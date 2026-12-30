use archforge_core::name_of;
use archforge_diagram as diagram;
use archforge_er as er;
use archforge_mof::{ClassId, Obj, PropId, Store};
use archforge_uml as uml;

const LONGEST: usize = 80;

pub(crate) fn header(store: &Store, obj: Obj) -> Option<String> {
    uml::objects::is_object(store, obj).then(|| uml::objects::header(store, obj))
}

pub(crate) fn link(store: &Store, obj: Obj) -> Option<String> {
    uml::links::is_link(store, obj).then(|| uml::links::row_text(store, obj))
}

pub(crate) fn unnamed(store: &Store, obj: Obj) -> Option<String> {
    let class = store.class_of(obj).ok()?;
    let text = match class.metamodel() {
        er::INDEX => er_words(store, obj, class),
        uml::INDEX => uml_words(store, obj, class),
        diagram::INDEX if class == diagram::DEFAULT_DIAGRAM_BINDING => arrow(
            store,
            target(store, obj, diagram::default_diagram_binding::OWNER_ELEMENT)?,
            target(store, obj, diagram::default_diagram_binding::DEFAULT_DIAGRAM)?,
        ),
        _ => None,
    }?;
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(LONGEST) {
        _ if flat.is_empty() => None,
        Some((end, _)) => Some(format!("{}…", &flat[..end])),
        None => Some(flat),
    }
}

pub(crate) fn keyword(store: &Store, obj: Obj) -> Option<String> {
    uml::figures::line(store, obj)?.keyword
}

fn target(store: &Store, obj: Obj, prop: PropId) -> Option<Obj> {
    store.get(obj, prop).ok()?.as_ref().filter(|o| store.is_alive(*o))
}

fn text(store: &Store, obj: Obj, prop: PropId) -> String {
    store.get(obj, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

fn arrow(store: &Store, from: Obj, to: Obj) -> Option<String> {
    Some(format!("{} → {}", name_of(store, from), name_of(store, to)))
}

fn er_words(store: &Store, obj: Obj, class: ClassId) -> Option<String> {
    match class {
        c if c == er::RELATIONSHIP => arrow(store, target(store, obj, er::relationship::FROM)?, target(store, obj, er::relationship::TO)?),
        c if c == er::GENERALIZATION => {
            let (supertype, subtype, _) = er::rules::generalization_parts(store, obj);
            arrow(store, subtype?, supertype?)
        }
        c if c == er::FOREIGN_KEY => {
            arrow(store, er::rules::entity_of(store, obj)?, er::rules::entity_of(store, target(store, obj, er::foreign_key::REFERENCES)?)?)
        }
        c if [er::PRIMARY_KEY, er::UNIQUE_CONSTRAINT, er::CHECK_CONSTRAINT, er::TABLE_INDEX].contains(&c) => {
            er::rules::entity_of(store, obj).map(|_| er::rules::display_name(store, obj))
        }
        c if c == er::INDEX_COLUMN => Some(
            target(store, obj, er::index_column::ATTRIBUTE).map_or_else(|| text(store, obj, er::index_column::EXPRESSION), |a| name_of(store, a)),
        ),
        c if c == er::DOMAIN_CHECK => Some(text(store, obj, er::domain_check::EXPRESSION)),
        _ => None,
    }
}

fn uml_words(store: &Store, obj: Obj, class: ClassId) -> Option<String> {
    match class {
        c if c == uml::COMMENT => Some(text(store, obj, uml::comment::BODY)),
        c if c == uml::CONSTRAINT => Some(uml::constraints::braces(store, obj)),
        c if c == uml::SLOT => Some(uml::objects::slot_text(store, obj)),
        c if c == uml::INSTANCE_VALUE || c == uml::LITERAL_NULL => Some(uml::values::show(store, obj)),
        c if c == uml::PROFILE_APPLICATION => target(store, obj, uml::profile_application::APPLIED_PROFILE).map(|p| name_of(store, p)),
        _ if let Some(stereotype) = uml::applications::stereotype_of(store, obj) => Some(applied(store, stereotype, obj)),
        _ => uml::figures::ends(store, obj).and_then(|(from, to)| arrow(store, from, to)).or_else(|| Some(uml::values::text(store, obj))),
    }
}

fn applied(store: &Store, stereotype: Obj, application: Obj) -> String {
    let keyword = format!("«{}»", name_of(store, stereotype));
    match uml::profiles::element_of(store, application) {
        Some(e) => format!("{keyword} on {}", uml::profiles::named_text(&uml::profiles::named(store, e))),
        None => keyword,
    }
}
