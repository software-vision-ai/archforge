use archforge_core::skills::Problem;
use archforge_engine::{CommandError, Reason};
use archforge_mof::{Obj, Store, Value};

use crate::commands::{fail, refuse, short, uuid_of};
use crate::{COMMENT, ENUMERATION_LITERAL, OPERATION, PACKAGE, PROPERTY, comment, element, property};

pub const MAX_DESCRIPTION: usize = 4096;

pub const MAX_COMMENTS: usize = 64;

const DESCRIBABLE: &str = "a package, a class, an interface, an enumeration, a data type, a primitive type, an association class, a component, an actor, a use case, an attribute, an operation, a literal, an association, a generalization, a dependency, an interface realization, an include or a generalization set";

pub fn describable(store: &Store, o: Obj) -> bool {
    let Ok(class) = store.class_of(o) else { return false };
    if class == PROPERTY {
        return store.get(o, property::ASSOCIATION).ok().and_then(|v| v.as_ref()).is_none();
    }
    crate::is_classifier(class)
        || crate::is_relationship(class)
        || [PACKAGE, crate::ACTOR, crate::USE_CASE, crate::COMPONENT, crate::INCLUDE, OPERATION, ENUMERATION_LITERAL, crate::GENERALIZATION_SET]
            .contains(&class)
}

fn owned_comments(store: &Store, element: Obj) -> (impl Iterator<Item = Obj> + '_, bool) {
    let listed = store.reflect(element).ok().and_then(|r| r.list(element::OWNED_COMMENT)).unwrap_or(&[]);
    (listed.iter().take(MAX_COMMENTS).filter_map(Value::as_ref), listed.len() >= MAX_COMMENTS)
}

fn is_about_alone(store: &Store, c: Obj, element: Obj) -> bool {
    store.is_alive(c)
        && store.class_of(c).ok() == Some(COMMENT)
        && store.reflect(c).ok().and_then(|r| r.list(comment::ANNOTATED_ELEMENT)).is_some_and(|a| a == [Value::Ref(element)])
}

fn description_comments(store: &Store, element: Obj) -> Vec<Obj> {
    owned_comments(store, element).0.filter(|c| is_about_alone(store, *c, element)).collect()
}

pub fn description_comment(store: &Store, element: Obj) -> Option<Obj> {
    if !describable(store, element) {
        return None;
    }
    owned_comments(store, element).0.find(|c| is_about_alone(store, *c, element))
}

pub fn description_of(store: &Store, element: Obj) -> String {
    description_comment(store, element)
        .and_then(|c| store.get(c, comment::BODY).ok())
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn text_problem(text: &str) -> Option<Problem> {
    if text.chars().count() > MAX_DESCRIPTION {
        Some(Problem::too_long(MAX_DESCRIPTION))
    } else if text.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        Some(Problem::new(Reason::ControlCharacter, "holds a control character"))
    } else if text.trim() != text {
        Some(Problem::edge_space())
    } else {
        None
    }
}

pub fn describe_element(store: &mut Store, o: Obj, text: &str) -> Result<(), CommandError> {
    if !describable(store, o) {
        return Err(refuse("element", format!("{} takes no description; {DESCRIBABLE} does", uuid_of(store, o)?)).because(Reason::TakesNoDescription));
    }
    if let Some(problem) = text_problem(text) {
        return Err(refuse(
            "text",
            format!(
                "the text {:?} {problem}; a description is up to {MAX_DESCRIPTION} characters with no control character but line breaks and tabs, and no space at either end, or nothing to clear it",
                short(text)
            ),
        )
        .because(problem.reason));
    }
    if owned_comments(store, o).1 {
        return Err(refuse(
            "element",
            format!(
                "{} owns {MAX_COMMENTS} or more comments, which only a model read from a file holds; its description is looked for among its first {MAX_COMMENTS} alone, so it is neither described nor cleared here. Remove some of its comments in the file first",
                uuid_of(store, o)?
            ),
        )
        .because(Reason::TooManyComments { max: MAX_COMMENTS }));
    }
    let held = description_comments(store, o);
    store
        .transaction(|st| {
            let (first, rest) = match held.split_first() {
                Some((first, rest)) if !text.is_empty() => (Some(*first), rest),
                _ => (None, held.as_slice()),
            };
            for c in rest {
                st.destroy(*c)?;
            }
            match first {
                Some(c) => st.set(c, comment::BODY, Value::str(text)),
                None if text.is_empty() => Ok(()),
                None => {
                    let c = st.create(COMMENT)?;
                    st.set(c, comment::BODY, Value::str(text))?;
                    st.push(o, element::OWNED_COMMENT, Value::Ref(c))?;
                    st.push(c, comment::ANNOTATED_ELEMENT, Value::Ref(o)).map(|_| ())
                }
            }
        })
        .map_err(fail)
}
