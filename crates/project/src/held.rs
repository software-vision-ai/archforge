//! What makes a merge of two branches whole or refused, beside the metamodels' tables. Dolt merges
//! row by row and knows no model, so what every branch keeps on its own is stored where a merge
//! meets it:
//!
//! - [`PARTS`] has one row for every element, keyed by its id. Every column and every list that
//!   refers to an element, and the owner of every list, does so by a foreign key to it
//!   ([`reference`]), so a merge that would keep a reference to an element the other branch removed
//!   is refused.
//! - [`CLAIMS`] has one row for everything that may exist once ([`Claims`]), keyed by a digest of
//!   what that is, with the element that has it. Two branches that each make one put two elements
//!   in one row, which Dolt refuses.
//! - An element's own row of [`PARTS`] also holds its place in the list that owns it: the owner, the
//!   list and the rank among its entries, as one cell ([`archforge_mof::places`]). Each addition to a
//!   list is a row of its own, so what two branches add merges, and an element two branches put in
//!   two places is refused. An element a single property holds has an owner and no place.
//! - [`ORDER`] has one row for each mark: of a list whose order, or whose content where it is decided
//!   as a whole, two branches must not both change, and of who owns whom.
//! - A holder whose elements' names would mean more were it elsewhere ([`archforge_mof::claims::Reserved`])
//!   has those names in its digest too.
//! - An element's own row of [`PARTS`] holds one digest of its owner and its claim. Of two branches,
//!   one may move an element and the other name it, or both may move it, apart: every other row then
//!   merges, and this one, changed by both, is the conflict. The owner is in it whether or not the
//!   element claims anything, as an element without a name claims none until the other branch names
//!   it; and the two are one cell, as Dolt merges two cells of a row that each branch changed one of.
//!   The claim is in it with its name as spelled, so a rename that changes only the case meets a
//!   move as well: UML's package Types is known by its name exactly. What is claimed, in [`CLAIMS`],
//!   ignores case. A name no claim is made of, as a dependency's, is in neither: no rule reads it
//!   with the owner, so its rename and a move merge.
//!
//! The digests and the claims are worked out of the rows written, by rules the metamodels give;
//! nothing reads them back into a model. The places and the marks are read back: they are the only
//! record of a list of parts. A claim's own row names its element without a foreign key: an element that goes, or
//! claims something else, changes its row of [`PARTS`], so there is nothing left for one to refuse.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use archforge_mof::claims::{Claims, Key, Listed};
use archforge_mof::digest::Digest;
use archforge_mof::places::{ListRule, ListRules, MAX_RANK, Mark, Rank};
use archforge_mof::rows::{Cell, MAX_NESTING, Rows};
use archforge_mof::schema::{Junction, Table};
use archforge_mof::{ClassId, NameKind, PropId, TypeRef, Universe, Uuid};

/// The table of every element.
pub(crate) const PARTS: &str = "model_part";
/// Its columns: the element's id, the digest of its owner and its claim, its owner, and its place in
/// the owner's list ([`place`]), both empty where it has none.
pub(crate) const PART_COLUMNS: [(&str, &str); 4] =
    [("id", "BINARY(16) NOT NULL"), ("owner_and_claim", "BINARY(16) NOT NULL"), (OWNER, "BINARY(16) NULL"), ("place", "VARBINARY(4177) NULL")];
/// The most bytes of a place: the owner's id, the longest name of a list, the zero after it and the
/// longest rank. [`PART_COLUMNS`] says it.
pub(crate) const MAX_PLACE: usize = 16 + MAX_NAME + 1 + MAX_RANK;
/// The longest name SQL takes.
pub(crate) const MAX_NAME: usize = 64;
/// The column that names an element's owner, or the one whose list it is.
pub(crate) const OWNER: &str = "owner";
/// The table of what may exist once.
pub(crate) const CLAIMS: &str = "model_claim";
/// Its columns: the claim, and the element that has it.
pub(crate) const CLAIM_COLUMNS: [(&str, &str); 2] = [("claim", "BINARY(16) NOT NULL"), ("part", "BINARY(16) NOT NULL")];
/// The table of the marks.
pub(crate) const ORDER: &str = "model_order";
/// Its columns: the element whose list it is, the list's name, and the mark. The mark of who owns
/// whom is under the element nothing owns, with no list's name.
pub(crate) const ORDER_COLUMNS: [(&str, &str); 3] =
    [(OWNER, "BINARY(16) NOT NULL"), ("list", "VARCHAR(64) NOT NULL"), ("mark", "BINARY(16) NOT NULL")];
/// The tables that hold a model together, each with its columns and how many of the first of them
/// are its key.
pub(crate) const TOGETHER: [(&str, &[(&str, &str)], usize); 3] = [(PARTS, &PART_COLUMNS, 1), (CLAIMS, &CLAIM_COLUMNS, 1), (ORDER, &ORDER_COLUMNS, 2)];
/// The columns of them that refer to an element.
pub(crate) const TOGETHER_REFER: [(&str, &str); 2] = [(PARTS, OWNER), (ORDER, OWNER)];

/// How a project stores a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kept {
    /// By the places of the elements it owns: it has no table.
    Places,
    /// In a table of its own keyed by the owner and the element, as nobody sees an order.
    Set,
    /// In a table of its own keyed by the owner and the position.
    Positions,
}

/// How the list `j` is stored; refused where two of its entries could not be told apart, or where the
/// entries two branches each add would meet at one position.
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

/// An element's place: its owner, the list and the rank in it, as one cell. A name holds no zero, so
/// the rank starts after the first one.
fn place(owner: Uuid, list: &str, rank: &Rank) -> Cell {
    Cell::Bytes(owner.0.iter().copied().chain(list.bytes()).chain([0]).chain(rank.bytes().iter().copied()).collect())
}

/// The owner, the list's name and the rank a [`place`] says; none for bytes that are no place.
pub(crate) fn read_place(bytes: &[u8]) -> Option<(Uuid, &[u8], Rank)> {
    let (owner, rest) = bytes.split_first_chunk::<16>()?;
    let end = rest.iter().position(|b| *b == 0).filter(|end| (1..=MAX_NAME).contains(end))?;
    Some((Uuid(*owner), rest.get(..end)?, Rank::new(rest.get(end + 1..)?)?))
}

/// The foreign key that holds the elements `column` of `table` refers to, as a table's definition
/// says it. Its name is made of the two alone, so two branches that each make the table make one.
pub(crate) fn reference(table: &str, column: &str) -> String {
    let name: String = Digest::of("reference").with(table.as_bytes()).with(column.as_bytes()).id().0.iter().map(|b| format!("{b:02x}")).collect();
    format!("CONSTRAINT `held_{name}` FOREIGN KEY (`{column}`) REFERENCES `{PARTS}` (`{}`)", PART_COLUMNS[0].0)
}

/// Whether the values of `prop` are elements.
pub(crate) fn refers(universe: &Universe, prop: PropId) -> bool {
    universe.prop(prop).is_some_and(|p| matches!(p.ty, TypeRef::Class(_) | TypeRef::Any))
}

/// The rows of [`PARTS`], [`CLAIMS`] and [`ORDER`] for a model.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Held {
    pub(crate) parts: Vec<[Cell; 4]>,
    pub(crate) claims: Vec<[Cell; 2]>,
    pub(crate) order: Vec<[Cell; 3]>,
}

/// The rules of a project's [`Claims`], found in its tables.
#[derive(Debug)]
pub(crate) struct Rules {
    /// Beside each table of the schema.
    tables: Vec<TableRules>,
    /// Beside each list.
    lists: Vec<ListRead>,
    entries: Vec<EntryRule>,
    reserved: Vec<ReservedRule>,
}

/// What is read of a list's rows.
#[derive(Debug)]
struct ListRead {
    name: &'static str,
    rule: ListRule,
    /// The list of the same owners whose mark it has, by its name; its own unless it shares another's.
    marked_as: &'static str,
    /// Whether its entries are elements.
    refers: bool,
    /// Whether its owner owns them.
    owning: bool,
}

/// What is read of a table's rows.
#[derive(Debug)]
struct TableRules {
    name: &'static str,
    id: usize,
    /// The columns that name an element, each with its name.
    refers: Vec<(usize, &'static str)>,
    /// The columns that name an element the row's own owns.
    owned: Vec<usize>,
    /// In the order they are tried.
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

/// A [`Reserved`] as it is read: the numbers are a table's, a column's or a list's.
#[derive(Debug)]
struct ReservedRule {
    table: usize,
    name: usize,
    list: usize,
    named: usize,
    their_name: usize,
    names: &'static [&'static str],
    home: &'static str,
    root: EntryRule,
}

/// Where a [`Key`] is read: the numbers are a table's, a column's or a list table's.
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
    /// `claims` found in `tables` and `junctions`; refused where a rule names a class without a
    /// table or a property its class does not store, or is told apart from no other.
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
                // Two names are told apart by the property they are kept in too, as the store does.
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
        let mut reserved = Vec::with_capacity(claims.reserved.len());
        for r in &claims.reserved {
            let (table, named) = (find.table(r.class)?, find.table(r.named)?);
            reserved.push(ReservedRule {
                table,
                name: find.name(table)?,
                list: find.list(table, r.list)?,
                named,
                their_name: find.name(named)?,
                names: r.names,
                home: r.home,
                root: find.entry(&r.root)?,
            });
        }
        let read = |j: &Junction| {
            let with = lists.marked_as(j.prop);
            let marked_as = junctions.iter().find(|other| (other.class, other.prop) == (j.class, with)).map_or(j.name, |other| other.name);
            ListRead { name: j.name, rule: lists.of(j.prop), marked_as, refers: refers(universe, j.prop), owning: owns(j.prop) }
        };
        let lists = junctions.iter().map(read).collect();
        Ok(Rules { tables: out, lists, entries, reserved })
    }

    /// The rules as text, for the fingerprint of the tables they are written to, whose order the
    /// numbers in it follow.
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
        for r in &self.reserved {
            let root = format!("{} {} {} {}", r.root.table, r.root.mark, r.root.value, r.root.list);
            text.push_str(&format!("reserved {} {} {} {} {} {:?} {} {root}\n", r.table, r.name, r.list, r.named, r.their_name, r.names, r.home));
        }
        text
    }

    /// The rank each entry of the list at `index` is written with.
    pub(crate) fn ranks(&self, rows: &Rows, index: usize) -> impl Iterator<Item = Rank> {
        ranks(self.lists.get(index).map_or(ListRule::Whole, |list| list.rule), rows, index)
    }

    /// What `rows`, of the tables these rules were made for, hold. Of two elements that claim the
    /// same, as a merge by an Archforge without claims or a file may leave them, the one of the lower
    /// id has the claim: the same however the rows are ordered. Refused with the reason where a row
    /// refers to an element, or a list has an owner, that is not among `rows`. The foreign keys would
    /// refuse it too, but the rows are written without them (see `writing`).
    pub(crate) fn held(&self, rows: &Rows) -> Result<Held, String> {
        let model = Model::new(self, rows);
        model.whole(self)?;
        let mut parts = Vec::with_capacity(model.elements.len());
        let mut claims: BTreeMap<Uuid, Uuid> = BTreeMap::new();
        let mut claim = |claim: Uuid, part: Uuid| {
            claims.entry(claim).and_modify(|has| *has = part.min(*has)).or_insert(part);
        };
        let reserved = self.reserved.iter().flat_map(|rule| model.reserved(self, rule)).collect::<HashMap<_, _>>();
        for (rules, table_rows) in self.tables.iter().zip(&rows.tables) {
            for row in table_rows {
                let Some(id) = id_at(row, rules.id) else { continue };
                let own = rules.claims.iter().find_map(|rule| model.claim(rule, id, row));
                if let Some(own) = own {
                    claim(own.claim.id(), id);
                }
                let element = model.elements.get(&id);
                let owner = element.and_then(|e| e.owner);
                let spelled = own.map(|own| own.spelled.id());
                let held = [owner, spelled].iter().fold(Digest::of("part"), |held, one| held.with(one.as_ref().map_or(&[], |id| &id.0)));
                let held = reserved.get(&id).into_iter().flatten().fold(held, |held, name| held.with(name.as_bytes()));
                let place = match (owner, element.and_then(|e| e.place.as_ref())) {
                    (Some(owner), Some((list, rank))) => place(owner, self.lists.get(*list).map_or("", |list| list.name), rank),
                    _ => Cell::Null,
                };
                parts.push([Cell::Id(id), Cell::Id(held.id()), owner.map_or(Cell::Null, Cell::Id), place]);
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
        // The one element nothing owns; of several, as a file may leave them, always the same.
        let top = rows.order.tree.and_then(|mark| Some((model.elements.iter().filter(|(_, e)| e.owner.is_none()).map(|(id, _)| *id).min()?, mark)));
        let order = marks.chain(top.map(|(top, mark)| marked(top, "", mark))).collect();
        Ok(Held { parts, claims: claims.into_iter().map(|(claim, part)| [Cell::Id(claim), Cell::Id(part)]).collect(), order })
    }
}

/// Finds what a rule names in the tables.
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

    /// The column of the name of the elements of `table`.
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

/// The rows of a model as its claims are read from them.
struct Model<'a> {
    rows: &'a Rows,
    elements: HashMap<Uuid, Element>,
    /// An element two rows say they own, if there is one: only one of them could be stored.
    twice: Option<Uuid>,
    /// The one entry of each list a rule reads, by the list table and the owner; none for a list
    /// of several.
    single: HashMap<(usize, Uuid), Option<Uuid>>,
}

/// The rank each entry of the list at `index`, of the rule `rule`, is written with: the one given
/// with it, or its position's where not every entry was given one.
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
    /// The list that owns it, among the lists, and its rank there.
    place: Option<(usize, Rank)>,
}

impl<'a> Model<'a> {
    fn new(rules: &Rules, rows: &'a Rows) -> Model<'a> {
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

    /// The reserved names the elements of each holder carry, in one order, by the holder: not of the
    /// home, where each may come from another branch.
    fn reserved(&self, rules: &Rules, rule: &ReservedRule) -> BTreeMap<Uuid, BTreeSet<&'a str>> {
        let text = |row: &'a [Cell], column: usize| if let Some(Cell::Text(text)) = row.get(column) { Some(&**text) } else { None };
        let rows_of = |table: usize| {
            let id = rules.tables.get(table).map_or(usize::MAX, |t| t.id);
            self.rows.tables.get(table).into_iter().flatten().filter_map(move |row| Some((id_at(row, id)?, row.as_slice())))
        };
        let mut held: BTreeMap<Uuid, BTreeSet<&str>> = BTreeMap::new();
        for (part, row) in rows_of(rule.named) {
            let Some(name) = text(row, rule.their_name).filter(|name| rule.names.contains(name)) else { continue };
            if let Some(Element { owner: Some(owner), place: Some((list, _)), .. }) = self.elements.get(&part)
                && *list == rule.list
            {
                held.entry(*owner).or_default().insert(name);
            }
        }
        if held.is_empty() {
            return held;
        }
        let owner = |id: &Uuid| self.elements.get(id).and_then(|e| e.owner);
        // The first the root's mark lists, where it is a holder at the top; of several marks the one
        // the store reads first, which is the one of the lowest id.
        let marked: BTreeSet<Uuid> =
            rows_of(rule.root.table).filter(|(_, row)| text(row, rule.root.mark) == Some(rule.root.value)).map(|(id, _)| id).collect();
        let at_top = |id: &Uuid| {
            let holder = self.elements.get(id).is_some_and(|e| e.table == rule.table);
            holder && owner(id).is_some_and(|top| owner(&top).is_none())
        };
        let listed = self.rows.junctions.get(rule.root.list).map(Vec::as_slice).unwrap_or_default();
        let first = |mark: &Uuid| listed.iter().filter(|(of, ..)| of == mark).min_by_key(|(_, at, _)| *at);
        let root = marked.iter().filter_map(|mark| if let Some((_, _, Cell::Id(id))) = first(mark) { Some(*id) } else { None }).find(at_top);
        let home = rows_of(rule.table).find(|(id, row)| {
            let under = match root {
                Some(root) => owner(id) == Some(root),
                None => at_top(id),
            };
            under && text(row, rule.name) == Some(rule.home)
        });
        if let Some((home, _)) = home {
            held.remove(&home);
        }
        held
    }

    /// Refused unless every element a row refers to, and the owner of every list, is there, and every
    /// element has one owner at most.
    fn whole(&self, rules: &Rules) -> Result<(), String> {
        if let Some(twice) = self.twice {
            return Err(format!("{twice} is owned in two places"));
        }
        let there = |id: &Uuid| self.elements.contains_key(id);
        let refused = |table: &str, column: &str, id: Uuid| Err(format!("{table}.{column} refers to {id}, which is no element of the model"));
        for (read, table_rows) in rules.tables.iter().zip(&self.rows.tables) {
            for (row, (at, column)) in table_rows.iter().flat_map(|row| read.refers.iter().map(move |at| (row, *at))) {
                if let Some(id) = id_at(row, at).filter(|id| !there(id)) {
                    return refused(read.name, column, id);
                }
            }
        }
        for (read, list) in rules.lists.iter().zip(&self.rows.junctions) {
            for (owner, _, entry) in list {
                if !there(owner) {
                    return refused(read.name, "owner", *owner);
                }
                if let Cell::Id(entry) = entry
                    && read.refers
                    && !there(entry)
                {
                    return refused(read.name, "value", *entry);
                }
            }
        }
        for (read, marks) in rules.lists.iter().zip(&self.rows.order.marks) {
            if let Some((owner, _)) = marks.iter().find(|(owner, _)| !there(owner)) {
                return refused(ORDER, read.name, *owner);
            }
        }
        Ok(())
    }

    /// What the element `id` of `row` claims by `rule`; none when it has not the rule's whole key.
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

    /// The nearest element of the table `table` that `id` is in.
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
    /// The list tables whose one entry a rule reads.
    fn lists_read(&self) -> HashSet<usize> {
        let places = self.tables.iter().flat_map(|t| &t.claims).flat_map(|rule| &rule.key);
        let named = places.filter_map(|place| match place {
            Place::One(named) | Place::OneOrNone(named) | Place::Through { then: named, .. } => Some(*named),
            _ => None,
        });
        named.filter_map(|named| if let Named::List(at) = named { Some(at) } else { None }).collect()
    }
}

/// A claim, whose name is read whatever the case, and the same with its name as spelled.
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

    /// A place reads back as it was written, up to the longest name and rank, which fill the column
    /// exactly; other bytes are no place.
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
