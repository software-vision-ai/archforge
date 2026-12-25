//! What ER brings to the shell's explorers, search, problems and panels: the
//! Models tree's schemas with their skills, types, sequences, views and tables, and a table's
//! skills and columns; `+` adds a schema, a table or a column; the search's schemas, tables,
//! columns, relationships and types; the problems the rules find, in the user's words;
//! Properties for every ER element, drawn by ER's sections; and over the canvas, the mapping table
//! offer a many-to-many relationship's badge opens.

use std::collections::BTreeSet;

use archforge_er::rules as r;
use archforge_mof::{ClassId, Obj, Store, Uuid, Value};
use archforge_shell_api::screens::ScreensPart;
use egui::Rect;
use serde_json::json;

use crate::ux::{Palette, icons};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::explorer::fresh_name;
use archforge_shell_api::i18n::{Rows, fmt, tr, trn};
use archforge_shell_api::notation_ui::Problem;
use archforge_shell_api::notation_ui::Subject;
use archforge_shell_api::notation_ui::{Added, ChatKind, Entry, Layer, NotationState, NotationUi, Offer, Overlaid, Removal, Words};
use archforge_shell_api::notation_ui::{Row, Tree};
use archforge_shell_api::panels::FIELD;

/// ER's screens part, as the app registers it (`archforge_shell_api::screens`): ER in the shell
/// and its diagram kind. The shell exports it until ER's screens have a crate of their own.
pub const ER: ScreensPart = ScreensPart { ui: &ErUi, kinds: &[&crate::er_kind::ErKind] };

/// ER in the shell.
pub struct ErUi;

/// ER's own catalogue of each language, in the order of `LANGUAGES`, embedded: the rows only
/// ER's screens name ([`NotationUi::catalogues`]).
static CATALOGUES: &[Rows] = &[
    Rows { code: "en", catalogue: "er/en.tsv", text: include_str!("i18n/er/en.tsv") },
    Rows { code: "de", catalogue: "er/de.tsv", text: include_str!("i18n/er/de.tsv") },
    Rows { code: "es", catalogue: "er/es.tsv", text: include_str!("i18n/er/es.tsv") },
    Rows { code: "fr", catalogue: "er/fr.tsv", text: include_str!("i18n/er/fr.tsv") },
    Rows { code: "pt-PT", catalogue: "er/pt-PT.tsv", text: include_str!("i18n/er/pt-PT.tsv") },
    Rows { code: "ja", catalogue: "er/ja.tsv", text: include_str!("i18n/er/ja.tsv") },
    Rows { code: "zh-Hans", catalogue: "er/zh-Hans.tsv", text: include_str!("i18n/er/zh-Hans.tsv") },
];

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

/// The alive elements `o` lists in `prop`, in its order.
pub(crate) fn children(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|c| store.is_alive(*c)).collect()
}

fn class(store: &Store, o: Obj) -> Option<archforge_mof::ClassId> {
    store.class_of(o).ok()
}

/// A relationship's tables as its line runs, `Customer → Order`.
fn relationship_ends(store: &Store, o: Obj) -> String {
    let end = |p| store.get(o, p).ok().and_then(|v| v.as_ref()).map(|e| name(store, e)).unwrap_or_default();
    archforge_shell_api::notation_ui::ends_label(&end(archforge_er::relationship::FROM), &end(archforge_er::relationship::TO))
}

/// The schemas of the model, in the order the model lists them.
fn schemas(store: &Store) -> Vec<Obj> {
    let Some(model) = archforge_core::skills::model_of(store) else { return Vec::new() };
    children(store, model, archforge_core::model::MEMBER).into_iter().filter(|o| class(store, *o) == Some(archforge_er::SCHEMA)).collect()
}

/// What goes with `objs` when they are removed together, as the delete dialog says it: the
/// relationships that reach them, then the keys and the foreign keys the ER cascade takes, a sentence for
/// each there is, none counting what `objs` name or hold themselves.
fn consequences(store: &Store, objs: &[Obj]) -> Vec<String> {
    let reaching = |e: Obj| {
        store.referrers(e).into_iter().filter(|(_, p)| *p == archforge_er::relationship::FROM || *p == archforge_er::relationship::TO).map(|(r, _)| r)
    };
    let mut relationships: BTreeSet<Obj> = BTreeSet::new();
    let (mut keys, mut fks) = (BTreeSet::new(), BTreeSet::new());
    for obj in objs.iter().copied() {
        match class(store, obj) {
            Some(c) if c == archforge_er::ENTITY => relationships.extend(reaching(obj)),
            Some(c) if c == archforge_er::SCHEMA => {
                relationships.extend(children(store, obj, archforge_er::schema::RELATIONSHIP));
                relationships.extend(children(store, obj, archforge_er::schema::ENTITY).into_iter().flat_map(reaching));
            }
            _ => {}
        }
        let (k, f) = archforge_er::commands::dependents(store, obj).unwrap_or_default();
        keys.extend(k);
        fks.extend(f);
    }
    let beside = |of: BTreeSet<Obj>| of.into_iter().filter(|x| !objs.iter().any(|o| o == x || (objs.len() > 1 && store.contains(*o, *x)))).count();
    let (relationships, keys, fks) = (beside(relationships), beside(keys), beside(fks));
    let one = objs.len() == 1;
    let n = |count: usize| u64::try_from(count).unwrap_or(u64::MAX);
    [
        (relationships > 0).then(|| match one {
            true => trn("{n} relationship goes with it.", "{n} relationships go with it.", n(relationships)),
            false => trn("{n} relationship goes with them.", "{n} relationships go with them.", n(relationships)),
        }),
        (keys > 0).then(|| match one {
            true => trn("{n} key goes with it.", "{n} keys go with it.", n(keys)),
            false => trn("{n} key goes with them.", "{n} keys go with them.", n(keys)),
        }),
        (fks > 0).then(|| match one {
            true => trn("{n} foreign key goes with it.", "{n} foreign keys go with it.", n(fks)),
            false => trn("{n} foreign key goes with them.", "{n} foreign keys go with them.", n(fks)),
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl NotationUi for ErUi {
    fn metamodel(&self) -> u16 {
        archforge_er::INDEX
    }

    fn is_top(&self, store: &Store, member: Obj) -> bool {
        class(store, member) == Some(archforge_er::SCHEMA)
    }

    /// A schema with its skills, types, sequences and views, and its tables, each with its skills
    /// and columns.
    fn tree(&self, store: &Store, schema: Obj, t: &Tree<'_>) -> Vec<Row> {
        let mut out = Vec::new();
        let entities = children(store, schema, archforge_er::schema::ENTITY);
        let mut rows_under = t.skill_rows(schema, 1);
        for d in r::domains_of(store, schema) {
            let label = name(store, d);
            if t.matches(&label) {
                let base = Some(r::text_of(store, d, archforge_er::domain::BASE_TYPE)).filter(|t| !t.is_empty());
                rows_under.extend(t.row(d, 1, "domain", &icons::DOMAIN, label).map(|row| Row { detail: base, ..row }));
            }
        }
        for en in r::enums_of(store, schema) {
            let label = name(store, en);
            if t.matches(&label) {
                let n = r::literals_of(store, en).len();
                let detail = Some(trn("{n} literal", "{n} literals", n as u64));
                rows_under.extend(t.row(en, 1, "enum", &icons::ENUM, label).map(|row| Row { detail, ..row }));
            }
        }
        for q in r::sequences_of(store, schema) {
            let label = name(store, q);
            if t.matches(&label) {
                rows_under.extend(t.row(q, 1, "sequence", &icons::SEQUENCE, label));
            }
        }
        for v in r::views_of(store, schema) {
            let label = name(store, v);
            if t.matches(&label) {
                rows_under.extend(t.row(v, 1, "view", &icons::VIEW, label));
            }
        }
        for e in &entities {
            let e_label = name(store, *e);
            let attributes = children(store, *e, archforge_er::entity::ATTRIBUTE);
            let mut under_entity = t.skill_rows(*e, 2);
            for a in &attributes {
                let label = name(store, *a);
                let ty = Some(r::type_display(store, *a)).filter(|t| !t.is_empty());
                if t.matches(&label) {
                    under_entity.extend(t.row(*a, 2, "column", &icons::COLUMN, label).map(|row| Row { detail: ty, muted: true, ..row }));
                }
            }
            let expandable = if t.filtering() { !under_entity.is_empty() } else { !t.skills(*e).is_empty() || !attributes.is_empty() };
            if t.matches(&e_label) || !under_entity.is_empty() {
                let expanded = expandable && t.open(*e);
                rows_under.extend(t.row(*e, 1, "table", &icons::TABLE, e_label).map(|row| Row { expandable, expanded, draggable: true, ..row }));
                if expanded {
                    rows_under.extend(under_entity);
                }
            }
        }
        let s_label = name(store, schema);
        let has_types = !r::domains_of(store, schema).is_empty()
            || !r::enums_of(store, schema).is_empty()
            || !r::sequences_of(store, schema).is_empty()
            || !r::views_of(store, schema).is_empty();
        let expandable = if t.filtering() { !rows_under.is_empty() } else { !t.skills(schema).is_empty() || !entities.is_empty() || has_types };
        if t.matches(&s_label) || !rows_under.is_empty() {
            let expanded = expandable && t.open(schema);
            out.extend(t.row(schema, 0, "schema", &icons::SCHEMA, s_label).map(|row| Row { expandable, expanded, ..row }));
            if expanded {
                out.extend(rows_under);
            }
        }
        out
    }

    fn offers(&self, store: &Store, selection: Option<Obj>) -> Vec<Offer> {
        let offer = |key, word: String| Offer { key, word };
        match selection.and_then(|o| class(store, o)) {
            Some(c) if c == archforge_er::SCHEMA => vec![offer("table", tr("Table")), offer("schema", tr("Schema"))],
            Some(c) if c == archforge_er::ENTITY || c == archforge_er::ATTRIBUTE => vec![offer("column", tr("Column")), offer("table", tr("Table"))],
            _ => vec![offer("schema", tr("Schema"))],
        }
    }

    /// A schema, a table in the selection's schema, or a column in the selection's table; a table
    /// lands on an open diagram of its schema too, and a column's table grows with it, in the
    /// same step.
    fn add(&self, cx: &mut Ctx, key: &str, sel: Option<Obj>) -> Option<Result<Added, String>> {
        let store = cx.session.as_ref()?.doc();
        let no_name = || Some(Err(tr("No free name is left")));
        let mut parents: Vec<Uuid> = Vec::new();
        let out = match key {
            "schema" => {
                let Some(name) = fresh_name("Schema", schemas(store).into_iter().map(|s| name(store, s)), false) else { return no_name() };
                archforge_shell_api::panels::run_cx(cx, "er.schema.add", json!({ "name": name }))
            }
            "table" => {
                let schema = sel.and_then(|o| r::schema_of(store, o))?;
                let taken = children(store, schema, archforge_er::schema::ENTITY).into_iter().map(|e| name(store, e));
                let Some(name) = fresh_name("Table", taken, false) else { return no_name() };
                let schema_id = store.uuid(schema).ok()?;
                parents.push(schema_id);
                crate::er_place::add_entity(cx, schema_id, &name).map(|id| json!({ "id": id.to_string() }))
            }
            "column" => {
                let entity = sel.and_then(|o| match class(store, o) {
                    Some(c) if c == archforge_er::ENTITY => Some(o),
                    Some(c) if c == archforge_er::ATTRIBUTE => r::entity_of(store, o),
                    _ => None,
                })?;
                let taken = children(store, entity, archforge_er::entity::ATTRIBUTE).into_iter().map(|a| name(store, a));
                let Some(name) = fresh_name("column", taken, true) else { return no_name() };
                let entity_id = store.uuid(entity).ok()?;
                parents.extend(r::schema_of(store, entity).and_then(|s| store.uuid(s).ok()));
                parents.push(entity_id);
                let params = json!({ "entity": entity_id.to_string(), "name": name, "type": "TEXT" });
                crate::er_place::run_growing(cx, &tr("Add column"), "er.attribute.add", params, entity_id)
            }
            _ => return None,
        };
        match out {
            Ok(out) => out.get("id").and_then(|v| v.as_str()).and_then(Uuid::parse).map(|id| Ok(Added { id, parents })),
            Err(e) => Some(Err(e)),
        }
    }

    fn rename(&self, store: &Store, obj: Obj) -> Option<(&'static str, &'static str)> {
        match class(store, obj)? {
            c if c == archforge_er::SCHEMA => Some(("er.schema.rename", "schema")),
            c if c == archforge_er::ENTITY => Some(("er.entity.rename", "entity")),
            c if c == archforge_er::ATTRIBUTE => Some(("er.attribute.rename", "attribute")),
            _ => None,
        }
    }

    /// The relationships, keys and foreign keys that go with `objs`, counted and said.
    fn consequences(&self, _: &[&'static dyn NotationUi], store: &Store, objs: &[Obj]) -> Vec<String> {
        consequences(store, objs)
    }

    /// Nothing: what goes with an ER element is counted in the dialog before it goes
    /// ([`NotationUi::consequences`]), and no rule of its own names what goes.
    fn before_removal(&self, store: &Store, objs: &[Obj]) -> Removal {
        let _ = (store, objs);
        Removal::default()
    }

    /// `{what} removed`.
    fn removed_text(&self, what: &str, removal: &Removal) -> String {
        let _ = removal;
        fmt(&tr("{what} removed"), &[("what", what)])
    }

    /// A schema's tables, types, sequences and views, a table's columns (slices S5 and S7).
    fn has_children(&self, store: &Store, obj: Obj) -> bool {
        [
            archforge_er::schema::ENTITY,
            archforge_er::schema::DOMAIN,
            archforge_er::schema::ENUM_TYPE,
            archforge_er::schema::SEQUENCE,
            archforge_er::schema::VIEW,
            archforge_er::entity::ATTRIBUTE,
        ]
        .into_iter()
        .any(|prop| !children(store, obj, prop).is_empty())
    }

    /// The schema and its tables.
    fn foldable(&self, store: &Store, schema: Obj) -> Vec<Obj> {
        std::iter::once(schema).chain(children(store, schema, archforge_er::schema::ENTITY)).collect()
    }

    /// The table and the schema of the element.
    fn parents(&self, store: &Store, obj: Obj) -> Vec<Obj> {
        [r::entity_of(store, obj).filter(|e| *e != obj), r::schema_of(store, obj).filter(|s| *s != obj)].into_iter().flatten().collect()
    }

    fn entry(&self, store: &Store, o: Obj) -> Option<Entry> {
        let place = |kind: String, at: String| if at.is_empty() { kind } else { format!("{kind} · {at}") };
        let schema_name = |o: Obj| r::schema_of(store, o).map(|s| name(store, s)).unwrap_or_default();
        let entry = |icon, order, label, detail| Some(Entry { icon, order, label, detail });
        match class(store, o)? {
            c if c == archforge_er::SCHEMA => entry(&icons::SCHEMA, 1, name(store, o), tr("Schema")),
            c if c == archforge_er::ENTITY => entry(&icons::TABLE, 2, name(store, o), place(tr("Table"), schema_name(o))),
            c if c == archforge_er::ATTRIBUTE => {
                let table = r::entity_of(store, o).map(|e| name(store, e)).unwrap_or_default();
                entry(&icons::COLUMN, 3, name(store, o), place(tr("Column"), table))
            }
            c if c == archforge_er::RELATIONSHIP => {
                // The search asks this of the notation of `o`, which for a relationship of ER's is
                // ER: its label is asked of ER alone.
                let ends = relationship_ends(store, o);
                entry(&icons::LINK, 4, archforge_shell_api::notation_ui::label(&[&ErUi], store, o), place(tr("Relationship"), ends))
            }
            c if c == archforge_er::DOMAIN => entry(&icons::DOMAIN, 5, name(store, o), place(tr("Domain"), schema_name(o))),
            c if c == archforge_er::ENUM_TYPE => entry(&icons::ENUM, 5, name(store, o), place(tr("Enum type"), schema_name(o))),
            c if c == archforge_er::SEQUENCE => entry(&icons::SEQUENCE, 5, name(store, o), place(tr("Sequence"), schema_name(o))),
            c if c == archforge_er::VIEW => entry(&icons::VIEW, 5, name(store, o), place(tr("View"), schema_name(o))),
            _ => None,
        }
    }

    /// A column's table, a relationship's line's first table.
    fn shown(&self, store: &Store, o: Obj) -> Option<Obj> {
        match class(store, o) {
            Some(c) if c == archforge_er::ATTRIBUTE => r::entity_of(store, o),
            Some(c) if c == archforge_er::RELATIONSHIP => store.get(o, archforge_er::relationship::FROM).ok().and_then(|v| v.as_ref()),
            _ => Some(o),
        }
    }

    /// A table without a primary key, a many-to-many relationship still waiting for its mapping
    /// table, a foreign key the rules refuse, a key column that may be null, a key whose columns
    /// the rules refuse, and the rest the rules find; a column's or a key's on its table. A rule's
    /// problem that is typed (a key's columns, a column's enum default, a check, an index's columns,
    /// a foreign key, an enum type's literals) is said by its reason in the words of the notations of
    /// `uis`, the English only for a reason the interface doesn't say; a domain's problem is not typed
    /// yet.
    fn problems(&self, uis: &[&'static dyn NotationUi], store: &Store, _at: archforge_engine::Revision, out: &mut Vec<Problem>) {
        for o in store.alive() {
            let Ok(class) = store.class_of(o) else { continue };
            if class == archforge_er::ENTITY {
                if r::primary_key_of(store, o).is_none() {
                    out.push(Problem { element: o, text: fmt(&tr("{name} has no primary key"), &[("name", &name(store, o))]) });
                }
                for a in children(store, o, archforge_er::entity::ATTRIBUTE) {
                    if r::in_primary_key(store, a) && r::is_nullable(store, a) {
                        out.push(Problem { element: o, text: fmt(&tr("{column} is a key column and may be null"), &[("column", &name(store, a))]) });
                    }
                }
                for k in r::primary_key_of(store, o).into_iter().chain(r::unique_constraints(store, o)) {
                    let primary = store.class_of(k).ok() == Some(archforge_er::PRIMARY_KEY);
                    if let Some(p) = r::key_columns_problem(store, o, &r::key_columns(store, k), primary) {
                        let said = archforge_shell_api::panels::said(uis, &p.reason()).unwrap_or_else(|| p.said());
                        out.push(Problem { element: o, text: fmt(&tr("{key}: {problem}"), &[("key", &r::label(store, k)), ("problem", &said)]) });
                    }
                }
                if !r::subtype_links(store, o).is_empty()
                    && r::mapping_of(store, o) == archforge_er::SubtypeMapping::TablePerType
                    && r::primary_key_of(store, o).is_none()
                {
                    out.push(Problem { element: o, text: fmt(&tr("{name} has subtypes but no primary key to share"), &[("name", &name(store, o))]) });
                }
                for a in children(store, o, archforge_er::entity::ATTRIBUTE) {
                    if let Some(p) = r::enum_default_problem(store, a) {
                        let said = archforge_shell_api::panels::said(uis, &p.reason()).unwrap_or_else(|| p.said());
                        out.push(Problem { element: o, text: fmt(&tr("{key}: {problem}"), &[("key", &name(store, a)), ("problem", &said)]) });
                    }
                }
                for c in r::checks_of(store, o) {
                    if let Some(p) = r::check_problem(&r::text_of(store, c, archforge_er::check_constraint::EXPRESSION)) {
                        let said = archforge_shell_api::panels::said(uis, &p.reason()).unwrap_or_else(|| p.said());
                        out.push(Problem {
                            element: o,
                            text: fmt(&tr("{key}: {problem}"), &[("key", &r::display_name(store, c)), ("problem", &said)]),
                        });
                    }
                }
                for ix in r::indexes_of(store, o) {
                    if let Some(p) = r::index_columns_problem(store, o, &r::index_specs(store, ix)) {
                        // The columns' problem is typed, so it is said in the user's words, the English
                        // only for a reason the interface doesn't say.
                        let said = archforge_shell_api::panels::said(uis, &p.reason()).unwrap_or_else(|| p.said());
                        out.push(Problem {
                            element: o,
                            text: fmt(&tr("{key}: {problem}"), &[("key", &r::display_name(store, ix)), ("problem", &said)]),
                        });
                    }
                }
                for fk in children(store, o, archforge_er::entity::FOREIGN_KEY) {
                    let parts = r::key_parts(store, fk);
                    let text = match (parts.entity, parts.key) {
                        // A key or a foreign key in no table or schema has no typed reason, so its English.
                        (Some(e), Some(k)) => r::key_problem(store, e, k, &parts.columns, [parts.on_delete, parts.on_update], parts.relationship)
                            .map(|p| p.reason().and_then(|reason| archforge_shell_api::panels::said(uis, &reason)).unwrap_or_else(|| p.said())),
                        _ => Some(tr("lacks its table or its key")),
                    };
                    if let Some(p) = text {
                        out.push(Problem { element: o, text: fmt(&tr("{key}: {problem}"), &[("key", &r::label(store, fk)), ("problem", &p)]) });
                    }
                }
            }
            if class == archforge_er::DOMAIN
                && let Some(p) = r::domain_problem(store, o)
            {
                out.push(Problem { element: o, text: fmt(&tr("{key}: {problem}"), &[("key", &name(store, o)), ("problem", &p)]) });
            }
            if class == archforge_er::ENUM_TYPE
                && let Some(p) = r::literals_problem(&r::literals_of(store, o))
            {
                // The literals' rule is typed, so it is said in the user's words, the English only
                // for a reason the interface doesn't say.
                let said = archforge_shell_api::panels::said(uis, &p.reason).unwrap_or_else(|| p.to_string());
                out.push(Problem { element: o, text: fmt(&tr("{key}: {problem}"), &[("key", &name(store, o)), ("problem", &said)]) });
            }
            if class == archforge_er::RELATIONSHIP {
                let end = |p| store.get(o, p).ok().and_then(|v| v.as_ref()).map(|e| name(store, e)).unwrap_or_default();
                let ends = [("from", end(archforge_er::relationship::FROM)), ("to", end(archforge_er::relationship::TO))];
                let ends: Vec<(&str, &str)> = ends.iter().map(|(k, v)| (*k, v.as_str())).collect();
                if r::is_many_to_many(store, o) {
                    out.push(Problem { element: o, text: fmt(&tr("{from} to {to} is many to many"), &ends) });
                } else if r::child_end_one_or_more(store, o) {
                    // Said in the model's words: which table must have at least one of which, why the
                    // database cannot hold it, and what to choose instead.
                    let one_or_more = |p| r::cardinality_of(store, o, p) == Some(archforge_er::Cardinality::OneOrMore);
                    let (one, many) = if one_or_more(archforge_er::relationship::TO_END) {
                        (end(archforge_er::relationship::FROM), end(archforge_er::relationship::TO))
                    } else {
                        (end(archforge_er::relationship::TO), end(archforge_er::relationship::FROM))
                    };
                    #[rustfmt::skip]
                    let said = tr("Every {one} has at least one {many} only on the diagram: no database key can require it. Choose zero or more if a {one} may have none.");
                    let text = fmt(&said, &[("one", one.as_str()), ("many", many.as_str())]);
                    out.push(Problem { element: o, text });
                }
            }
        }
    }

    /// A column's problems show on its table.
    fn problem_holder(&self, store: &Store, o: Obj) -> Obj {
        if class(store, o) == Some(archforge_er::ATTRIBUTE) { r::entity_of(store, o).unwrap_or(o) } else { o }
    }

    /// How Properties names an ER element: its kind line, its word, This …, and On this … · {n}.
    fn words(&self, store: &Store, o: Obj) -> Option<Words> {
        let words = |kind: String, word: String, this: String, on_this: String| Words { kind, word, this, on_this, name: name(store, o) };
        Some(match class(store, o)? {
            c if c == archforge_er::SCHEMA => words(tr("Schema · model"), tr("Schema"), tr("This schema"), tr("On this schema · {n}")),
            c if c == archforge_er::ENTITY => words(tr("Table · model, in every diagram"), tr("Table"), tr("This table"), tr("On this table · {n}")),
            c if c == archforge_er::ATTRIBUTE => words(tr("Column · model"), tr("Column"), tr("This column"), tr("On this column · {n}")),
            c if c == archforge_er::DOMAIN => words(tr("Domain · model"), tr("Domain"), tr("This domain"), tr("On this domain · {n}")),
            c if c == archforge_er::ENUM_TYPE => words(tr("Enum type · model"), tr("Enum type"), tr("This enum type"), tr("On this enum type · {n}")),
            c if c == archforge_er::SEQUENCE => words(tr("Sequence · model"), tr("Sequence"), tr("This sequence"), tr("On this sequence · {n}")),
            c if c == archforge_er::VIEW => words(tr("View · model"), tr("View"), tr("This view"), tr("On this view · {n}")),
            c if c == archforge_er::GENERALIZATION => {
                let (sup, sub, _) = r::generalization_parts(store, o);
                let n = |e: Option<Obj>| e.map(|e| name(store, e)).unwrap_or_default();
                let kind = fmt(&tr("Subtype · {sub} is a {super}"), &[("sub", &n(sub)), ("super", &n(sup))]);
                Words { name: n(sub), ..words(kind, tr("Subtype"), tr("This subtype"), tr("On this subtype · {n}")) }
            }
            c if c == archforge_er::RELATIONSHIP => {
                let end = |p| store.get(o, p).ok().and_then(|v| v.as_ref()).map(|e| name(store, e)).unwrap_or_default();
                let kind = fmt(
                    &tr("Relationship · {from} to {to}"),
                    &[("from", &end(archforge_er::relationship::FROM)), ("to", &end(archforge_er::relationship::TO))],
                );
                words(kind, tr("Relationship"), tr("This relationship"), tr("On this relationship · {n}"))
            }
            _ => return None,
        })
    }

    /// An unnamed relationship by its tables, `Customer → Order`, as the search lists it; a subtype
    /// link from its subtype to its supertype, as a UML generalization reads (AR-216).
    fn unnamed(&self, store: &Store, o: Obj) -> Option<String> {
        match class(store, o)? {
            c if c == archforge_er::RELATIONSHIP => Some(relationship_ends(store, o)),
            c if c == archforge_er::GENERALIZATION => {
                let (sup, sub, _) = r::generalization_parts(store, o);
                Some(archforge_shell_api::notation_ui::ends_label(&name(store, sub?), &name(store, sup?)))
            }
            _ => None,
        }
    }

    /// A relationship carries no skills: the Skills panel says so in its words.
    fn no_skills(&self, store: &Store, o: Obj) -> Option<String> {
        (class(store, o) == Some(archforge_er::RELATIONSHIP)).then(|| tr("Relationships carry no skills"))
    }

    /// A skill for every table or every relationship says so, and one for every column too unless
    /// a type pattern narrows the columns: the pattern says it then, as the shell does.
    fn skill_target(&self, kind: ClassId, pattern: &str) -> Option<String> {
        Some(match kind {
            c if c == archforge_er::ENTITY => tr("every table"),
            c if c == archforge_er::RELATIONSHIP => tr("every relationship"),
            c if c == archforge_er::ATTRIBUTE && pattern.is_empty() => tr("every column"),
            _ => return None,
        })
    }

    /// A column's panel is its table's, so its first section says Table.
    fn heading(&self, store: &Store, o: Obj) -> Option<String> {
        (class(store, o) == Some(archforge_er::ATTRIBUTE)).then(|| tr("Table"))
    }

    /// A column shares its table's page, whose Properties it shows; none for a column of no table.
    fn page(&self, store: &Store, o: Obj) -> Option<Obj> {
        if class(store, o) == Some(archforge_er::ATTRIBUTE) { r::entity_of(store, o) } else { Some(o) }
    }

    /// Properties' body for an ER element: a schema's name and sections, a table's or a
    /// relationship's panel, and for a column, a type, a sequence, a view or a generalization the
    /// panel of what holds it, its own row marked.
    fn body(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
        let width = r.width() - 2.0 * archforge_shell_api::panels::PAD;
        match subject.class {
            Some(c) if c == archforge_er::SCHEMA => {
                archforge_shell_api::panels::name_field_cx(
                    cx,
                    ui,
                    p,
                    egui::pos2(r.left() + archforge_shell_api::panels::PAD, y),
                    width,
                    subject,
                    "er.schema.rename",
                    "schema",
                );
                if let (Some(o), Some(id)) = (subject.obj, subject.id) {
                    let y = crate::er_types::types_section(cx, ui, p, r, y + 17.0 + FIELD + 16.0, o, id);
                    let y = crate::er_objects::section_of(cx, ui, p, r, y, o, id, crate::er_objects::ObjectKind::Sequence);
                    let y = crate::er_objects::section_of(cx, ui, p, r, y, o, id, crate::er_objects::ObjectKind::View);
                    archforge_shell_api::panels::problems_section_cx(cx, ui, p, r, y + 4.0, o);
                }
            }
            Some(c) if c == archforge_er::GENERALIZATION => {
                // A generalization: its supertype's Subtypes section.
                let sup = cx.session.as_ref().and_then(|s| {
                    let store = s.doc();
                    let sup = crate::er_subtypes::supertype_of_link(store, subject.obj?)?;
                    Some((sup, store.uuid(sup).ok()?))
                });
                if let (Some((sup, sup_id)), Some(id)) = (sup, subject.id) {
                    let y = crate::er_subtypes::subtypes_section(cx, ui, p, r, y, sup, sup_id, id);
                    archforge_shell_api::panels::problems_section_cx(cx, ui, p, r, y + 4.0, sup);
                }
            }
            Some(c) if c == archforge_er::DOMAIN || c == archforge_er::ENUM_TYPE => {
                // A type: its schema's Types section, this type's row marked.
                let schema = cx.session.as_ref().and_then(|s| {
                    let store = s.doc();
                    let schema = r::schema_of(store, subject.obj?)?;
                    Some((schema, store.uuid(schema).ok()?, crate::er_types::kind_of(store, subject.obj?)?))
                });
                if let Some((schema, schema_id, _)) = schema {
                    let y = crate::er_types::types_section(cx, ui, p, r, y, schema, schema_id);
                    archforge_shell_api::panels::problems_section_cx(cx, ui, p, r, y + 4.0, schema);
                }
            }
            Some(c) if c == archforge_er::SEQUENCE || c == archforge_er::VIEW => {
                // A sequence or view: its schema's section, its row marked.
                let schema = cx.session.as_ref().and_then(|s| {
                    let store = s.doc();
                    let schema = r::schema_of(store, subject.obj?)?;
                    Some((schema, store.uuid(schema).ok()?, crate::er_objects::kind_of(store, subject.obj?)?))
                });
                if let Some((schema, schema_id, kind)) = schema {
                    let y = crate::er_objects::section_of(cx, ui, p, r, y, schema, schema_id, kind);
                    archforge_shell_api::panels::problems_section_cx(cx, ui, p, r, y + 4.0, schema);
                }
            }
            Some(c) if c == archforge_er::ENTITY => crate::er_table::entity_body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_er::RELATIONSHIP => crate::er_relation::body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_er::ATTRIBUTE => {
                // A column: its table's panel, the column's row marked.
                let table = cx.session.as_ref().and_then(|s| {
                    let store = s.doc();
                    let e = r::entity_of(store, subject.obj?)?;
                    let words = self.words(store, e)?;
                    Some(Subject::of(e, store.uuid(e).ok()?, archforge_er::ENTITY, words))
                });
                if let Some(table) = table {
                    crate::er_table::entity_body(cx, ui, p, r, y, &table);
                }
            }
            _ => {}
        }
    }

    /// ER's own refusals: those its commands alone give, in the ER editors' words.
    fn said(&self, uis: &[&'static dyn NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
        crate::er_said::said(uis, reason)
    }

    /// No schema or no table yet, for the ER commands that need one.
    fn disabled(&self, reason: &str) -> Option<String> {
        crate::er_said::disabled(reason)
    }

    /// A relationship may lose its name, which leaves it unnamed.
    fn may_be_unnamed(&self, cmd: &str) -> bool {
        cmd == "er.relationship.rename"
    }

    /// ER's own catalogues ([`CATALOGUES`]).
    fn catalogues(&self) -> &'static [Rows] {
        CATALOGUES
    }

    /// Every class its commands create ([`CREATED`]).
    fn created_classes(&self) -> &'static [ClassId] {
        CREATED
    }

    /// An entity is a table, an attribute a column, a generalization a subtype.
    fn kind_word(&self, class: ClassId) -> Option<String> {
        Some(match class {
            c if c == archforge_er::ENTITY => tr("Table"),
            c if c == archforge_er::ATTRIBUTE => tr("Column"),
            c if c == archforge_er::GENERALIZATION => tr("Subtype"),
            _ => return None,
        })
    }

    /// A table's attributes are its Columns, and an enum type's own list its Literals.
    fn list_heading(&self, class: ClassId) -> Option<String> {
        Some(match class {
            c if c == archforge_er::ATTRIBUTE => tr("Columns"),
            c if c == archforge_er::ENUM_TYPE => tr("Literals"),
            _ => return None,
        })
    }

    /// The ER kinds its commands name in a refusal: a table, a column, a key and the rest.
    fn a_kind(&self, kind: &str) -> Option<String> {
        crate::er_said::a_kind(kind)
    }

    /// A schema or a table, as the agent reads them for DDL or documentation.
    fn scope_word(&self, store: &Store, obj: Obj) -> Option<String> {
        Some(match class(store, obj)? {
            c if c == archforge_er::SCHEMA => tr("Schema"),
            c if c == archforge_er::ENTITY => tr("Table"),
            _ => return None,
        })
    }

    /// A relationship and a generalization count as lines; a table, a column and a schema as
    /// kinds of their own.
    fn chat_kind(&self, table: &str) -> Option<ChatKind> {
        Some(match table {
            "er_relationship" | "er_generalization" => ChatKind::Line,
            "er_entity" => ChatKind::Own("er_entity"),
            "er_attribute" => ChatKind::Own("er_attribute"),
            "er_schema" => ChatKind::Own("er_schema"),
            _ => return None,
        })
    }

    /// "8 tables", "3 columns", "1 schema".
    fn chat_count(&self, kind: &str, n: u64) -> Option<String> {
        Some(match kind {
            "er_entity" => trn("{n} table", "{n} tables", n),
            "er_attribute" => trn("{n} column", "{n} columns", n),
            "er_schema" => trn("{n} schema", "{n} schemas", n),
            _ => return None,
        })
    }

    /// The ER rules' longest name.
    fn name_limit(&self) -> usize {
        r::MAX_NAME
    }

    /// The ER rules' longest text, which a description is.
    fn description_limit(&self) -> usize {
        r::MAX_TEXT
    }

    /// Its editors closed, a new relationship's ends the first choice and no mapping offer.
    fn new_state(&self) -> Box<dyn NotationState> {
        Box::new(crate::er_state::ErState::default())
    }

    /// A selected relationship goes from the model with its foreign key and the key columns that
    /// key brought, without Shift; with Shift, the shared removals ask about its line.
    fn canvas_delete(&self, cx: &mut Ctx, shift: bool) -> bool {
        !shift && crate::er_connect::remove_selected_relationship(cx)
    }

    /// The mapping table offer, over the fade and under the toast, while one is open; it closes
    /// itself once its relationship is gone. Nothing at the other layers.
    fn canvas_overlay(&self, cx: &mut Ctx, ui: &mut egui::Ui, layer: Layer, on: &Overlaid<'_>) {
        if layer == Layer::Offers {
            crate::er_connect::mapping_offer(cx, ui, on.p, on.r);
        }
    }

    /// A many-to-many relationship's badge offers its mapping table.
    fn resolve_hint(&self) -> Option<String> {
        Some(tr("Many to many · add a mapping table"))
    }

    /// Opens the mapping table offer for the many-to-many relationship `element`.
    fn resolve(&self, cx: &mut Ctx, element: Uuid) {
        crate::er_connect::offer_mapping(cx, element);
    }

    /// Every table box too short for its table's columns grows to show them all
    /// ([`crate::er_place::fit_tables`]).
    fn open_repair(&self, store: &mut Store) {
        crate::er_place::fit_tables(store);
    }
}

/// The words of ER's figures, which reach `tr` through the figures' descriptions, for the
/// catalogue tests.
#[cfg(feature = "snapshot")]
pub fn texts() -> impl Iterator<Item = &'static str> {
    archforge_er::figures::WORDS.iter().copied()
}

/// The ER classes `archforge_er`'s commands create, each with a kind word of its own.
const CREATED: &[ClassId] = &[
    archforge_er::ATTRIBUTE,
    archforge_er::CHECK_CONSTRAINT,
    archforge_er::DOMAIN,
    archforge_er::DOMAIN_CHECK,
    archforge_er::ENTITY,
    archforge_er::ENUM_TYPE,
    archforge_er::FOREIGN_KEY,
    archforge_er::GENERALIZATION,
    archforge_er::INDEX_COLUMN,
    archforge_er::PRIMARY_KEY,
    archforge_er::RELATIONSHIP,
    archforge_er::SCHEMA,
    archforge_er::SEQUENCE,
    archforge_er::TABLE_INDEX,
    archforge_er::UNIQUE_CONSTRAINT,
    archforge_er::VIEW,
];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use archforge_shell_api::i18n::{LANGUAGES, register};
    use archforge_shell_api::notation_ui::NotationUi;

    /// Adds the catalogue files under `dir` to `out`, each by its path from the catalogues' folder
    /// (`er/de.tsv`), as the build script walks them; a listing that fails part way fails the test.
    fn catalogue_files(dir: &Path, under: &str, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().unwrap().is_dir() {
                catalogue_files(&entry.path(), &format!("{under}{name}/"), out);
            } else if name.ends_with(".tsv") {
                out.push(format!("{under}{name}"));
            }
        }
    }

    /// Every catalogue file under the folder, which the build script checks, is one of ER's
    /// registered catalogues ([`NotationUi::catalogues`]), and every one of them is a file there;
    /// they are one for each language, in the languages' order, so the machinery takes them.
    #[test]
    fn every_catalogue_in_the_folder_is_registered() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("i18n");
        let mut files = Vec::new();
        catalogue_files(&dir, "", &mut files);
        files.sort();
        let catalogues = super::ErUi.catalogues();
        let mut registered: Vec<&str> = catalogues.iter().map(|rows| rows.catalogue).collect();
        registered.sort();
        assert_eq!(files, registered, "a catalogue the build checks is a registered one, and the other way round");
        let languages: Vec<&str> = LANGUAGES.iter().map(|l| l.code).collect();
        assert_eq!(catalogues.iter().map(|rows| rows.code).collect::<Vec<_>>(), languages, "one for each language, in the languages' order");
        assert_eq!(register(catalogues), Ok(()), "the machinery takes ER's catalogues");
    }
}
