use archforge_mof::{ClassId, DataId, DataKind, PropId, Universe};

use crate::i18n::tr;
use crate::notation_ui::{NotationUi, of_class};

const CORE_KINDS: &[ClassId] = &[archforge_core::LINK, archforge_core::MODEL, archforge_core::SKILL, archforge_core::TAG];

fn is_kind(uis: &[&'static dyn NotationUi], class: ClassId) -> bool {
    CORE_KINDS.contains(&class) || of_class(uis, class).is_some_and(|ui| ui.created_classes().contains(&class))
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn kinds(uis: &[&'static dyn NotationUi]) -> Vec<ClassId> {
    CORE_KINDS.iter().chain(uis.iter().flat_map(|ui| ui.created_classes())).copied().collect()
}

fn in_the_model(uis: &[&'static dyn NotationUi], metamodel: u16) -> bool {
    metamodel == archforge_core::INDEX || uis.iter().any(|ui| ui.metamodel() == metamodel)
}

pub fn words(name: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut chars = name.chars().peekable();
    let mut previous: Option<char> = None;
    while let Some(c) = chars.next() {
        let starts = c.is_uppercase() && previous.is_none_or(|p| !p.is_uppercase() || chars.peek().is_some_and(|n| n.is_lowercase()));
        match parts.last_mut() {
            Some(part) if !starts => part.push(c),
            _ => parts.push(c.to_string()),
        }
        previous = Some(c);
    }
    let cased = parts.iter().enumerate().map(|(i, part)| {
        if part.chars().count() > 1 && part.chars().all(char::is_uppercase) {
            part.clone()
        } else if i == 0 {
            let mut letters = part.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
        } else {
            part.to_lowercase()
        }
    });
    cased.collect::<Vec<String>>().join(" ")
}

pub fn property_label(uis: &[&'static dyn NotationUi], universe: &Universe, prop: PropId) -> Option<String> {
    Some(tr(&words(&universe.prop(prop).filter(|_| in_the_model(uis, prop.metamodel()))?.name)))
}

pub fn literal_label(uis: &[&'static dyn NotationUi], universe: &Universe, ty: DataId, index: u32) -> Option<String> {
    let DataKind::Enumeration(literals) = &universe.data_type(ty).filter(|_| in_the_model(uis, ty.metamodel()))?.kind else { return None };
    Some(tr(&words(literals.get(usize::try_from(index).ok()?)?)))
}

fn notation_word(uis: &[&'static dyn NotationUi], class: ClassId) -> Option<String> {
    if class == archforge_diagram::DEFAULT_DIAGRAM_BINDING {
        return Some(tr("Default diagram"));
    }
    of_class(uis, class)?.kind_word(class)
}

pub fn kind_label(uis: &[&'static dyn NotationUi], universe: &Universe, class: ClassId) -> String {
    if let Some(word) = notation_word(uis, class) {
        return word;
    }
    match universe.class(class).filter(|_| is_kind(uis, class)) {
        Some(known) => tr(&words(&known.name)),
        None => tr("Element"),
    }
}

pub fn kind_label_by(uis: &[&'static dyn NotationUi], universe: &Universe, class: ClassId, by: Option<(PropId, u32)>) -> String {
    by.and_then(|(prop, literal)| of_class(uis, class)?.kind_word_by(class, prop, literal)).unwrap_or_else(|| kind_label(uis, universe, class))
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn texts(notations: &archforge_notations::Notations, uis: &[&'static dyn NotationUi]) -> Vec<(u16, String)> {
    let Ok(universe) = notations.universe() else { return Vec::new() };
    let mut all = Vec::new();
    for metamodel in universe.metamodels().filter(|m| in_the_model(uis, m.index)) {
        let named = |name: &str| (metamodel.index, words(name));
        all.extend(metamodel.props.iter().filter(|p| archforge_notations::differences::on_a_card(p)).map(|p| named(&p.name)));
        for ty in &metamodel.data_types {
            if let DataKind::Enumeration(literals) = &ty.kind {
                all.extend(literals.iter().map(|l| named(l)));
            }
        }
    }
    let worded = kinds(uis).into_iter().filter(|c| notation_word(uis, *c).is_none());
    all.extend(worded.filter_map(|c| universe.class(c).map(|known| (c.metamodel(), words(&known.name)))));
    all
}
