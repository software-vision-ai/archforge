use archforge_mof::{Obj, Store};
use archforge_shell_api::cx::CtxRef;
use archforge_shell_api::i18n::{fmt, tr, tr_ctx};
use archforge_shell_api::notation_ui::Detail;
use archforge_shell_api::panels::PATH_SEP;
use archforge_uml::inclusions::{self, Choice, Kept, Problem};

use crate::uml_roles::{Kind, Role};
use crate::uml_use_case_lines::{inclusion_problem, inclusion_refused};

const ROLES: [Role; 2] = [
    Role { key: "including", label: || tr("Including use case"), gone: || tr("The including use case you picked was removed in the meantime.") },
    Role { key: "included", label: || tr("Included use case"), gone: || tr("The included use case you picked was removed in the meantime.") },
];

pub(crate) struct Including;

impl Kind for Including {
    fn id(&self) -> &'static str {
        "workspace.properties.include"
    }

    fn roles(&self) -> &'static [Role; 2] {
        &ROLES
    }

    fn ends(&self, store: &Store, i: Obj) -> Option<[Obj; 2]> {
        let (including, included) = (store.class_of(i).ok() == Some(archforge_uml::INCLUDE)).then(|| inclusions::ends(store, i))?;
        Some([including?, included?])
    }

    fn source(&self, _: &Store, _: Obj) -> Option<usize> {
        Some(0)
    }

    fn offered(&self, store: &Store, i: Obj, side: usize, across: Obj) -> Vec<(Obj, Option<String>)> {
        let (kept, again) = match side {
            0 => (Kept::Included(across), tr("includes it already")),
            _ => (Kept::Including(across), tr("included already")),
        };
        let choice = Choice::of(store, kept, Some(i));
        let written = self.ends(store, i).filter(|ends| ends.get(1 - side) == Some(&across)).and_then(|ends| ends.get(side).copied());
        let why = |goal: Obj| choice.problem(goal).filter(|_| Some(goal) != written).map(|problem| in_short(problem, &again));
        archforge_uml::use_cases::all(store).into_iter().map(|goal| (goal, why(goal))).collect()
    }

    fn refused(&self, cx: &CtxRef, i: Obj, [including, included]: [Obj; 2]) -> Option<String> {
        let problem = inclusion_problem(cx, Kept::Included(included), Some(i), including)?;
        inclusion_refused(cx, &problem, [including, included])
    }

    fn sentence(&self, picked: bool, [including, included]: [&str; 2]) -> String {
        let words = if picked {
            tr("After Apply, {including} uses the behaviour of {included}.")
        } else {
            tr("{including} uses the behaviour of {included}.")
        };
        fmt(&words, &[("including", including), ("included", included)])
    }

    fn pick_first(&self) -> String {
        tr("Pick another use case first")
    }

    fn moves_hint(&self) -> String {
        tr("Drag a line end onto another use case.")
    }
}

pub(crate) fn in_short(problem: Problem, again: &str) -> String {
    match problem {
        Problem::Itself => tr_ctx("use case", "itself"),
        Problem::Again(_) => again.to_string(),
        Problem::Circle(_) => tr("would create a cycle"),
    }
}

pub(crate) fn detail(store: &Store, i: Obj) -> Option<Detail> {
    let [including, _] = Including.ends(store, i)?;
    let named = !archforge_core::name_of(store, i).is_empty();
    Some(Detail { kind: if named { tr("Include") } else { String::new() }, way: crate::uml_use_cases::owner_path(store, including), sep: PATH_SEP })
}
