use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

use archforge_mof::claims::{Claims, Key, Listed, Rest};
use archforge_mof::digest::Digest;
use archforge_mof::places::{ListRule, ListRules, MAX_RANK, Mark, Rank};
use archforge_mof::rows::{Cell, MAX_NESTING, Rows};
use archforge_mof::schema::{Junction, Table};
use archforge_mof::{ClassId, NameKind, PropId, TypeRef, Universe, Uuid};

pub(crate) const PARTS: &str = "model_part";
pub(crate) const PART_COLUMNS: [(&str, &str); 4] =
    [("id", "BINARY(16) NOT NULL"), ("owner_and_claim", "BINARY(16) NOT NULL"), (OWNER, "BINARY(16) NULL"), ("place", "VARBINARY(4177) NULL")];
pub(crate) const MAX_PLACE: usize = 16 + MAX_NAME + 1 + MAX_RANK;
pub(crate) const MAX_NAME: usize = 64;
pub(crate) const OWNER: &str = "owner";
pub(crate) const CLAIMS: &str = "model_claim";
pub(crate) const CLAIM_COLUMNS: [(&str, &str); 2] = [("claim", "BINARY(16) NOT NULL"), ("part", "BINARY(16) NOT NULL")];
pub(crate) const ORDER: &str = "model_order";
pub(crate) const ORDER_COLUMNS: [(&str, &str); 3] =
    [(OWNER, "BINARY(16) NOT NULL"), ("list", "VARCHAR(64) NOT NULL"), ("mark", "BINARY(16) NOT NULL")];
pub(crate) const ANCHORS: &str = "model_anchor";
pub(crate) const ANCHOR_COLUMNS: [(&str, &str); 2] = [("id", "BINARY(16) NOT NULL"), ("owner_and_claim", "BINARY(16) NOT NULL")];
pub(crate) const RESTS: &str = "model_rest";
pub(crate) const REST_COLUMNS: [(&str, &str); 3] =
    [("part", "BINARY(16) NOT NULL"), ("on_part", "BINARY(16) NOT NULL"), ("on_digest", "BINARY(16) NOT NULL")];
pub(crate) const WORK: &str = "model_work";
pub(crate) const WORK_COLUMNS: [(&str, &str); 1] = [("mark", "BINARY(16) NOT NULL")];
pub(crate) const TOGETHER: [(&str, &[(&str, &str)], usize); 6] = [
    (PARTS, &PART_COLUMNS, 1),
    (CLAIMS, &CLAIM_COLUMNS, 1),
    (ORDER, &ORDER_COLUMNS, 2),
    (ANCHORS, &ANCHOR_COLUMNS, 1),
    (RESTS, &REST_COLUMNS, 1),
    (WORK, &WORK_COLUMNS, 1),
];
pub(crate) const TOGETHER_REFER: [(&str, &str); 4] = [(PARTS, OWNER), (ORDER, OWNER), (ANCHORS, ANCHOR_COLUMNS[0].0), (RESTS, REST_COLUMNS[0].0)];
pub(crate) const ANCHOR_KEY: &str = "UNIQUE KEY `anchor_digest` (`id`, `owner_and_claim`)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kept {
    Places,
    Set,
    Positions,
}

pub(crate) fn kept(universe: &Universe, rules: &ListRules, j: &Junction) -> Result<Kept, String> {
    let Some(prop) = universe.prop(j.prop) else { return Err(format!("{} has no property", j.name)) };
    if prop.is_composite {
        return Ok(Kept::Places);
    }
    match rules.of(j.prop) {
        ListRule::NoOrder if refers(universe, j.prop) && prop.is_unique => Ok(Kept::Set),
        ListRule::NoOrder => Err(format!("{} has no order and does not hold elements, each once", j.name)),
        ListRule::Additions => Err(format!("{} takes what each branch adds and does not own it", j.name)),
        ListRule::Whole => Ok(Kept::Positions),
    }
}

fn place(owner: Uuid, list: &str, rank: &Rank) -> Cell {
    Cell::Bytes(owner.0.iter().copied().chain(list.bytes()).chain([0]).chain(rank.bytes().iter().copied()).collect())
}

pub(crate) fn read_place(bytes: &[u8]) -> Option<(Uuid, &[u8], Rank)> {
    let (owner, rest) = bytes.split_first_chunk::<16>()?;
    let end = rest.iter().position(|b| *b == 0).filter(|end| (1..=MAX_NAME).contains(end))?;
    Some((Uuid(*owner), rest.get(..end)?, Rank::new(rest.get(end + 1..)?)?))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForeignKey {
    pub(crate) name: String,
    pub(crate) table: &'static str,
    pub(crate) to: &'static str,
    pub(crate) columns: Vec<(&'static str, &'static str)>,
}

impl fmt::Display for ForeignKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let named = |names: Vec<&str>| names.into_iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ");
        let (own, other) = self.columns.iter().copied().unzip();
        write!(f, "CONSTRAINT `{}` FOREIGN KEY ({}) REFERENCES `{}` ({})", self.name, named(own), self.to, named(other))
    }
}

impl ForeignKey {
    pub(crate) fn index(&self) -> String {
        let columns: Vec<String> = self.columns.iter().map(|(own, _)| format!("`{own}`")).collect();
        format!("KEY `{}` ({})", self.name, columns.join(", "))
    }
}

pub(crate) fn reference(table: &'static str, column: &'static str) -> ForeignKey {
    let digest = Digest::of("reference").with(table.as_bytes()).with(column.as_bytes()).id();
    let name = format!("held_{}", digest.0.iter().map(|b| format!("{b:02x}")).collect::<String>());
    ForeignKey { name, table, to: PARTS, columns: vec![(column, PART_COLUMNS[0].0)] }
}

pub(crate) fn rests() -> ForeignKey {
    let columns = [REST_COLUMNS[1].0, REST_COLUMNS[2].0].into_iter().zip(ANCHOR_COLUMNS.map(|(name, _)| name)).collect();
    ForeignKey { name: "held_rests".into(), table: RESTS, to: ANCHORS, columns }
}

pub(crate) fn refers(universe: &Universe, prop: PropId) -> bool {
    universe.prop(prop).is_some_and(|p| matches!(p.ty, TypeRef::Class(_) | TypeRef::Any))
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Held {
    pub(crate) parts: Vec<[Cell; 4]>,
    pub(crate) claims: Vec<[Cell; 2]>,
    pub(crate) order: Vec<[Cell; 3]>,
    pub(crate) anchors: Vec<Anchor>,
    pub(crate) rests: Vec<Rested>,
}

pub(crate) type Anchor = [Uuid; 2];
pub(crate) type Rested = [Uuid; 3];

#[derive(Debug)]
pub(crate) struct Rules {
    tables: Vec<TableRules>,
    lists: Vec<ListRead>,
    entries: Vec<EntryRule>,
    rests: Vec<Option<RestRule>>,
    anchors: BTreeSet<usize>,
}

#[derive(Debug)]
struct ListRead {
    name: &'static str,
    rule: ListRule,
    marked_as: &'static str,
    refers: bool,
    owning: bool,
}

#[derive(Debug)]
struct TableRules {
    name: &'static str,
    id: usize,
    refers: Vec<(usize, &'static str)>,
    owned: Vec<usize>,
    claims: Vec<Rule>,
}

#[derive(Debug)]
struct Rule {
    of: String,
    key: Vec<Place>,
}

#[derive(Debug)]
struct EntryRule {
    of: String,
    table: usize,
    mark: usize,
    value: &'static str,
    list: usize,
}

#[derive(Debug)]
enum RestRule {
    Owner { name: usize, names: &'static [&'static str], on: BTreeSet<usize> },
    Through { through: usize, at: usize, then: Named },
}

impl RestRule {
    fn describe(&self) -> String {
        match self {
            RestRule::Owner { name, names, on } => format!("the owner at {on:?} by {name} {names:?}"),
            RestRule::Through { through, at, then } => format!("through {through} at {at} then {}", then.describe()),
        }
    }
}

#[derive(Debug)]
enum Place {
    Owner,
    Within(usize),
    OwnerOf(usize),
    Name(usize),
    One(Named),
    OneOrNone(Named),
    Pair(usize, usize),
    Through { through: usize, at: usize, then: Named, is: usize },
}

#[derive(Debug, Clone, Copy)]
enum Named {
    Column(usize),
    List(usize),
}

impl Place {
    fn describe(&self) -> String {
        match self {
            Place::Owner => "owner".to_string(),
            Place::Within(table) => format!("within {table}"),
            Place::OwnerOf(table) => format!("owner of {table}"),
            Place::Name(column) => format!("name {column}"),
            Place::One(one) => format!("one {}", one.describe()),
            Place::OneOrNone(one) => format!("one or none {}", one.describe()),
            Place::Pair(a, b) => format!("pair {a} {b}"),
            Place::Through { through, at, then, is } => format!("through {through} at {at} then {} is {is}", then.describe()),
        }
    }
}

impl Named {
    fn describe(self) -> String {
        match self {
            Named::Column(at) => format!("column {at}"),
            Named::List(at) => format!("list {at}"),
        }
    }
}

impl Rules {
    pub(crate) fn new(universe: &Universe, tables: &[Table], junctions: &[Junction], claims: &Claims, lists: &ListRules) -> Result<Rules, String> {
        let find = Find { universe, tables, junctions };
        let owns = |p: PropId| universe.prop(p).is_some_and(|p| p.is_composite);
        let mut of: HashSet<&str> = HashSet::new();
        if let Some(twice) = claims.elements.iter().map(|c| c.of).chain(claims.entries.iter().map(|c| c.of)).find(|w| !of.insert(w)) {
            return Err(format!("two rules claim the {twice:?}"));
        }
        let mut out = Vec::with_capacity(tables.len());
        for (at, t) in tables.iter().enumerate() {
            let mut rules = Vec::new();
            for claim in claims.elements.iter().filter(|c| c.classes.contains(&t.class)) {
                let key = claim.key.iter().map(|k| find.place(at, *k)).collect::<Result<_, _>>()?;
                rules.push(Rule { of: claim.of.to_string(), key });
            }
            let kind = claims.names.iter().find(|(class, _)| *class == t.class).map(|(_, kind)| *kind);
            if let (Some(kind), Some(name)) = (kind, universe.info(t.class).and_then(|i| i.name_prop)) {
                let of = format!("name {} {} {}", find.metamodel(name.metamodel()), universe.prop_name(name), find.kind(kind));
                rules.push(Rule { of, key: vec![Place::Owner, Place::Name(find.column(at, name)?)] });
            }
            let refers =
                t.columns.iter().enumerate().filter(|(_, c)| c.prop.is_some_and(|p| refers(universe, p))).map(|(i, c)| (i, c.name)).collect();
            let owned = t.columns.iter().enumerate().filter(|(_, c)| c.prop.is_some_and(owns)).map(|(i, _)| i).collect();
            let id = t.columns.iter().position(|c| c.prop.is_none()).ok_or_else(|| format!("the table {} has no id", t.name))?;
            out.push(TableRules { name: t.name, id, refers, owned, claims: rules });
        }
        for class in claims.elements.iter().flat_map(|c| c.classes) {
            find.table(*class)?;
        }
        let entries = claims.entries.iter().map(|c| find.entry(c)).collect::<Result<_, _>>()?;
        let mut rests: Vec<Option<RestRule>> = tables.iter().map(|_| None).collect();
        let mut anchors = BTreeSet::new();
        for rest in &claims.rests {
            let table = find.table(rest.class())?;
            let on = rest.on().iter().map(|class| find.table(*class)).collect::<Result<BTreeSet<_>, _>>()?;
            anchors.extend(&on);
            let rule = match *rest {
                Rest::Owner { names, .. } => RestRule::Owner { name: find.name(table)?, names, on },
                Rest::Through { through, at, then, .. } => {
                    let at = find.table(at)?;
                    RestRule::Through { through: find.column(table, through)?, at, then: find.named(at, then)? }
                }
            };
            if rests.get_mut(table).and_then(|of| of.replace(rule)).is_some() {
                return Err(format!("two rules say what {} rests on", universe.class_name(rest.class())));
            }
        }
        let read = |j: &Junction| {
            let with = lists.marked_as(j.prop);
            let marked_as = junctions.iter().find(|other| (other.class, other.prop) == (j.class, with)).map_or(j.name, |other| other.name);
            ListRead { name: j.name, rule: lists.of(j.prop), marked_as, refers: refers(universe, j.prop), owning: owns(j.prop) }
        };
        let lists = junctions.iter().map(read).collect();
        Ok(Rules { tables: out, lists, entries, rests, anchors })
    }

    pub(crate) fn describe(&self) -> String {
        let mut text = String::new();
        for (at, t) in self.tables.iter().enumerate() {
            for rule in &t.claims {
                let key: Vec<String> = rule.key.iter().map(Place::describe).collect();
                text.push_str(&format!("claim {at} {} {}\n", rule.of, key.join(", ")));
            }
        }
        for rule in &self.entries {
            text.push_str(&format!("claim {} {} {} {} {}\n", rule.table, rule.of, rule.mark, rule.value, rule.list));
        }
        for list in &self.lists {
            text.push_str(&format!("list {} {:?} {}\n", list.name, list.rule, list.marked_as));
        }
        for (at, rule) in self.rests.iter().enumerate().filter_map(|(at, rule)| Some((at, rule.as_ref()?))) {
            text.push_str(&format!("rest {at} {}\n", rule.describe()));
        }
        text.push_str(&format!("anchors {:?}\n", self.anchors));
        text
    }

    pub(crate) fn ranks(&self, rows: &Rows, index: usize) -> impl Iterator<Item = Rank> {
        ranks(self.lists.get(index).map_or(ListRule::Whole, |list| list.rule), rows, index)
    }

    pub(crate) fn held(&self, rows: &Rows) -> Result<Held, String> {
        let model = Model::new(self, rows);
        model.whole(self)?;
        let mut parts = Vec::with_capacity(model.elements.len());
        let mut claims: BTreeMap<Uuid, Uuid> = BTreeMap::new();
        let mut claim = |claim: Uuid, part: Uuid| {
            claims.entry(claim).and_modify(|has| *has = part.min(*has)).or_insert(part);
        };
        for (rules, table_rows) in self.tables.iter().zip(&rows.tables) {
            for row in table_rows {
                let Some(id) = id_at(row, rules.id) else { continue };
                let own = rules.claims.iter().find_map(|rule| model.claim(rule, id, row));
                if let Some(own) = own {
                    claim(own.claim.id(), id);
                }
                let element = model.elements.get(&id);
                let owner = element.and_then(|e| e.owner);
                let place = match (owner, element.and_then(|e| e.place.as_ref())) {
                    (Some(owner), Some((list, rank))) => place(owner, self.lists.get(*list).map_or("", |list| list.name), rank),
                    _ => Cell::Null,
                };
                parts.push([Cell::Id(id), Cell::Id(digest(owner, own)), owner.map_or(Cell::Null, Cell::Id), place]);
            }
        }
        for rule in &self.entries {
            let (Some(rules), Some(table_rows), Some(listed)) =
                (self.tables.get(rule.table), rows.tables.get(rule.table), rows.junctions.get(rule.list))
            else {
                continue;
            };
            let marked = |row: &&Vec<Cell>| matches!(row.get(rule.mark), Some(Cell::Text(t)) if **t == *rule.value);
            let owners: HashSet<Uuid> = table_rows.iter().filter(marked).filter_map(|row| id_at(row, rules.id)).collect();
            for (owner, _, entry) in listed.iter().filter(|(owner, ..)| owners.contains(owner)) {
                if let Cell::Id(entry) = entry {
                    claim(Digest::of(&rule.of).with(&entry.0).id(), *owner);
                }
            }
        }
        let marked = |owner: Uuid, list: &str, mark: Mark| [Cell::Id(owner), Cell::Text(list.into()), Cell::Id(Uuid(mark.0))];
        let marks =
            self.lists.iter().zip(&rows.order.marks).flat_map(|(list, marks)| marks.iter().map(move |(o, mark)| marked(*o, list.name, *mark)));
        let top = rows.order.tree.and_then(|mark| Some((model.elements.iter().filter(|(_, e)| e.owner.is_none()).map(|(id, _)| *id).min()?, mark)));
        let order = marks.chain(top.map(|(top, mark)| marked(top, "", mark))).collect();
        let (anchors, rests) = self.rests(&model)?;
        Ok(Held { parts, claims: claims.into_iter().map(|(claim, part)| [Cell::Id(claim), Cell::Id(part)]).collect(), order, anchors, rests })
    }

    pub(crate) fn check_rests(&self, model: &Model, anchors: &BTreeSet<Anchor>, rests: &BTreeSet<Rested>) -> Result<(), String> {
        let now: BTreeSet<Rested> = self.rests(model)?.1.into_iter().collect();
        if let Some([part, on, _]) = now.difference(rests).next() {
            return Err(format!("{part} rests on {on}, and {RESTS} does not say so as it is now"));
        }
        if let Some([part, on, _]) = rests.difference(&now).next() {
            return Err(format!("{RESTS} says that {part} rests on {on}, which it does not"));
        }
        match rests.iter().find(|[_, on, digest]| !anchors.contains(&[*on, *digest])) {
            Some([part, on, _]) => Err(format!("{part} rests on {on}, which {ANCHORS} does not hold as it is now")),
            None => Ok(()),
        }
    }

    fn rests(&self, model: &Model) -> Result<(Vec<Anchor>, Vec<Rested>), String> {
        let (mut anchors, mut resting) = (Vec::new(), Vec::new());
        for (table, (rules, table_rows)) in self.tables.iter().zip(&model.rows.tables).enumerate() {
            let (anchored, rule) = (self.anchors.contains(&table), self.rests.get(table).and_then(Option::as_ref));
            if !anchored && rule.is_none() {
                continue;
            }
            for (id, row) in table_rows.iter().filter_map(|row| Some((id_at(row, rules.id)?, row))) {
                if anchored {
                    let claimed = rules.claims.iter().find_map(|rule| model.claim(rule, id, row));
                    anchors.push([id, digest(model.elements.get(&id).and_then(|e| e.owner), claimed)]);
                }
                resting.extend(rule.and_then(|rule| model.rests_on(rule, id, row)).map(|on| (id, on)));
            }
        }
        let digests: HashMap<Uuid, Uuid> = anchors.iter().map(|[id, digest]| (*id, *digest)).collect();
        let row = |(part, on): (Uuid, Uuid)| match digests.get(&on) {
            Some(digest) => Ok([part, on, *digest]),
            None => Err(format!("{part} rests on {on}, which is no element that others may rest on")),
        };
        let rests = resting.into_iter().map(row).collect::<Result<_, _>>()?;
        Ok((anchors, rests))
    }
}

fn digest(owner: Option<Uuid>, claimed: Option<Claimed>) -> Uuid {
    let spelled = claimed.map(|own| own.spelled.id());
    [owner, spelled].iter().fold(Digest::of("part"), |held, one| held.with(one.as_ref().map_or(&[], |id| &id.0))).id()
}

struct Find<'a> {
    universe: &'a Universe,
    tables: &'a [Table],
    junctions: &'a [Junction],
}

impl Find<'_> {
    fn metamodel(&self, index: u16) -> String {
        self.universe.metamodels().find(|m| m.index == index).map_or_else(|| index.to_string(), |m| m.name.to_string())
    }

    fn kind(&self, kind: NameKind) -> String {
        match kind {
            NameKind::Group(name) => format!("group {name}"),
            NameKind::Class(class) => format!("class {}", self.universe.class_name(class)),
        }
    }

    fn table(&self, class: ClassId) -> Result<usize, String> {
        self.tables.iter().position(|t| t.class == class).ok_or_else(|| format!("{} is claimed and has no table", self.universe.class_name(class)))
    }

    fn missing(&self, table: usize, prop: PropId) -> String {
        let table = self.tables.get(table).map_or("a table", |t| t.name);
        format!("{table} does not hold {}, which a claim reads", self.universe.prop_name(prop))
    }

    fn column(&self, table: usize, prop: PropId) -> Result<usize, String> {
        let columns = self.tables.get(table).map(|t| t.columns).unwrap_or_default();
        columns.iter().position(|c| c.prop == Some(prop)).ok_or_else(|| self.missing(table, prop))
    }

    fn list(&self, table: usize, prop: PropId) -> Result<usize, String> {
        let class = self.tables.get(table).map(|t| t.class);
        self.junctions.iter().position(|j| Some(j.class) == class && j.prop == prop).ok_or_else(|| self.missing(table, prop))
    }

    fn entry(&self, c: &Listed) -> Result<EntryRule, String> {
        let table = self.table(c.class)?;
        Ok(EntryRule { of: c.of.to_string(), table, mark: self.column(table, c.mark)?, value: c.value, list: self.list(table, c.list)? })
    }

    fn name(&self, table: usize) -> Result<usize, String> {
        let name = self.tables.get(table).and_then(|t| self.universe.info(t.class)?.name_prop);
        self.column(table, name.ok_or("a claim reads the name of a class without one")?)
    }

    fn named(&self, table: usize, prop: PropId) -> Result<Named, String> {
        self.column(table, prop).map(Named::Column).or_else(|_| self.list(table, prop).map(Named::List))
    }

    fn place(&self, table: usize, key: Key) -> Result<Place, String> {
        Ok(match key {
            Key::Owner => Place::Owner,
            Key::Within(class) => Place::Within(self.table(class)?),
            Key::OwnerOf(class) => Place::OwnerOf(self.table(class)?),
            Key::Name => Place::Name(self.name(table)?),
            Key::One(prop) => Place::One(self.named(table, prop)?),
            Key::OneOrNone(prop) => Place::OneOrNone(self.named(table, prop)?),
            Key::Pair(a, b) => Place::Pair(self.column(table, a)?, self.column(table, b)?),
            Key::Through { through, at, then, is } => {
                let at = self.table(at)?;
                Place::Through { through: self.column(table, through)?, at, then: self.named(at, then)?, is: self.table(is)? }
            }
        })
    }
}

pub(crate) struct Model<'a> {
    rows: &'a Rows,
    elements: HashMap<Uuid, Element>,
    twice: Option<Uuid>,
    single: HashMap<(usize, Uuid), Option<Uuid>>,
}

fn ranks(rule: ListRule, rows: &Rows, index: usize) -> impl Iterator<Item = Rank> {
    let list = rows.junctions.get(index).map_or(&[][..], Vec::as_slice);
    let given = rows.order.ranks.get(index).filter(|ranks| ranks.len() == list.len());
    list.iter().enumerate().map(move |(row, (_, at, _))| match given.and_then(|ranks| ranks.get(row)) {
        _ if rule == ListRule::NoOrder => Rank::none(),
        Some(rank) => rank.clone(),
        None => Rank::at(usize::try_from(*at).unwrap_or(usize::MAX)),
    })
}

struct Element {
    table: usize,
    row: usize,
    owner: Option<Uuid>,
    place: Option<(usize, Rank)>,
}

#[derive(Debug)]
pub(crate) struct Gone {
    pub(crate) table: &'static str,
    column: &'static str,
    id: Uuid,
}

impl fmt::Display for Gone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{} refers to {}, which is no element of the model", self.table, self.column, self.id)
    }
}

impl<'a> Model<'a> {
    pub(crate) fn new(rules: &Rules, rows: &'a Rows) -> Model<'a> {
        let mut elements = HashMap::with_capacity(rows.tables.iter().map(Vec::len).sum());
        for (table, (read, table_rows)) in rules.tables.iter().zip(&rows.tables).enumerate() {
            for (row, cells) in table_rows.iter().enumerate() {
                if let Some(id) = id_at(cells, read.id) {
                    elements.insert(id, Element { table, row, owner: None, place: None });
                }
            }
        }
        let mut twice = None;
        let mut own = |owner: Uuid, part: Uuid, place: Option<(usize, Rank)>| {
            if let Some(element) = elements.get_mut(&part) {
                if element.owner.is_some() {
                    twice = Some(part);
                }
                (element.owner, element.place) = (Some(owner), place);
            }
        };
        for (read, table_rows) in rules.tables.iter().zip(&rows.tables) {
            for (cells, column) in table_rows.iter().flat_map(|cells| read.owned.iter().map(move |c| (cells, *c))) {
                if let (Some(owner), Some(part)) = (id_at(cells, read.id), id_at(cells, column)) {
                    own(owner, part, None);
                }
            }
        }
        for (index, (read, list)) in rules.lists.iter().zip(&rows.junctions).enumerate().filter(|(_, (read, _))| read.owning) {
            for ((owner, _, part), rank) in list.iter().zip(ranks(read.rule, rows, index)) {
                if let Cell::Id(part) = part {
                    own(*owner, *part, Some((index, rank)));
                }
            }
        }
        let mut single: HashMap<(usize, Uuid), Option<Uuid>> = HashMap::new();
        for at in rules.lists_read() {
            for (owner, _, entry) in rows.junctions.get(at).into_iter().flatten() {
                let entry = if let Cell::Id(entry) = entry { Some(*entry) } else { None };
                single.entry((at, *owner)).and_modify(|one| *one = None).or_insert(entry);
            }
        }
        Model { rows, elements, twice, single }
    }

    fn rests_on(&self, rule: &RestRule, id: Uuid, row: &[Cell]) -> Option<Uuid> {
        match rule {
            RestRule::Owner { name, names, on } => match row.get(*name)? {
                Cell::Text(text) if names.contains(&&**text) => {
                    let owner = self.elements.get(&id)?.owner?;
                    self.elements.get(&owner).filter(|e| on.contains(&e.table)).map(|_| owner)
                }
                _ => None,
            },
            RestRule::Through { through, at, then } => {
                let through = id_at(row, *through)?;
                let element = self.elements.get(&through).filter(|e| e.table == *at)?;
                self.one(through, self.rows.tables.get(*at)?.get(element.row)?, *then)
            }
        }
    }

    fn whole(&self, rules: &Rules) -> Result<(), String> {
        if let Some(twice) = self.twice {
            return Err(format!("{twice} is owned in two places"));
        }
        self.gone(rules).map_or(Ok(()), |gone| Err(gone.to_string()))
    }

    pub(crate) fn gone(&self, rules: &Rules) -> Option<Gone> {
        let there = |id: &Uuid| self.elements.contains_key(id);
        let gone = |table, column, id| Some(Gone { table, column, id });
        for (read, table_rows) in rules.tables.iter().zip(&self.rows.tables) {
            for (row, (at, column)) in table_rows.iter().flat_map(|row| read.refers.iter().map(move |at| (row, *at))) {
                if let Some(id) = id_at(row, at).filter(|id| !there(id)) {
                    return gone(read.name, column, id);
                }
            }
        }
        for (read, list) in rules.lists.iter().zip(&self.rows.junctions) {
            for (owner, _, entry) in list {
                if !there(owner) {
                    return gone(read.name, "owner", *owner);
                }
                if let Cell::Id(entry) = entry
                    && read.refers
                    && !there(entry)
                {
                    return gone(read.name, "value", *entry);
                }
            }
        }
        for (read, marks) in rules.lists.iter().zip(&self.rows.order.marks) {
            if let Some((owner, _)) = marks.iter().find(|(owner, _)| !there(owner)) {
                return gone(ORDER, read.name, *owner);
            }
        }
        None
    }

    fn claim(&self, rule: &Rule, id: Uuid, row: &[Cell]) -> Option<Claimed> {
        let owner = |id: Uuid| self.elements.get(&id)?.owner;
        let mut claim = Claimed::of(&rule.of);
        for place in &rule.key {
            claim = match place {
                Place::Owner => claim.with(&owner(id)?.0),
                Place::Within(table) => claim.with(&self.within(id, *table)?.0),
                Place::OwnerOf(table) => claim.with(&owner(self.within(id, *table)?)?.0),
                Place::Name(column) => match row.get(*column)? {
                    Cell::Text(name) if !name.is_empty() => claim.name(name),
                    _ => return None,
                },
                Place::One(named) => claim.with(&self.one(id, row, *named)?.0),
                Place::OneOrNone(named) => match self.one(id, row, *named) {
                    Some(one) => claim.with(&one.0),
                    None => claim.with(&[]),
                },
                Place::Pair(a, b) => {
                    let (a, b) = (id_at(row, *a)?, id_at(row, *b)?);
                    claim.with(&a.min(b).0).with(&a.max(b).0)
                }
                Place::Through { through, at, then, is } => {
                    let through = id_at(row, *through)?;
                    let element = self.elements.get(&through).filter(|e| e.table == *at)?;
                    let named = self.one(through, self.rows.tables.get(*at)?.get(element.row)?, *then)?;
                    claim.with(&self.elements.get(&named).filter(|e| e.table == *is).map(|_| named)?.0)
                }
            };
        }
        Some(claim)
    }

    fn within(&self, id: Uuid, table: usize) -> Option<Uuid> {
        std::iter::successors(self.elements.get(&id)?.owner, |up| self.elements.get(up)?.owner)
            .take(MAX_NESTING)
            .find(|up| self.elements.get(up).is_some_and(|e| e.table == table))
    }

    fn one(&self, id: Uuid, row: &[Cell], named: Named) -> Option<Uuid> {
        match named {
            Named::Column(column) => id_at(row, column),
            Named::List(at) => self.single.get(&(at, id)).copied().flatten(),
        }
    }
}

impl Rules {
    fn lists_read(&self) -> HashSet<usize> {
        let places = self.tables.iter().flat_map(|t| &t.claims).flat_map(|rule| &rule.key);
        let named = places.filter_map(|place| match place {
            Place::One(named) | Place::OneOrNone(named) | Place::Through { then: named, .. } => Some(*named),
            _ => None,
        });
        let through = |rule: &RestRule| if let RestRule::Through { then, .. } = rule { Some(*then) } else { None };
        let named = named.chain(self.rests.iter().flatten().filter_map(through));
        named.filter_map(|named| if let Named::List(at) = named { Some(at) } else { None }).collect()
    }
}

#[derive(Clone, Copy)]
struct Claimed {
    claim: Digest,
    spelled: Digest,
}

impl Claimed {
    fn of(word: &str) -> Claimed {
        Claimed { claim: Digest::of(word), spelled: Digest::of(word) }
    }

    fn with(self, bytes: &[u8]) -> Claimed {
        Claimed { claim: self.claim.with(bytes), spelled: self.spelled.with(bytes) }
    }

    fn name(self, name: &str) -> Claimed {
        Claimed { claim: self.claim.with(archforge_mof::name_key(name).as_bytes()), spelled: self.spelled.with(name.as_bytes()) }
    }
}

fn id_at(row: &[Cell], column: usize) -> Option<Uuid> {
    match row.get(column) {
        Some(Cell::Id(id)) => Some(*id),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_reads_back_as_written() {
        let owner = Uuid([7; 16]);
        for (list, rank) in [("a", vec![]), ("core_model_member", vec![0, 1, 0]), (&"n".repeat(MAX_NAME), vec![9; MAX_RANK])] {
            let rank = Rank::new(&rank).unwrap();
            let Cell::Bytes(bytes) = place(owner, list, &rank) else { panic!("not bytes") };
            assert!(bytes.len() <= MAX_PLACE);
            assert_eq!(read_place(&bytes), Some((owner, list.as_bytes(), rank)));
        }
        let whole: Vec<u8> = [&owner.0[..], b"list", &[0], &[1; MAX_RANK + 1]].concat();
        for bytes in [&whole[..], &whole[..15], &whole[..20], &[&owner.0[..], &[0, 1]].concat()] {
            assert_eq!(read_place(bytes), None);
        }
        assert_eq!(PART_COLUMNS[3].1, format!("VARBINARY({MAX_PLACE}) NULL"));
    }
}
