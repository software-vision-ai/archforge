#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_control::CallError;
use serde_json::{Value, json};

fn infos() -> Result<Vec<Value>, String> {
    let mut n: u128 = 0;
    let ids = Box::new(move || {
        n = n.wrapping_add(1);
        archforge_mof::Uuid(n.to_le_bytes())
    });
    let session = archforge_notations::NOTATIONS.new_project_session("Model", ids)?;
    session.registry().infos(&session.facts()).into_iter().map(|i| serde_json::to_value(i).map_err(|e| e.to_string())).collect()
}

struct Recorder(std::cell::RefCell<Vec<Value>>);

impl archforge_mcp::Backend for Recorder {
    fn call(&self, method: &str, params: Value) -> Result<Value, CallError> {
        assert_eq!(method, "engine.execute");
        self.0.borrow_mut().push(params);
        Ok(json!({ "result": null }))
    }
}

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
        for word in text.split(|c: char| !(c.is_ascii_lowercase() || c == '_' || c == '.' || c == '-')).map(|w| w.trim_matches('.')) {
            if word.contains('_') {
                assert!(tools.contains(&word), "compact {compact}: {word} is not a listed tool");
            } else if word.contains('.') {
                assert!(ids.contains(&word) || kinds.contains(&word), "compact {compact}: {word} is not a command");
            }
        }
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
            "use cases, the goals that the system lets its actors reach",
            "components, the systems or the parts of one that offer use cases",
            "uml.component.add",
            "ER diagrams",
            "agent access",
            "undo",
        ] {
            if read_only && (promise.starts_with("uml.") || promise == "undo") {
                continue;
            }
            let promise = if compact || !promise.starts_with("uml.") { promise.to_string() } else { archforge_mcp::tool_name(promise) };
            assert!(text.contains(&promise), "compact {compact}: says nothing of {promise}");
        }
        for kind in kinds.iter().filter(|_| !read_only) {
            let named = text.split(|c: char| !(c.is_ascii_lowercase() || c == '.' || c == '-')).any(|w| w == *kind);
            assert!(named, "compact {compact}: says nothing of the kind {kind}");
        }
        let of = archforge_uml::contexts::kinds_said();
        assert_eq!(text.matches(&of).count(), if read_only { 1 } else { 2 }, "compact {compact}: {of}");
        assert!(!text.contains("C4"), "compact {compact}: advertises C4");
        assert_eq!(text.contains("This session is read-only"), read_only, "compact {compact}: says whether it may change the model");
        scopes.push(text.split(". ").take(2).collect::<Vec<_>>().join(". "));
    }
    assert!(scopes.iter().all(|s| *s == scopes[0]), "every mode describes the same scope and the same access");
}

#[test]
fn the_manual_names_what_a_use_case_diagram_is_of() {
    let manual = include_str!("../../../docs/manual/07-agents.md").split_whitespace().collect::<Vec<_>>().join(" ");
    let of = archforge_uml::contexts::kinds_said();
    assert!(manual.contains(&format!("UML use case diagram is of {of},")), "{of}");
}

fn words_of(class: &str) -> String {
    let spaced: String = class.chars().flat_map(|c| [c.is_ascii_uppercase().then_some(' '), Some(c.to_ascii_lowercase())]).flatten().collect();
    format!("{}{}", spaced.trim_start(), if spaced.ends_with('s') { "es" } else { "s" })
}

fn listed<'a>(text: &'a str, before: &str, after: &str) -> std::collections::BTreeSet<&'a str> {
    let rest = text.split_once(before).unwrap_or_else(|| panic!("nothing says {before:?}")).1;
    let list = rest.split_once(after).unwrap_or_else(|| panic!("{before:?} goes on without {after:?}")).0;
    list.split(", ").flat_map(|part| part.split(" and ")).collect()
}

#[test]
fn every_text_names_just_what_a_use_case_diagram_shows() {
    use archforge_diagram::Notation as _;
    let universe = archforge_uml::universe().unwrap();
    let worded = |of: &dyn Fn(archforge_mof::ClassId) -> bool| -> Vec<String> {
        universe.classes().filter(|class| of(*class)).map(|class| words_of(&universe.class_name(class))).collect()
    };
    let shown = worded(&|class| archforge_uml::UmlNotation.shows(archforge_uml::USE_CASE_DIAGRAM, class));
    let mut drawn = worded(&|class| archforge_uml::UmlNotation.connects(archforge_uml::USE_CASE_DIAGRAM, class));
    drawn.sort_unstable();
    let lines = format!("the {} between them", drawn.join(" and "));
    let elements: std::collections::BTreeSet<&str> = shown.iter().map(String::as_str).collect();
    assert!(elements.contains("use cases"), "{elements:?}");
    let all = infos().unwrap();
    for (compact, place, connect) in [(false, "diagram_place", "diagram_connect"), (true, "diagram.place", "diagram.connect")] {
        let none = Recorder(std::cell::RefCell::new(Vec::new()));
        let catalog = archforge_mcp::Catalog::new(&all, compact);
        let init = archforge_mcp::handle(br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#, &none, &catalog).unwrap();
        let text = init["result"]["instructions"].as_str().unwrap();
        assert_eq!(listed(text, "and shows only ", &format!(", which {place} puts on it")), elements, "compact {compact}");
        let associations = format!("the {} between its actors and use cases", drawn.join(" and "));
        assert!(text.contains(&format!("puts on it, {associations}, which {connect} draws, and notes")), "compact {compact}: {associations}");
        let missing = archforge_mcp::tool_name("diagram.connect-all");
        let missing = if compact { "diagram.connect-all" } else { &missing };
        for told in [format!("{place}, which shows an element without its lines"), format!("{missing}, which adds every line missing")] {
            assert!(text.contains(&told), "compact {compact}: {told}");
        }
    }
    let placed = all.iter().find(|command| command["id"] == "diagram.place").unwrap().to_string();
    assert!(placed.contains("without its lines: diagram.connect-all adds those"), "{placed}");
    let all_shown: std::collections::BTreeSet<&str> = elements.iter().copied().chain(lines.split(" and ")).chain(["notes"]).collect();
    for (chapter, text, before, after) in [
        ("01", include_str!("../../../docs/manual/01-introduction.md"), "can have UML use case diagrams too, which show ", "."),
        ("03", include_str!("../../../docs/manual/03-workspace.md"), "goals and system boundaries; for now it shows ", ")"),
        ("05", include_str!("../../../docs/manual/05-uml-class-model.md"), "and the UML use case diagram, which shows ", "."),
        ("07", include_str!("../../../docs/manual/07-agents.md"), "saying what the element is. The diagram shows ", ":"),
    ] {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(listed(&text, before, after), all_shown, "chapter {chapter}");
    }
}

struct Live(std::cell::RefCell<archforge_notations::Session>);

impl archforge_mcp::Backend for Live {
    fn call(&self, method: &str, params: Value) -> Result<Value, CallError> {
        assert_eq!(method, "engine.execute");
        let out = self.0.borrow_mut().execute(params["command"].as_str().unwrap(), &params["params"]);
        out.map(|o| json!({ "result": o.value })).map_err(|e| CallError::Refused(e.to_string()))
    }
}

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

#[test]
fn an_agent_places_actors_and_use_cases_on_use_case_diagrams() {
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
    let interface = id("uml_interface_add", json!({ "package": sales, "name": "Payable" }));
    let [buy, pay] = [(&json!(sales), "Buy"), (&class, "Pay")].map(|(owner, name)| id("uml_use_case_add", json!({ "owner": owner, "name": name })));
    let goals =
        ["Goals", "Returns"].map(|name| id("diagram_add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": sales, "name": name })));
    for d in &goals {
        for (n, (element, title)) in [(&buyer, "Buyer"), (&buy, "Buy"), (&pay, "Pay")].into_iter().enumerate() {
            let node = id("diagram_place", json!({ "diagram": d, "element": element, "x": 40 + 300 * n, "y": 60 }));
            let shown = asked("diagram_get", json!({ "diagram": d })).unwrap()["nodes"].clone();
            assert_eq!((&shown[n]["id"], &shown[n]["element"], &shown[n]["title"]), (&node, element, &json!(title)), "{shown}");
            assert_eq!(shown.as_array().unwrap().len(), n + 1);
        }
    }
    let shop = id("er_schema_add", json!({ "name": "shop" }));
    let tables = id("diagram_add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Tables" }));
    let before = agent.0.borrow().token();
    for (d, element, why) in [
        (&json!(overview), &buyer, "a uml.structure diagram does not show an actor"),
        (&json!(overview), &pay, "a uml.structure diagram does not show a use case"),
        (&tables, &buyer, "an er diagram does not show an actor"),
        (&tables, &buy, "an er diagram does not show a use case"),
        (&goals[0], &buyer, "the diagram shows this element already"),
        (&goals[0], &pay, "the diagram shows this element already"),
        (&goals[0], &interface, "a uml.use-case diagram does not show an interface"),
    ] {
        let refused = asked("diagram_place", json!({ "diagram": d, "element": element, "x": 0, "y": 0 })).unwrap_err();
        assert!(refused.contains(why), "{why}: {refused}");
    }
    assert_eq!(agent.0.borrow().token(), before, "nothing changed");
    let node = |d: &Value| asked("diagram_get", json!({ "diagram": d })).unwrap()["nodes"].clone();
    let there = node(&goals[1]);
    asked("diagram_unplace", json!({ "nodes": [node(&goals[0])[0]["id"], node(&goals[0])[2]["id"]] })).unwrap();
    assert_eq!((&node(&goals[0])[0]["title"], node(&goals[0])[1].clone()), (&json!("Buy"), json!(null)), "two are off");
    assert_eq!(node(&goals[1]), there, "off one diagram alone");
    assert_eq!(asked("uml_actor_list", json!({})).unwrap()["actors"][0]["id"], buyer, "and still in the model");
    assert_eq!(asked("uml_use_case_list", json!({ "owner": class })).unwrap()["use_cases"][0]["id"], pay, "and so is the use case");
}

#[test]
fn an_agent_places_classes_and_components_as_system_boundaries() {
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
    let desk = id("uml_class_add", json!({ "package": sales, "name": "Desk" }));
    let drawer = id("uml_nested_add", json!({ "owner": desk, "kind": "class", "name": "Drawer" }));
    let till = id("uml_component_add", json!({ "package": sales, "name": "Till" }));
    let goals = id("diagram_add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": sales, "name": "Goals" }));
    let card = id("diagram_place", json!({ "diagram": overview, "element": desk, "x": 0, "y": 600 }));
    let shown = |d: &Value, node: &Value| {
        let nodes = asked("diagram_get", json!({ "diagram": d })).unwrap()["nodes"].clone();
        nodes.as_array().unwrap().iter().find(|n| n["id"] == *node).cloned().unwrap()
    };
    for (element, title) in [(&desk, "Desk"), (&drawer, "Drawer"), (&till, "Till")] {
        let node = id("diagram_place", json!({ "diagram": goals, "element": element, "x": 40, "y": 60 }));
        let is = shown(&goals, &node);
        assert_eq!((&is["element"], &is["title"], &is["width"], &is["height"]), (element, &json!(title), &json!(480.0), &json!(400.0)), "{is}");
        let refused = asked("diagram_place", json!({ "diagram": goals, "element": element, "x": 0, "y": 0 })).unwrap_err();
        assert!(refused.contains("the diagram shows this element already"), "{refused}");
    }
    let on_overview = shown(&json!(overview), &card);
    for n in 0..8 {
        id("uml_attribute_add", json!({ "class": desk, "name": format!("shelf{n}") }));
    }
    let nodes = asked("diagram_get", json!({ "diagram": goals })).unwrap()["nodes"].clone();
    assert!(nodes.as_array().unwrap().iter().all(|n| (&n["width"], &n["height"]) == (&json!(480.0), &json!(400.0))), "{nodes}");
    assert!(shown(&json!(overview), &card)["height"].as_f64() > on_overview["height"].as_f64(), "the card fits its rows");
}

#[test]
fn an_agent_makes_lists_moves_and_removes_a_component() {
    let (session, sales, overview, ..) = sales_project();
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
    let shop = id("uml_package_add", json!({ "name": "Shop" }));
    let class = id("uml_class_add", json!({ "package": sales, "name": "Order" }));
    id("uml_interface_add", json!({ "package": shop, "name": "TILL" }));
    let till = id("uml_component_add", json!({ "package": sales, "name": "Till" }));
    let pay = id("uml_use_case_add", json!({ "owner": till, "name": "Pay" }));
    let buy = id("uml_use_case_add", json!({ "owner": sales, "name": "Buy" }));
    for goal in [&pay, &buy] {
        asked("uml_use_case_subject_add", json!({ "use_case": goal, "subject": till })).unwrap();
    }
    asked("element_describe", json!({ "element": till, "text": "Takes money." })).unwrap();
    id("diagram_add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": till, "name": "Goals" }));
    let listed = |package: &Value| asked("uml_component_list", json!({ "package": package })).unwrap()["components"].clone();
    let component = |name: &str, package: &Value, path: [&str; 2]| {
        let goal = |id: &Value, name: &str| json!({ "id": id, "name": name });
        json!([{
            "id": till, "name": name, "description": "Takes money.", "package": package, "path": path,
            "owned_use_cases": [goal(&pay, "Pay")], "offered_use_cases": [goal(&buy, "Buy"), goal(&pay, "Pay")],
        }])
    };
    assert_eq!(listed(&json!(sales)), component("Till", &json!(sales), ["Model", "Sales"]));
    let subjects = asked("uml_use_case_list", json!({ "owner": till })).unwrap()["use_cases"][0].clone();
    assert_eq!(subjects["owner"], json!({ "id": till, "name": "Till", "kind": "component" }));
    assert_eq!(subjects["subjects"], json!([{ "id": till, "name": "Till", "kind": "component" }]));
    let before = agent.0.borrow().token();
    for (tool, args, why) in [
        ("uml_component_add", json!({ "package": sales, "name": "order" }), "there is a class named Order already"),
        ("uml_component_add", json!({ "package": sales, "name": " " }), "the name is empty"),
        ("uml_component_add", json!({ "package": till, "name": "Drawer" }), "is a component, not a package"),
        ("uml_class_add", json!({ "package": sales, "name": "TILL" }), "there is a component named Till already"),
        ("uml_component_rename", json!({ "component": class, "name": "Till 2" }), "is a class, not a component"),
        ("uml_class_rename", json!({ "class": till, "name": "Till 2" }), "is a component"),
        ("uml_component_move", json!({ "component": till, "package": shop }), "there is an interface named TILL already"),
        ("uml_attribute_add", json!({ "class": till, "name": "slots" }), "is a component"),
        ("uml_attribute_add", json!({ "class": class, "name": "at", "type": till }), "is a component"),
        ("uml_object_add", json!({ "package": sales, "classifiers": [till] }), "is a component"),
        ("uml_association_add", json!({ "from": class, "to": till }), "is a component"),
        ("diagram_place", json!({ "diagram": overview, "element": till, "x": 0, "y": 0 }), "a uml.structure diagram does not show a component"),
    ] {
        let refused = asked(tool, args).unwrap_err();
        assert!(refused.contains(why), "{tool}: {refused}");
    }
    assert_eq!(agent.0.borrow().token(), before, "nothing changed");
    asked("uml_component_rename", json!({ "component": till, "name": "Checkout" })).unwrap();
    assert_eq!(asked("uml_component_move", json!({ "component": till, "package": shop })).unwrap()["id"], till);
    assert_eq!((listed(&json!(sales)), listed(&json!(""))), (json!([]), component("Checkout", &shop, ["Model", "Shop"])));
    let read_only = archforge_mcp::Catalog::new(&all, false).read_only(true);
    for (tool, args) in [
        ("uml_component_add", json!({ "package": sales, "name": "Scale" })),
        ("uml_component_rename", json!({ "component": till, "name": "Scale" })),
        ("uml_component_move", json!({ "component": till, "package": sales })),
    ] {
        assert_eq!(call(&read_only, tool, args)["error"]["code"], json!(archforge_mcp::READ_ONLY), "{tool}");
    }
    assert!(call(&read_only, "uml_component_list", json!({}))["result"]["content"][0]["text"].as_str().unwrap().contains("Takes money."));
    asked("element_remove", json!({ "ids": [till] })).unwrap();
    let left = asked("uml_use_case_list", json!({})).unwrap()["use_cases"].clone();
    assert_eq!((left.as_array().unwrap().len(), &left[0]["id"], &left[0]["subjects"]), (1, &buy, &json!([])), "the use case it owned went with it");
    assert_eq!(asked("diagram_list", json!({})).unwrap().to_string().matches("use-case").count(), 0, "and so did its diagram");
}

#[test]
fn an_agent_makes_moves_and_offers_use_cases() {
    let (session, sales, overview, ..) = sales_project();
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
    let desk = id("uml_class_add", json!({ "package": sales, "name": "Desk" }));
    let buyer = id("uml_actor_add", json!({ "package": sales, "name": "Buyer" }));
    let buy = id("uml_use_case_add", json!({ "owner": sales, "name": "Buy" }));
    let pay = id("uml_use_case_add", json!({ "owner": buy, "name": "Pay" }));
    asked("element_describe", json!({ "element": pay, "text": "By card." })).unwrap();
    asked("uml_use_case_subject_add", json!({ "use_case": pay, "subject": desk })).unwrap();
    let goals = id("diagram_add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": sales, "name": "Goals" }));
    let before = agent.0.borrow().token();
    for (tool, args, why) in [
        ("uml_use_case_add", json!({ "owner": sales, "name": "BUY" }), "Sales has a use case named Buy already"),
        ("uml_use_case_add", json!({ "owner": sales, "name": " " }), "the name is empty"),
        ("uml_use_case_add", json!({ "owner": goals, "name": "Rent" }), "Goals is a diagram and owns no use cases"),
        ("uml_use_case_add", json!({ "name": "Rent" }), "owner"),
        ("uml_use_case_rename", json!({ "use_case": buyer, "name": "Rent" }), "is an actor, not a use case"),
        ("uml_use_case_move", json!({ "use_case": buy, "owner": pay }), "Pay lies inside Buy"),
        ("uml_use_case_subject_add", json!({ "use_case": buy, "subject": buyer }), "is an actor"),
        ("uml_use_case_subject_remove", json!({ "use_case": buy, "subject": desk }), "Desk is no subject of Buy"),
        ("uml_attribute_add", json!({ "class": desk, "name": "by", "type": buy }), "is a use case"),
        ("uml_classifier_set_owner", json!({ "classifier": buy, "owner": desk }), "is a use case"),
        ("diagram_place", json!({ "diagram": overview, "element": buy, "x": 0, "y": 0 }), "a uml.structure diagram does not show a use case"),
    ] {
        let refused = asked(tool, args).unwrap_err();
        assert!(refused.contains(why), "{tool}: {refused}");
    }
    assert_eq!(agent.0.borrow().token(), before, "nothing changed");
    let owners = asked("uml_use_case_owners", json!({ "use_case": buy })).unwrap()["owners"].clone();
    let allowed = |o: &Value| owners.as_array().unwrap().iter().find(|row| row["id"] == *o).map(|row| row["allowed"].clone());
    assert_eq!([allowed(&desk), allowed(&buyer), allowed(&pay)], [Some(json!(true)), Some(json!(true)), None], "{owners}");
    asked("uml_use_case_rename", json!({ "use_case": buy, "name": "Order" })).unwrap();
    asked("uml_use_case_move", json!({ "use_case": buy, "owner": desk })).unwrap();
    let listed = asked("uml_use_case_list", json!({ "owner": buy })).unwrap()["use_cases"].clone();
    assert_eq!(
        listed,
        json!([{
            "id": pay, "name": "Pay", "description": "By card.",
            "owner": { "id": buy, "name": "Order", "kind": "use_case" }, "path": ["Model", "Sales", "Desk", "Order"],
            "subjects": [{ "id": desk, "name": "Desk", "kind": "class" }], "extension_points": [], "includes": [], "extends": [],
        }])
    );
    let read_only = archforge_mcp::Catalog::new(&all, false).read_only(true);
    let refused = call(&read_only, "uml_use_case_add", json!({ "owner": sales, "name": "Rent" }));
    assert_eq!(refused["error"]["code"], json!(archforge_mcp::READ_ONLY));
    assert!(call(&read_only, "uml_use_case_list", json!({}))["result"]["content"][0]["text"].as_str().unwrap().contains("By card."));
    asked("element_remove", json!({ "ids": [desk] })).unwrap();
    assert_eq!(asked("uml_use_case_list", json!({})).unwrap()["use_cases"], json!([]), "gone with the class that owned them");
}

#[test]
fn an_agent_makes_moves_reads_describes_and_removes_includes() {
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
    let [reserve, renew, find, check] = ["Reserve a book", "Renew a loan", "Find a copy", "Check availability"]
        .map(|name| id("uml_use_case_add", json!({ "owner": sales, "name": name })));
    let buyer = id("uml_actor_add", json!({ "package": sales, "name": "Buyer" }));
    let include = |including: &Value, included: &Value| json!({ "including": including, "included": included });
    let [checks, _, looks] = [(&reserve, &check), (&renew, &check), (&check, &find)].map(|(a, b)| id("uml_include_add", include(a, b)));
    asked("element_describe", json!({ "element": checks, "text": "First of all." })).unwrap();
    let before = agent.0.borrow().token();
    for (tool, args, why) in [
        ("uml_include_add", include(&reserve, &check), "Reserve a book includes Check availability already"),
        ("uml_include_add", include(&check, &check), "a use case cannot include itself"),
        ("uml_include_add", include(&check, &renew), "Renew a loan already includes Check availability. A use case cannot include itself"),
        ("uml_include_add", include(&find, &reserve), "Reserve a book already includes Find a copy through Check availability."),
        ("uml_include_add", include(&reserve, &buyer), "is an actor; an include here joins use cases only"),
        ("uml_relationship_reconnect", json!({ "relationship": looks, "end": "target", "class": reserve }), "Reserve a book already includes"),
    ] {
        let refused = asked(tool, args).unwrap_err();
        assert!(refused.contains(why), "{tool}: {refused}");
    }
    assert_eq!(agent.0.borrow().token(), before, "nothing changed");
    let listed = |goal: &Value| asked("uml_relationship_list", json!({ "class": goal })).unwrap()["relationships"].clone();
    assert_eq!(
        listed(&reserve),
        json!([{ "id": checks, "kind": "include", "name": "", "description": "First of all.", "findings": [], "including": reserve, "included": check }])
    );
    assert_eq!(listed(&check).as_array().unwrap().len(), 3);
    let goals = asked("uml_use_case_list", json!({})).unwrap()["use_cases"].clone();
    let of = |goal: &Value| goals.as_array().unwrap().iter().find(|g| g["id"] == *goal).unwrap()["includes"].clone();
    assert_eq!([of(&reserve), of(&find)], [json!([{ "id": check, "name": "Check availability", "include": checks }]), json!([])]);
    asked("uml_relationship_reconnect", json!({ "relationship": checks, "end": "source", "class": renew, "other": find })).unwrap();
    assert_eq!(listed(&reserve), json!([]));
    let of_renew = listed(&renew);
    let moved = of_renew.as_array().unwrap().iter().find(|i| i["id"] == checks).expect("at the use case it moved to");
    assert_eq!([&moved["including"], &moved["included"], &moved["description"]], [&renew, &find, &json!("First of all.")]);
    let read_only = archforge_mcp::Catalog::new(&all, false).read_only(true);
    assert_eq!(call(&read_only, "uml_include_add", include(&reserve, &renew))["error"]["code"], json!(archforge_mcp::READ_ONLY));
    asked("element_remove", json!({ "ids": [checks] })).unwrap();
    assert_eq!(listed(&find).as_array().unwrap().len(), 1, "only what Check availability includes is left");
}

fn uuid(text: &str) -> archforge_mof::Uuid {
    archforge_mof::Uuid::parse(text).unwrap()
}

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
    let extra = agent.0.borrow_mut().execute("uml.package.add", &json!({ "name": "Extra" })).unwrap().value["id"].clone();
    let before = agent.0.borrow().token();
    let fresh = json!({ "receiving_package": extra, "merged_package": shared, "expected_revision": { "history": before.history, "revision": before.revision } });
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "uml_package_merge_add", "arguments": fresh } });
    let refused = archforge_mcp::handle(line.to_string().as_bytes(), &agent, &read_only).unwrap();
    assert_eq!(refused["error"]["code"], json!(archforge_mcp::READ_ONLY), "{refused}");
    assert_eq!(agent.0.borrow().token(), before, "refused before it runs: no merge made");
}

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

fn method_infos() -> Vec<Value> {
    archforge_notations::NOTATIONS.methods().map(|(_, m)| serde_json::to_value(m.info().unwrap()).unwrap()).collect()
}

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
