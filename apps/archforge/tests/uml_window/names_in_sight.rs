use super::actor_figures::{Actors, RENAME, Window, actors, added_goal, in_sight, open, place, retype, structure, wheel_at};
use super::actors::agent;
use super::toolbars::press;
use super::typing_ends::{covers, lies_on_the_canvas};
use super::use_case_contexts::{run, select, tap, typed};
use super::*;
use archforge_ui_egui::ux::palette;
use egui::{Color32, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use serde_json::json;

const LONG: &str = "Self-service kiosk for lending, returning and renewing the books of every branch of the city library of the northern district";
const FIGURES: [&str; 7] = ["boundary", "use case", "actor", "class", "package", "table", "object"];
const NAMED: &[&str] = FIGURES.split_at(6).0;

struct Named {
    h: Window,
    d: String,
    node: String,
    element: String,
}

fn named(theme: ThemeKind, what: &str) -> Named {
    let Actors { mut h, made, member, lending, .. } = actors(theme);
    let services = made["Services"].clone();
    let (d, element) = match what {
        "boundary" => (lending, made["Desk"].clone()),
        "use case" => (lending, added_goal(&mut h, &services, "Lend a book")),
        "actor" => (lending, member),
        "table" => {
            let schema = run(&mut h, "er.schema.add", json!({ "name": "billing" }));
            let table = run(&mut h, "er.entity.add", json!({ "schema": schema, "name": "invoice" }));
            (run(&mut h, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Tables" })), table)
        }
        _ => {
            let element = match what {
                "class" => made["Loan"].clone(),
                "package" => run(&mut h, "uml.package.add", json!({ "parent": services, "name": "Archive" })),
                _ => run(&mut h, "uml.object.add", json!({ "package": services, "name": "first", "classifiers": [made["Loan"]] })),
            };
            (structure(&mut h, &services, "Classes"), element)
        }
    };
    let node = place(&mut h, &d, &element, 300, 200);
    open(&mut h, &d);
    Named { h, d, node, element }
}

impl Named {
    fn f2(&mut self) -> Rect {
        select(&mut self.h, &[&self.element]);
        self.h.state_mut().canvas.focused = true;
        self.h.state_mut().explorer.focused = false;
        tap(&mut self.h, Key::F2);
        self.opened()
    }

    fn opened(&mut self) -> Rect {
        self.h.run_steps(3);
        assert!(self.h.state().canvas.rename.is_some(), "the name is open");
        if has_id(&self.h, RENAME) { rect_of(&self.h, RENAME) } else { Rect::NOTHING }
    }

    fn pan(&self) -> Vec2 {
        self.h.state().canvas.pan
    }

    fn pan_to(&mut self, pan: Vec2) {
        self.h.state_mut().canvas.pan = pan;
        self.h.run_steps(2);
    }

    fn field_apart_from_the_pan(&mut self) -> Rect {
        let canvas = rect_of(&self.h, "workspace.canvas");
        let figure = node_bounds(&self.h, &self.node);
        let zoom = self.h.state().canvas.zoom;
        self.pan_to(vec2(160.0, 160.0) - vec2(figure.x as f32, figure.y as f32) * zoom);
        let field = self.f2();
        let field = field.translate(-self.pan() - canvas.min.to_vec2());
        tap(&mut self.h, Key::Escape);
        field
    }
}

fn shortest(h: &Window, field: Rect) -> Vec2 {
    let canvas = rect_of(h, "workspace.canvas");
    let over: Vec<Rect> = lies_on_the_canvas(h).into_iter().map(|(_, at)| at).collect();
    let (mut xs, mut ys) = (
        vec![0.0, canvas.left() - field.left(), canvas.right() - field.right()],
        vec![0.0, canvas.top() - field.top(), canvas.bottom() - field.bottom()],
    );
    for over in &over {
        xs.extend([over.left() - field.right(), over.right() - field.left()]);
        ys.extend([over.top() - field.bottom(), over.bottom() - field.top()]);
    }
    let all = xs.into_iter().flat_map(|x| ys.iter().map(move |y| vec2(x, *y)));
    let clear = all.filter(|by| {
        let at = field.translate(*by);
        canvas.expand(0.1).contains_rect(at) && !over.iter().any(|over| over.shrink(0.1).intersects(at))
    });
    clear.min_by(|a, b| a.length().total_cmp(&b.length())).expect("there is room for the field")
}

#[test]
fn f2_brings_the_name_of_any_figure_into_view_by_the_shortest_way() {
    let mut wrong = Vec::new();
    for (theme, what) in [ThemeKind::Light, ThemeKind::Dark].into_iter().flat_map(|theme| FIGURES.map(|what| (theme, what))) {
        let mut n = named(theme, what);
        let field = n.field_apart_from_the_pan();
        let canvas = rect_of(&n.h, "workspace.canvas");
        let beyond = canvas.expand2(field.size() * 0.3);
        let far = canvas.expand(4000.0);
        let mut places = vec![("the middle", canvas.center()), ("inside the corner", canvas.min + field.size() / 2.0 + Vec2::splat(2.0))];
        for (at, near) in [(beyond, "across an edge"), (far, "far off")] {
            places.extend([at.left_center(), at.right_center(), at.center_top(), at.center_bottom()].map(|p| (near, p)));
            places.extend([at.left_top(), at.right_top(), at.left_bottom(), at.right_bottom()].map(|p| (near, p)));
        }
        places.extend(lies_on_the_canvas(&n.h).into_iter().map(|(over, at)| (over, at.center())));
        for (place, at) in places {
            let pan = at - canvas.min - field.center().to_vec2();
            n.pan_to(pan);
            let was = field.translate(canvas.min.to_vec2() + pan);
            let wanted = shortest(&n.h, was);
            let is = n.f2();
            let (moved, covered) = (n.pan() - pan, if is.is_positive() { covers(&n.h, is) } else { vec!["out of sight"] });
            if !covered.is_empty() || (moved.length() - wanted.length()).abs() > 3.0 {
                wrong.push(format!("{theme:?}, {what}, {place}: moved by {moved:?}, not {wanted:?}: {covered:?}"));
            }
            tap(&mut n.h, Key::Escape);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_double_click_on_what_is_seen_of_a_figure_brings_its_name_into_view() {
    let mut wrong = Vec::new();
    for (theme, what) in [ThemeKind::Light, ThemeKind::Dark].into_iter().flat_map(|theme| ["boundary", "use case", "actor"].map(|what| (theme, what)))
    {
        let mut n = named(theme, what);
        n.h.state_mut().canvas.zoom = if what == "boundary" { 1.0 } else { 2.0 };
        let field = n.field_apart_from_the_pan();
        let (canvas, zoom) = (rect_of(&n.h, "workspace.canvas"), n.h.state().canvas.zoom);
        let over = |h: &Window, what| lies_on_the_canvas(h).into_iter().find(|(over, _)| *over == what).unwrap().1;
        let (minimap, toolbar) = (over(&n.h, "the minimap"), over(&n.h, "the toolbar"));
        let places = [
            ("above", pos2(canvas.center().x, canvas.top() - field.height())),
            ("across the top", canvas.center_top()),
            ("to the left", pos2(canvas.left() - 0.2 * field.width(), canvas.center().y)),
            ("to the right", pos2(canvas.right() + 0.2 * field.width(), canvas.center().y)),
            ("below", pos2(canvas.center().x, canvas.bottom() + field.height())),
            ("under the minimap", minimap.center()),
            ("under the toolbar", toolbar.center()),
        ];
        for (place, at) in places {
            let pan = at - canvas.min - field.center().to_vec2();
            n.pan_to(pan);
            select(&mut n.h, &[]);
            let was = field.translate(canvas.min.to_vec2() + pan);
            let figure = node_bounds(&n.h, &n.node);
            let figure = Rect::from_min_size(
                canvas.min + pan + vec2(figure.x as f32, figure.y as f32) * zoom,
                vec2(figure.width as f32, figure.height as f32) * zoom,
            );
            let taken = match what {
                "actor" => Rect::from_center_size(pos2(figure.center().x, figure.top() + 0.36 * (was.top() - figure.top())), Vec2::splat(2.0)),
                "use case" => figure.shrink2(figure.size() * 0.2),
                _ => figure.shrink(12.0),
            };
            let points = (0..=20).flat_map(|i| (0..=20).map(move |k| vec2(i as f32, k as f32) / 20.0)).map(|share| taken.min + taken.size() * share);
            let seen =
                points.filter(|at| canvas.shrink(4.0).contains(*at) && covers(&n.h, Rect::from_center_size(*at, Vec2::splat(12.0))).is_empty());
            let Some(press) = seen.max_by(|a, b| was.distance_to_pos(*a).total_cmp(&was.distance_to_pos(*b))) else { continue };
            let wanted = shortest(&n.h, was);
            double_click(&mut n.h, press);
            let is = n.opened();
            let (moved, covered) = (n.pan() - pan, if is.is_positive() { covers(&n.h, is) } else { vec!["out of sight"] });
            if !covered.is_empty() || (moved.length() - wanted.length()).abs() > 3.0 {
                wrong.push(format!("{theme:?}, {what}, {place}, pressed at {press:?}: moved by {moved:?}, not {wanted:?}: {covered:?}"));
            }
            tap(&mut n.h, Key::Escape);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn caret(h: &Window) -> Option<Rect> {
    h.output().platform_output.ime.as_ref().map(|ime| ime.cursor_rect)
}

fn caret_seen(h: &Window) -> Result<(), String> {
    let Some(at) = caret(h) else { return Err("no caret is drawn".into()) };
    let covered = covers(h, at);
    if covered.is_empty() { Ok(()) } else { Err(format!("the caret at {at:?}: {covered:?}")) }
}

#[test]
fn a_name_wider_than_the_canvas_shows_its_start_and_its_caret() {
    in_both_appearances(|theme| {
        let mut n = named(theme, "boundary");
        agent(&mut n.h, "diagram.resize", json!({ "node": n.node, "width": 4000, "height": 3000 }));
        n.h.run();
        for by_key in [false, true] {
            for away in [vec2(-1500.0, -1200.0), vec2(-3300.0, -2300.0), vec2(-280.0, -260.0)] {
                n.pan_to(away);
                let canvas = rect_of(&n.h, "workspace.canvas");
                let is = if by_key {
                    n.f2()
                } else {
                    double_click(&mut n.h, canvas.center());
                    n.opened()
                };
                let case = format!("{theme:?}, {away:?}, by key {by_key}");
                assert!(is.width() > canvas.width() && canvas.top() <= is.top() && is.bottom() <= canvas.bottom(), "{case}: {is:?}");
                assert!(canvas.x_range().contains(is.left()), "{case}: where it starts, {is:?} in {canvas:?}");
                assert_eq!(caret_seen(&n.h), Ok(()), "{case}");
                let (pan, from) = (n.pan(), is.left());
                typed(&mut n.h, "Front desk");
                n.h.run_steps(2);
                assert_eq!((n.pan(), rect_of(&n.h, RENAME).left()), (pan, from), "{case}: what is typed in sight moves nothing");
                n.h.state_mut().canvas.zoom = 2.0;
                typed(&mut n.h, LONG);
                n.h.run_steps(3);
                assert_eq!(caret_seen(&n.h), Ok(()), "{case}: typed past the edge");
                let (canvas, field) = (rect_of(&n.h, "workspace.canvas"), rect_of(&n.h, RENAME));
                assert!(field.left() < canvas.left(), "{case}: {field:?}");
                tap(&mut n.h, Key::Home);
                n.h.run_steps(3);
                assert_eq!(caret_seen(&n.h), Ok(()), "{case}: Home");
                let pan = n.pan();
                tap(&mut n.h, Key::ArrowRight);
                n.h.run_steps(3);
                assert_eq!((caret_seen(&n.h), n.pan()), (Ok(()), pan), "{case}: a step in sight");
                tap(&mut n.h, Key::End);
                n.h.run_steps(3);
                assert_eq!(caret_seen(&n.h), Ok(()), "{case}: End");
                let pan = n.pan();
                tap(&mut n.h, Key::ArrowLeft);
                n.h.run_steps(3);
                assert_eq!((caret_seen(&n.h), n.pan()), (Ok(()), pan), "{case}: a step back in sight");
                tap(&mut n.h, Key::Escape);
                n.h.state_mut().canvas.zoom = 1.0;
            }
        }
    });
}

type Change = fn(&mut Named);

#[test]
fn a_view_that_changes_while_a_name_is_open_shows_the_name_again() {
    let changes: [(&str, Change); 6] = [
        ("a letter typed", |n| typed(&mut n.h, "k")),
        ("the caret moved", |n| tap(&mut n.h, Key::Home)),
        ("a smaller window", |n| {
            n.h.set_size(vec2(1300.0, 560.0));
            n.h.run_steps(3);
        }),
        ("a figure an agent moves", |n| _ = agent(&mut n.h, "diagram.move", json!({ "nodes": [n.node], "dx": 2600, "dy": 1900 }))),
        ("a figure an agent makes larger", |n| _ = agent(&mut n.h, "diagram.resize", json!({ "node": n.node, "width": 640, "height": 520 }))),
        ("a name refused", |n| {
            retype(&mut n.h, " ");
            n.pan_to(vec2(-2500.0, -2500.0));
            tap(&mut n.h, Key::Enter);
        }),
    ];
    let mut wrong = Vec::new();
    for (theme, what) in [ThemeKind::Light, ThemeKind::Dark].into_iter().flat_map(|theme| FIGURES.map(|what| (theme, what))) {
        for (change, go) in changes.into_iter().filter(|(change, _)| NAMED.contains(&what) || *change != "a name refused") {
            let mut n = named(theme, what);
            n.f2();
            let was = n.h.state().canvas.rename.as_ref().unwrap().text.clone();
            for away in [vec2(0.0, 3000.0), vec2(-3000.0, 0.0)] {
                let beside = rect_of(&n.h, "workspace.canvas").left_center() + vec2(30.0, 0.0);
                wheel_at(&mut n.h, beside, away);
                let scrolled = n.pan();
                n.h.run_steps(5);
                if in_sight(&n.h, RENAME) || n.pan() != scrolled {
                    wrong.push(format!("{theme:?}, {what}: the view is the person's to scroll, {away:?}"));
                }
            }
            if change == "a figure an agent makes larger" {
                let canvas = rect_of(&n.h, "workspace.canvas");
                let at = node_bounds(&n.h, &n.node);
                n.pan_to(canvas.size() + Vec2::splat(20.0) - vec2(at.x as f32, at.y as f32));
            }
            go(&mut n);
            n.h.run_steps(4);
            let covered = if has_id(&n.h, RENAME) { covers(&n.h, rect_of(&n.h, RENAME)) } else { vec!["out of sight"] };
            if !covered.is_empty() {
                wrong.push(format!("{theme:?}, {what}, {change}: {covered:?}"));
            }
            let text = &n.h.state().canvas.rename.as_ref().unwrap().text;
            let wanted = match change {
                "a letter typed" => "k",
                "a name refused" => " ",
                _ => &was,
            };
            assert_eq!(text, wanted, "{theme:?}, {what}, {change}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_name_is_never_drawn_outside_the_canvas() {
    let mut wrong = Vec::new();
    for (theme, what) in [ThemeKind::Light, ThemeKind::Dark].into_iter().flat_map(|theme| FIGURES.map(|what| (theme, what))) {
        let mut n = named(theme, what);
        n.f2();
        retype(&mut n.h, "Wwwwww");
        let (canvas, tint) = (rect_of(&n.h, "workspace.canvas"), Color32::from(palette(theme.is_dark()).accent_tint));
        for edge in [canvas.left_center(), canvas.right_center(), canvas.center_top(), canvas.center_bottom()] {
            let by = edge - rect_of(&n.h, RENAME).center();
            let pan = n.pan() + by;
            n.pan_to(pan);
            let field = rect_of(&n.h, RENAME);
            assert!(!canvas.contains_rect(field), "{theme:?}, {what}: across the edge at {edge:?}");
            let mut tinted = 0;
            for c in &n.h.output().shapes {
                let of_the_field = match &c.shape {
                    egui::Shape::Rect(r) => r.fill == tint && r.rect.center().distance(field.center()) < 1.0,
                    egui::Shape::Text(t) => t.galley.text() == "Wwwwww" && field.expand(4.0).contains(t.visual_bounding_rect().center()),
                    egui::Shape::LineSegment { points, .. } => field.expand(4.0).contains_rect(Rect::from_two_pos(points[0], points[1])),
                    _ => false,
                };
                if of_the_field {
                    tinted += usize::from(matches!(c.shape, egui::Shape::Rect(_)));
                    let drawn = c.clip_rect.intersect(c.shape.visual_bounding_rect());
                    if drawn.is_positive() && !canvas.contains_rect(drawn) {
                        wrong.push(format!("{theme:?}, {what}, at {edge:?}: {drawn:?}"));
                    }
                }
            }
            assert_eq!(tinted, 1, "{theme:?}, {what}: the field at {edge:?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_name_refused_at_the_edge_shows_why() {
    let mut wrong = Vec::new();
    for (theme, what) in [ThemeKind::Light, ThemeKind::Dark].into_iter().flat_map(|theme| NAMED.iter().map(move |what| (theme, *what))) {
        let mut n = named(theme, what);
        let field = n.field_apart_from_the_pan();
        let canvas = rect_of(&n.h, "workspace.canvas");
        for at in [canvas.left_bottom() + vec2(60.0, 900.0), canvas.right_center() + vec2(900.0, 0.0), canvas.center_top() - vec2(0.0, 900.0)] {
            n.pan_to(at - canvas.min - field.center().to_vec2());
            n.f2();
            retype(&mut n.h, " ");
            tap(&mut n.h, Key::Enter);
            n.h.run_steps(4);
            let why = n.h.state().canvas.rename.as_ref().unwrap().refused.clone().expect("refused");
            let said = super::models::painted_whole(&n.h, &why);
            let covered = said.map_or(vec!["it is cut short"], |said| covers(&n.h, said));
            if !covered.is_empty() || !covers(&n.h, rect_of(&n.h, RENAME)).is_empty() {
                wrong.push(format!("{theme:?}, {what}, from {at:?}: {covered:?}"));
            }
            tap(&mut n.h, Key::Escape);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_name_waits_for_the_button_to_come_up() {
    let mut n = named(ThemeKind::Light, "boundary");
    agent(&mut n.h, "diagram.resize", json!({ "node": n.node, "width": 3000, "height": 900 }));
    let canvas = rect_of(&n.h, "workspace.canvas");
    n.h.state_mut().canvas.zoom = 2.0;
    n.pan_to(vec2(-560.0, -300.0));
    let field = n.f2();
    retype(&mut n.h, LONG);
    n.h.run_steps(3);
    let pan = n.pan();
    let (from, to) = (pos2(canvas.center().x, rect_of(&n.h, RENAME).center().y), pos2(canvas.left() - 60.0, rect_of(&n.h, RENAME).center().y));
    let button = |pos: Pos2, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    n.h.event(egui::Event::PointerMoved(from));
    n.h.event(button(from, true));
    n.h.step();
    for at in [from - vec2(80.0, 0.0), to] {
        n.h.event(egui::Event::PointerMoved(at));
        n.h.run_steps(3);
        assert_eq!(n.pan(), pan, "the text stays under the pointer that selects in it");
    }
    n.h.event(button(to, false));
    n.h.run_steps(4);
    assert_ne!(n.pan(), pan, "then the view follows, {field:?}");
    assert_eq!(caret_seen(&n.h), Ok(()));
}

#[test]
fn a_name_under_the_chat_or_beside_it_is_seen_in_a_narrow_window() {
    let mut n = named(ThemeKind::Dark, "boundary");
    n.h.set_size(vec2(1000.0, 640.0));
    n.h.run_steps(3);
    n.pan_to(vec2(-200.0, -260.0));
    n.f2();
    assert_eq!(caret_seen(&n.h), Ok(()));
    for hides in ["workspace.panels.properties", "workspace.panels.agent", "workspace.explorers.models"] {
        press(&mut n.h, hides);
        n.h.run_steps(4);
        if n.h.state().canvas.rename.is_none() {
            n.f2();
        }
        assert_eq!(caret_seen(&n.h), Ok(()), "{hides}");
        let (canvas, field) = (rect_of(&n.h, "workspace.canvas"), rect_of(&n.h, RENAME));
        assert!(canvas.contains(field.left_top()), "{hides}: {field:?} in {canvas:?}, {}", n.d);
    }
}
