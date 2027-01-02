use archforge_diagram::commands::nodes_showing;
use archforge_mof::{Obj, Store, Uuid, name_key};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::editing::stands_for;
use archforge_shell_api::i18n::{fmt, tr, tr_ctx};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::owner_names::Step;
use archforge_uml::inclusions::{Choice as Judged, Kept};

use crate::uml_choose::{self, Asks, Choice, Words};
use crate::uml_inclusion::in_short;
use crate::uml_relate::{On, Relate, TOOL};
use crate::uml_use_case_lines::{self, is_goal};

#[derive(Debug)]
struct Included {
    diagram: Uuid,
    including: Uuid,
}

impl Included {
    fn source(&self, store: &Store) -> Option<(Obj, Obj)> {
        let (d, goal) = (store.by_uuid(self.diagram)?, store.by_uuid(self.including)?);
        (!nodes_showing(store, d, goal).is_empty()).then_some((d, goal))
    }
}

impl Choice for Included {
    fn id(&self) -> &'static str {
        "workspace.choose-target"
    }

    fn words(&self, uis: &[&'static dyn NotationUi], store: &Store) -> Words {
        let from = store.by_uuid(self.including).map(|goal| Step::read(uis, store, goal, None).name).unwrap_or_default();
        Words {
            title: tr("Include a use case"),
            line: fmt(&tr("From {name}"), &[("name", &from)]),
            search: tr("Find a use case"),
            nothing: tr("This diagram shows no other use case. Cancel, and place the one to include on the diagram first."),
            no_match: tr("No use case matches. Type another name or owner."),
            asks: Some(Asks {
                heading: tr("Choose the included goal"),
                reach: tr("Choose a goal"),
                confirm: tr_ctx("button", "Include"),
                gone: tr("The chosen use case is no longer on this diagram."),
            }),
        }
    }

    fn offered(&self, store: &Store) -> Vec<(Obj, Option<String>)> {
        let Some((d, including)) = self.source(store) else { return Vec::new() };
        let shown = |goal: &Obj| *goal != including && !nodes_showing(store, d, *goal).is_empty();
        let mut goals: Vec<Obj> = archforge_uml::use_cases::all(store).into_iter().filter(shown).collect();
        goals.sort_by_cached_key(|goal| name_key(&archforge_core::name_of(store, *goal)));
        let judged = Judged::of(store, Kept::Including(including), None);
        let why = |problem| in_short(problem, &tr("included already"));
        goals.into_iter().map(|goal| (goal, judged.problem(goal).map(why))).collect()
    }

    fn over(&self, store: &Store) -> Option<String> {
        if store.by_uuid(self.diagram).is_none() {
            return Some(tr("The diagram was removed, so nothing was included."));
        }
        self.source(store).is_none().then(|| tr("The including use case is no longer on this diagram, so nothing was included."))
    }

    fn chosen(&self, cx: &mut Ctx, id: Uuid) {
        let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
        let Some((d, including)) = self.source(store) else { return };
        let figure = |goal: Obj| nodes_showing(store, d, goal).first().and_then(|node| store.uuid(*node).ok());
        let (Some(from), Some(to)) = (figure(including), store.by_uuid(id).and_then(figure)) else { return };
        uml_use_case_lines::draw(cx, d, from, Some(to));
        cx.canvas.tool = Tool::Select;
    }
}

pub(crate) fn open(cx: &mut Ctx, d: Obj) -> bool {
    let drawing = cx.canvas.tool == Tool::Connect(TOOL) && cx.canvas.gesture.is_none() && !cx.looking_only;
    if !drawing || On::UseCases.chosen(cx.notation_states) != Relate::Include {
        return false;
    }
    let Some(session) = cx.session.as_ref() else { return false };
    let (store, [chosen]) = (session.doc(), session.view().selection.as_slice()) else { return false };
    let goal = stands_for(store, *chosen);
    let (Ok(diagram), Ok(including), true) = (store.uuid(d), store.uuid(goal), is_goal(store, goal)) else { return false };
    let target = Included { diagram, including };
    let shown = target.source(store).is_some();
    if shown {
        uml_choose::open(cx, Box::new(target));
    }
    shown
}
