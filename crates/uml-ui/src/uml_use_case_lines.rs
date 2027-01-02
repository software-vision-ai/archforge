use archforge_diagram::{Depth, DiagramView};
use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::inclusions::{self, Choice, InclusionRule, Kept};
use archforge_uml::participations;
use egui::{Pos2, Rect, Stroke, StrokeKind};

use crate::uml_include_cycle::{self, Left};
use crate::uml_relate::{On, Relate, TOOL, draw_line, shown_at};
use crate::uml_state::uml;
use crate::ux::Palette;
use archforge_shell_api::canvas::{Tool, View, current_grid, line_mark};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::editing::{Action, Gesture, select_cx};
use archforge_shell_api::i18n::tr;
use archforge_shell_api::kinds::Press;
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::panels::{refusal, said};

pub(crate) enum Landing {
    Open { next: String },
    Refused { why: String, next: String },
    Circle { rule: Box<InclusionRule>, next: String },
    New { offer: String },
    Again { said: String, line: Uuid, shown: bool },
    Moves,
}

impl Landing {
    fn again(store: &Store, d: Obj, lines: &[Obj], said: String) -> Option<Landing> {
        let shown = |line: &Obj| !archforge_diagram::commands::edges_showing(store, d, *line).is_empty();
        let line = lines.iter().find(|line| shown(line)).or(lines.first())?;
        Some(Landing::Again { said, line: store.uuid(*line).ok()?, shown: shown(line) })
    }

    pub(crate) fn takes(&self) -> bool {
        matches!(self, Landing::New { .. } | Landing::Again { .. } | Landing::Moves)
    }

    fn forbidden(&self) -> bool {
        matches!(self, Landing::Refused { .. } | Landing::Circle { .. })
    }

    fn words(self) -> [String; 2] {
        match self {
            Landing::Open { next } => [next, tr("Esc cancels")],
            Landing::Refused { why, next } => [why, next],
            Landing::Circle { rule, next } => [crate::uml_said::inclusion_said(&rule), next],
            Landing::New { offer } => [offer, tr("Esc cancels")],
            Landing::Again { said, shown: true, .. } => [said, tr("Let go to select their line")],
            Landing::Again { said, shown: false, .. } => [said, tr("Let go to draw their line")],
            Landing::Moves => [tr("Let go to move this end here"), tr("Esc cancels")],
        }
    }

    pub(crate) fn stop(self, cx: &mut Ctx, left: Left) {
        match self {
            Landing::Circle { rule, .. } => uml_include_cycle::open(cx, rule, left),
            Landing::Open { next } => cx.canvas.notice = Some(next),
            Landing::Refused { why, next } => cx.canvas.notice = Some([why, next].join("\n")),
            Landing::New { .. } | Landing::Again { .. } | Landing::Moves => {}
        }
    }
}

pub(crate) fn is_goal(store: &Store, element: Obj) -> bool {
    store.class_of(element).ok() == Some(archforge_uml::USE_CASE)
}

fn is_include(store: &Store, line: Obj) -> bool {
    store.class_of(line).ok() == Some(archforge_uml::INCLUDE)
}

fn starts_at(kind: Relate, store: &Store, element: Obj) -> bool {
    match kind {
        Relate::Include => is_goal(store, element),
        _ => participations::takes_part(store, element),
    }
}

fn start_words(kind: Relate) -> String {
    match kind {
        Relate::Include => tr("Draw an include from a use case to the use case it includes"),
        _ => tr("Draw the line from an actor to a use case, or from a use case to an actor"),
    }
}

pub(crate) fn start_problem(cx: &CtxRef, store: &Store, element: Option<Obj>) -> Option<String> {
    let kind = On::UseCases.chosen(cx.notation_states);
    (!element.is_some_and(|o| starts_at(kind, store, o))).then(|| start_words(kind))
}

pub(crate) fn pressed(cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
    let at = press.at.filter(|_| press.clicked && cx.canvas.tool == Tool::Connect(TOOL))?;
    let figure = |n: &Obj| press.notations.node_depth(press.store, *n) != Depth::Ground;
    let node = (press.node_at)(at).filter(figure).and_then(|n| press.store.uuid(n).ok());
    let element = node.and_then(|n| shown_at(press.store, n));
    let why = start_problem(cx, press.store, element)?;
    let pressed = element.and_then(|o| press.store.uuid(o).ok()).or(node);
    Some(Action::Own(Box::new(move |cx| {
        if pressed.is_some() {
            select_cx(cx, pressed.into_iter().collect());
        }
        cx.canvas.notice = Some(why);
    })))
}

fn refused(uis: &[&'static dyn NotationUi], store: &Store, problem: participations::Problem, [from, to]: [Obj; 2]) -> String {
    said(uis, &problem.reason(store)).unwrap_or_else(|| problem.why(store, from, to))
}

fn landing(cx: &CtxRef, from_node: Uuid, to_node: Option<Uuid>) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    let kind = On::UseCases.chosen(cx.notation_states);
    let Some(from) = shown_at(store, from_node).filter(|o| starts_at(kind, store, *o)) else {
        return Some(Landing::Open { next: start_words(kind) });
    };
    let d = archforge_diagram::diagram_of(store, store.by_uuid(from_node)?)?;
    let to = to_node.and_then(|n| shown_at(store, n));
    match kind {
        Relate::Include => include_landing(cx, d, from, to),
        _ => association_landing(cx, d, from, to),
    }
}

fn association_landing(cx: &CtxRef, d: Obj, from: Obj, to: Option<Obj>) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    let next = if is_goal(store, from) { tr("Drop the line on an actor") } else { tr("Drop the line on a use case") };
    let Some(to) = to else { return Some(Landing::Open { next }) };
    if let Some(again) = Landing::again(store, d, &participations::joining(store, from, to), tr("These two are associated already")) {
        return Some(again);
    }
    Some(match participations::join_problem(store, from, to) {
        Some(problem) => Landing::Refused { why: refused(cx.notation_uis, store, problem, [from, to]), next },
        None => Landing::New { offer: tr("Let go to associate this actor and this use case") },
    })
}

fn include_landing(cx: &CtxRef, d: Obj, including: Obj, to: Option<Obj>) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    let next = tr("Drop the line on the use case to include");
    let Some(included) = to.filter(|o| *o != including && is_goal(store, *o)) else { return Some(Landing::Open { next }) };
    let Some(problem) = inclusion_problem(cx, Kept::Including(including), None, included) else {
        return Some(Landing::New { offer: tr("Let go to include this use case") });
    };
    if let inclusions::Problem::Again(_) = problem {
        let said = inclusion_refused(cx, &problem, [including, included])?;
        let between = inclusions::included(store, including).into_iter().filter(|(_, goal)| *goal == included);
        return Landing::again(store, d, &between.map(|(i, _)| i).collect::<Vec<Obj>>(), said);
    }
    not_included(cx, &problem, [including, included], next)
}

fn not_included(cx: &CtxRef, problem: &inclusions::Problem, [including, included]: [Obj; 2], next: String) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    Some(match problem.rule(store, including, included) {
        Some(rule @ InclusionRule::Circle { .. }) => Landing::Circle { rule: Box::new(rule), next },
        _ => Landing::Refused { why: inclusion_refused(cx, problem, [including, included])?, next },
    })
}

pub(crate) fn inclusion_refused(cx: &CtxRef, problem: &inclusions::Problem, [including, included]: [Obj; 2]) -> Option<String> {
    let store = cx.session.as_ref()?.doc();
    let words = said(cx.notation_uis, &problem.reason(store, including, included));
    Some(words.unwrap_or_else(|| problem.why(store, including, included)))
}

#[derive(Debug)]
pub struct Asked {
    of: ((u64, u64), Kept, Option<Obj>),
    choice: Choice,
}

pub(crate) fn inclusion_problem(cx: &CtxRef, kept: Kept, except: Option<Obj>, onto: Obj) -> Option<inclusions::Problem> {
    let session = cx.session.as_ref()?;
    let store = session.doc();
    let of = ((session.history(), store.changes()), kept, except);
    let mut asked = uml(cx.notation_states)?.inclusion.borrow_mut();
    let asked = match asked.take() {
        Some(before) if before.of == of => asked.insert(before),
        _ => asked.insert(Asked { of, choice: Choice::of(store, kept, except) }),
    };
    asked.choice.problem(onto)
}

pub(crate) fn end_landing(cx: &CtxRef, element: Uuid, source: bool, to_node: Option<Uuid>) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    let line = store.by_uuid(element)?;
    let onto = to_node.and_then(|n| shown_at(store, n));
    if is_include(store, line) { include_end_landing(cx, line, source, onto) } else { association_end_landing(cx, line, source, onto) }
}

fn association_end_landing(cx: &CtxRef, a: Obj, source: bool, onto: Option<Obj>) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    if !participations::is_drawn_between_both(store, a) {
        return None;
    }
    let [first, second] = archforge_uml::figures::member_ends(store, a)?;
    let end = if source { first } else { second };
    let was = archforge_uml::nary::end_type(store, end)?;
    let next = if is_goal(store, was) { tr("Drop this end on another use case") } else { tr("Drop this end on another actor") };
    let Some(onto) = onto.filter(|o| *o != was) else { return Some(Landing::Open { next }) };
    Some(match participations::move_problem(store, a, end, onto) {
        Some(problem) => Landing::Refused { why: refused(cx.notation_uis, store, problem, [onto, was]), next },
        None => Landing::Moves,
    })
}

fn include_end_landing(cx: &CtxRef, i: Obj, source: bool, onto: Option<Obj>) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    let (Some(including), Some(included)) = inclusions::ends(store, i) else { return None };
    let (was, kept) = if source { (including, Kept::Included(included)) } else { (included, Kept::Including(including)) };
    let next = tr("Drop this end on another use case");
    let Some(onto) = onto.filter(|o| *o != was && is_goal(store, *o)) else { return Some(Landing::Open { next }) };
    let pair = if source { [onto, included] } else { [including, onto] };
    match inclusion_problem(cx, kept, Some(i), onto) {
        Some(problem) => not_included(cx, &problem, pair, next),
        None => Some(Landing::Moves),
    }
}

pub(crate) fn draw(cx: &mut Ctx, d: Obj, from_node: Uuid, to_node: Option<Uuid>) {
    cx.canvas.notice = None;
    let kind = On::UseCases.chosen(cx.notation_states);
    let exists = match landing(&cx.cx_ref(), from_node, to_node) {
        Some(Landing::New { .. }) => None,
        Some(Landing::Again { said, line, shown: false }) => Some((line, said)),
        Some(Landing::Again { said, line, shown: true }) => {
            select_cx(cx, vec![line]);
            cx.canvas.notice = Some(said);
            return;
        }
        Some(elsewhere) => return elsewhere.stop(cx, Left::NotMade),
        None => return,
    };
    let (Some(session), Some(to_node)) = (cx.session.as_mut(), to_node) else { return };
    let store = session.doc();
    let id = |o: Option<Obj>| o.and_then(|o| store.uuid(o).ok());
    let to = shown_at(store, to_node);
    let (Some(from_id), Some(to_id), Some(diagram)) = (id(shown_at(store, from_node)), id(to), id(Some(d))) else { return };
    let (command, params, adds) = kind.command(from_id, to_id);
    let label = match (kind, exists.is_some()) {
        (Relate::Include, true) => tr("Draw include"),
        (_, true) => tr("Draw association"),
        (_, false) => tr(adds),
    };
    let mut line = exists.as_ref().map(|(line, _)| *line);
    let out = session.batch(&label, |b| {
        if line.is_none() {
            line = b.execute(command, &params)?.get("id").and_then(|i| i.as_str()).and_then(Uuid::parse);
        }
        let first = line.and_then(|l| archforge_uml::figures::ends(b.doc(), b.doc().by_uuid(l)?)).map(|(first, _)| first);
        let [source, target] = if first == to { [to_node, from_node] } else { [from_node, to_node] }.map(|n| n.to_string());
        draw_line(b, kind, (diagram, &line.map(|l| l.to_string()).unwrap_or_default()), [&source, &target])
    });
    match out {
        Ok(_) => {
            select_cx(cx, line.into_iter().collect());
            cx.canvas.notice = exists.map(|(_, said)| said);
        }
        Err(e) => cx.canvas.notice = Some(refusal(cx.notation_uis, &e)),
    }
}

pub(crate) fn live_line(cx: &CtxRef, paint: &egui::Painter, p: &Palette, view: View, from_node: Uuid, pointer: Pos2, target: Option<Rect>) {
    let Some(session) = cx.session.as_ref() else { return };
    let store = session.doc();
    let Some(from) = store.by_uuid(from_node).filter(|n| store.is_alive(*n)) else { return };
    let Some(d) = archforge_diagram::diagram_of(store, from) else { return };
    let grid = current_grid(cx.canvas, session, d);
    let outline = |n: Option<Obj>| n.and_then(|n| grid.outline(n));
    let Some(start) = outline(Some(from)) else { return };
    let landing = landing(cx, from_node, cx.canvas.over);
    let ([_, mark], dashed) = On::UseCases.chosen(cx.notation_states).look();
    let z = view.zoom;
    let dashes = |line: &[Pos2], stroke: Stroke| egui::Shape::dashed_line(line, stroke, 6.0 * z.max(0.5), 4.0 * z.max(0.5));
    let arrow = |tip: Pos2, back: Pos2, stroke: Stroke| line_mark(paint, mark, tip, back, stroke, z, p.canvas);
    let end = outline(cx.canvas.over.and_then(|n| store.by_uuid(n)));
    if let (Some(end), Some(rect), true) = (end, target, landing.as_ref().is_some_and(Landing::takes)) {
        let line = archforge_diagram::route::between(archforge_diagram::Way::Straight, start, end, (0.5, 0.5), &[], &[]);
        let line: Vec<Pos2> = line.into_iter().map(|(x, y)| view.to_screen(x, y)).collect();
        let stroke = Stroke::new((1.5 * z).clamp(1.0, 3.0), p.accent);
        if let [.., back, tip] = line.as_slice() {
            arrow(*tip, *back, stroke);
        }
        if dashed {
            paint.extend(dashes(&line, stroke));
        } else {
            paint.add(egui::Shape::line(line, stroke));
        }
        paint.rect_stroke(rect.expand(4.0), 4.0, Stroke::new(1.5, p.accent), StrokeKind::Inside);
        return;
    }
    let (x, y) = start.exit(view.to_canvas(pointer));
    let ink = if landing.is_some_and(|landing| landing.forbidden()) { p.text_muted } else { p.accent };
    let (from, stroke) = (view.to_screen(x, y), Stroke::new((1.2 * z).clamp(1.0, 2.5), ink));
    paint.extend(dashes(&[from, pointer], stroke));
    arrow(pointer, from, stroke);
}

pub(crate) fn drag_words(cx: &CtxRef) -> Option<[String; 2]> {
    let over = cx.canvas.over;
    let landing = match cx.canvas.gesture.as_ref()? {
        Gesture::Connect { from_node, .. } => landing(cx, *from_node, over),
        Gesture::Reconnect { element, source, .. } => end_landing(cx, *element, *source, over),
        _ => None,
    };
    landing.map(Landing::words)
}

pub(crate) fn joins_figures(store: &Store, line: Obj) -> bool {
    is_include(store, line) || participations::is_drawn_between_both(store, line)
}

pub(crate) fn moves_onto(store: &Store, line: Obj) -> String {
    if is_include(store, line) {
        tr("Drag onto another use case to move this end")
    } else {
        tr("Drag onto another actor or use case to move this end")
    }
}
