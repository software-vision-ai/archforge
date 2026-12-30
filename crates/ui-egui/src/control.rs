use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use serde_json::{Value, json};

use archforge_engine::MethodSpec;

use crate::i18n::tr;
use crate::{SaveState, Shell};
use archforge_shell_api::notation_ui::Agent;

pub struct ControlRequest {
    pub method: String,
    pub params: Value,
    pub origin: Option<String>,
    pub conversation: Option<String>,
    pub reply: std::sync::mpsc::Sender<Result<Value, String>>,
    pub state: Arc<AtomicU8>,
    pub read_only: bool,
    pub live: Arc<AtomicBool>,
    pub generation: u64,
}

pub type SessionGeneration = Arc<AtomicU64>;

pub const REVOKED: &str = "revoked: the access this token gave has ended";

pub const VIEWING: &str = "viewing";

pub const CHANGED: &str = "changed";

pub const HELD: &str = "held";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Reads,
    Writes,
    Commands,
}

pub const ACCESS: [(&str, Access); 10] = [
    ("engine.commands", Access::Reads),
    ("engine.describe", Access::Reads),
    ("engine.execute", Access::Commands),
    ("engine.batch", Access::Commands),
    ("engine.undo", Access::Writes),
    ("engine.redo", Access::Writes),
    ("document.inspect", Access::Reads),
    ("ui.inspect", Access::Reads),
    ("app.save", Access::Writes),
    ("app.saved", Access::Reads),
];

pub fn only_reads(shell: &Shell, method: &str, params: &Value) -> Result<bool, String> {
    let Some((_, access)) = ACCESS.iter().find(|(m, _)| *m == method) else { return Ok(matches!(notation_method(shell, method), Ok(Some(_)))) };
    let query = |id: Option<&str>| match (shell.session.as_ref(), id) {
        (None, _) => true,
        (Some(s), Some(id)) => s.registry().is_query(id) == Some(true),
        (Some(_), None) => false,
    };
    match access {
        Access::Reads => Ok(true),
        Access::Writes => Ok(false),
        Access::Commands if method == "engine.batch" => {
            let Some(steps) = params.get("steps").and_then(Value::as_array) else { return Ok(false) };
            if steps.len() > MAX_STEPS {
                return Err(format!("a batch has 1 to {MAX_STEPS} steps"));
            }
            Ok(steps.iter().all(|step| query(step.get("command").and_then(Value::as_str))))
        }
        Access::Commands => Ok(query(params.get("command").and_then(Value::as_str))),
    }
}

pub const WAITING: u8 = 0;
pub const TAKEN: u8 = 1;
pub const ABANDONED: u8 = 2;

pub fn abandon(state: &AtomicU8) -> bool {
    state.compare_exchange(WAITING, ABANDONED, Ordering::SeqCst, Ordering::SeqCst).is_ok()
}

pub const MAX_REFERENCED: usize = 1024 * 1024;
pub const MAX_RESULTS: usize = 8 * 1024 * 1024;

const PER_FRAME: usize = 32;
pub const MAX_STEPS: usize = 256;

pub const METHODS: [(&str, &[&str]); 10] = [
    ("engine.commands", &["filter"]),
    ("engine.describe", &["command"]),
    ("engine.execute", &["command", "params"]),
    ("engine.batch", &["label", "steps"]),
    ("engine.undo", &[]),
    ("engine.redo", &[]),
    ("document.inspect", &[]),
    ("ui.inspect", &[]),
    ("app.save", &["description"]),
    ("app.saved", &["ticket"]),
];

pub const READS: [&str; 5] = ["engine.commands", "engine.describe", "document.inspect", "ui.inspect", "app.saved"];

pub fn notation_methods<'a>(listed: impl IntoIterator<Item = (u16, &'a MethodSpec)>) -> Result<Vec<(u16, &'a MethodSpec)>, String> {
    let listed: Vec<_> = listed.into_iter().collect();
    if let Some((_, changing)) = listed.iter().find(|(_, m)| m.changes) {
        return Err(format!(
            "no notation's method is offered: {} is listed as a change, and a notation's methods only read; changes go through engine.execute, with undo",
            changing.name
        ));
    }
    Ok(listed)
}

fn notation_method(shell: &Shell, method: &str) -> Result<Option<(u16, &'static MethodSpec)>, String> {
    Ok(notation_methods(shell.notations.methods())?.into_iter().find(|(_, m)| m.name == method))
}

pub(crate) fn frame(shell: &mut Shell) {
    let egui = shell.egui.clone();
    for ui in shell.notation_uis {
        if shell.notations.methods().any(|(index, _)| index == ui.metamodel()) {
            let _ = shell.cx(|cx| ui.agent(cx, &egui, Agent::Frame));
        }
    }
}

fn known_keys(method: &str, keys: &[&str], given: &serde_json::Map<String, Value>) -> Result<(), String> {
    match given.keys().find(|k| !keys.contains(&k.as_str())) {
        None => Ok(()),
        Some(key) if keys.is_empty() => Err(format!("{method} takes no parameters, not {key:?}")),
        Some(key) => Err(format!("{method} has no parameter {key:?}; it takes {}", keys.join(", "))),
    }
}

fn notation_call(shell: &mut Shell, method: &str, params: &Value) -> Result<Value, String> {
    let Some((index, spec)) = notation_method(shell, method)? else {
        let all: Vec<&str> = METHODS.iter().map(|(m, _)| *m).chain(shell.notations.methods().map(|(_, m)| m.name)).collect();
        return Err(format!("unknown method {method:?}; the methods are {}", all.join(", ")));
    };
    let Some(given) = params.as_object() else { return Err("params must be an object".into()) };
    let docs = spec.docs()?;
    let keys: Vec<&str> = docs.iter().map(|d| d.key.as_str()).collect();
    known_keys(method, &keys, given)?;
    let checked = archforge_engine::params::validate(&docs, params, false).map_err(|e| format!("{method}: {e}"))?.to_value();
    let Some(ui) = shell.notation_uis.iter().find(|u| u.metamodel() == index) else {
        return Err(format!("{method} is listed, but no screens of its notation are in this window to answer it"));
    };
    let egui = shell.egui.clone();
    match shell.cx(|cx| ui.agent(cx, &egui, Agent::Call { method, params: &checked })) {
        Some(answer) => answer.map_err(|e| e.to_string()),
        None => Err(format!("{method} is listed, but its notation answers nothing to it")),
    }
}

pub(crate) fn drain(shell: &mut Shell) {
    for _ in 0..PER_FRAME {
        let Some(rx) = shell.control.as_ref() else { return };
        let Ok(req) = rx.try_recv() else { return };
        if req.state.compare_exchange(WAITING, TAKEN, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            continue;
        }
        let answer = answer_request(shell, &req);
        let _ = req.reply.send(answer);
    }
}

pub fn answer_request(shell: &mut Shell, req: &ControlRequest) -> Result<Value, String> {
    if !req.live.load(Ordering::SeqCst) {
        return Err(REVOKED.to_string());
    }
    if req.generation != shell.session_generation() {
        let words = tr("The project shown changed after this request was sent, so it was not run. Look at what is shown now and send it again.");
        return Err(format!("{CHANGED}: {words}"));
    }
    crate::chat_panel::gate(shell, req.origin.as_deref(), req.conversation.as_deref(), &req.method, &req.params)?;
    let before = crate::chat_panel::before(shell, &req.method, &req.params, req.origin.as_deref());
    if let Some(why) = viewing_refusal(shell, &req.method, &req.params) {
        let refused = Err(why);
        if let Some(b) = before {
            crate::chat_panel::after(shell, &req.method, b, &refused, true);
        }
        return refused;
    }
    if shell.is_held() && !only_reads(shell, &req.method, &req.params)? {
        let words = tr("The project is held still while it is being replaced, so this request was not run. Try again when that has finished.");
        let refused = Err(format!("{HELD}: {words}"));
        if let Some(b) = before {
            crate::chat_panel::after(shell, &req.method, b, &refused, true);
        }
        return refused;
    }
    if req.read_only && !only_reads(shell, &req.method, &req.params)? {
        let what = match req.params.get("command").and_then(Value::as_str) {
            Some(id) if req.method == "engine.execute" => format!("the command {id:?} is not a query"),
            _ if req.method == "engine.batch" => "a step of the batch is not a query".to_string(),
            _ => format!("{} changes the project", req.method),
        };
        let refused = Err(format!("this conversation may only read: {what}; Allow changes in the conversation lets it change the model"));
        if let Some(b) = before {
            crate::chat_panel::after(shell, &req.method, b, &refused, true);
        }
        return refused;
    }
    let answer = crate::effective_view::agent_request(shell, |shell| answer_from(shell, &req.method, &req.params, req.origin.as_deref(), true));
    if let Some(b) = before {
        crate::chat_panel::after(shell, &req.method, b, &answer, false);
    }
    answer
}

fn viewing_refusal(shell: &Shell, method: &str, params: &Value) -> Option<String> {
    shell.version_in_view()?;
    match only_reads(shell, method, params) {
        Ok(true) => None,
        Ok(false) => Some(format!(
            "{VIEWING}: {}",
            tr("Archforge is viewing an earlier version of this project, so this request was not run. Go back to current work, then send it again.")
        )),
        Err(why) => Some(why),
    }
}

pub fn answer(shell: &mut Shell, method: &str, params: &Value) -> Result<Value, String> {
    answer_from(shell, method, params, None, false)
}

pub fn answer_from(shell: &mut Shell, method: &str, params: &Value, origin: Option<&str>, agent: bool) -> Result<Value, String> {
    let Some((_, keys)) = METHODS.iter().find(|(m, _)| *m == method) else { return notation_call(shell, method, params) };
    let Some(given) = params.as_object() else { return Err("params must be an object".into()) };
    known_keys(method, keys, given)?;
    if let Some(why) = viewing_refusal(shell, method, params) {
        return Err(why);
    }
    match method {
        "document.inspect" => Ok(inspect(shell)),
        "app.save" => save(shell, params, agent.then_some(origin)),
        "app.saved" => saved(shell, params),
        "ui.inspect" => {
            Ok(json!({ "controls": shell.widgets().iter().map(|w| json!({ "id": w.id, "kind": w.kind, "rect": w.rect })).collect::<Vec<_>>() }))
        }
        _ => engine(shell, method, params, origin),
    }
}

fn inspect(shell: &Shell) -> Value {
    let Some(session) = shell.session.as_ref() else {
        return json!({ "open": false, "branch": null, "projects": shell.tabs.iter().map(|t| t.name.clone()).collect::<Vec<_>>() });
    };
    let store = session.doc();
    let outside = shell.changed_outside().then(|| crate::WriteError::ChangedOutside.words());
    let ids = |objs: &[archforge_mof::Obj]| objs.iter().filter_map(|o| store.uuid(*o).ok()).map(|u| u.to_string()).collect::<Vec<_>>();
    json!({
        "open": true,
        "viewing": shell.version_in_view().map(|version| json!({
            "version": version,
            "reading": shell.viewing().is_none(),
            "work_unsaved": shell.active.is_some_and(|i| shell.tab_unsaved(i)),
        })),
        "project": shell.project.as_ref().map(|p| json!({ "name": p.name, "path": p.path.display().to_string() })),
        "branch": shell.project.as_ref().and_then(|p| shell.services.projects.as_ref()?.current_branch(&p.path)),
        "history": session.token().history,
        "revision": session.token().revision,
        "unsaved": session.is_dirty() || shell.typing_unkept(),
        "saving": shell.is_saving(),
        "save_error": outside.or_else(|| shell.save_error.clone()),
        "undo": session.undo_label(),
        "redo": session.redo_label(),
        "undo_origin": session.undo_origin(),
        "redo_origin": session.redo_origin(),
        "selection": ids(&session.view().selection),
        "diagram": shell.canvas.active.map(|d| d.to_string()),
        "tabs": shell.canvas.tabs.iter().map(|t| t.to_string()).collect::<Vec<_>>(),
        "invalid_stored_model": invalid_stored_model(session),
    })
}

fn invalid_stored_model(session: &archforge_notations::Session) -> Value {
    let Some(archforge_engine::Reason::InvalidStoredModel(invalid)) = session.invalid() else { return Value::Null };
    let violation = |v: &archforge_engine::MergeViolation| json!({ "rule": v.rule, "route": v.route, "omitted": v.omitted });
    json!({ "total": invalid.total, "violations": invalid.violations.iter().map(violation).collect::<Vec<_>>() })
}

fn save(shell: &mut Shell, params: &Value, agent: Option<Option<&str>>) -> Result<Value, String> {
    let description = match params.get("description") {
        None => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => return Err(crate::i18n::tr("A description has to be text, so nothing was saved.")),
    };
    if shell.session.is_none() {
        return Err("no project is open in Archforge; open one first".into());
    }
    if shell.services.projects.is_none() || shell.project.is_none() {
        return Err("this window saves no projects".into());
    }
    if shell.is_saving() && description.is_some() {
        return Err(crate::i18n::tr("A save is under way, so this description was not used. Try again when it has finished."));
    }
    if !shell.is_saving() {
        let by = match agent {
            Some(origin) => crate::SavedBy::Agent(origin.map(str::to_string)),
            None => crate::SavedBy::Person(shell.state.user_name.clone()),
        };
        shell.save_as(by, description);
        if !shell.is_saving() {
            if crate::panels::refused_description(&shell.panels) {
                let why = shell.panels.notice.clone().unwrap_or_default();
                return Err(format!("the description being typed in Properties was refused, so nothing was saved: {why}"));
            }
            if shell.session.as_ref().is_some_and(|s| !s.is_dirty()) {
                return Ok(json!({ "saving": false, "saved": true, "unsaved": false }));
            }
            return Err("the save could not start: the project's changes have not reached it yet; try again in a moment".into());
        }
    }
    let project = shell.project.as_ref().map(|p| p.name.clone());
    Ok(json!({ "saving": true, "ticket": shell.save_ticket, "project": project }))
}

fn saved(shell: &Shell, params: &Value) -> Result<Value, String> {
    let Some(ticket) = params.get("ticket").and_then(Value::as_u64) else { return Err("app.saved needs \"ticket\", a number app.save gave".into()) };
    match shell.save_state(ticket) {
        SaveState::Running => Ok(json!({ "saving": true })),
        SaveState::Saved(revision) => Ok(json!({ "saving": false, "saved": true, "revision": revision })),
        SaveState::Failed(e) => Err(format!("the save failed: {e}")),
        SaveState::Unknown => Err(format!("the project was closed before save {ticket} answered, so whether it was saved is not known")),
        SaveState::Forgotten => Err(format!("no save {ticket} is known: it may be too old to remember")),
    }
}

fn changed(key: &str, value: Value, undo: Option<&str>, origin: Option<&str>) -> Value {
    let mut answer = json!({ key: value, "undo": undo });
    if let Some(o) = origin {
        answer["origin"] = Value::String(o.to_string());
    }
    answer
}

fn engine(shell: &mut Shell, method: &str, params: &Value, origin: Option<&str>) -> Result<Value, String> {
    let Some(session) = shell.session.as_mut() else { return Err("no project is open in Archforge; open one first".into()) };
    let text = |key: &str| params.get(key).and_then(Value::as_str);
    match method {
        "engine.commands" => {
            let filter = text("filter").unwrap_or_default().to_lowercase();
            let infos = session.registry().infos(&session.facts());
            let listed: Vec<Value> = infos
                .iter()
                .filter(|c| filter.is_empty() || c.id.contains(&filter) || c.label.to_lowercase().contains(&filter))
                .map(|c| json!({ "id": c.id, "label": c.label, "enabled": c.enabled, "changes": c.journal }))
                .collect();
            Ok(json!({ "commands": listed }))
        }
        "engine.describe" => {
            let id = text("command").ok_or("engine.describe needs command, a command id")?;
            let infos = session.registry().infos(&session.facts());
            let info = infos.into_iter().find(|c| c.id == id).ok_or_else(|| format!("there is no command {id:?}; engine.commands lists them"))?;
            serde_json::to_value(info).map_err(|e| e.to_string())
        }
        "engine.execute" => {
            let id = text("command").ok_or("engine.execute needs command, a command id")?;
            let args = params.get("params").cloned().unwrap_or_else(|| json!({}));
            let out = session.execute_from(id, &args, origin).map_err(|e| e.to_string())?;
            Ok(changed("result", out.value, session.undo_label(), origin))
        }
        "engine.batch" => {
            let steps = params.get("steps").and_then(Value::as_array).ok_or("engine.batch needs steps, a list of {command, params}")?;
            if steps.is_empty() || steps.len() > MAX_STEPS {
                return Err(format!("a batch has 1 to {MAX_STEPS} steps"));
            }
            let label = text("label").unwrap_or("Agent changes").to_string();
            let mut results: Vec<Value> = Vec::with_capacity(steps.len());
            let mut held = 0usize;
            let mut problem: Option<String> = None;
            let outcome = session.batch_from(&label, origin, |b| {
                for (n, step) in steps.iter().enumerate() {
                    let mut stop = |why: String| {
                        problem = Some(format!("step {n}: {why}"));
                        archforge_engine::EngineError::NotAnObject
                    };
                    let Some(step) = step.as_object() else { return Err(stop("a step is {command, params}".into())) };
                    if let Some(key) = step.keys().find(|k| *k != "command" && *k != "params") {
                        return Err(stop(format!("a step has no key {key:?}; it has command and params")));
                    }
                    let Some(id) = step.get("command").and_then(Value::as_str) else { return Err(stop("a step needs command".into())) };
                    let mut budget = MAX_REFERENCED;
                    let args = match resolve(step.get("params").cloned().unwrap_or_else(|| json!({})), &results, &mut budget) {
                        Ok(args) => args,
                        Err(why) => return Err(stop(why)),
                    };
                    match b.execute(id, &args) {
                        Ok(v) => {
                            held = held.saturating_add(size(&v));
                            if held > MAX_RESULTS {
                                return Err(stop(format!("the batch's results pass {} MiB; split it", MAX_RESULTS / 1024 / 1024)));
                            }
                            results.push(v);
                        }
                        Err(e) => return Err(stop(e.to_string())),
                    }
                }
                Ok(())
            });
            if let Err(e) = outcome {
                return Err(format!("the batch was rolled back: {}", problem.unwrap_or_else(|| e.to_string())));
            }
            Ok(changed("results", Value::Array(results), session.undo_label(), origin))
        }
        "engine.undo" => session.undo().map(|label| json!({ "undone": label })).map_err(|e| e.to_string()),
        "engine.redo" => session.redo().map(|label| json!({ "redone": label })).map_err(|e| e.to_string()),
        _ => Err(format!("unknown method {method:?}")),
    }
}

fn size(v: &Value) -> usize {
    serde_json::to_vec(v).map(|b| b.len()).unwrap_or(usize::MAX)
}

fn resolve(value: Value, results: &[Value], budget: &mut usize) -> Result<Value, String> {
    match value {
        Value::String(s) if s.starts_with("$$") => Ok(Value::String(s.get(1..).unwrap_or_default().to_string())),
        Value::String(s) if s.starts_with('$') => {
            let mut parts = s.get(1..).unwrap_or_default().split('.');
            let n: usize = match parts.next().and_then(|n| n.parse().ok()) {
                Some(n) => n,
                None => return Ok(Value::String(s)),
            };
            let mut at = results.get(n).ok_or_else(|| format!("{s} refers to step {n}, which has not run"))?;
            for part in parts {
                at = match at {
                    Value::Object(o) => o.get(part),
                    Value::Array(a) => part.parse::<usize>().ok().and_then(|i| a.get(i)),
                    _ => None,
                }
                .ok_or_else(|| format!("{s}: step {n}'s result has no {part:?}"))?;
            }
            let cost = size(at);
            *budget = budget
                .checked_sub(cost)
                .ok_or_else(|| format!("the references of a step bring in more than {} KiB; refer to less", MAX_REFERENCED / 1024))?;
            Ok(at.clone())
        }
        Value::Array(items) => items.into_iter().map(|v| resolve(v, results, budget)).collect::<Result<Vec<_>, _>>().map(Value::Array),
        Value::Object(map) => {
            map.into_iter().map(|(k, v)| resolve(v, results, budget).map(|v| (k, v))).collect::<Result<serde_json::Map<_, _>, _>>().map(Value::Object)
        }
        other => Ok(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_reach_into_earlier_results_within_a_budget() {
        let results = vec![json!({ "id": "a", "list": [1, { "x": 2 }] })];
        let mut budget = MAX_REFERENCED;
        let got = resolve(json!({ "e": "$0.id", "v": ["$0.list.1.x"], "keep": "$money", "literal": "$$5", "n": 3 }), &results, &mut budget).unwrap();
        assert_eq!(got, json!({ "e": "a", "v": [2], "keep": "$money", "literal": "$5", "n": 3 }));
        assert!(resolve(json!("$1"), &results, &mut budget).is_err());
        assert!(resolve(json!("$0.nope"), &results, &mut budget).is_err());
        let big = vec![json!({ "text": "x".repeat(100_000) })];
        let many = Value::Array(vec![json!("$0"); 1000]);
        let mut budget = MAX_REFERENCED;
        assert!(resolve(many, &big, &mut budget).unwrap_err().contains("KiB"));
    }

    fn project() -> Shell {
        let mut n: u128 = 0;
        let ids = Box::new(move || {
            n += 1;
            archforge_mof::Uuid(n.to_le_bytes())
        });
        let mut shell = Shell::new(crate::Services::default(), crate::tests::NOTATIONS, &crate::tests::SCREENS);
        shell.session = Some(crate::tests::NOTATIONS.new_project_session("Shop", ids).unwrap());
        shell
    }

    #[test]
    fn a_method_list_that_declares_a_change_is_refused() {
        let reads = MethodSpec { name: "sketch.job.status", label: "How it stands", params: "", changes: false };
        let changes = MethodSpec { name: "sketch.job.clear", label: "Clear it", params: "", changes: true };
        assert_eq!(notation_methods([(1, &reads)]).unwrap(), [(1, &reads)]);
        let refused = notation_methods([(1, &reads), (2, &changes)]).unwrap_err();
        assert!(refused.contains("sketch.job.clear is listed as a change"), "{refused}");
        let shell = project();
        assert_eq!(notation_method(&shell, "sketch.job.status").unwrap().map(|(_, m)| m.name), Some("sketch.job.status"));
        assert!(only_reads(&shell, "sketch.job.status", &json!({ "request": 1 })).unwrap());
        assert!(!only_reads(&shell, "sketch.job.stop", &json!({})).unwrap(), "a method no list has may change");
    }

    fn request(method: &str, params: Value, read_only: bool, live: bool) -> ControlRequest {
        let (reply, _) = std::sync::mpsc::channel();
        ControlRequest {
            method: method.into(),
            params,
            origin: Some("Chat 1".into()),
            conversation: None,
            reply,
            state: Arc::new(AtomicU8::new(TAKEN)),
            read_only,
            live: Arc::new(AtomicBool::new(live)),
            generation: 0,
        }
    }

    #[test]
    fn every_method_is_classified_exactly_once() {
        for (method, _) in METHODS {
            assert_eq!(ACCESS.iter().filter(|(m, _)| *m == method).count(), 1, "{method}");
        }
        assert_eq!(ACCESS.len(), METHODS.len(), "no class for a method that does not exist");
        let reads: Vec<&str> = ACCESS.iter().filter(|(_, a)| *a == Access::Reads).map(|(m, _)| *m).collect();
        assert_eq!(reads, READS.to_vec(), "READS lists exactly the methods that read");
    }

    #[test]
    fn a_command_reads_exactly_when_the_engine_calls_it_a_query() {
        let shell = project();
        let session = shell.session.as_ref().unwrap();
        let registry = session.registry().clone();
        let mut queries = 0;
        for id in registry.ids() {
            let query = registry.is_query(id).unwrap();
            queries += usize::from(query);
            let execute = only_reads(&shell, "engine.execute", &json!({ "command": id, "params": {} })).unwrap();
            let batch = only_reads(&shell, "engine.batch", &json!({ "steps": [{ "command": id }] })).unwrap();
            assert_eq!((execute, batch), (query, query), "{id}");
        }
        assert!(queries > 0 && queries < registry.len(), "the table has queries and changes");
        assert!(!only_reads(&shell, "engine.execute", &json!({ "command": "no.such" })).unwrap(), "an unknown command may change");
        assert!(!only_reads(&shell, "engine.execute", &json!({})).unwrap());
        let mixed = json!({ "steps": [{ "command": "sketch.package.list" }, { "command": "sketch.package.add", "params": { "name": "x" } }] });
        assert!(!only_reads(&shell, "engine.batch", &mixed).unwrap(), "one change makes the batch a change");
        let long = json!({ "steps": vec![json!({ "command": "sketch.package.list" }); MAX_STEPS + 1] });
        assert!(only_reads(&shell, "engine.batch", &long).unwrap_err().contains("1 to 256"));
    }

    #[test]
    fn a_read_only_token_reads_and_every_change_is_refused_unrun() {
        let mut shell = project();
        let revision = |s: &Shell| s.session.as_ref().unwrap().revision();
        let before = revision(&shell);
        for (method, params) in [
            ("document.inspect", json!({})),
            // not a diagram kind: the commands whose ids hold er
            ("engine.commands", json!({ "filter": "er" })),
            ("engine.execute", json!({ "command": "sketch.package.list" })),
            ("engine.batch", json!({ "steps": [{ "command": "sketch.package.list" }, { "command": "sketch.package.list" }] })),
        ] {
            assert!(answer_request(&mut shell, &request(method, params, true, true)).is_ok(), "{method} reads");
        }
        for (method, params) in [
            ("engine.execute", json!({ "command": "sketch.package.add", "params": { "name": "x" } })),
            ("engine.batch", json!({ "steps": [{ "command": "sketch.package.add", "params": { "name": "x" } }] })),
            ("engine.undo", json!({})),
            ("engine.redo", json!({})),
            ("app.save", json!({})),
        ] {
            let refused = answer_request(&mut shell, &request(method, params, true, true)).unwrap_err();
            assert!(refused.contains("may only read"), "{method}: {refused}");
        }
        assert_eq!(revision(&shell), before, "nothing changed");
        let add = json!({ "command": "sketch.package.add", "params": { "name": "shop" } });
        assert!(answer_request(&mut shell, &request("engine.execute", add.clone(), false, false)).unwrap_err() == REVOKED);
        assert_eq!(revision(&shell), before);
        let done = answer_request(&mut shell, &request("engine.execute", add, false, true)).unwrap();
        assert_eq!(done["origin"], "Chat 1");
        assert!(revision(&shell) > before);
    }

    #[test]
    fn while_held_a_changing_request_is_refused_naming_the_hold_and_reads_are_answered() {
        crate::i18n::set_language("en");
        let mut shell = project();
        let add = json!({ "command": "sketch.package.add", "params": { "name": "shop" } });
        answer_request(&mut shell, &request("engine.execute", add.clone(), false, true)).unwrap();
        let before = shell.session.as_ref().unwrap().revision();
        shell.begin_hold().unwrap();
        for (method, params) in [
            ("engine.execute", add.clone()),
            ("engine.batch", json!({ "steps": [{ "command": "sketch.package.add", "params": { "name": "x" } }] })),
            ("engine.undo", json!({})),
            ("engine.redo", json!({})),
            ("app.save", json!({})),
        ] {
            let refused = answer_request(&mut shell, &request(method, params, false, true)).unwrap_err();
            assert!(refused.starts_with("held: "), "{method}: {refused}");
        }
        assert_eq!(shell.session.as_ref().unwrap().revision(), before);
        for (method, params) in [("document.inspect", json!({})), ("engine.execute", json!({ "command": "sketch.package.list" }))] {
            assert!(answer_request(&mut shell, &request(method, params, false, true)).is_ok(), "{method} reads");
        }
        shell.end_hold();
        let other = json!({ "command": "sketch.package.add", "params": { "name": "billing" } });
        assert!(answer_request(&mut shell, &request("engine.execute", other, false, true)).is_ok(), "afterwards it runs");
    }

    #[test]
    fn a_request_from_an_earlier_session_is_refused_and_a_later_one_runs() {
        crate::i18n::set_language("en");
        let mut shell = project();
        let add = json!({ "command": "sketch.package.add", "params": { "name": "shop" } });
        let earlier = request("engine.execute", add.clone(), false, true);
        let reading = request("document.inspect", json!({}), false, true);
        let before = shell.session.as_ref().unwrap().revision();
        shell.session_replaced();
        for req in [&earlier, &reading] {
            let refused = answer_request(&mut shell, req).unwrap_err();
            assert!(refused.starts_with("changed: "), "{refused}");
        }
        assert_eq!(shell.session.as_ref().unwrap().revision(), before, "nothing ran");
        let mut later = request("engine.execute", add, false, true);
        later.generation = shell.session_generation();
        assert!(answer_request(&mut shell, &later).is_ok());
    }

    #[test]
    fn the_project_state_names_its_history_beside_its_revision() {
        let [one, two] = [project(), project()].map(|mut shell| {
            let state = answer_request(&mut shell, &request("document.inspect", json!({}), true, true)).unwrap();
            let session = shell.session.as_ref().unwrap();
            assert_eq!((state["history"].as_u64(), state["revision"].as_u64()), (Some(session.history()), Some(session.revision())));
            state
        });
        assert_eq!(one["revision"], two["revision"]);
        assert_ne!(one["history"], two["history"]);
        let mut shell = project();
        let session = shell.session.as_mut().unwrap();
        let committed = session.revision();
        session.begin_interaction("sketch.package.add").unwrap();
        session.preview(&json!({ "name": "shop" })).unwrap();
        let state = answer_request(&mut shell, &request("document.inspect", json!({}), true, true)).unwrap();
        assert_ne!(state["revision"].as_u64(), Some(committed), "a preview names its own revision");
    }

    #[test]
    fn a_request_given_up_on_is_never_taken() {
        let state = AtomicU8::new(WAITING);
        assert!(abandon(&state));
        assert!(state.compare_exchange(WAITING, TAKEN, Ordering::SeqCst, Ordering::SeqCst).is_err());
        let state = AtomicU8::new(TAKEN);
        assert!(!abandon(&state), "a request already running is not given up");
    }
}
