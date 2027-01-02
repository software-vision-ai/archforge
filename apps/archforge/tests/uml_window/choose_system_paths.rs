use std::collections::BTreeMap;

use super::beside_an_agent::Numbers;
use super::choose_system::{SEARCH, component, listed, open_picker, path_shown, reached, row_of, systems};
use super::new_actor::Made;
use super::use_case_contexts::{run, select, tap, typed};
use super::*;
use egui::{Event, Key, Modifiers, Pos2, Rect, vec2};
use serde_json::json;

const KINDS: [&str; 2] = ["Class", "Component"];

fn package(h: &mut Window, parent: &str, name: &str) -> String {
    run(h, "uml.package.add", json!({ "name": name, "parent": parent }))
}

fn class(h: &mut Window, package: &str, name: &str) -> String {
    run(h, "uml.class.add", json!({ "package": package, "name": name }))
}

type Window = Harness<'static, Shell>;

fn picker_with(theme: ThemeKind, add: impl FnOnce(&mut Window, &Made)) -> Window {
    let (mut h, made, _) = systems(theme);
    add(&mut h, &made);
    select(&mut h, &[]);
    open_picker(&mut h);
    h.event(Event::PointerMoved(Pos2::new(5.0, 5.0)));
    h.run();
    h
}

fn look_for(h: &mut Window, text: &str) {
    key(h, Key::A, Modifiers::COMMAND);
    typed(h, text);
}

fn shown(h: &Window) -> Vec<String> {
    listed(h).iter().map(|said| path_shown(h, said)).collect()
}

fn beside_the_list(h: &Window, whole: &str) -> Option<Rect> {
    let texts = h.output().shapes.iter().filter_map(|shape| if let egui::Shape::Text(t) = &shape.shape { Some(t) } else { None });
    let mut said = texts.filter(|t| t.galley.text().starts_with(whole));
    let at = said.next().map(|t| t.galley.rect.translate(t.pos.to_vec2()));
    assert!(said.next().is_none(), "{whole} is there once");
    at
}

fn path_drawn(h: &Window, said: &str) -> (String, f32) {
    let (row, path) = (rect_of(h, &row_of(h, said)), path_shown(h, said));
    let texts = h.output().shapes.iter().filter_map(|shape| if let egui::Shape::Text(t) = &shape.shape { Some(t) } else { None });
    let drawn: Vec<_> = texts.filter(|t| row.contains(t.pos) && t.galley.text() == path).collect();
    let [drawn] = drawn[..] else { panic!("{said} is drawn once") };
    assert!(!drawn.galley.elided, "{path} is wider than its row");
    (path, (drawn.pos.x + drawn.galley.size().x - row.left()) / row.width())
}

#[test]
fn rows_of_one_name_say_where_each_lies_whatever_their_kind() {
    const DESK: &str = "Reception, returns and reservations desk of the public library of the old town";
    in_both_appearances(|theme| {
        let mut h = picker_with(theme, |h, made| {
            for (branch, add) in [("North", class as fn(&mut Window, &str, &str) -> String), ("South", component)] {
                let named = package(h, &made["Shop"], &format!("{branch} branch"));
                let returns = package(h, &named, "Returns and reservations");
                add(h, &returns, "Returns desk");
                let long = package(h, &made["Shop"], &format!("{DESK}, {}", branch.to_lowercase()));
                add(h, &long, "Cash desk");
                if branch == "North" {
                    class(h, &long, "Till");
                }
            }
        });
        look_for(&mut h, "returns desk");
        let rows = shown(&h);
        let desks: Vec<&String> = rows.iter().filter(|row| row.ends_with(" › Returns desk")).collect();
        assert_eq!(desks.len(), 2, "{theme:?}: {rows:?}");
        assert!(desks[0].contains("North branch › Ret") && desks[1].contains("South branch › Ret"), "{theme:?}: {desks:?}");

        look_for(&mut h, "cash desk");
        let rows = shown(&h);
        assert_eq!(rows.len(), 2, "{theme:?}: {rows:?}");
        for (row, end) in rows.iter().zip(["north › Cash desk", "south › Cash desk"]) {
            assert!(row.ends_with(end), "{theme:?}: {rows:?}");
        }
        for name in ["cash desk", "till"] {
            look_for(&mut h, name);
            for said in listed(&h) {
                let (row, filled) = path_drawn(&h, &said);
                assert!(row.contains("Reception") && filled > 0.7, "{theme:?}: {row} fills {filled} of its row");
            }
        }
    });
}

#[test]
fn names_that_differ_only_in_the_middle_read_apart() {
    in_both_appearances(|theme| {
        let mut h = picker_with(theme, |h, made| {
            let desks = package(h, &made["Shop"], "Desks");
            for n in 1..=12 {
                component(h, &desks, &format!("Self-service kiosk {n} for lending and returning books"));
            }
            for (side, place) in [("north", "EMEA"), ("south", "APAC"), ("north", "APAC"), ("south", "EMEA")] {
                class(h, &desks, &format!("Registration of visitors in the {side} wing of the library ({place}) at night"));
                let long = package(h, &made["Services"], &format!("Registration of visitors in the {side} wing of the library ({place})"));
                class(h, &long, "Counter");
            }
        });
        for (typed, parts) in [
            ("self-service", (1..=10).map(|n| vec![format!(" {n} ")]).collect::<Vec<_>>()),
            ("registration", vec![vec!["no".into(), "EM".into()], vec!["so".into(), "AP".into()]]),
            ("counter", vec![vec!["no".into(), "EM".into()], vec!["so".into(), "AP".into()]]),
        ] {
            look_for(&mut h, typed);
            let rows = shown(&h);
            for (i, row) in rows.iter().enumerate() {
                assert!(!rows[..i].contains(row), "{theme:?}: {row} stands twice, {rows:#?}");
            }
            for parts in parts {
                assert!(rows.iter().any(|row| parts.iter().all(|part| row.contains(part.as_str()))), "{theme:?}: {parts:?} in {rows:#?}");
            }
        }
    });
}

#[test]
fn the_whole_path_of_the_row_reached_is_read_without_a_pointer() {
    const LONG: &str = "Registration of visitors in the public library of the old town";
    for size in [vec2(1440.0, 900.0), vec2(640.0, 400.0)] {
        in_both_appearances(|theme| {
            let at = format!("{theme:?} in {size:?}");
            let mut h = picker_with(theme, |h, made| {
                for side in ["north", "south"] {
                    let long = package(h, &made["Shop"], &format!("{LONG}, {side}"));
                    class(h, &long, "Counter");
                }
                class(h, &made["Shop"], "Countess");
            });
            h.set_size(size);
            h.run();
            look_for(&mut h, "count");
            let whole = |side: &str| format!("Commerce platform › Shop › {LONG}, {side} › Counter");
            let reads = |h: &Window, side: &str, other: &str| {
                let hint = beside_the_list(h, &whole(side)).unwrap_or_else(|| panic!("{at}: {:?}", painted(h)));
                let list = rect_of(h, &row_of(h, &listed(h)[0]));
                let window = Rect::from_min_size(Pos2::ZERO, size);
                assert!(hint.left() > list.right() && window.contains_rect(hint), "{at}: {hint:?} beside {list:?}");
                assert_eq!(beside_the_list(h, &whole(other)), None, "{at}");
            };
            let short = "Commerce platform › Shop › Countess";
            assert!(reached(&h).unwrap().starts_with(&whole("north")), "{at}: {:?}", listed(&h));
            reads(&h, "north", "south");
            tap(&mut h, Key::ArrowDown);
            reads(&h, "south", "north");
            tap(&mut h, Key::ArrowDown);
            assert!(reached(&h).unwrap().starts_with(short), "{at}");
            let hints = |h: &Window| ["north", "south"].map(|side| beside_the_list(h, &whole(side)));
            assert!(beside_the_list(&h, short).is_some() && hints(&h) == [None; 2], "{at}: what is whole in its row is said once");
            tap(&mut h, Key::ArrowUp);
            tap(&mut h, Key::Escape);
            assert!(!ids(&h).iter().any(|id| id == SEARCH) && hints(&h) == [None; 2], "{at}");
        });
    }
}

const STARTS: [&str; 4] = ["Self-service kiosk", "Returns and reservations", "Registration of the visitors", "Reading room"];
const DIFFER: [&str; 14] = ["1", "2", "11", "12", "21", "A", "B", "north", "south", "north-east", "north wing", "south wing", "(EMEA)", "(APAC)"];
const ENDS: [&str; 4] = ["for lending and returning books", "of the public library of the old town", "beside the entrance", ""];

fn a_name(n: &mut Numbers) -> String {
    let (start, differ, end) = (*n.one(&STARTS).unwrap(), *n.one(&DIFFER).unwrap(), *n.one(&ENDS).unwrap());
    match n.under(5) {
        0 => format!("{differ} {start} {end}"),
        1 => format!("{start} {end} {differ}"),
        _ => format!("{start} {differ} {end}"),
    }
    .trim()
    .to_string()
}

fn every_row(h: &mut Window) -> BTreeMap<String, String> {
    let mut rows = BTreeMap::new();
    loop {
        for said in listed(h) {
            let (shown, _) = path_drawn(h, &said);
            rows.insert(said, shown);
        }
        let before = reached(h);
        tap(h, Key::PageDown);
        if reached(h) == before {
            return rows;
        }
    }
}

#[test]
fn no_two_rows_read_the_same_whatever_their_names() {
    let (mut cut, mut one_name) = (0, 0);
    for seed in 0..12 {
        let mut n = Numbers(seed);
        let mut h = picker_with(ThemeKind::Light, |h, made| {
            let mut packages = vec![made["Shop"].clone(), made["Services"].clone()];
            let s = h.state_mut().session.as_mut().unwrap();
            let mut add = |command: &str, owner: (&str, &str), name: &str| {
                Some(s.execute(command, &json!({ owner.0: owner.1, "name": name })).ok()?.value["id"].as_str()?.to_string())
            };
            for _ in 0..5 {
                let parent = n.one(&packages).unwrap().clone();
                packages.extend(add("uml.package.add", ("parent", &parent), &a_name(&mut n)));
            }
            let names: Vec<String> = (0..12).map(|_| a_name(&mut n)).collect();
            for _ in 0..45 {
                let command = ["uml.class.add", "uml.component.add"][n.under(2)];
                let (package, name) = (n.one(&packages).unwrap().clone(), n.one(&names).unwrap().clone());
                add(command, ("package", &package), &name);
            }
        });
        let rows = every_row(&mut h);
        assert!(rows.len() > 30, "{seed}: {}", rows.len());
        let mut by_shown: BTreeMap<&str, &str> = BTreeMap::new();
        for (said, shown) in &rows {
            let path = KINDS.iter().find_map(|kind| said.strip_suffix(&format!(" · {kind}"))).unwrap();
            cut += usize::from(path != shown);
            one_name += usize::from(shown.starts_with('…'));
            if let Some(other) = by_shown.insert(shown, path) {
                assert_eq!(other, path, "{seed}: both read {shown}");
            }
        }
    }
    assert!(cut > 200 && one_name > 50, "{cut} cut, {one_name} of them without their first owner");
}
