use std::cell::RefCell;

use super::*;

/// A stand-in for the application: records each call and answers from `answer`.
struct Fake {
    calls: RefCell<Vec<(String, Value)>>,
    answer: Result<Value, CallError>,
}

impl Fake {
    fn ok() -> Fake {
        Fake { calls: RefCell::new(Vec::new()), answer: Ok(json!({ "done": true })) }
    }
}

impl Backend for Fake {
    fn call(&self, method: &str, params: Value) -> Result<Value, CallError> {
        self.calls.borrow_mut().push((method.to_string(), params));
        self.answer.clone()
    }
}

fn ask(backend: &dyn Backend, message: Value) -> Value {
    handle(message.to_string().as_bytes(), backend, &Catalog::default()).unwrap()
}

#[test]
fn initialize_answers_the_clients_version_when_spoken_and_the_newest_otherwise() {
    let fake = Fake::ok();
    let r = ask(&fake, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }));
    assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(r["result"]["capabilities"], json!({ "tools": { "listChanged": false }, "resources": { "subscribe": false, "listChanged": false } }));
    let r = ask(&fake, json!({ "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": { "protocolVersion": "1999-01-01" } }));
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    // The instructions name the primitive types an agent may make, beside the built-in ones (AR-124).
    let said = r["result"]["instructions"].as_str().unwrap_or_default();
    assert!(said.contains("primitive types, beside the built-in Integer") && said.contains("uml_primitive_type_add"), "{said}");
    // And the association classes it may draw between two classes (AR-125).
    assert!(said.contains("association classes, an association between two classes") && said.contains("uml_association_class_add"), "{said}");
    // And the modifiers of attributes and association ends, with the commands that set them (AR-126).
    assert!(
        said.contains("property modifiers on attributes and association ends")
            && said.contains("subsets or redefines")
            && said.contains("the association end's command set")
            && said.contains("a field left out keeping its value and clearing said explicitly"),
        "{said}"
    );
    assert_eq!(ask(&fake, json!({ "jsonrpc": "2.0", "id": "p", "method": "ping" }))["result"], json!({}));
    // A notification is never answered.
    assert!(handle(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, &fake, &Catalog::default()).is_none());
    assert_eq!(ask(&fake, json!({ "jsonrpc": "2.0", "id": 3, "method": "prompts/list" }))["error"]["code"], -32601);
}

/// A stand-in that answers as Archforge does with a project open: a schema `s1` with a table `t1`,
/// skills in effect on either; anything else unknown.
struct Model {
    open: bool,
    calls: RefCell<Vec<(String, Value)>>,
    /// Edits the user makes while reads go on: each project read after the first takes one, until
    /// none are left.
    edits: std::cell::Cell<u32>,
    revision: std::cell::Cell<u64>,
}

impl Model {
    fn open() -> Model {
        Model { open: true, calls: RefCell::new(Vec::new()), edits: 0.into(), revision: 7.into() }
    }
}

impl Backend for Model {
    /// Answers the reads the tests make from a fixed small model, recording every call.
    fn call(&self, method: &str, params: Value) -> Result<Value, CallError> {
        self.calls.borrow_mut().push((method.to_string(), params.clone()));
        let refused = |why: &str| Err(CallError::Refused(why.to_string()));
        if method == "document.inspect" {
            let inspected = self.calls.borrow().iter().filter(|(m, _)| m == "document.inspect").count();
            if inspected > 1 && self.edits.get() > 0 {
                self.edits.set(self.edits.get() - 1);
                self.revision.set(self.revision.get() + 1);
            }
            return Ok(if self.open {
                json!({ "open": true, "revision": self.revision.get(), "project": { "name": "Shop" } })
            } else {
                json!({ "open": false })
            });
        }
        let p = &params["params"];
        let answer = match params["command"].as_str().unwrap_or_default() {
            "er.schema.get" if p["schema"] == "s1" => {
                json!({ "id": "s1", "name": "shop", "entities": [{ "id": "t1", "attributes": [{ "name": "id" }] }] })
            }
            "er.entity.get" if p["entity"] == "t1" => json!({ "id": "t1", "name": "customer", "attributes": [{ "name": "id" }] }),
            "uml.class.get" if p["class"] == "c1" => json!({ "id": "c1", "kind": "class", "name": "Order", "attributes": [
                { "id": "a2", "name": "total", "default": "0", "derived": true, "read_only": false, "ordered": false, "unique": true, "subsets": [], "redefines": [] }
            ] }),
            "uml.class.get" if p["class"] == "i1" => json!({ "id": "i1", "kind": "interface", "name": "Payable" }),
            "uml.class.get" if p["class"] == "e1" => {
                json!({ "id": "e1", "kind": "enumeration", "name": "OrderStatus", "literals": [{ "id": "l1", "name": "Placed" }] })
            }
            "uml.class.get" if p["class"] == "p1" => {
                json!({ "id": "p1", "kind": "primitive_type", "name": "Sku", "attributes": [], "operations": [], "built_in": false })
            }
            "uml.class.get" if p["class"] == "r1" => {
                json!({ "id": "r1", "kind": "association_class", "name": "Review", "attributes": [], "operations": [], "ends": [{ "id": "e0" }, { "id": "e1" }] })
            }
            "uml.class.get" if p["class"] == "d1" => {
                json!({ "id": "d1", "kind": "data_type", "name": "Money", "attributes": [{ "id": "a1", "name": "amount" }], "operations": [] })
            }
            "skill.list" => json!({ "skills": [{ "id": "k1", "name": "DDL" }] }),
            "skill.effective" if p["element"] == "s1" || p["element"] == "t1" => {
                json!({ "skills": [{ "id": "k1", "name": "DDL", "origin": null, "overridden_by": null, "trigger": p["trigger"] }] })
            }
            "skill.effective" => return refused("there is no element x"),
            _ => return refused("unknown"),
        };
        Ok(json!({ "result": answer }))
    }
}

fn read(backend: &dyn Backend, uri: &str) -> Value {
    ask(backend, json!({ "jsonrpc": "2.0", "id": 9, "method": "resources/read", "params": { "uri": uri } }))
}

/// The text of a read's one content, as JSON.
fn content(r: &Value) -> Value {
    assert_eq!(r["result"]["contents"][0]["mimeType"], "application/json", "{r}");
    serde_json::from_str(r["result"]["contents"][0]["text"].as_str().unwrap()).unwrap()
}

/// The project, the skills and elements read as resources with the revision; what cannot be read is said.
#[test]
fn the_model_and_its_skills_read_as_resources_with_the_revision_and_say_what_they_cannot_read() {
    let model = Model::open();
    let listed = ask(&model, json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/list" }));
    let uris: Vec<&str> = listed["result"]["resources"].as_array().unwrap().iter().map(|r| r["uri"].as_str().unwrap()).collect();
    assert_eq!(uris, ["archforge://project", "archforge://skills"]);
    let templates = ask(&model, json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/templates/list" }));
    assert_eq!(templates["result"]["resourceTemplates"].as_array().unwrap().len(), 3);
    assert_eq!(content(&read(&model, "archforge://project"))["revision"], 7);
    assert_eq!(content(&read(&model, "archforge://skills"))["skills"][0]["name"], "DDL");
    // A schema reads with its tables; a table alone.
    let schema = content(&read(&model, "archforge://element/s1"));
    assert_eq!((schema["kind"].as_str(), schema["revision"].as_i64()), (Some("schema"), Some(7)));
    assert_eq!(schema["schema"]["entities"][0]["attributes"][0]["name"], "id");
    assert_eq!(content(&read(&model, "archforge://element/t1"))["kind"], "table");
    // A class and an interface, which the class read gives both, each as what it is.
    let class = content(&read(&model, "archforge://element/c1"));
    assert_eq!(class["kind"], "class");
    // Its attributes with their modifiers, as the class read gives them (AR-126).
    let total = &class["class"]["attributes"][0];
    assert_eq!((total["default"].as_str(), total["derived"].as_bool(), total["unique"].as_bool()), (Some("0"), Some(true), Some(true)));
    let templates = ask(&model, json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/templates/list" }));
    assert!(templates["result"]["resourceTemplates"][0]["description"].as_str().unwrap().contains("modifiers (default, derived, read_only"));
    let interface = content(&read(&model, "archforge://element/i1"));
    assert_eq!((interface["kind"].as_str(), interface["interface"]["name"].as_str()), (Some("interface"), Some("Payable")));
    // An enumeration, which the class read gives too, as what it is, with its literals.
    let enumeration = content(&read(&model, "archforge://element/e1"));
    assert_eq!((enumeration["kind"].as_str(), enumeration["enumeration"]["literals"][0]["name"].as_str()), (Some("enumeration"), Some("Placed")));
    // A data type, which the class read gives too, as what it is, with its attributes.
    let data_type = content(&read(&model, "archforge://element/d1"));
    assert_eq!((data_type["kind"].as_str(), data_type["data_type"]["attributes"][0]["name"].as_str()), (Some("data_type"), Some("amount")));
    // A primitive type, which the class read gives too, as what it is, saying it is the model's own.
    let primitive = content(&read(&model, "archforge://element/p1"));
    assert_eq!((primitive["kind"].as_str(), primitive["primitive_type"]["built_in"].as_bool()), (Some("primitive_type"), Some(false)));
    // An association class, which the class read gives too, as what it is, with its ends (AR-125).
    let review = content(&read(&model, "archforge://element/r1"));
    assert_eq!((review["kind"].as_str(), review["association_class"]["ends"].as_array().map(Vec::len)), (Some("association_class"), Some(2)));
    // The skills in effect, for every trigger or for one, as skill.effective gives them.
    let effective = content(&read(&model, "archforge://skills/effective/t1/export"));
    assert_eq!((effective["trigger"].as_str(), effective["skills"][0]["name"].as_str()), (Some("export"), Some("DDL")));
    assert_eq!(content(&read(&model, "archforge://skills/effective/s1"))["trigger"], Value::Null);
    // Every read only reads: inspections and queries, never a command that changes the model.
    for (method, params) in model.calls.borrow().iter() {
        let command = params["command"].as_str().unwrap_or_default();
        assert!(
            method == "document.inspect" || command.ends_with(".get") || command.ends_with(".list") || command == "skill.effective",
            "{method} {params}"
        );
    }
    // What it cannot read is said, with what it can.
    let unknown = read(&model, "archforge://element/zz");
    assert_eq!(unknown["error"]["code"], -32002, "{unknown}");
    assert!(unknown["error"]["message"].as_str().unwrap().contains("packages and other elements"), "{unknown}");
    let bad = read(&model, "archforge://skills/effective/t1/everything");
    assert!(bad["error"]["message"].as_str().unwrap().contains("modelling, drawing, naming, export"), "{bad}");
    let other = read(&model, "file:///etc/passwd");
    assert!(other["error"]["message"].as_str().unwrap().contains("archforge://project"), "{other}");
    assert_eq!(read(&model, "archforge://skills/effective/x")["error"]["code"], -32002);
    assert_eq!(ask(&model, json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/read", "params": {} }))["error"]["code"], -32602);
    // With no project open, nothing reads.
    let closed = Model { open: false, ..Model::open() };
    assert!(read(&closed, "archforge://skills")["error"]["message"].as_str().unwrap().contains("no project is open"));
}

#[test]
fn a_read_that_straddles_an_edit_is_made_again_and_one_that_never_settles_is_refused() {
    // One edit lands while the table is read: the read is made again, at the revision after it.
    let model = Model::open();
    model.edits.set(1);
    let table = content(&read(&model, "archforge://element/t1"));
    assert_eq!(table["revision"], 8, "the content carries the revision it was read at");
    assert_eq!(model.calls.borrow().iter().filter(|(m, _)| m == "document.inspect").count(), 4);
    // Edits that never stop: the read is refused rather than labelled with a revision it was not
    // read at.
    let busy = Model::open();
    busy.edits.set(u32::MAX);
    let refused = read(&busy, "archforge://skills");
    assert_eq!(refused["error"]["code"], -32003, "{refused}");
    assert!(refused["error"]["message"].as_str().unwrap().contains("read it again"), "{refused}");
}

#[test]
fn only_the_reads_say_they_are_read_only() {
    let list = tool_list();
    let tools = list["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 9);
    for t in tools {
        let read_only = t["annotations"]["readOnlyHint"].as_bool().unwrap();
        let name = t["name"].as_str().unwrap();
        assert_eq!(read_only, ["list_commands", "describe_command", "inspect_document"].contains(&name), "{name}");
        assert_eq!(
            t["annotations"]["destructiveHint"].as_bool().unwrap(),
            !read_only && name != "save_project",
            "{name}: every change can remove something, undo and redo included; a save only adds a version"
        );
        assert_eq!(t["inputSchema"]["additionalProperties"], false, "{name}");
    }
}

/// The text of `r`, after checking that it is a tool's refusal of an argument: an error result
/// naming the tool, the argument `key` and the kind of refusal (a word such as "unknown"), without
/// fixing craft-mcp-server's wording. The key is looked for beside the tool's name, never within it.
fn refused(r: &Value, tool: &str, key: &str, kind: &str) -> String {
    assert_eq!(r["result"]["isError"], true, "{r}");
    let text = r["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
    assert!(text.contains(tool) && text.replace(tool, "").contains(key) && text.contains(kind), "{tool}, {key}, {kind} in {text}");
    text
}

#[test]
fn a_tool_calls_its_method_and_refuses_unknown_arguments() {
    let fake = Fake::ok();
    let call = |name: &str, args: Value| {
        ask(&fake, json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": name, "arguments": args } }))
    };
    let r = call("execute_command", json!({ "command": "er.entity.add", "params": { "name": "A" } }));
    assert_eq!(r["result"]["isError"], false);
    assert_eq!(fake.calls.borrow()[0], ("engine.execute".into(), json!({ "command": "er.entity.add", "params": { "name": "A" } })));
    call("call_app", json!({ "method": "ui.inspect" }));
    assert_eq!(fake.calls.borrow()[1], ("ui.inspect".into(), json!({})));
    // An unknown argument's refusal names the ones the tool takes (CS-3).
    let text = refused(&call("execute_command", json!({ "command": "x", "cmd": "x" })), "execute_command", "cmd", "unknown");
    assert!(text.contains("params"), "{text}");
    refused(&call("describe_command", json!({})), "describe_command", "command", "missing");
    // A fixed tool's arguments are checked by type too.
    refused(&call("execute_command", json!({ "command": "x", "params": "no" })), "execute_command", "params", "type");
    assert_eq!(fake.calls.borrow().len(), 2, "refused calls reach nothing");
    let r = call("format_disk", json!({}));
    assert_eq!(r["error"]["code"], -32602);
    // An application that is not running: the agent reads why.
    let down = Fake { calls: RefCell::new(Vec::new()), answer: Err(CallError::Unreachable("no Archforge on port 47000".into())) };
    let r = ask(&down, json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": { "name": "inspect_document" } }));
    assert!(r["result"]["isError"].as_bool().unwrap() && r["result"]["content"][0]["text"].as_str().unwrap().contains("not reachable"));
}

#[test]
fn a_line_too_long_is_answered_and_the_next_one_still_served() {
    let fake = Fake::ok();
    let mut input = vec![b'x'; MAX_LINE + 5];
    input.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n");
    let mut out = Vec::new();
    serve(&mut std::io::BufReader::new(&input[..]), &mut out, &fake, &Catalog::default()).unwrap();
    let replies: Vec<Value> = out.split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| serde_json::from_slice(l).unwrap()).collect();
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert_eq!(replies[1]["result"], json!({}));
}

#[test]
fn hostile_messages_never_crash_the_server() {
    let fake = Fake::ok();
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let shapes = [
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"batch","arguments":{"steps":"no"}}}"#,
        r#"{"jsonrpc":"2.0","id":{},"method":"tools/call","params":[]}"#,
        r#"{"jsonrpc":"2.0","id":null,"method":7}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"call_app","arguments":{"method":{"x":1}}}}"#,
        r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
        r#"{"id":1e400,"method":"initialize","params":{"protocolVersion":null}}"#,
        "\u{0}\u{1}\u{2}",
    ];
    let mut input = Vec::new();
    for _ in 0..400 {
        match next() % 3 {
            0 => input.extend((0..(next() % 200)).map(|_| (next() % 256) as u8).filter(|b| *b != b'\n')),
            1 => input.extend_from_slice(shapes[(next() % shapes.len() as u64) as usize].as_bytes()),
            _ => {
                let depth = (next() % 4000) as usize;
                input.extend(std::iter::repeat_n(b'{', depth));
            }
        }
        input.push(b'\n');
    }
    let mut out = Vec::new();
    serve(&mut std::io::BufReader::new(&input[..]), &mut out, &fake, &Catalog::default()).unwrap();
    assert!(!out.is_empty());
}

/// Two commands as the engine describes them: one that changes the model, one that reads it.
fn infos() -> Vec<Value> {
    vec![
        json!({ "id": "er.entity.add", "label": "Add entity", "journal": true, "params": [
            { "key": "schema", "kind": "string", "default": null, "range": null, "choices": [], "meaning": "the schema's id" },
            { "key": "name", "kind": "string", "default": "", "range": null, "choices": [], "meaning": "its name" },
            { "key": "width", "kind": "integer", "default": 240, "range": [40.0, 4000.0], "choices": [], "meaning": "its width" },
            { "key": "kind", "kind": "string", "default": "table", "range": null, "choices": ["table", "view"], "meaning": "what it is" },
            { "key": "unique", "kind": "bool", "default": false, "range": null, "choices": [], "meaning": "a flag" },
        ] }),
        json!({ "id": "er.foreign-key.list", "label": "List foreign keys", "journal": false, "params": [] }),
        json!({ "id": "view.select", "label": "Select", "journal": true, "undoable": false, "params": [] }),
        json!({ "id": "edit.undo", "label": "Undo", "journal": true, "params": [] }),
        // Would shadow a general tool, and has a kind this does not know: both left out.
        json!({ "id": "inspect.document", "label": "Shadow", "journal": false, "params": [] }),
        json!({ "id": "er.odd", "label": "Odd", "journal": true, "params": [{ "key": "x", "kind": "colour", "default": null, "range": null, "choices": [], "meaning": "?" }] }),
    ]
}

#[test]
fn every_command_becomes_a_tool_with_a_schema_from_its_documentation() {
    let catalog = Catalog::new(&infos(), false);
    let list = catalog.list();
    let tools = list["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 12, "the general nine, two commands and view.select");
    assert_eq!(tools.iter().filter(|t| t["name"] == "inspect_document").count(), 1, "never shadowed");
    let add = tools.iter().find(|t| t["name"] == "er_entity_add").unwrap();
    assert_eq!(add["inputSchema"]["required"], json!(["schema"]));
    assert_eq!(
        add["inputSchema"]["properties"]["width"],
        json!({ "type": "integer", "description": "its width", "default": 240, "minimum": 40.0, "maximum": 4000.0 })
    );
    assert_eq!(add["inputSchema"]["properties"]["kind"]["enum"], json!(["table", "view"]));
    assert_eq!(add["inputSchema"]["properties"]["unique"]["type"], "boolean");
    assert_eq!((add["annotations"]["readOnlyHint"].clone(), add["annotations"]["destructiveHint"].clone()), (json!(false), json!(true)));
    assert_eq!(add["inputSchema"]["properties"]["coalesce"]["type"], "string", "the engine's own key on undoable commands");
    let list_fk = tools.iter().find(|t| t["name"] == "er_foreign_key_list").unwrap();
    assert_eq!(list_fk["annotations"]["readOnlyHint"], true);
    assert!(list_fk["inputSchema"]["properties"].get("coalesce").is_none());
    // A change of the view alone: neither read-only nor destructive, and said so.
    let select = tools.iter().find(|t| t["name"] == "view_select").unwrap();
    assert_eq!((select["annotations"]["readOnlyHint"].clone(), select["annotations"]["destructiveHint"].clone()), (json!(false), json!(false)));
    assert!(select["description"].as_str().unwrap().contains("not recorded for undo"));
}

#[test]
fn a_command_tool_runs_its_command_and_refuses_what_it_does_not_take() {
    let fake = Fake::ok();
    let catalog = Catalog::new(&infos(), false);
    let call = |name: &str, args: Value| {
        handle(
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string().as_bytes(),
            &fake,
            &catalog,
        )
        .unwrap()
    };
    let r = call("er_entity_add", json!({ "schema": "s1", "name": "Invoice" }));
    assert_eq!(r["result"]["isError"], false);
    assert_eq!(
        fake.calls.borrow()[0],
        ("engine.execute".into(), json!({ "command": "er.entity.add", "params": { "schema": "s1", "name": "Invoice" } }))
    );
    // Each refusal is a tool result that names the tool, the argument and what is wrong with it.
    for (args, key, kind) in [
        (json!({ "schema": "s", "colour": "red" }), "colour", "unknown"),
        (json!({ "name": "x" }), "schema", "missing"),
        (json!({ "schema": "s", "width": "wide" }), "width", "type"),
        (json!({ "schema": "s", "kind": "chair" }), "kind", "one of"),
        // A required key set to null counts as missing, as the engine counts it.
        (json!({ "schema": null }), "schema", "missing"),
        // A float with a fraction, or past 2^53, is no integer, as the engine reads it.
        (json!({ "schema": "s", "width": 300.5 }), "width", "type"),
        (json!({ "schema": "s", "width": 1e20 }), "width", "type"),
    ] {
        let text = refused(&call("er_entity_add", args), "er_entity_add", key, kind);
        if kind == "unknown" {
            for taken in ["coalesce", "kind", "name", "schema", "unique", "width"] {
                assert!(text.contains(taken), "{taken} in {text}");
            }
        }
    }
    assert_eq!(fake.calls.borrow().len(), 1, "refused calls reach nothing");
    // An integer written as a float without a fraction passes, as the engine takes it, and goes on
    // as given.
    assert_eq!(call("er_entity_add", json!({ "schema": "s", "width": 300.0 }))["result"]["isError"], false);
    assert_eq!(fake.calls.borrow()[1].1["params"]["width"], json!(300.0));
    assert_eq!(call("er_entity_fly", json!({}))["error"]["code"], -32602);
}

/// The smallest value a command's parameter documentation allows: its first choice, the low end of
/// its range as documented, or the plainest value of its kind.
fn minimal(param: &Value) -> Value {
    if let Some(first) = param["choices"].as_array().and_then(|c| c.first()) {
        return first.clone();
    }
    match param["kind"].as_str() {
        Some("integer" | "number") => param["range"][0].as_f64().map_or(json!(0), |lo| json!(lo)),
        Some("bool") => json!(false),
        Some("array") => json!([]),
        Some("object") => json!({}),
        _ => json!(""),
    }
}

/// A call built from each command's own documentation, as small as it allows, passes the argument
/// check: the schema is never stricter than the engine.
#[test]
fn a_minimal_call_from_each_commands_documentation_passes_the_check() {
    let mut all = infos();
    // A required integer whose range starts at a float, and an optional key left out.
    all.push(json!({ "id": "er.entity.resize", "label": "Resize", "journal": true, "params": [
        { "key": "width", "kind": "integer", "default": null, "range": [40.0, 4000.0], "choices": [], "meaning": "its width" },
        { "key": "note", "kind": "string", "optional": true, "default": null, "range": null, "choices": [], "meaning": "a note" },
    ] }));
    let catalog = Catalog::new(&all, false);
    let fake = Fake::ok();
    let mut checked = 0;
    for info in &all {
        let name = tool_name(info["id"].as_str().unwrap());
        if !catalog.commands.iter().any(|c| c.name == name) {
            continue;
        }
        // The keys the engine needs: those without a default that are not optional.
        let args: serde_json::Map<String, Value> = info["params"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["default"].is_null() && p["optional"] != true)
            .map(|p| (p["key"].as_str().unwrap().to_string(), minimal(p)))
            .collect();
        let r = handle(tool_call(&name, Value::Object(args)).as_slice(), &fake, &catalog).unwrap();
        assert_eq!(r["result"]["isError"], false, "{name}: {r}");
        checked += 1;
    }
    assert_eq!(checked, 4, "er.entity.add, er.foreign-key.list, view.select and er.entity.resize");
}

#[test]
fn the_compact_listing_offers_a_search_and_the_tools_still_answer() {
    let fake = Fake::ok();
    let catalog = Catalog::new(&infos(), true);
    let list = catalog.list();
    let names: Vec<&str> = list["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"search_tools") && !names.contains(&"er_entity_add"));
    let found = handle(
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "search_tools", "arguments": { "query": "add entity" } } })
            .to_string()
            .as_bytes(),
        &fake,
        &catalog,
    )
    .unwrap();
    let text: Value = serde_json::from_str(found["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text["commands"][0]["command"], "er.entity.add");
    assert_eq!(text["commands"][0]["annotations"]["destructiveHint"], true);
    assert_eq!(text["more"], 0);
    // What search finds runs through a listed tool.
    let r = handle(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "execute_command", "arguments": { "command": "er.entity.add", "params": { "schema": "s" } } } }).to_string().as_bytes(), &fake, &catalog).unwrap();
    assert_eq!(r["result"]["isError"], false);
    let huge = handle(
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "search_tools", "arguments": { "query": "a ".repeat(40) } } })
            .to_string()
            .as_bytes(),
        &fake,
        &catalog,
    )
    .unwrap();
    assert!(huge["result"]["content"][0]["text"].as_str().unwrap().contains("at most"));
    let init = handle(br#"{"jsonrpc":"2.0","id":5,"method":"initialize","params":{}}"#, &fake, &catalog).unwrap();
    let said = init["result"]["instructions"].as_str().unwrap();
    assert!(
        said.contains("search_tools")
            && said.contains("uml.primitive-type.add")
            && said.contains("primitive types, beside the built-in")
            && said.contains("uml.association-class.add")
            && said.contains("property modifiers on attributes and association ends"),
        "{said}"
    );
    let r = handle(
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "er_entity_add", "arguments": { "schema": "s" } } })
            .to_string()
            .as_bytes(),
        &fake,
        &catalog,
    )
    .unwrap();
    assert_eq!(r["result"]["isError"], false);
}

/// A stand-in that answers each method from a script, in turn.
struct Script(RefCell<Vec<(&'static str, Value, Result<Value, CallError>)>>);

impl Backend for Script {
    fn call(&self, method: &str, params: Value) -> Result<Value, CallError> {
        let mut next = self.0.borrow_mut();
        assert!(!next.is_empty(), "unexpected {method}");
        let (want, want_params, answer) = next.remove(0);
        assert_eq!((method, params), (want, want_params));
        answer
    }
}

fn save(script: &Script) -> Value {
    let r =
        ask(script, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "save_project", "arguments": {} } }))["result"]
            .clone();
    assert!(script.0.borrow().is_empty(), "every scripted call made");
    r
}

#[test]
fn save_project_follows_its_save_by_the_ticket_until_it_is_done() {
    let begun = || ("app.save", json!({}), Ok(json!({ "saving": true, "ticket": 7, "project": "Shop" })));
    let saved = |answer| ("app.saved", json!({ "ticket": 7 }), answer);
    let script = Script(RefCell::new(vec![
        begun(),
        saved(Ok(json!({ "saving": true }))),
        saved(Ok(json!({ "saving": false, "saved": true, "revision": 42 }))),
    ]));
    let r = save(&script);
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(
        serde_json::from_str::<Value>(r["content"][0]["text"].as_str().unwrap()).unwrap(),
        json!({ "saved": true, "project": "Shop", "revision": 42 })
    );
    // A save that fails says why.
    let script = Script(RefCell::new(vec![begun(), saved(Err(CallError::Refused("the save failed: the disk is full".into())))]));
    let r = save(&script);
    assert!(r["isError"].as_bool().unwrap() && r["content"][0]["text"].as_str().unwrap().contains("the disk is full"), "{r}");
    // Archforge gone while the save runs: started, outcome unknown.
    let script = Script(RefCell::new(vec![begun(), saved(Err(CallError::Unreachable("connection refused".into())))]));
    let text = save(&script)["content"][0]["text"].as_str().unwrap().to_string();
    assert!(text.contains("was started") && text.contains("unknown"), "{text}");
    // Nothing to save: answered at once.
    let script = Script(RefCell::new(vec![("app.save", json!({}), Ok(json!({ "saving": false, "saved": true, "unsaved": false })))]));
    assert_eq!(serde_json::from_str::<Value>(save(&script)["content"][0]["text"].as_str().unwrap()).unwrap()["saved"], true);
}

/// The description given to the tool is the one the save is asked with.
#[test]
fn save_project_carries_a_description() {
    let call =
        |arguments: Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "save_project", "arguments": arguments } });
    let described = json!({ "description": "Renamed Customer" });
    let script = Script(RefCell::new(vec![("app.save", described.clone(), Ok(json!({ "saving": false, "saved": true, "unsaved": false })))]));
    assert_eq!(ask(&script, call(described))["result"]["isError"], false);
    assert!(script.0.borrow().is_empty(), "the save was asked with the description");
}

/// A tools/call message.
fn tool_call(name: &str, args: Value) -> Vec<u8> {
    json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string().into_bytes()
}

#[test]
fn a_read_only_session_lists_only_the_reads_and_refuses_every_other_tool_by_name() {
    for compact in [false, true] {
        let full = Catalog::new(&infos(), compact);
        let catalog = Catalog::new(&infos(), compact).read_only(true);
        assert!(catalog.is_read_only() && !full.is_read_only());
        let list = catalog.list();
        let listed: Vec<&Value> = list["tools"].as_array().unwrap().iter().collect();
        assert!(!listed.is_empty());
        for t in &listed {
            assert_eq!(t["annotations"]["readOnlyHint"], true, "compact {compact}: {t}");
        }
        // The listing is the full one less every tool that does not only read; compact, the reads
        // stay listed, since a client calls only what it was offered, and search_tools joins them.
        let all = Catalog::new(&infos(), false).list();
        let mut reads: Vec<&str> = all["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["annotations"]["readOnlyHint"] == true)
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        if compact {
            reads.push("search_tools");
        }
        let mut names: Vec<&str> = listed.iter().map(|t| t["name"].as_str().unwrap()).collect();
        reads.sort();
        names.sort();
        assert_eq!(names, reads, "compact {compact}");
        assert!(names.contains(&"inspect_document") && !names.contains(&"execute_command") && !names.contains(&"call_app"));
        assert!(names.contains(&"er_foreign_key_list") && !names.contains(&"er_entity_add") && !names.contains(&"view_select"));
        // Every tool the full server would run that does not only read is refused with the typed
        // error, naming it, before anything reaches the application; listed or not (compact).
        let mut known: Vec<String> = TOOLS.iter().map(|t| t.name.to_string()).collect();
        known.extend(full.commands.iter().map(|c| c.name.clone()));
        let fake = Fake::ok();
        let mut refused = 0;
        for name in &known {
            let entry = full.entries().find(|e| e.name() == name).unwrap();
            let r = handle(&tool_call(name, json!({})), &fake, &catalog).unwrap();
            if entry.read_only() {
                assert!(r.get("error").is_none_or(|e| e["code"] != READ_ONLY), "compact {compact}: {name} reads: {r}");
                continue;
            }
            refused += 1;
            assert_eq!(r["error"]["code"], READ_ONLY, "compact {compact}: {name}: {r}");
            assert_eq!(r["error"]["data"], json!({ "tool": name, "readOnly": true }));
            let message = r["error"]["message"].as_str().unwrap();
            assert!(message.contains(name.as_str()) && message.contains("read-only"), "{message}");
        }
        assert!(refused >= 6, "compact {compact}: execute_command, batch, undo, redo, save_project, call_app and the command tools");
        assert!(
            fake.calls.borrow().iter().all(|(m, p)| m == "engine.commands"
                || m == "engine.describe"
                || m == "document.inspect"
                || (m == "engine.execute" && p["command"] == "er.foreign-key.list")),
            "only reads reached the application: {:?}",
            fake.calls.borrow()
        );
        // Refused even with arguments that would be right, and whatever call_app is asked to send.
        let r = handle(&tool_call("call_app", json!({ "method": "document.inspect" })), &fake, &catalog).unwrap();
        assert_eq!(r["error"]["code"], READ_ONLY);
        let r = handle(&tool_call("er_entity_add", json!({ "schema": "s1" })), &fake, &catalog).unwrap();
        assert_eq!(r["error"]["code"], READ_ONLY);
        // An unknown tool is still unknown, not read-only.
        assert_eq!(handle(&tool_call("format_disk", json!({})), &fake, &catalog).unwrap()["error"]["code"], -32602);
    }
}

#[test]
fn a_read_only_search_finds_only_reads_and_runs_them_by_their_tool() {
    let fake = Fake::ok();
    let catalog = Catalog::new(&infos(), true).read_only(true);
    let found = handle(&tool_call("search_tools", json!({ "query": "e" })), &fake, &catalog).unwrap();
    let text: Value = serde_json::from_str(found["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let commands: Vec<&str> = text["commands"].as_array().unwrap().iter().map(|c| c["command"].as_str().unwrap()).collect();
    assert_eq!(commands, ["er.foreign-key.list"], "{text}");
    assert_eq!(text["commands"][0]["tool"], "er_foreign_key_list");
    assert!(text["run"].as_str().unwrap().contains("tool"), "{text}");
    let r = handle(&tool_call("er_foreign_key_list", json!({})), &fake, &catalog).unwrap();
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(fake.calls.borrow()[0], ("engine.execute".into(), json!({ "command": "er.foreign-key.list", "params": {} })));
    // The instructions say the session is read-only and name only what it offers.
    let init = handle(br#"{"jsonrpc":"2.0","id":5,"method":"initialize","params":{}}"#, &fake, &catalog).unwrap();
    let said = init["result"]["instructions"].as_str().unwrap();
    assert!(said.contains("read-only") && !said.contains("execute_command") && !said.contains("batch"), "{said}");
}

/// Two notation methods that read and one that would change, as the notations' lists give them
/// (`engine::MethodInfo` as JSON).
fn method_infos() -> Vec<Value> {
    let param = |key: &str, kind: &str, optional: bool| json!({ "key": key, "kind": kind, "default": null, "optional": optional, "range": null, "choices": [], "meaning": "m" });
    vec![
        json!({ "id": "sketch.job.request", "label": "Start a job", "params": [param("package", "string", false), param("request", "integer", true)], "journal": false, "undoable": false }),
        json!({ "id": "sketch.job.status", "label": "How a job stands", "params": [param("request", "integer", false)], "journal": false, "undoable": false }),
        json!({ "id": "sketch.job.clear", "label": "Clear a job", "params": [], "journal": true, "undoable": false }),
        // Each named as another tool is: a command's, a general tool's, and an earlier method's.
        json!({ "id": "er.foreign-key.list", "label": "Shadows a command", "params": [], "journal": false, "undoable": false }),
        json!({ "id": "inspect.document", "label": "Shadows a general tool", "params": [], "journal": false, "undoable": false }),
        json!({ "id": "sketch.job.status", "label": "Shadows a method", "params": [], "journal": false, "undoable": false }),
    ]
}

/// Each notation method that reads is a tool calling its method with the arguments as given,
/// listed in every mode and read-only, so a read-only session offers and runs it; its schema refuses
/// what the method does not take; one that would change is left out, and so is one named as
/// another tool is; call_app names them.
#[test]
fn a_notations_methods_are_read_only_tools_that_call_them() {
    for (compact, read_only) in [(false, false), (true, false), (false, true), (true, true)] {
        let catalog = Catalog::new(&infos(), compact).methods(&method_infos()).read_only(read_only);
        let list = catalog.list();
        let tools = list["tools"].as_array().unwrap();
        let tool = |name: &str| tools.iter().find(|t| t["name"] == name).cloned();
        let status = tool("sketch_job_status").unwrap_or_else(|| panic!("listed: compact {compact}, read-only {read_only}"));
        assert_eq!(status["annotations"]["readOnlyHint"], true);
        assert_eq!(status["inputSchema"]["required"], json!(["request"]));
        assert_eq!(tool("sketch_job_request").unwrap()["inputSchema"]["required"], json!(["package"]), "request may be left out");
        assert!(tool("sketch_job_clear").is_none(), "a change is not offered");
        for taken in ["er_foreign_key_list", "inspect_document", "sketch_job_status"] {
            let named: Vec<&Value> = tools.iter().filter(|t| t["name"] == taken).collect();
            assert!(named.len() <= 1 && named.iter().all(|t| !t["description"].as_str().unwrap().starts_with("Shadows")), "{taken}: {named:?}");
        }
        if !read_only {
            let call_app = tool("call_app").unwrap()["description"].as_str().unwrap().to_string();
            assert!(call_app.contains("app.saved") && call_app.contains("sketch.job.request, sketch.job.status."), "{call_app}");
        }
        let fake = Fake::ok();
        let r = handle(&tool_call("sketch_job_status", json!({ "request": 3 })), &fake, &catalog).unwrap();
        assert_eq!(r["result"]["isError"], false, "{r}");
        assert_eq!(fake.calls.borrow().clone(), [("sketch.job.status".to_string(), json!({ "request": 3 }))]);
        let r = handle(&tool_call("sketch_job_status", json!({ "request": 3, "page": 1 })), &fake, &catalog).unwrap();
        assert_eq!(r["result"]["isError"], true, "an argument it does not take: {r}");
        assert_eq!(fake.calls.borrow().len(), 1, "refused before it was sent");
    }
    let plain = Catalog::new(&infos(), false).list();
    let call_app = plain["tools"].as_array().unwrap().iter().find(|t| t["name"] == "call_app").unwrap()["description"].clone();
    assert_eq!(call_app, TOOLS.iter().find(|t| t.method.is_none()).unwrap().description, "no methods, its own words");
}
