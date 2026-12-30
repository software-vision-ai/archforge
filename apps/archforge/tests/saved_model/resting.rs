use super::*;

#[test]
fn no_route_over_several_steps_makes_a_persons_own_type_a_built_in_one() {
    let all = kinds();
    let e = Do(&all.1);
    let types = || e.package("", "Types");
    let first_use = || e.typed("Holder", "n", "Integer");
    let built_in = || find(json!("$Types"), "Integer", "built in");
    let number = |name: &str| ("uml.primitive-type.rename", json!({ "primitive_type": "$built in", "name": name }));
    let own = || e.primitive("$Types", "Integer");
    let ways: [[Edit; 3]; 2] = [
        [e.package_named("$Types", "Sorts"), e.package_named("$Types", "Types"), ("by hand", json!({ "element": "$Types", "name": "Sorts" }))],
        [e.package_to("$Types", "Else"), e.package_to("$Types", ""), ("by hand", json!({ "element": "$Types", "to": e.id("Else") }))],
    ];
    let refused = || Want::Refused("model_rest");
    let mut pairs: Vec<Pair> = Vec::new();
    for [away, back, by_hand] in &ways {
        let (away, back) = (|| away.clone(), || back.clone());
        let used_and_away = || vec![types(), first_use(), built_in(), save(), by_hand.clone(), save()];
        let given_up = || vec![types(), first_use(), save(), undo(), away(), save()];
        pairs.extend([
            (
                "the package gets another name / its Integer another",
                used_and_away(),
                [vec![e.package_named("$Types", "Kind")], vec![number("Number")]],
                refused(),
            ),
            (
                "the package becomes Types / an own Integer",
                [used_and_away(), vec![number("Number"), save()]].concat(),
                [vec![back()], vec![own()]],
                refused(),
            ),
            ("80 Types restored / another Integer in its place", used_and_away(), [vec![restore(1)], vec![number("Legacy"), own()]], refused()),
            (
                "80 Types restored / its Integer removed, another added",
                used_and_away(),
                [vec![restore(1)], vec![e.attribute_set("$n", "type", ""), e.remove("$built in"), own()]],
                refused(),
            ),
            ("80 Types restored / an Integer of the person's own", given_up(), [vec![restore(1)], vec![own()]], refused()),
            ("80 an Integer of the person's own / Types restored", given_up(), [vec![own()], vec![restore(1)]], refused()),
            (
                "a package becomes Types / the same, a first use, and Types no longer",
                vec![types(), away(), save()],
                [vec![back()], vec![back(), e.package("", "Unrelated"), save(), first_use(), save(), by_hand.clone()]],
                refused(),
            ),
            ("Types no longer and again / a first use", vec![types()], [vec![away(), save(), back()], vec![first_use()]], clean()),
        ]);
    }
    hold("rest-routes", &all, &pairs);
}

#[test]
fn a_first_use_merges_with_another_order_in_types() {
    let env = Env::new("rest-order");
    let schema = schema();
    let (mut s, o) = kinds();
    let e = Do(&o);
    make(&mut s, &[e.typed("Holder", "r", "Real"), e.typed("Holder", "b", "Boolean")]);
    let types = s.doc().uuid(archforge_uml::members::types_package(s.doc()).unwrap()).unwrap();
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Order", &first);
    let turned = |st: &mut Store| st.move_item(st.by_uuid(types).unwrap(), package::PACKAGED_ELEMENT, 1, 0).unwrap();
    let turned = by_hand(&project, &schema, "turned", &first, 1 << 40, &[&turned]);
    let mut line = Line::new(&project, &schema, "uses", "main", std::slice::from_ref(&first), 1 << 41);
    line.does(&e.typed("Holder", "n", "Integer"));
    line.save();
    let found = joined(&project, &schema, &Base::One(first.clone()), [&turned, &line.versions[1]], ["turned", "uses"]).unwrap().unwrap();
    let st = found.session.doc();
    let names: Vec<String> = st
        .list(st.by_uuid(types).unwrap(), package::PACKAGED_ELEMENT)
        .unwrap()
        .iter()
        .filter_map(Value::as_ref)
        .map(|t| archforge_core::name_of(st, t))
        .collect();
    assert_eq!(names, ["Boolean", "Real", "Integer"]);
    project.close().unwrap();
}

#[test]
fn an_extension_stays_with_its_stereotype() {
    let refused = || Want::Refused("model_rest");
    let extends =
        |e: &Do, stereotype: &str, metaclasses: &[&str]| ("uml.stereotype.set", json!({ "stereotype": e.id(stereotype), "extends": metaclasses }));
    let to = |e: &Do, stereotype: &str, profile: &str| ("uml.stereotype.set", json!({ "stereotype": e.id(stereotype), "profile": e.id(profile) }));
    let named = |e: &Do, stereotype: &str, name: &str| ("uml.stereotype.set", json!({ "stereotype": e.id(stereotype), "name": name }));
    let all = same_step::unused();
    let e = &Do(&all.1);
    let first = || vec![extends(e, "First", &["Class"])];
    let pairs = vec![
        ("81 a stereotype moved / its first extension", vec![], [vec![to(e, "First", "Signs")], first()], refused()),
        ("81 a stereotype renamed / its first extension", vec![], [vec![named(e, "First", "New")], first()], refused()),
        ("81 a stereotype removed / its first extension", vec![], [vec![e.remove("First")], first()], refused()),
        (
            "81 a stereotype moved and back / its first extension",
            vec![],
            [vec![to(e, "First", "Signs"), save(), to(e, "First", "Marks")], first()],
            clean(),
        ),
        ("81 a stereotype moved / another one's extension", vec![], [vec![to(e, "First", "Signs")], vec![extends(e, "Second", &["Class"])]], clean()),
        (
            "81 a stereotype moved / the first extension undone",
            vec![],
            [vec![to(e, "First", "Signs")], [first(), vec![save(), undo()]].concat()],
            clean(),
        ),
    ];
    hold("rest-first-extension", &all, &pairs);
    let all = crowd();
    let e = &Do(&all.1);
    let more = || vec![extends(e, "Rated", &["Class", "Package"])];
    let pairs = vec![
        (
            "81 a stereotype moved / one more extension",
            vec![],
            [vec![to(e, "Entity", "Other")], vec![extends(e, "Entity", &["Class", "Package"])]],
            refused(),
        ),
        ("81 a stereotype renamed / one more extension", vec![], [vec![named(e, "Rated", "New")], more()], refused()),
        ("81 a stereotype moved / its extension gone", vec![], [vec![to(e, "Entity", "Other")], vec![extends(e, "Entity", &[])]], refused()),
        ("81 a stereotype moved / a property of it", vec![], [vec![to(e, "Entity", "Other")], vec![e.attribute("Entity", "since")]], clean()),
        ("81 a stereotype renamed / one more extension of another", vec![], [vec![named(e, "Entity", "New")], more()], clean()),
        (
            "81 a stereotype renamed / its profile renamed",
            vec![],
            [vec![named(e, "Entity", "New")], vec![("uml.profile.rename", json!({ "profile": e.id("Applied"), "name": "Applies" }))]],
            clean(),
        ),
    ];
    hold("rest-extension", &all, &pairs);
}

#[test]
fn a_template_parameter_named_as_a_built_in_type_rests_on_nothing() {
    let all = kinds();
    let e = Do(&all.1);
    let parameter = |name: &str| ("uml.template-parameter.add", json!({ "classifier": e.id("Holder"), "name": name, "kind": "primitive-type" }));
    let all_five = || archforge_uml::members::BUILT_IN.map(parameter).to_vec();
    let pairs = vec![
        ("parameters named as the built-in types / the class moved", vec![], [all_five(), vec![e.class_to("Holder", "Kinds")]], clean()),
        (
            "the class moved, its package made Types / another parameter",
            all_five(),
            [vec![e.class_to("Holder", "Kinds"), e.package_named("Kinds", "Types")], vec![e.attribute("Holder", "x")]],
            clean(),
        ),
    ];
    hold("rest-parameter", &all, &pairs);
}

#[test]
fn a_project_whose_rests_are_not_as_its_elements_are_is_refused() {
    let env = Env::new("rest-checked");
    let schema = schema();
    let (mut s, o) = workshop();
    let own = run(&mut s, "uml.primitive-type.add", json!({ "package": o["Q"], "name": "Integer" }));
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Checked", &base);
    let whole = project.read_model(&schema).unwrap();
    let hex = |id: &str| format!("x'{}'", id.replace('-', ""));
    let (own, q, r, a) = (hex(&own), hex(&o["Q"]), hex(&o["R"]), hex(&o["A"]));
    let count = |what: &str| -> i64 { working(&project).query_first(format!("SELECT COUNT(*) FROM {what}")).unwrap().unwrap() };
    let kinds = ["uml_primitive_type WHERE BINARY name IN ('Integer', 'String', 'Boolean', 'Real', 'UnlimitedNatural')", "uml_extension"];
    assert_eq!(count("model_rest"), kinds.map(count).iter().sum::<i64>(), "one for each that rests, and none more");
    assert_eq!(kinds.map(count), [2, 1], "the built-in Integer, the one in Q, and an extension");
    let packages = ["uml_package", "uml_model", "uml_profile", "uml_stereotype"].map(count).iter().sum::<i64>();
    assert_eq!(count("model_anchor"), packages, "one for every package and stereotype");
    let wrong = format!("x'{}'", "ab".repeat(16));
    let of = |table: &str, id: &str| format!("(SELECT owner_and_claim FROM {table} WHERE id = {id})");
    let edits: [(&str, String, &str); 8] = [
        ("a type of a built-in name without its rest", format!("DELETE FROM model_rest WHERE part = {own}"), "rests on"),
        ("an extension without its rest", "DELETE FROM model_rest WHERE part IN (SELECT id FROM uml_extension)".into(), "rests on"),
        ("a class with a rest", format!("INSERT INTO model_rest VALUES ({a}, {q}, {})", of("model_anchor", &q)), "which it does not"),
        (
            "a rest on another package",
            format!("UPDATE model_rest SET on_part = {r}, on_digest = {} WHERE part = {own}", of("model_anchor", &r)),
            "does not say so as it is now",
        ),
        ("a digest the package has not", format!("UPDATE model_rest SET on_digest = {wrong} WHERE part = {own}"), "does not say so as it is now"),
        (
            "the digest of a name the package once had, in both rows",
            format!("UPDATE model_rest SET on_digest = {wrong} WHERE part = {own}; UPDATE model_anchor SET owner_and_claim = {wrong} WHERE id = {q}"),
            "does not say so as it is now",
        ),
        (
            "another digest of the anchor alone",
            format!("UPDATE model_anchor SET owner_and_claim = {wrong} WHERE id = {q}"),
            "model_anchor does not hold",
        ),
        ("no anchor", format!("DELETE FROM model_anchor WHERE id = {q}"), "model_anchor does not hold"),
    ];
    for (what, by_hand, says) in edits {
        let mut c = working(&project);
        c.query_drop("SET foreign_key_checks = 0").unwrap();
        by_hand.split("; ").for_each(|one| c.query_drop(one).unwrap());
        project.go_by_what_is_there().unwrap();
        assert!(count("dolt_status") > 0, "{what}: something changed");
        let read = project.read_model(&schema);
        assert!(matches!(&read, Err(archforge_project::Error::Damaged { why, .. }) if why.contains(says)), "{what}: {:?}", read.map(|_| "opened"));
        assert!(project.commit(what).unwrap());
        let version = head_of(&project);
        let read = project.read_model_at(&schema, &version);
        assert!(matches!(&read, Err(archforge_project::Error::Damaged { why, .. }) if why.contains(says)), "{what}: {:?}", read.map(|_| "opened"));
        project.write_model(&schema, &base).unwrap();
        assert!(sorted(&project.read_model(&schema).unwrap()) == sorted(&whole), "{what}: written again it opens");
        assert!(project.commit("Mended").unwrap());
    }
    let lonely = hex(&o["P"]);
    working(&project).query_drop(format!("UPDATE model_anchor SET owner_and_claim = {wrong} WHERE id = {lonely}")).unwrap();
    project.go_by_what_is_there().unwrap();
    project.read_model(&schema).unwrap();
    project.write_model(&schema, &base).unwrap();
    assert!(!project.has_unsaved().unwrap());

    let mut broken = base.clone();
    let at = |name: &str| schema.tables().iter().position(|t| t.name == name).unwrap();
    let ends = at("uml_extension_end");
    let column = schema.tables()[ends].columns.iter().position(|c| c.prop == Some(archforge_uml::extension_end::TYPE)).unwrap();
    broken.tables[ends][0][column] = rows::Cell::Id(Uuid::parse(&o["A"]).unwrap());
    let classes = at("uml_class");
    broken.tables[classes].pop();
    let before = (state_of(&project, "main"), project.read_model(&schema).unwrap());
    let written = project.write_model(&schema, &broken);
    assert!(matches!(&written, Err(archforge_project::Error::Damaged { .. })), "{written:?}");
    let mut broken = base.clone();
    broken.tables[ends][0][column] = rows::Cell::Id(Uuid::parse(&o["A"]).unwrap());
    let written = project.write_model(&schema, &broken);
    assert!(matches!(&written, Err(archforge_project::Error::Damaged { why, .. }) if why.contains("rests on")), "{written:?}");
    assert!((state_of(&project, "main"), project.read_model(&schema).unwrap()) == before, "the refused write changed something");
    project.close().unwrap();
}
