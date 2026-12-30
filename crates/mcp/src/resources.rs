use archforge_control::CallError;
use serde_json::{Value, json};

use crate::Backend;

const NOT_FOUND: i64 = -32002;
const TRIGGERS: [&str; 4] = ["modelling", "drawing", "naming", "export"];
const JSON_TYPE: &str = "application/json";

pub(crate) fn list() -> Value {
    json!({ "resources": [
        {
            "uri": "archforge://project",
            "name": "project",
            "title": "Open project",
            "description": "The project open in Archforge: its name, model revision, selection and open diagram.",
            "mimeType": JSON_TYPE,
        },
        {
            "uri": "archforge://skills",
            "name": "skills",
            "title": "Skills",
            "description": "Every skill of the model: its name, the element it sits on, the kind it aims at, its triggers and dialect, and its text.",
            "mimeType": JSON_TYPE,
        },
    ] })
}

pub(crate) fn templates() -> Value {
    json!({ "resourceTemplates": [
        {
            "uriTemplate": "archforge://element/{id}",
            "name": "element",
            "title": "An element",
            "description": "A schema with its tables, a table, a class, an interface, an enumeration with its literals, a data type with its attributes and operations, a primitive type, an association class with its ends, attributes and operations, or a diagram, by id; each attribute and association end with its modifiers (default, derived, read_only, ordered, unique, subsets, redefines), an association end with its qualifiers; a UML element, its attributes, operations and literals each with its description; a classifier with its constraints, stored as written and never evaluated, and a template with its template parameters (kind, constraint, default and the bindings that use each). Packages and other elements are read through the tools.",
            "mimeType": JSON_TYPE,
        },
        {
            "uriTemplate": "archforge://skills/effective/{id}",
            "name": "effective-skills",
            "title": "Skills in effect",
            "description": "The skills in effect on an element or a diagram, outermost first: where each comes from and what overrides it.",
            "mimeType": JSON_TYPE,
        },
        {
            "uriTemplate": "archforge://skills/effective/{id}/{trigger}",
            "name": "effective-skills-for",
            "title": "Skills in effect for a trigger",
            "description": "The same for one trigger: modelling, drawing, naming or export (export guides generating code such as SQL DDL).",
            "mimeType": JSON_TYPE,
        },
    ] })
}

type Failure = (i64, String);

fn unreachable(e: CallError) -> Failure {
    match e {
        CallError::Unreachable(e) => (NOT_FOUND, format!("Archforge is not reachable: {e}")),
        CallError::Refused(e) => (NOT_FOUND, e),
    }
}

fn query(backend: &dyn Backend, command: &str, params: Value) -> Result<Value, CallError> {
    backend.call("engine.execute", json!({ "command": command, "params": params })).map(|v| v.get("result").cloned().unwrap_or(Value::Null))
}

fn project(backend: &dyn Backend) -> Result<Value, Failure> {
    let state = backend.call("document.inspect", json!({})).map_err(unreachable)?;
    if state.get("open") != Some(&Value::Bool(true)) {
        return Err((NOT_FOUND, "no project is open in Archforge; open one first".into()));
    }
    Ok(state)
}

fn element(backend: &dyn Backend, id: &str) -> Result<Value, Failure> {
    for (kind, command, key) in [
        ("schema", "er.schema.get", "schema"),
        ("table", "er.entity.get", "entity"),
        ("class", "uml.class.get", "class"),
        ("diagram", "diagram.get", "diagram"),
    ] {
        if let Ok(found) = query(backend, command, json!({ key: id })) {
            let kind = match found.get("kind").and_then(Value::as_str) {
                Some("interface") if kind == "class" => "interface",
                Some("enumeration") if kind == "class" => "enumeration",
                Some("data_type") if kind == "class" => "data_type",
                Some("primitive_type") if kind == "class" => "primitive_type",
                Some("association_class") if kind == "class" => "association_class",
                _ => kind,
            };
            return Ok(json!({ "kind": kind, kind: found }));
        }
    }
    Err((
        NOT_FOUND,
        format!(
            "no schema, table, class, interface, enumeration, data type, primitive type, association class or diagram has the id {id:?}; packages and other elements are read through the tools"
        ),
    ))
}

pub(crate) fn read(backend: &dyn Backend, uri: &str) -> Result<Value, Failure> {
    let Some(path) = uri.strip_prefix("archforge://") else {
        return Err((-32602, format!("unknown resource {uri:?}; the server reads {ACCEPTED}")));
    };
    for _ in 0..READ_ATTEMPTS {
        let state = project(backend)?;
        let body = content(backend, uri, path, state.clone())?;
        let after = project(backend)?;
        if after.get("revision") == state.get("revision") && after.get("project") == state.get("project") {
            return Ok(json!({ "contents": [{ "uri": uri, "mimeType": JSON_TYPE, "text": body.to_string() }] }));
        }
    }
    Err((CHANGING, format!("the model changed each of the {READ_ATTEMPTS} times {uri} was read; read it again once the edits stop")))
}

const ACCEPTED: &str = "archforge://project, archforge://skills, archforge://element/{id}, archforge://skills/effective/{id} and archforge://skills/effective/{id}/{trigger}";

const READ_ATTEMPTS: usize = 3;

const CHANGING: i64 = -32003;

fn content(backend: &dyn Backend, uri: &str, path: &str, state: Value) -> Result<Value, Failure> {
    let revision = state.get("revision").cloned().unwrap_or(Value::Null);
    let parts: Vec<&str> = path.split('/').collect();
    let body = match parts.as_slice() {
        ["project"] => state,
        ["skills"] => json!({ "revision": revision, "skills": query(backend, "skill.list", json!({})).map_err(unreachable)?.get("skills").cloned() }),
        ["element", id] if !id.is_empty() => {
            let mut found = element(backend, id)?;
            if let Value::Object(m) = &mut found {
                m.insert("revision".into(), revision);
            }
            found
        }
        ["skills", "effective", id] | ["skills", "effective", id, ""] if !id.is_empty() => effective(backend, id, "", revision)?,
        ["skills", "effective", id, trigger] if !id.is_empty() => {
            if !TRIGGERS.contains(trigger) {
                return Err((-32602, format!("{trigger:?} is not a trigger; the triggers are {}", TRIGGERS.join(", "))));
            }
            effective(backend, id, trigger, revision)?
        }
        _ => return Err((-32602, format!("unknown resource {uri:?}; the server reads {ACCEPTED}"))),
    };
    Ok(body)
}

fn effective(backend: &dyn Backend, id: &str, trigger: &str, revision: Value) -> Result<Value, Failure> {
    let skills = query(backend, "skill.effective", json!({ "element": id, "trigger": trigger })).map_err(unreachable)?;
    Ok(
        json!({ "revision": revision, "element": id, "trigger": if trigger.is_empty() { Value::Null } else { json!(trigger) }, "skills": skills.get("skills").cloned() }),
    )
}
