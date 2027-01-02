use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::{Detail, Subject};
use archforge_shell_api::panels::{self, FIELD, Look, PATH_SEP, button_in, name_field_as_cx, refusal};
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::participations::{self, Participation};
use egui::{Pos2, Rect, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_panel::package_parts;
use crate::uml_roles::{Kind, Role};
use crate::ux::{self, Palette, types};

const NO_DIRECTION: &str = "workspace.properties.association.direction.remove";
const NO_AGGREGATION: &str = "workspace.properties.association.aggregation.remove";

const ROLES: [Role; 2] = [
    Role { key: "actor", label: || tr("Actor"), gone: || tr("The actor you picked was removed in the meantime.") },
    Role { key: "use-case", label: || tr("Use case"), gone: || tr("The use case you picked was removed in the meantime.") },
];

pub(crate) struct Participating;

impl Kind for Participating {
    fn id(&self) -> &'static str {
        "workspace.properties.association"
    }

    fn roles(&self) -> &'static [Role; 2] {
        &ROLES
    }

    fn ends(&self, store: &Store, a: Obj) -> Option<[Obj; 2]> {
        participations::of(store, a).map(|of| [of.actor, of.goal])
    }

    fn source(&self, store: &Store, a: Obj) -> Option<usize> {
        let actor_first = archforge_uml::figures::member_ends(store, a)?[0] == participations::of(store, a)?.actor_end;
        Some(usize::from(!actor_first))
    }

    fn offered(&self, store: &Store, a: Obj, side: usize, across: Obj) -> Vec<(Obj, Option<String>)> {
        let Some(of) = participations::of(store, a) else { return Vec::new() };
        let all: Vec<Obj> = match side {
            0 => archforge_uml::commands::all_packages(store).into_iter().flat_map(|package| archforge_uml::actors::actors(store, package)).collect(),
            _ => archforge_uml::use_cases::all(store),
        };
        let (end, other) = if side == 0 { (of.actor_end, of.goal_end) } else { (of.goal_end, of.actor_end) };
        let taken = |onto: Obj| participations::ends_problem(store, a, [(end, onto), (other, across)]).is_some();
        all.into_iter().map(|onto| (onto, taken(onto).then(|| tr("associated already")))).collect()
    }

    fn refused(&self, cx: &CtxRef, a: Obj, onto: [Obj; 2]) -> Option<String> {
        let store = cx.session.as_ref()?.doc();
        let of = participations::of(store, a)?;
        let problem = participations::ends_problem(store, a, [(of.actor_end, onto[0]), (of.goal_end, onto[1])])?;
        Some(panels::said(cx.notation_uis, &problem.reason(store)).unwrap_or_else(|| problem.why(store, onto[0], onto[1])))
    }

    fn sentence(&self, picked: bool, [actor, goal]: [&str; 2]) -> String {
        let words = if picked { tr("After Apply, {actor} participates in {goal}.") } else { tr("{actor} participates in {goal}.") };
        fmt(&words, &[("actor", actor), ("goal", goal)])
    }

    fn pick_first(&self) -> String {
        tr("Pick another actor or use case first")
    }

    fn moves_hint(&self) -> String {
        crate::uml_relate::moves_hint()
    }

    fn above(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: Pos2, width: f32, subject: &Subject) -> f32 {
        name_field_as_cx(cx, ui, p, at, width, subject, "uml.relationship.rename", "relationship", "workspace.properties.name");
        at.y + 17.0 + FIELD + 12.0
    }

    fn below(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, id: Uuid, called: [&str; 2]) -> f32 {
        let given = cx.session.as_ref().and_then(|s| {
            let a = s.doc().by_uuid(id)?;
            Some(given(s.doc(), a, participations::of(s.doc(), a)?, called))
        });
        given_rows(cx, ui, p, at, id, &given.unwrap_or_default())
    }
}

pub(crate) fn detail(store: &Store, o: Obj) -> Option<Detail> {
    participations::of(store, o)?;
    let named = !archforge_core::name_of(store, o).is_empty();
    let way = archforge_uml::commands::package_of(store, o).map(|package| package_parts(store, package)).unwrap_or_default();
    Some(Detail { kind: if named { tr("Association") } else { String::new() }, way, sep: PATH_SEP })
}

struct Given {
    id: &'static str,
    words: Vec<String>,
    ends: Vec<usize>,
    remove: String,
    set: (&'static str, Json),
}

fn given(store: &Store, a: Obj, of: Participation, called: [&str; 2]) -> Vec<Given> {
    let ends = [of.actor_end, of.goal_end];
    let in_file = archforge_uml::figures::member_ends(store, a).unwrap_or(ends);
    let chosen = |which: [bool; 2]| -> Vec<usize> {
        let on = ends.iter().zip(which).filter(|(_, on)| *on);
        on.filter_map(|(end, _)| in_file.iter().position(|e| e == end)).collect()
    };
    let navigable = ends.map(|end| archforge_uml::figures::navigable(store, a, end));
    let direction = match navigable {
        [false, false] => None,
        [true, true] => Some(tr("It has a direction to both ends.")),
        [to_actor, _] => Some(fmt(&tr("It has a direction, to {name}."), &[("name", if to_actor { called[0] } else { called[1] })])),
    };
    let aggregated = ends.map(|end| crate::uml_relate::aggregation(store, end));
    let held = aggregated.iter().enumerate().filter_map(|(part, kind)| {
        let words = match kind {
            0 => return None,
            1 => tr("It is an aggregation: {whole} is the whole, {part} its part."),
            _ => tr("It is a composition: {whole} is the whole, {part} its part."),
        };
        Some(fmt(&words, &[("whole", called[1 - part]), ("part", called[part])]))
    });
    let held: Vec<String> = held.collect();
    let of_direction = direction.map(|words| Given {
        id: NO_DIRECTION,
        words: vec![words],
        ends: chosen(navigable),
        remove: tr("Remove direction"),
        set: ("navigable", json!(false)),
    });
    let of_aggregation = (!held.is_empty()).then(|| Given {
        id: NO_AGGREGATION,
        words: held,
        ends: chosen(aggregated.map(|kind| kind > 0)),
        remove: if aggregated.contains(&2) { tr("Remove composition") } else { tr("Remove aggregation") },
        set: ("aggregation", json!("none")),
    });
    of_direction.into_iter().chain(of_aggregation).collect()
}

fn given_rows(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, id: Uuid, given: &[Given]) -> f32 {
    let mut y = at.top();
    for g in given {
        for words in &g.words {
            let set = ux::galley_rows(ui.painter(), words, types::SMALL, p.text_secondary, Some(at.width()), 6);
            let area = Rect::from_min_size(pos2(at.left(), y), vec2(at.width(), set.size().y));
            ui.painter().galley(area.min, set, p.text_secondary.into());
            widgets::name_text(ui.interact(area, egui_id(&format!("{}.said", g.id)), egui::Sense::hover()), words);
            y = area.bottom() + 8.0;
        }
        if !cx.looking_only {
            let (button, resp) = button_in(cx.registry, ui, p, g.id, pos2(at.left(), y), &g.remove, Look::Secondary, true, None);
            if resp.clicked() {
                take_away(cx, id, g);
            }
            y = button.bottom() + 16.0;
        }
    }
    y
}

fn take_away(cx: &mut Ctx, id: Uuid, given: &Given) {
    let Some(session) = cx.session.as_mut() else { return };
    let (field, value) = &given.set;
    let out = session.batch(&given.remove, |b| {
        for end in &given.ends {
            b.execute("uml.association.set-end", &json!({ "association": id.to_string(), "end": end, *field: value }))?;
        }
        Ok(())
    });
    cx.panels.notice = out.err().map(|e| refusal(cx.notation_uis, &e));
}
