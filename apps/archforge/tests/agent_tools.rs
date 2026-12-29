//! The agent's tools over the app's real command table, ER's and UML's: each command tool's hints
//! are the table's own classification, and the MCP instructions name only what the table has and
//! promise what the notations build. The command-line tool lists and serves the same table; these
//! checks name ER's and UML's commands, so they live in the app, the one crate that holds both
//! notations (ADR 0005), not in the command-line tool, which names no notation command.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_control::CallError;
use serde_json::{Value, json};

/// The commands as a fresh project of the app's notations lists them, as the command-line tool's
/// offline verbs list them.
fn infos() -> Result<Vec<Value>, String> {
    let mut n: u128 = 0;
    let ids = Box::new(move || {
        n = n.wrapping_add(1);
        archforge_mof::Uuid(n.to_le_bytes())
    });
    let session = archforge_notations::NOTATIONS.new_project_session("Model", ids)?;
    session.registry().infos(&session.facts()).into_iter().map(|i| serde_json::to_value(i).map_err(|e| e.to_string())).collect()
}

/// A stand-in for the application that records the commands the tools ask for.
struct Recorder(std::cell::RefCell<Vec<Value>>);

impl archforge_mcp::Backend for Recorder {
    /// Records the parameters of an `engine.execute` request, the one method the tools send, and
    /// answers with no result.
    fn call(&self, method: &str, params: Value) -> Result<Value, CallError> {
        assert_eq!(method, "engine.execute");
        self.0.borrow_mut().push(params);
        Ok(json!({ "result": null }))
    }
}

/// The smallest value of a schema property's type.
fn sample(p: &Value) -> Value {
    if let Some(first) = p["enum"].as_array().and_then(|e| e.first()) {
        return first.clone();
    }
    match p["type"].as_str() {
        Some("integer" | "number") => p.get("minimum").cloned().unwrap_or(json!(0)),
        Some("boolean") => json!(false),
        Some("array") => json!([]),
        Some("object") => json!({}),
        _ => json!("x"),
    }
}

/// Every tool's arguments as its schema requires them.
fn required(tool: &Value) -> Value {
    let schema = &tool["inputSchema"];
    let args: serde_json::Map<String, Value> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| (k.as_str().unwrap().to_string(), sample(&schema["properties"][k.as_str().unwrap()])))
        .collect();
    Value::Object(args)
}

/// Each command tool's hints are the command table's own classification: read-only exactly
/// for a query (neither journaled nor undoable), which the engine refuses to let change
/// anything, and destructive exactly for an undoable change. Run on a model, every read leaves
/// the model, its history and its journal as they were.
#[test]
fn every_read_only_hint_is_the_command_tables_own_and_reads_change_nothing() {
    let all = infos().unwrap();
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let list = catalog.list();
    let tools = list["tools"].as_array().unwrap();
    let mut n: u128 = 0;
    let ids = Box::new(move || {
        n = n.wrapping_add(1);
        archforge_mof::Uuid(n.to_le_bytes())
    });
    let mut engine = archforge_notations::NOTATIONS.new_project_session("Model", ids).unwrap();
    let schema = engine.execute("er.schema.add", &json!({ "name": "shop" })).unwrap().value["id"].as_str().unwrap().to_string();
    engine.execute("er.entity.add", &json!({ "schema": schema, "name": "Customer" })).unwrap();
    let package = engine.execute("uml.package.add", &json!({ "name": "sales" })).unwrap().value["id"].as_str().unwrap().to_string();
    engine.execute("uml.class.add", &json!({ "package": package, "name": "Order" })).unwrap();
    let mut reads = 0;
    for c in &all {
        let id = c["id"].as_str().unwrap();
        let Some(tool) = tools.iter().find(|t| t["name"] == archforge_mcp::tool_name(id)) else {
            assert!(id == "edit.undo" || id == "edit.redo", "{id} has no tool");
            continue;
        };
        let (journal, undoable) = (c["journal"].as_bool().unwrap(), c["undoable"].as_bool().unwrap());
        let read_only = tool["annotations"]["readOnlyHint"].as_bool().unwrap();
        assert_eq!(read_only, !journal && !undoable, "{id}: readOnlyHint against the table's journal {journal}, undoable {undoable}");
        assert_eq!(tool["annotations"]["destructiveHint"].as_bool().unwrap(), journal && undoable, "{id}");
        if read_only {
            reads += 1;
            let before = (engine.revision(), engine.undo_label().map(str::to_string), engine.journal().count(), engine.can_redo());
            let _ = engine.execute(id, &required(tool));
            let after = (engine.revision(), engine.undo_label().map(str::to_string), engine.journal().count(), engine.can_redo());
            assert_eq!(before, after, "{id} said it only reads");
        }
    }
    assert!(reads >= 15, "{reads} reads");
}

/// The MCP instructions name only real tools and commands, promise what is built, and say the same scope in both modes.
#[test]
fn the_onboarding_names_only_what_the_table_has_and_both_modes_say_the_same_scope() {
    let all = infos().unwrap();
    let ids: Vec<&str> = all.iter().map(|c| c["id"].as_str().unwrap()).collect();
    let mut scopes = Vec::new();
    let kinds = archforge_notations::NOTATIONS.kinds();
    for (compact, read_only) in [(false, false), (true, false), (false, true), (true, true)] {
        let catalog = archforge_mcp::Catalog::new(&all, compact).read_only(read_only);
        let list = catalog.list();
        let tools: Vec<&str> = list["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        let init = archforge_mcp::handle(
            br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            &Recorder(std::cell::RefCell::new(Vec::new())),
            &catalog,
        )
        .unwrap();
        let text = init["result"]["instructions"].as_str().unwrap().to_string();
        // A command id may hold a hyphen (`uml.data-type.add`), so a word runs through one.
        for word in text.split(|c: char| !(c.is_ascii_lowercase() || c == '_' || c == '.' || c == '-')).map(|w| w.trim_matches('.')) {
            if word.contains('_') {
                assert!(tools.contains(&word), "compact {compact}: {word} is not a listed tool");
            } else if word.contains('.') {
                // A command id, or a diagram kind diagram.add takes, such as the UML structure diagram's.
                assert!(ids.contains(&word) || kinds.contains(&word), "compact {compact}: {word} is not a command");
            }
        }
        // Literals are built (AR-122), data types (AR-123), primitive types (AR-124) and
        // association classes (AR-125): an agent is told it can make them.
        for promise in [
            "UML structure diagrams",
            "UML use case diagrams",
            "interfaces",
            "data types with their attributes and operations",
            "enumerations with their literals",
            "uml.literal.add",
            "uml.data-type.add",
            "primitive types, beside the built-in Integer, String, Boolean, Real and UnlimitedNatural",
            "uml.primitive-type.add",
            "association classes, an association between two classes that is a class with its own attributes and operations",
            "uml.association-class.add",
            "ER diagrams",
            "agent access",
            "undo",
        ] {
            // A read-only session promises no changes.
            if read_only && (promise.starts_with("uml.") || promise == "undo") {
                continue;
            }
            // A command's id in the compact mode, its tool's name in the other.
            let promise = if compact || !promise.starts_with("uml.") { promise.to_string() } else { archforge_mcp::tool_name(promise) };
            assert!(text.contains(&promise), "compact {compact}: says nothing of {promise}");
        }
        // Every diagram kind diagram.add takes is named to an agent that may add one.
        for kind in kinds.iter().filter(|_| !read_only) {
            let named = text.split(|c: char| !(c.is_ascii_lowercase() || c == '.' || c == '-')).any(|w| w == *kind);
            assert!(named, "compact {compact}: says nothing of the kind {kind}");
        }
        // What a use case diagram is of is every kind of element it takes, each time it is said (AR-992).
        let of = archforge_uml::contexts::kinds_said();
        assert_eq!(text.matches(&of).count(), if read_only { 1 } else { 2 }, "compact {compact}: {of}");
        assert!(!text.contains("C4"), "compact {compact}: advertises C4");
        assert_eq!(text.contains("This session is read-only"), read_only, "compact {compact}: says whether it may change the model");
        scopes.push(text.split(". ").take(2).collect::<Vec<_>>().join(". "));
    }
    assert!(scopes.iter().all(|s| *s == scopes[0]), "every mode describes the same scope and the same access");
}

/// The manual tells an agent of every kind of element a use case diagram may be of, in the words of the
/// refusal (AR-992).
#[test]
fn the_manual_names_what_a_use_case_diagram_is_of() {
    let manual = include_str!("../../../docs/manual/07-agents.md").split_whitespace().collect::<Vec<_>>().join(" ");
    let of = archforge_uml::contexts::kinds_said();
    assert!(manual.contains(&format!("UML use case diagram is of {of},")), "{of}");
}

/// A stand-in for the window's control channel over a real project: `engine.execute`, the one method
/// a command's tool sends, runs the command on the session and answers `{"result": …}`, or refuses
/// with the engine's own words, as the window's channel does.
struct Live(std::cell::RefCell<archforge_notations::Session>);

impl archforge_mcp::Backend for Live {
    /// Runs the command the request names on the session.
    fn call(&self, method: &str, params: Value) -> Result<Value, CallError> {
        assert_eq!(method, "engine.execute");
        let out = self.0.borrow_mut().execute(params["command"].as_str().unwrap(), &params["params"]);
        out.map(|o| json!({ "result": o.value })).map_err(|e| CallError::Refused(e.to_string()))
    }
}

/// A project of the app's notations with the UML package Sales and its first and second structure
/// diagrams, each made under the same ids: (session, Sales, the first, the second, a diagram of
/// Billing).
fn sales_project() -> (archforge_notations::Session, String, String, String, String) {
    let mut n: u128 = 0;
    let ids = Box::new(move || {
        n = n.wrapping_add(1);
        archforge_mof::Uuid(n.to_le_bytes())
    });
    let mut s = archforge_notations::NOTATIONS.new_project_session("Model", ids).unwrap();
    let mut run = |cmd: &str, p: Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
    let (sales, billing) = (run("uml.package.add", json!({ "name": "Sales" })), run("uml.package.add", json!({ "name": "Billing" })));
    let diagram = |of: &str, name: &str| json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of, "name": name });
    let (overview, detail) = (run("diagram.add", diagram(&sales, "Sales overview")), run("diagram.add", diagram(&sales, "Sales detail")));
    let invoices = run("diagram.add", diagram(&billing, "Invoices"));
    (s, sales, overview, detail, invoices)
}

/// 396-M1: the agent's default-diagram tools, called by the names the MCP server lists, answer as
/// the model does: `uml_package_default_get` and `uml_package_diagram`, which entry asks, give the
/// resolver's diagram before and after `uml_package_default_set` chooses another, a refused choice
/// carries the engine's own words, and the project ends as the same commands run on the model leave
/// it. A read-only server offers the two reads and refuses the choice before it runs.
#[test]
fn the_default_diagram_tools_answer_as_the_model_does() {
    let (mut model, sales, overview, detail, invoices) = sales_project();
    let agent = Live(std::cell::RefCell::new(sales_project().0));
    let all = infos().unwrap();
    let call = |catalog: &archforge_mcp::Catalog, name: &str, args: &Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        archforge_mcp::handle(line.to_string().as_bytes(), &agent, catalog).unwrap()
    };
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let resolved = |s: &archforge_notations::Session| {
        let st = s.doc();
        let Ok(archforge_uml::defaults::DefaultDiagram::Bound(d)) = archforge_uml::defaults::resolve(st, st.by_uuid(uuid(&sales)).unwrap()) else {
            panic!("Sales is bound")
        };
        st.uuid(d).unwrap().to_string()
    };
    let token = |s: &archforge_notations::Session| json!({ "history": s.token().history, "revision": s.token().revision });
    for (command, diagram, default) in [
        ("uml.package.default.get", None, &overview),
        ("uml.package.diagram", None, &overview),
        ("uml.package.default.set", Some(&invoices), &overview),
        ("uml.package.default.set", Some(&detail), &detail),
        ("uml.package.default.get", None, &detail),
        ("uml.package.diagram", None, &detail),
    ] {
        // Each session reads its own revision, as each caller does.
        let args = |s: &archforge_notations::Session| match diagram {
            Some(d) => json!({ "package": sales, "diagram": d, "expected_revision": token(s) }),
            None => json!({ "package": sales }),
        };
        let (args, theirs) = (args(&model), args(&agent.0.borrow()));
        let direct = model.execute(command, &args).map(|o| o.value).map_err(|e| e.to_string());
        let reply = call(&catalog, &archforge_mcp::tool_name(command), &theirs);
        let text = reply["result"]["content"][0]["text"].as_str().unwrap();
        let through = if reply["result"]["isError"] == json!(true) {
            Err(text.to_string())
        } else {
            Ok(serde_json::from_str::<Value>(text).unwrap()["result"].clone())
        };
        assert_eq!(through, direct, "{command} {args}");
        assert_eq!((resolved(&model), resolved(&agent.0.borrow())), (default.clone(), default.clone()), "{command} {args}");
    }
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let rows = |s: &archforge_notations::Session| archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    assert!(rows(&model) == rows(&agent.0.borrow()), "the agent's project is the model's");
    let read_only = archforge_mcp::Catalog::new(&all, false).read_only(true);
    let get = call(&read_only, "uml_package_default_get", &json!({ "package": sales }));
    assert_eq!(get["result"]["isError"], json!(false), "{get}");
    let set = json!({ "package": sales, "diagram": overview, "expected_revision": token(&model) });
    assert_eq!(call(&read_only, "uml_package_default_set", &set)["error"]["code"], json!(archforge_mcp::READ_ONLY));
    assert_eq!(resolved(&agent.0.borrow()), detail, "refused before it ran");
}

/// AR-991: an agent makes a use case diagram with the tools the MCP server lists: `diagram_add` with
/// the kind's name and a package or a class (AR-992) makes it, `diagram_list` names it with its kind and
/// what it is of beside the structure diagrams, and `diagram_note` puts a note on it; of an enumeration
/// or of nothing it is refused, in words that say what it may be of. A read-only server lists it too,
/// and refuses to make another.
#[test]
fn an_agent_makes_and_lists_a_use_case_diagram() {
    let (session, sales, overview, detail, invoices) = sales_project();
    let agent = Live(std::cell::RefCell::new(session));
    let all = infos().unwrap();
    let call = |catalog: &archforge_mcp::Catalog, name: &str, args: Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        archforge_mcp::handle(line.to_string().as_bytes(), &agent, catalog).unwrap()
    };
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let result = |reply: Value| -> Result<Value, String> {
        let text = reply["result"]["content"][0]["text"].as_str().unwrap().to_string();
        if reply["result"]["isError"] == json!(true) { Err(text) } else { Ok(serde_json::from_str::<Value>(&text).unwrap()["result"].clone()) }
    };
    let (structure, use_case) = (archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM);
    let goals = |of: &str| json!({ "kind": use_case, "element": of, "name": "Goals" });
    let made = result(call(&catalog, "diagram_add", goals(&sales))).unwrap()["id"].as_str().unwrap().to_string();
    let element = |cmd: &str| {
        let made = agent.0.borrow_mut().execute(cmd, &json!({ "package": sales, "name": cmd.replace('.', " ") })).unwrap();
        made.value["id"].as_str().unwrap().to_string()
    };
    let (class, enumeration) = (element("uml.class.add"), element("uml.enumeration.add"));
    let of_class = result(call(&catalog, "diagram_add", goals(&class))).unwrap()["id"].as_str().unwrap().to_string();
    let listed = |catalog: &archforge_mcp::Catalog| -> Vec<(String, String, String, String)> {
        let list = result(call(catalog, "diagram_list", json!({}))).unwrap();
        let text = |d: &Value, key: &str| d[key].as_str().unwrap_or_default().to_string();
        list.as_array().unwrap().iter().map(|d| (text(d, "id"), text(d, "kind"), text(d, "name"), text(d, "element"))).collect()
    };
    let billing =
        agent.0.borrow_mut().execute("diagram.get", &json!({ "diagram": invoices })).unwrap().value["element"].as_str().unwrap().to_string();
    let row = |id: &str, kind: &str, name: &str, of: &str| (id.to_string(), kind.to_string(), name.to_string(), of.to_string());
    let mut wanted = vec![
        row(&overview, structure, "Sales overview", &sales),
        row(&detail, structure, "Sales detail", &sales),
        row(&invoices, structure, "Invoices", &billing),
        row(&made, use_case, "Goals", &sales),
        row(&of_class, use_case, "Goals", &class),
    ];
    let mut found = listed(&catalog);
    wanted.sort();
    found.sort();
    assert_eq!(found, wanted);
    let note = result(call(&catalog, "diagram_note", json!({ "diagram": made, "text": "Ask sales", "x": 20, "y": 20 })));
    assert!(note.unwrap()["id"].is_string(), "a note goes on it");
    let before = agent.0.borrow().token();
    let why = result(call(&catalog, "diagram_add", goals(&enumeration))).unwrap_err();
    for said in ["uml enumeration add is an enumeration", "a package", "a class", "a use case"] {
        assert!(why.contains(said), "{said}: {why}");
    }
    assert!(result(call(&catalog, "diagram_add", goals(""))).is_err(), "not of nothing");
    let read_only = archforge_mcp::Catalog::new(&all, false).read_only(true);
    assert_eq!(call(&read_only, "diagram_add", goals(&sales))["error"]["code"], json!(archforge_mcp::READ_ONLY));
    assert_eq!(agent.0.borrow().token(), before, "nothing more made");
    assert_eq!(listed(&read_only).len(), 5, "listed to an agent that only reads");
}

/// AR-1071: an agent makes, reads, renames and removes an actor with the tools the MCP server lists. A name
/// taken, whatever its case, a blank one, a missing package and an actor given as a type or a classifier are
/// refused in words that say why, with nothing changed. A server that only reads lists actors and makes none.
#[test]
fn an_agent_makes_lists_renames_and_removes_an_actor() {
    let (session, sales, ..) = sales_project();
    let agent = Live(std::cell::RefCell::new(session));
    let all = infos().unwrap();
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let call = |catalog: &archforge_mcp::Catalog, name: &str, args: Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        archforge_mcp::handle(line.to_string().as_bytes(), &agent, catalog).unwrap()
    };
    let asked = |name: &str, args: Value| -> Result<Value, String> {
        let reply = call(&catalog, name, args);
        let text = reply["result"]["content"][0]["text"].as_str().unwrap().to_string();
        if reply["result"]["isError"] == json!(true) { Err(text) } else { Ok(serde_json::from_str::<Value>(&text).unwrap()["result"].clone()) }
    };
    let made = asked("uml_actor_add", json!({ "package": sales, "name": "Buyer" })).unwrap()["id"].clone();
    let listed = || asked("uml_actor_list", json!({ "package": sales })).unwrap()["actors"].clone();
    let actor = |name: &str| json!([{ "id": made, "name": name, "description": "", "package": sales, "path": ["Model", "Sales"] }]);
    assert_eq!(listed(), actor("Buyer"));
    let class = asked("uml_class_add", json!({ "package": sales, "name": "Buyer" })).unwrap()["id"].clone();
    let before = agent.0.borrow().token();
    for (tool, args, why) in [
        ("uml_actor_add", json!({ "package": sales, "name": "buyer" }), "there is an actor named Buyer already"),
        ("uml_actor_add", json!({ "package": sales, "name": " " }), "the name is empty"),
        ("uml_actor_add", json!({ "name": "Clerk" }), "package"),
        ("uml_actor_rename", json!({ "actor": class, "name": "Clerk" }), "is a class, not an actor"),
        ("uml_attribute_add", json!({ "class": class, "name": "by", "type": made }), "is an actor"),
        ("uml_object_add", json!({ "package": sales, "classifiers": [made] }), "is an actor"),
    ] {
        let refused = asked(tool, args).unwrap_err();
        assert!(refused.contains(why), "{tool}: {refused}");
    }
    assert_eq!(agent.0.borrow().token(), before, "nothing changed");
    asked("uml_actor_rename", json!({ "actor": made, "name": "Customer" })).unwrap();
    assert_eq!(listed(), actor("Customer"), "the same actor");
    let read_only = archforge_mcp::Catalog::new(&all, false).read_only(true);
    assert_eq!(call(&read_only, "uml_actor_add", json!({ "package": sales, "name": "Clerk" }))["error"]["code"], json!(archforge_mcp::READ_ONLY));
    assert!(call(&read_only, "uml_actor_list", json!({}))["result"]["content"][0]["text"].as_str().unwrap().contains("Customer"));
    asked("element_remove", json!({ "ids": [made] })).unwrap();
    assert_eq!(listed(), json!([]));
}

/// AR-1072: an agent describes an actor and moves it to another package with the tools the MCP server lists,
/// and reads both back: the actor keeps its id. A move to a class, to a profile, to a package gone and to one
/// that has the name, and one of what is no actor are refused in words that say why, with nothing changed. A
/// server that only reads offers neither.
#[test]
fn an_agent_moves_and_describes_an_actor() {
    let (session, sales, ..) = sales_project();
    let agent = Live(std::cell::RefCell::new(session));
    let all = infos().unwrap();
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let call = |catalog: &archforge_mcp::Catalog, name: &str, args: Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        archforge_mcp::handle(line.to_string().as_bytes(), &agent, catalog).unwrap()
    };
    let asked = |name: &str, args: Value| -> Result<Value, String> {
        let reply = call(&catalog, name, args);
        let text = reply["result"]["content"][0]["text"].as_str().unwrap().to_string();
        if reply["result"]["isError"] == json!(true) { Err(text) } else { Ok(serde_json::from_str::<Value>(&text).unwrap()["result"].clone()) }
    };
    let id = |name: &str, args: Value| asked(name, args).unwrap()["id"].clone();
    let [shop, gone] = ["Shop", "Gone"].map(|name| id("uml_package_add", json!({ "name": name })));
    let taken = id("uml_package_add", json!({ "name": "Taken" }));
    let class = id("uml_class_add", json!({ "package": shop, "name": "Buyer" }));
    let profile = id("uml_profile_add", json!({ "name": "Access" }));
    let made = id("uml_actor_add", json!({ "package": sales, "name": "Buyer" }));
    id("uml_actor_add", json!({ "package": taken, "name": "BUYER" }));
    asked("element_remove", json!({ "ids": [gone] })).unwrap();
    asked("element_describe", json!({ "element": made, "text": "Buys.\nPays." })).unwrap();
    let before = agent.0.borrow().token();
    for (actor, to, why) in [
        (&made, &class, "is a class, not a package"),
        (&made, &profile, "is a profile, not a package"),
        (&made, &gone, "package"),
        (&made, &json!(""), "package"),
        (&made, &taken, "there is an actor named BUYER already"),
        (&class, &json!(sales), "is a class, not an actor"),
    ] {
        let refused = asked("uml_actor_move", json!({ "actor": actor, "package": to })).unwrap_err();
        assert!(refused.contains(why), "{to}: {refused}");
    }
    assert_eq!(agent.0.borrow().token(), before, "nothing changed");
    assert_eq!(asked("uml_actor_move", json!({ "actor": made, "package": shop })).unwrap()["id"], made);
    let listed = asked("uml_actor_list", json!({ "package": shop })).unwrap()["actors"].clone();
    assert_eq!(listed, json!([{ "id": made, "name": "Buyer", "description": "Buys.\nPays.", "package": shop, "path": ["Model", "Shop"] }]));
    assert_eq!(asked("uml_actor_list", json!({ "package": sales })).unwrap()["actors"], json!([]));
    let read_only = archforge_mcp::Catalog::new(&all, false).read_only(true);
    for (tool, args) in [("uml_actor_move", json!({ "actor": made, "package": sales })), ("element_describe", json!({ "element": made, "text": "" }))]
    {
        assert_eq!(call(&read_only, tool, args)["error"]["code"], json!(archforge_mcp::READ_ONLY), "{tool}");
    }
}

/// AR-1073: an agent shows an actor on use case diagrams with the tools the MCP server lists. `diagram_place`
/// puts it on each once, `diagram_get` gives the node with the actor's id and name, and `diagram_unplace` takes
/// it off one of them alone. On a structure and an ER diagram and a second time it is refused, as a class is on a
/// use case diagram, and the reason names the kinds of the diagram and of the element, each with its article.
#[test]
fn an_agent_places_an_actor_on_use_case_diagrams() {
    let (session, sales, overview, ..) = sales_project();
    let agent = Live(std::cell::RefCell::new(session));
    let all = infos().unwrap();
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let asked = |name: &str, args: Value| -> Result<Value, String> {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = archforge_mcp::handle(line.to_string().as_bytes(), &agent, &catalog).unwrap();
        let text = reply["result"]["content"][0]["text"].as_str().unwrap().to_string();
        if reply["result"]["isError"] == json!(true) { Err(text) } else { Ok(serde_json::from_str::<Value>(&text).unwrap()["result"].clone()) }
    };
    let id = |name: &str, args: Value| asked(name, args).unwrap()["id"].clone();
    let buyer = id("uml_actor_add", json!({ "package": sales, "name": "Buyer" }));
    let class = id("uml_class_add", json!({ "package": sales, "name": "Order" }));
    let goals =
        ["Goals", "Returns"].map(|name| id("diagram_add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": sales, "name": name })));
    for d in &goals {
        let node = id("diagram_place", json!({ "diagram": d, "element": buyer, "x": 40, "y": 60 }));
        let shown = asked("diagram_get", json!({ "diagram": d })).unwrap()["nodes"].clone();
        assert_eq!((&shown[0]["id"], &shown[0]["element"], &shown[0]["title"]), (&node, &buyer, &json!("Buyer")), "{shown}");
        assert_eq!(shown.as_array().unwrap().len(), 1);
    }
    let shop = id("er_schema_add", json!({ "name": "shop" }));
    let tables = id("diagram_add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Tables" }));
    let before = agent.0.borrow().token();
    for (d, element, why) in [
        (&json!(overview), &buyer, "a uml.structure diagram does not show an actor"),
        (&tables, &buyer, "an er diagram does not show an actor"),
        (&goals[0], &buyer, "the diagram shows this element already"),
        (&goals[0], &class, "a uml.use-case diagram does not show a class"),
    ] {
        let refused = asked("diagram_place", json!({ "diagram": d, "element": element, "x": 0, "y": 0 })).unwrap_err();
        assert!(refused.contains(why), "{why}: {refused}");
    }
    assert_eq!(agent.0.borrow().token(), before, "nothing changed");
    let node = |d: &Value| asked("diagram_get", json!({ "diagram": d })).unwrap()["nodes"].clone();
    asked("diagram_unplace", json!({ "nodes": [node(&goals[0])[0]["id"]] })).unwrap();
    assert_eq!((node(&goals[0]), node(&goals[1])[0]["title"].clone()), (json!([]), json!("Buyer")), "off one diagram alone");
    assert_eq!(asked("uml_actor_list", json!({})).unwrap()["actors"][0]["id"], buyer, "and still in the model");
}

/// The id a command gave back, as the store keys it.
fn uuid(text: &str) -> archforge_mof::Uuid {
    archforge_mof::Uuid::parse(text).unwrap()
}

/// 400-2: `uml.package-import.add` is in the app's command table and listed to agents as the tool
/// `uml_package_import_add`, with its parameters: the importing and the imported package and the
/// visibility, public or private, required; the import to reuse, `existing`, and a diagram with its
/// `source` and `target` nodes, each an optional id (AR-602); and the expected revision, which the
/// schema leaves optional so a call without it reaches the command's typed refusal.
#[test]
fn the_package_import_tool_is_listed_with_its_parameters() {
    let all = infos().unwrap();
    let info = all.iter().find(|c| c["id"] == "uml.package-import.add").expect("in the command table");
    let keys: Vec<&str> = info["params"].as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["importing_package", "imported_package", "visibility", "existing", "diagram", "source", "target", "expected_revision"]);
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let list = catalog.list();
    let tool = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == "uml_package_import_add").expect("listed as a tool");
    let schema = &tool["inputSchema"];
    assert_eq!(schema["required"], json!(["importing_package", "imported_package", "visibility"]));
    assert_eq!(schema["properties"]["visibility"]["enum"], json!(["public", "private"]));
    for key in ["existing", "diagram", "source", "target"] {
        assert_eq!(schema["properties"][key]["type"], "string", "{key}");
    }
    assert_eq!(schema["properties"]["expected_revision"]["type"], "object");
    assert_eq!(tool["annotations"]["destructiveHint"], true, "an undoable change");
}

/// 401-1: `uml.package-merge.add` is in the app's command table and listed to agents as the tool
/// `uml_package_merge_add`, with its parameters: the receiving and the merged package, required,
/// the merge to reuse, `existing`, an optional id (401-2), the diagram to show it on with its
/// `source` and `target` nodes, optional ids (401-19a), and the expected revision, which the
/// schema leaves optional so a call without it reaches the command's typed refusal; an undoable
/// change. 401-2: `uml.package-merge.set` is listed as `uml_package_merge_set`, the merge under
/// `relationship` required, either package optional, kept when left out, and the expected revision
/// as for adding; an undoable change too.
#[test]
fn the_package_merge_tools_are_listed_with_their_parameters() {
    let all = infos().unwrap();
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let list = catalog.list();
    let cases = [
        (
            "uml.package-merge.add",
            "uml_package_merge_add",
            &["receiving_package", "merged_package", "existing", "diagram", "source", "target", "expected_revision"][..],
            json!(["receiving_package", "merged_package"]),
        ),
        (
            "uml.package-merge.set",
            "uml_package_merge_set",
            &["relationship", "receiving_package", "merged_package", "expected_revision"][..],
            json!(["relationship"]),
        ),
    ];
    for (id, name, want, required) in cases {
        let info = all.iter().find(|c| c["id"] == id).expect("in the command table");
        let keys: Vec<&str> = info["params"].as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap()).collect();
        assert_eq!(keys, want, "{id}");
        let tool = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == name).expect("listed as a tool");
        let schema = &tool["inputSchema"];
        assert_eq!(schema["required"], required, "{name}");
        for key in want.iter().filter(|k| **k != "expected_revision") {
            assert_eq!(schema["properties"][*key]["type"], "string", "{name} {key}");
        }
        assert_eq!(schema["properties"]["expected_revision"]["type"], "object", "{name}");
        assert_eq!(tool["annotations"]["destructiveHint"], true, "{name}: an undoable change");
    }
}

/// 401-14b, AR-939: `uml.package-merge.findings` and `uml.object.findings` are offered to agents as the
/// read-only tools `uml_package_merge_findings` and `uml_object_findings`, also in a read-only session:
/// the merge under `relationship` required, the `package` optional, the `cursor` an optional string and
/// the `page_size` a whole number from 1 to 100, 100 when left out.
#[test]
fn the_findings_queries_are_read_only_tools() {
    let all = infos().unwrap();
    for (command, name, about, required) in [
        ("uml.package-merge.findings", "uml_package_merge_findings", "relationship", json!(["relationship"])),
        ("uml.object.findings", "uml_object_findings", "package", json!([])),
    ] {
        let info = all.iter().find(|c| c["id"] == command).expect("in the command table");
        assert_eq!((&info["journal"], &info["undoable"]), (&json!(false), &json!(false)), "{name}: a query");
        for read_only in [false, true] {
            let list = archforge_mcp::Catalog::new(&all, false).read_only(read_only).list();
            let tool = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == name).expect("listed as a tool");
            assert_eq!((&tool["annotations"]["readOnlyHint"], &tool["annotations"]["destructiveHint"]), (&json!(true), &json!(false)));
            let schema = &tool["inputSchema"];
            assert_eq!(schema["required"], required, "{name} {read_only}");
            assert_eq!((&schema["properties"][about]["type"], &schema["properties"]["cursor"]["type"]), (&json!("string"), &json!("string")));
            let size = &schema["properties"]["page_size"];
            assert_eq!(
                (&size["type"], &size["minimum"], &size["maximum"], &size["default"]),
                (&json!("integer"), &json!(1.0), &json!(100.0), &json!(100))
            );
        }
    }
}

/// A project of the app's notations, made under the same ids each time, with the packages Sales and
/// Shared each holding a class Order with the attributes a000 to a100, Shared's static: (session,
/// Sales, Shared).
fn static_orders() -> (archforge_notations::Session, String, String) {
    let mut n: u128 = 0;
    let ids = Box::new(move || {
        n = n.wrapping_add(1);
        archforge_mof::Uuid(n.to_le_bytes())
    });
    let mut s = archforge_notations::NOTATIONS.new_project_session("Model", ids).unwrap();
    let mut run = |cmd: &str, p: Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
    let [sales, shared] = ["Sales", "Shared"].map(|name| run("uml.package.add", json!({ "name": name })));
    for (package, is_static) in [(&sales, false), (&shared, true)] {
        let order = run("uml.class.add", json!({ "package": package, "name": "Order" }));
        for i in 0..101 {
            run("uml.attribute.add", json!({ "class": order, "name": format!("a{i:03}"), "type": "Integer", "static": is_static }));
        }
    }
    (s, sales, shared)
}

/// AR-635: the merge tools, called by the names the MCP server lists, answer as the model does:
/// `uml_package_merge_add` stores Sales's merge of Shared with its 102 findings, the first hundred
/// and the total, a merge rule never refusing it, and `uml_package_merge_findings` continues from
/// the cursor it gives with the last two, the pages, each session's cursor aside, those the
/// commands give the model. A read-only server lists the findings and refuses a new merge before
/// it runs, the model unchanged.
#[test]
fn the_merge_tools_answer_as_the_model_does_past_a_page_of_findings() {
    let (mut model, sales, shared) = static_orders();
    let agent = Live(std::cell::RefCell::new(static_orders().0));
    let all = infos().unwrap();
    let call = |catalog: &archforge_mcp::Catalog, name: &str, args: &Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = archforge_mcp::handle(line.to_string().as_bytes(), &agent, catalog).unwrap();
        assert_eq!(reply["result"]["isError"], json!(false), "{name}: {reply}");
        serde_json::from_str::<Value>(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap()["result"].clone()
    };
    let catalog = archforge_mcp::Catalog::new(&all, false);
    // Each session reads its own revision, as each caller does.
    let add = |s: &archforge_notations::Session| json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": { "history": s.token().history, "revision": s.token().revision } });
    let mut direct = model.execute("uml.package-merge.add", &add(&model)).unwrap().value;
    let theirs = add(&agent.0.borrow());
    let mut through = call(&catalog, "uml_package_merge_add", &theirs);
    let merge = direct["id"].clone();
    let more = |page: &Value| json!({ "relationship": merge, "cursor": page["next_cursor"] });
    let (rest, rest_through) =
        (model.execute("uml.package-merge.findings", &more(&direct)).unwrap().value, call(&catalog, "uml_package_merge_findings", &more(&through)));
    for page in [&mut direct, &mut through] {
        page.as_object_mut().unwrap().remove("next_cursor").expect("a page past the first");
    }
    assert_eq!((&through["status"], &through["total"], through["findings"].as_array().map(Vec::len)), (&json!("violations"), &json!(102), Some(100)));
    assert_eq!((through, rest_through["findings"].as_array().map(Vec::len)), (direct, Some(2)));
    assert_eq!(rest_through, rest, "the last page");
    let read_only = archforge_mcp::Catalog::new(&all, false).read_only(true);
    assert_eq!(call(&read_only, "uml_package_merge_findings", &json!({ "relationship": merge, "page_size": 1 }))["total"], json!(102));
    // A pair with no merge yet, so a merge that ran would show as a new revision.
    let extra = agent.0.borrow_mut().execute("uml.package.add", &json!({ "name": "Extra" })).unwrap().value["id"].clone();
    let before = agent.0.borrow().token();
    let fresh = json!({ "receiving_package": extra, "merged_package": shared, "expected_revision": { "history": before.history, "revision": before.revision } });
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "uml_package_merge_add", "arguments": fresh } });
    let refused = archforge_mcp::handle(line.to_string().as_bytes(), &agent, &read_only).unwrap();
    assert_eq!(refused["error"]["code"], json!(archforge_mcp::READ_ONLY), "{refused}");
    assert_eq!(agent.0.borrow().token(), before, "refused before it runs: no merge made");
}

/// `uml.dependency.add` is listed to agents as `uml_dependency_add` with its placement (AR-700):
/// beside the client and the supplier, required, and the optional name and `existing`, an optional
/// `diagram` and its `source` and `target` nodes, each an id.
#[test]
fn the_dependency_tool_lists_its_diagram_and_nodes() {
    let all = infos().unwrap();
    let info = all.iter().find(|c| c["id"] == "uml.dependency.add").expect("in the command table");
    let keys: Vec<&str> = info["params"].as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["client", "supplier", "name", "existing", "diagram", "source", "target"]);
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let list = catalog.list();
    let tool = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == "uml_dependency_add").expect("listed as a tool");
    let schema = &tool["inputSchema"];
    assert_eq!(schema["required"], json!(["client", "supplier"]));
    for key in ["existing", "diagram", "source", "target"] {
        assert_eq!(schema["properties"][key]["type"], "string", "{key}");
    }
    assert_eq!(tool["annotations"]["destructiveHint"], true, "an undoable change");
}

/// `uml.relationship.convert.preview` is listed to agents as `uml_relationship_convert_preview`
/// (AR-708): the relationship and the kind it would become, one of the three, required, and the
/// visibility, public or private, optional, as only an import takes it; the survivor to reuse and an
/// import survivor's final visibility, public or private, optional (AR-711); a read-only query,
/// which changes nothing.
#[test]
fn the_conversion_preview_tool_is_listed_as_a_read_only_query() {
    let all = infos().unwrap();
    let info = all.iter().find(|c| c["id"] == "uml.relationship.convert.preview").expect("in the command table");
    let keys: Vec<&str> = info["params"].as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["relationship", "target_kind", "visibility", "survivor", "final_visibility"]);
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let list = catalog.list();
    let tool = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == "uml_relationship_convert_preview").expect("listed as a tool");
    let schema = &tool["inputSchema"];
    assert_eq!(schema["required"], json!(["relationship", "target_kind"]));
    assert_eq!(schema["properties"]["target_kind"]["enum"], json!(["dependency", "package_import", "package_merge"]));
    assert_eq!(schema["properties"]["visibility"]["enum"], json!(["public", "private"]));
    assert_eq!(schema["properties"]["survivor"]["type"], "string");
    assert_eq!(schema["properties"]["final_visibility"]["enum"], json!(["public", "private"]));
    assert_eq!(tool["annotations"]["readOnlyHint"], true, "a query");
}

/// `uml.relationship.convert.apply` is listed to agents as `uml_relationship_convert_apply`
/// (AR-712): the preview's parameters, the relationship and the kind it becomes required, and the
/// preview's token, an object, required; an undoable change.
#[test]
fn the_conversion_apply_tool_takes_the_preview_s_parameters_and_its_token() {
    let all = infos().unwrap();
    let info = all.iter().find(|c| c["id"] == "uml.relationship.convert.apply").expect("in the command table");
    let keys: Vec<&str> = info["params"].as_array().unwrap().iter().map(|p| p["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["relationship", "target_kind", "visibility", "survivor", "final_visibility", "token"]);
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let list = catalog.list();
    let tool = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == "uml_relationship_convert_apply").expect("listed as a tool");
    let schema = &tool["inputSchema"];
    assert_eq!(schema["required"], json!(["relationship", "target_kind", "token"]));
    assert_eq!(schema["properties"]["target_kind"]["enum"], json!(["dependency", "package_import", "package_merge"]));
    assert_eq!(schema["properties"]["token"]["type"], "object");
    assert_eq!(tool["annotations"]["destructiveHint"], true, "an undoable change");
}

/// 400-3: `uml.package-import.set` is listed to agents as `uml_package_import_set`, the import
/// required and every other field optional, its visibility public or private; and
/// `uml_relationship_list` takes a `package` beside its `class`, neither required, as one of the
/// two is given.
#[test]
fn the_import_change_tool_and_the_package_list_parameter_are_listed() {
    let all = infos().unwrap();
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let list = catalog.list();
    let tool = |name: &str| list["tools"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} listed")).clone();
    let set = tool("uml_package_import_set");
    for key in ["relationship", "visibility", "importing_package", "imported_package", "expected_revision"] {
        assert!(set["inputSchema"]["properties"].get(key).is_some(), "{key}");
    }
    assert_eq!(set["inputSchema"]["required"], json!(["relationship"]));
    assert_eq!(set["inputSchema"]["properties"]["visibility"]["enum"], json!(["public", "private"]));
    assert_eq!(set["annotations"]["destructiveHint"], true, "an undoable change");
    let listed = tool("uml_relationship_list");
    assert_eq!(listed["inputSchema"]["properties"]["package"]["type"], "string");
    assert_eq!(listed["inputSchema"]["properties"]["class"]["type"], "string");
    assert!(listed["inputSchema"]["required"].as_array().is_none_or(|r| r.is_empty()), "{}", listed["inputSchema"]);
}

/// 400-17a: `uml_package_set` is listed to agents with the package required and its visibility,
/// public or private, and the expected revision optional, so a call without it reaches the
/// command's typed refusal; `uml_classifier_set` takes the same visibility and an optional expected
/// revision beside final and leaf. Both are undoable changes.
#[test]
fn the_package_and_classifier_set_tools_take_a_visibility() {
    let all = infos().unwrap();
    let catalog = archforge_mcp::Catalog::new(&all, false);
    let list = catalog.list();
    let tool = |name: &str| list["tools"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} listed")).clone();
    for (name, required, keys) in [
        ("uml_package_set", "package", &["package", "visibility", "expected_revision"][..]),
        ("uml_classifier_set", "classifier", &["classifier", "final", "leaf", "visibility", "expected_revision"][..]),
    ] {
        let set = tool(name);
        let schema = &set["inputSchema"];
        for key in keys {
            assert!(schema["properties"].get(key).is_some(), "{name}: {key}");
        }
        assert_eq!(schema["required"], json!([required]), "{name}");
        assert_eq!(schema["properties"]["visibility"]["enum"], json!(["public", "private"]), "{name}");
        assert_eq!(schema["properties"]["expected_revision"]["type"], "object", "{name}");
        assert_eq!(set["annotations"]["destructiveHint"], true, "{name}: an undoable change");
    }
}

/// The notations' control methods as the command-line tool reads them (ADR 0006).
fn method_infos() -> Vec<Value> {
    archforge_notations::NOTATIONS.methods().map(|(_, m)| serde_json::to_value(m.info().unwrap()).unwrap()).collect()
}

/// UML's effective request, status and cancel (398-K1) and its pages of members, findings and
/// sources (398-K2) are listed by UML alone, ER listing none; each only reads, and is an MCP tool
/// calling its method, read-only, so a read-only session offers it, with the keys the method list
/// gives and those it requires, a page's size from 1 to 100.
#[test]
fn the_effective_methods_are_read_only_tools_with_the_method_lists_keys() {
    let listed: Vec<&str> = archforge_notations::NOTATIONS.methods().map(|(_, m)| m.name).collect();
    assert!(archforge_notations::NOTATIONS.methods().all(|(index, _)| index == archforge_uml::INDEX));
    let effective = ["request", "status", "cancel", "members", "findings", "sources"].map(|m| format!("uml.package.effective.{m}"));
    assert_eq!(listed, effective);
    assert!(archforge_notations::NOTATIONS.methods().all(|(_, m)| !m.changes));
    let catalog = archforge_mcp::Catalog::new(&infos().unwrap(), true).methods(&method_infos()).read_only(true);
    let list = catalog.list();
    for (_, method) in archforge_notations::NOTATIONS.methods() {
        let name = archforge_mcp::tool_name(method.name);
        let tool = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == name.as_str()).unwrap_or_else(|| panic!("{name} listed"));
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{name}");
        let docs = method.docs().unwrap();
        let mut keys: Vec<&str> = tool["inputSchema"]["properties"].as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        let mut taken: Vec<&str> = docs.iter().map(|d| d.key.as_str()).collect();
        taken.sort_unstable();
        assert_eq!(keys, taken, "{name}");
        let required: Vec<&str> = docs.iter().filter(|d| !d.optional && d.default.is_none()).map(|d| d.key.as_str()).collect();
        assert_eq!(tool["inputSchema"]["required"], json!(required), "{name}");
        let size = tool["inputSchema"]["properties"].get("page_size").map(|s| (s["minimum"].clone(), s["maximum"].clone()));
        let paged = [".members", ".findings", ".sources"].iter().any(|list| method.name.ends_with(list));
        assert_eq!(size, paged.then(|| (json!(1.0), json!(100.0))), "{name}: a page holds 1 to 100");
    }
}
