pub mod claims;
pub mod commands;
pub mod figures;
mod generated;
pub mod lists;
pub mod names;
pub mod rules;

use std::sync::Arc;

use archforge_diagram::{Notation, ProjectView};
use archforge_mof::{ClassId, CompositeSlabs, MetaError, Metamodel, Obj, Store, Universe, Uuid};

pub use commands::{NO_ENTITIES, NO_SCHEMAS};
pub use generated::classes::*;
pub use generated::meta::*;
pub use generated::schema::{JUNCTIONS, TABLES};
pub use generated::slabs::ErSlabs;

pub const DIAGRAM_KIND: &str = "er";

pub const ENTITY_SIZE: (f64, f64) = (160.0, 100.0);

pub struct ErNotation;

pub static ALONE: &[&dyn Notation] = &[&ErNotation];

impl Notation for ErNotation {
    fn name(&self) -> &'static str {
        "ER"
    }

    fn metamodel(&self) -> u16 {
        INDEX
    }

    fn kinds(&self) -> &'static [&'static str] {
        &[DIAGRAM_KIND]
    }

    fn is_of(&self, _kind: &str, class: ClassId) -> bool {
        class == SCHEMA
    }

    fn needs_element(&self, _kind: &str) -> bool {
        true
    }

    fn shows(&self, _kind: &str, class: ClassId) -> bool {
        class == ENTITY
    }

    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        let of = store.get(diagram, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref());
        of.is_some_and(|s| store.class_of(s).ok() == Some(SCHEMA)) && rules::schema_of(store, element).is_some()
    }

    fn connects(&self, _kind: &str, class: ClassId) -> bool {
        class == RELATIONSHIP || class == GENERALIZATION
    }

    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        let end = |p| store.get(element, p).ok().and_then(|v| v.as_ref());
        match store.class_of(element).ok() {
            Some(c) if c == RELATIONSHIP => Some((end(relationship::FROM)?, end(relationship::TO)?)),
            Some(c) if c == GENERALIZATION => Some((end(generalization::SUBTYPE)?, end(generalization::SUPERTYPE)?)),
            _ => None,
        }
    }

    fn text_slots(&self, class: ClassId) -> &'static [&'static str] {
        if class == RELATIONSHIP { &["name", "from_end", "to_end", "from_role", "to_role"] } else { &[] }
    }

    fn default_size(&self, _class: ClassId) -> (f64, f64) {
        ENTITY_SIZE
    }

    fn card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<archforge_diagram::figure::Card> {
        figures::card(store, element, diagram)
    }

    fn line(&self, store: &Store, element: Obj) -> Option<archforge_diagram::figure::Line> {
        figures::line(store, element)
    }

    fn slot_text(&self, store: &Store, element: Obj, slot: &str) -> String {
        figures::slot_text(store, element, slot)
    }

    fn skill_subjects(&self) -> &'static [ClassId] {
        &[SCHEMA, ENTITY, ATTRIBUTE]
    }

    fn skill_kinds(&self) -> &'static [(ClassId, &'static str)] {
        &[(ENTITY, "table"), (RELATIONSHIP, "relationship"), (ATTRIBUTE, "column")]
    }

    fn typed_class(&self) -> Option<ClassId> {
        Some(ATTRIBUTE)
    }

    fn type_of(&self, store: &Store, a: Obj) -> archforge_core::skills::TypeNames {
        let own = rules::own_type_of(store, a);
        let (name, built_in) = match (rules::domain_of(store, a), rules::enum_of(store, a)) {
            (Some(d), _) => (rules::name_of(store, d), rules::type_of(store, a)),
            (None, Some(e)) => (rules::name_of(store, e), String::new()),
            (None, None) => (own.clone(), own),
        };
        archforge_core::skills::TypeNames { name, built_in }
    }

    fn remove(&self, store: &mut Store, objs: &[Obj]) -> Result<archforge_diagram::Removed, archforge_engine::CommandError> {
        let standing = archforge_diagram::Standing::before(store, |c| c == RELATIONSHIP);
        let gone = commands::remove_elements(store, objs)?;
        Ok(standing.removed(store, gone))
    }

    fn takes_description(&self, store: &Store, obj: Obj) -> bool {
        commands::describable(store, obj)
    }

    fn describe(&self, store: &mut Store, obj: Obj, text: &str) -> Result<(), archforge_engine::CommandError> {
        commands::describe_element(store, obj, text)
    }

    fn description(&self, store: &Store, obj: Obj) -> String {
        rules::text_of(store, obj, element::DESCRIPTION)
    }
}

pub type Session = archforge_engine::Session<Store, ProjectView>;

pub fn registry() -> Result<Arc<archforge_engine::Registry<Store, ProjectView>>, String> {
    let mut specs = archforge_engine::cmd::edit::specs();
    specs.extend(archforge_diagram::project::specs());
    specs.extend(commands::specs());
    specs.extend(archforge_diagram::commands::specs::<ProjectView>());
    specs.extend(archforge_core::skills::specs::<ProjectView>());
    archforge_engine::Registry::new(specs)
}

const FIRST_COUNTER: u64 = 1;

pub fn session_alone(name: &str, ids: Box<dyn FnMut() -> Uuid + Send>) -> Result<Session, String> {
    let registry = registry()?;
    let mut st = store(ids)?;
    let model = st.create(archforge_core::MODEL).map_err(|e| e.to_string())?;
    st.set(model, archforge_core::named_element::NAME, archforge_mof::Value::str(name)).map_err(|e| e.to_string())?;
    Ok(Session::with_view(registry, st, FIRST_COUNTER, archforge_engine::Options::default(), ProjectView::new(ALONE)))
}

pub fn storage() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    let tables = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(TABLES).copied().collect();
    let junctions = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(JUNCTIONS).copied().collect();
    (tables, junctions)
}

pub fn universe_with(others: Vec<Arc<Metamodel>>) -> Result<Arc<Universe>, MetaError> {
    let mut all = vec![metamodel()?, archforge_diagram::metamodel()?];
    all.extend(others);
    archforge_core::universe_with(all)
}

pub fn slabs() -> Result<CompositeSlabs, String> {
    let core = CompositeSlabs::new().with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))?;
    archforge_diagram::with_slabs(core)?.with(INDEX, Box::new(ErSlabs::default()))
}

pub fn store(ids: Box<dyn FnMut() -> Uuid + Send>) -> Result<Store, String> {
    let universe = universe_with(Vec::new()).map_err(|e| e.to_string())?;
    Ok(Store::new(universe, Box::new(slabs()?), ids))
}
