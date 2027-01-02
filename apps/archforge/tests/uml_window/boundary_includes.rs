use super::actor_figures::{Window, held, node_id, notice, place, redo, selected, undo_label};
use super::actors::{agent, row};
use super::boundary_figures::{painted_in_order, rectangle};
use super::include_drawing::{NEXT, NEXT_END, START, take_include};
use super::include_lines::{drawn_include, included, includes, reserving, struck, word_at};
use super::participation_lines::{Lending, arm, edges, end_handle, middle, on, text};
use super::use_case_contexts::{SIZE, doc, run, select, undo};
use super::*;
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::state::Explorer;
use archforge_uml as u;
use egui::{Rect, vec2};
use serde_json::json;

const FILLS: [Option<&str>; 2] = [None, Some("#EBF0FE")];

fn framed(h: &mut Window, d: &str, element: &str, (x, y): (i32, i32), (width, height): (i32, i32)) -> String {
    let frame = place(h, d, element, x, y);
    agent(h, "diagram.resize", json!({ "node": frame, "width": width, "height": height }));
    select(h, &[]);
    frame
}

fn alone(l: &mut Lending, kept: &[&str]) {
    let away: Vec<&String> = l.nodes.iter().filter(|(name, _)| !kept.contains(name)).map(|(_, node)| node).collect();
    agent(&mut l.h, "diagram.unplace", json!({ "nodes": away }));
}

fn on_border(frame: Rect, at: Rect) -> bool {
    frame.intersects(at) && !frame.shrink(1.0).contains_rect(at)
}

fn written_on(h: &Window, frame: &str, keyword: &str, name: &str) -> Vec<Rect> {
    let whole = rect_of(h, &node_id(frame));
    let texts: Vec<Rect> =
        text_boxes(h).into_iter().filter(|(t, at)| [keyword, name].contains(&t.as_str()) && whole.contains_rect(*at)).map(|(_, at)| at).collect();
    assert_eq!(texts.len(), 2, "{keyword} {name} in {:?}", text_boxes(h));
    texts
}

#[test]
fn an_include_is_drawn_and_taken_inside_a_boundary_and_out_of_it_as_without_one() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        alone(&mut l, &["Reserve a book", "Check availability", "Find a copy"]);
        let inside = included(&mut l, "Reserve a book", "Check availability");
        let crossing = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, made, d, .. } = l;
        select(&mut h, &[]);
        let drawn = |h: &Window| [&inside, &crossing].map(|(_, edge)| drawn_include(h, &d, edge));
        let bare = drawn(&h);
        for fill in FILLS {
            let frame = framed(&mut h, &d, &made["Desk"], (20, 0), (330, 430));
            if let Some(fill) = fill {
                agent(&mut h, "diagram.style", json!({ "ids": [frame], "fill": fill }));
                h.run();
            }
            let what = format!("{theme:?}, {fill:?}");
            let whole = rect_of(&h, &node_id(&frame));
            let lines = drawn(&h);
            assert_eq!(lines, bare, "{what}: each dashed arrow where it is without a boundary");
            let tips = lines.each_ref().map(|(points, ..)| points[points.len() - 1]);
            assert!(whole.contains(tips[0]) && !whole.contains(tips[1]), "{what}: one stays inside, one leaves");
            let (behind, _) = rectangle(&h, &frame);
            let all = painted_in_order(&h);
            let texts = written_on(&h, &frame, "«class»", "Desk");
            for ((line, edge), (points, _, ink)) in [&inside, &crossing].into_iter().zip(&lines) {
                let dash = |s: &egui::Shape| matches!(s, egui::Shape::LineSegment { points: p, stroke } if stroke.color == *ink && struck(Rect::from_two_pos(p[0], p[1]).expand(0.5), points));
                assert!(all.iter().position(dash).is_some_and(|i| i > behind), "{what}: over the boundary");
                let word = word_at(&h, edge);
                assert!(
                    !on_border(whole, word) && !struck(word, points) && !texts.iter().any(|at| at.intersects(word)),
                    "{what}: {word:?} on {whole:?}"
                );
                let (from, tip) = (points[0], points[points.len() - 1]);
                for share in [0.2, 0.5, 0.8] {
                    select(&mut h, &[]);
                    click(&mut h, from + (tip - from) * share);
                    assert_eq!(selected(&h), std::slice::from_ref(line), "{what}: a press on it at {share}");
                }
                select(&mut h, &[]);
            }
            h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
            agent(&mut h, "diagram.unplace", json!({ "nodes": [frame] }));
        }
    });
}

#[test]
fn an_includes_word_keeps_off_a_boundarys_border_its_keyword_and_its_name() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        alone(&mut l, &["Reserve a book", "Check availability", "Find a copy"]);
        let (_, upright) = included(&mut l, "Reserve a book", "Check availability");
        let (_, level) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, made, nodes, d } = l;
        select(&mut h, &[]);
        let usual = [&upright, &level].map(|edge| word_at(&h, edge));
        let frame = framed(&mut h, &d, &made["Desk"], (20, 0), (330, 430));
        let mut passed = 0;
        for (i, edge) in [&upright, &level].into_iter().enumerate() {
            let goal = rect_of(&h, &node_id(&nodes["Reserve a book"]));
            let reach = usual[i].max - goal.min;
            for off in (-3..9).map(|k| k as f32 * 6.0) {
                let size = if i == 0 { (330, (reach.y + 40.0 - off) as i32) } else { ((reach.x + 40.0 - off) as i32, 430) };
                agent(&mut h, "diagram.resize", json!({ "node": frame, "width": size.0, "height": size.1 }));
                h.run();
                let whole = rect_of(&h, &node_id(&frame));
                passed += usize::from(on_border(whole, usual[i]));
                let (word, line) = (word_at(&h, edge), drawn_include(&h, &d, edge).0);
                assert!(!on_border(whole, word) && !struck(word, &line), "{theme:?} {size:?}: {word:?} on the border of {whole:?}");
                let beside = on_border(whole, usual[i].expand(5.0));
                assert!(beside || word == usual[i], "{theme:?} {size:?}: {word:?}, usually {:?}", usual[i]);
            }
        }
        assert!(passed > 4, "{theme:?}: {passed} borders ran through the word's usual place");
        agent(&mut h, "diagram.resize", json!({ "node": frame, "width": 600, "height": 480 }));
        h.run();
        for (edge, usual) in [(&upright, usual[0]), (&level, usual[1])] {
            for part in 0..2 {
                let by = usual.center() - written_on(&h, &frame, "«class»", "Desk")[part].center();
                agent(&mut h, "diagram.move", json!({ "nodes": [frame], "dx": by.x, "dy": by.y }));
                h.run();
                let (texts, word) = (written_on(&h, &frame, "«class»", "Desk"), word_at(&h, edge));
                assert!(texts[part].intersects(usual), "{theme:?}: {texts:?} over {usual:?}");
                assert!(!texts.iter().any(|at| at.intersects(word)), "{theme:?}: {word:?} over {texts:?}");
            }
        }
    });
}

#[test]
fn an_include_let_go_on_a_boundary_makes_nothing_and_says_where_it_ends() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (line, edge) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, made, nodes, d } = l;
        let frame = framed(&mut h, &d, &made["Desk"], (-20, -20), (820, 580));
        let whole = rect_of(&h, &node_id(&frame));
        let texts = written_on(&h, &frame, "«class»", "Desk");
        let free = whole.right_bottom() - vec2(60.0, 60.0);
        let spots = [
            ("its border", egui::pos2(whole.right() - 1.0, whole.center().y)),
            ("its keyword", texts[0].center()),
            ("its name", texts[1].center()),
            ("its empty inside", free),
        ];
        let before = (rows_now(&h), includes(&h));
        for (what, spot) in spots {
            assert!(rect_of(&h, "workspace.canvas").contains(spot), "{what}: {spot:?} in {:?}", rect_of(&h, "workspace.canvas"));
            select(&mut h, &[]);
            take_include(&mut h);
            arm(&mut h);
            let goal = on(&h, &nodes["Reserve a book"]);
            let mut over = None;
            held(&mut h, goal, &[goal + vec2(4.0, 9.0), spot], |h| {
                assert!(painted_has(h, NEXT), "{theme:?} {what}: {:?}", painted(h));
                over = h.state().canvas.over;
            });
            assert_eq!(over, None, "{theme:?} {what}: not marked as a place to let go");
            assert_eq!((notice(&h).as_deref(), h.state().canvas.tool), (Some(NEXT), Tool::Select), "{theme:?} {what}");
            assert_eq!((rows_now(&h), includes(&h)), before, "{theme:?} {what}: nothing is made");

            take_include(&mut h);
            arm(&mut h);
            h.state_mut().canvas.notice = None;
            let to = on(&h, &nodes["Renew a loan"]);
            drag(&mut h, spot, to);
            assert_eq!(notice(&h).as_deref(), Some(START), "{theme:?}: a line begun on {what}");
            assert_eq!((rows_now(&h), includes(&h)), before, "{theme:?}: a line begun on {what}");
            h.state_mut().canvas.notice = None;
            click(&mut h, spot);
            assert_eq!((notice(&h).as_deref(), selected(&h)), (Some(START), Vec::new()), "{theme:?}: a click on {what}");

            h.state_mut().canvas.tool = Tool::Select;
            select(&mut h, &[&line]);
            let (handle, mut hint) = (end_handle(&h, "target"), false);
            held(&mut h, handle, &[spot], |h| hint = painted_has(h, NEXT_END));
            assert!(hint, "{theme:?}: an end over {what}");
            assert_eq!((rows_now(&h), includes(&h)), before, "{theme:?}: an end let go on {what}");
        }
        drawn_include(&h, &d, &edge);
    });
}

#[test]
fn an_include_goes_along_with_the_boundary_its_goals_are_nested_in() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        alone(&mut l, &["Find a copy"]);
        let Lending { mut h, made, mut nodes, d } = l;
        let frame = framed(&mut h, &d, &made["Desk"], (20, 20), (400, 480));
        for (name, y) in [("Reserve a book", 110), ("Check availability", 340)] {
            let nested = json!({ "diagram": d, "element": made[name], "parent": frame, "x": 60, "y": y });
            nodes.insert(name, run(&mut h, "diagram.place", nested));
        }
        let desk = made["Desk"].clone();
        let mut l = Lending { h, made, nodes, d };
        let (_, inside) = included(&mut l, "Reserve a book", "Check availability");
        let (_, crossing) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, d, .. } = l;
        select(&mut h, &[&desk]);
        let drawn = |h: &Window| [&inside, &crossing].map(|edge| drawn_include(h, &d, edge).0);
        let (was, word, before) = (drawn(&h), word_at(&h, &inside), rows_now(&h));
        let by = vec2(70.0, 50.0);
        let at = rect_of(&h, &node_id(&frame)).left_bottom() + vec2(60.0, -20.0);
        drag(&mut h, at, at + by);
        select(&mut h, &[]);
        let now = drawn(&h);
        assert!(now[0].iter().zip(&was[0]).all(|(now, was)| now.distance(*was + by) < 0.6), "{theme:?}: {now:?}, before {was:?}");
        assert!(now[1][0].distance(was[1][0]) > 30.0, "{theme:?}: the end of the one that leaves it goes along: {now:?}, before {was:?}");
        assert!(word_at(&h, &inside).center().distance(word.center() + by) < 0.6, "{theme:?}: its word too");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one undo step");
    });
}

#[test]
fn a_goal_from_models_put_in_a_boundary_brings_its_includes_of_goals_nested_there_and_outside() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        alone(&mut l, &["Renew a loan"]);
        let Lending { mut h, made, d, .. } = l;
        let frame = framed(&mut h, &d, &made["Desk"], (20, 20), (700, 360));
        run(&mut h, "diagram.place", json!({ "diagram": d, "element": made["Reserve a book"], "parent": frame, "x": 60, "y": 90 }));
        for (from, to) in [("Reserve a book", "Find a copy"), ("Renew a loan", "Find a copy"), ("Find a copy", "Look up a shelf")] {
            run(&mut h, "uml.include.add", json!({ "including": made[from], "included": made[to] }));
        }
        let root = u::commands::root_package(doc(&h)).and_then(|root| doc(&h).uuid(root).ok()).unwrap();
        h.state_mut().state.show_explorer(Explorer::Models);
        let opened = [&made["Services"], &made["Desk"]].map(|id| archforge_mof::Uuid::parse(id).unwrap());
        h.state_mut().explorer.expanded.extend([root].into_iter().chain(opened));
        h.run();
        let before = rows_now(&h);
        let (from, spot) = (rect_of(&h, &row(&made["Find a copy"])).center(), rect_of(&h, &node_id(&frame)).center() + vec2(190.0, 60.0));
        drag(&mut h, from, spot);
        assert_eq!((notice(&h), undo_label(&h).is_some()), (None, true), "{theme:?}");
        let lines: Vec<String> = edges(&mut h, &d).iter().map(|e| text(&e["id"])).collect();
        assert_eq!(lines.len(), 2, "{theme:?}: both includes of it, and not the one of a goal that is not there");
        select(&mut h, &[]);
        for edge in &lines {
            let points = drawn_include(&h, &d, edge).0;
            click(&mut h, middle(&points));
            assert_eq!(selected(&h).len(), 1, "{theme:?}");
            select(&mut h, &[]);
        }
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one undo step");
        redo(&mut h);
        assert_eq!(edges(&mut h, &d).len(), 2, "{theme:?}");
    });
}
