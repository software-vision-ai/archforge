use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::DiagramKind;
use archforge_shell_api::notation_ui::{NotationStates, NotationUi};
use egui::Rect;

use crate::uml_choose::{self, Choice, Words};
use crate::uml_new_element;
use crate::uml_state::{uml, uml_mut};
use crate::uml_tool_menu::{self, Row, ToolMenu};
use crate::uml_use_case::UmlUseCaseKind;
use crate::ux::{Icon, Palette, icons};

pub const TOOL: &str = "system-boundary";
pub const KINDS: &str = "system-boundary-kinds";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum System {
    #[default]
    Existing,
    NewClass,
    NewComponent,
}

impl System {
    pub const ALL: [System; 3] = [System::Existing, System::NewClass, System::NewComponent];

    pub fn key(self) -> &'static str {
        match self {
            System::Existing => "existing",
            System::NewClass => "new-class",
            System::NewComponent => "new-component",
        }
    }

    pub fn word(self) -> String {
        match self {
            System::Existing => tr("Existing system"),
            System::NewClass => tr("New class"),
            System::NewComponent => tr("New component"),
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            System::Existing => &icons::SYSTEM_BOUNDARY,
            System::NewClass => &icons::CLASS,
            System::NewComponent => &icons::COMPONENT,
        }
    }

    pub(crate) fn choose(self, states: &mut NotationStates) {
        if let Some(uml) = uml_mut(states) {
            uml.system = self;
        }
    }
}

macro_rules! system_row {
    ($id:literal, $system:ident) => {
        archforge_shell_api::kinds::ModelRow {
            key: $id,
            word: || crate::uml_system::System::$system.word(),
            tool: archforge_shell_api::canvas::Tool::Place(crate::uml_system::TOOL),
            choice: Some(|states| crate::uml_system::System::$system.choose(states)),
        }
    };
}
pub(crate) use system_row;

pub(crate) fn chosen(states: &NotationStates) -> System {
    uml(states).map(|uml| uml.system).unwrap_or_default()
}

pub(crate) fn tool_hint(cx: &CtxRef) -> String {
    fmt(&tr("System boundary: {choice}"), &[("choice", &chosen(cx.notation_states).word())])
}

pub(crate) fn popover(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, anchor: Rect) {
    let was = chosen(cx.notation_states);
    let menu = ToolMenu {
        id: "workspace.system-boundary",
        heading: None,
        width: 270.0,
        step: 34.0,
        rows: &System::ALL.map(|system| Row { key: system.key(), word: system.word(), icon: system.icon() }),
        line_above: None,
        current: System::ALL.iter().position(|system| *system == was).unwrap_or(0),
    };
    if let Some(system) = uml_tool_menu::draw(cx, ui, p, r, anchor, &menu).and_then(|i| System::ALL.get(i)) {
        system.choose(cx.notation_states);
        cx.canvas.tool = Tool::Place(TOOL);
    }
}

#[derive(Debug)]
struct Existing {
    diagram: Uuid,
    at: (f64, f64),
}

impl Choice for Existing {
    fn id(&self) -> &'static str {
        "workspace.choose-system"
    }

    fn words(&self, _: &[&'static dyn NotationUi], _: &Store) -> Words {
        Words {
            title: tr("Choose a system"),
            line: tr("Select a class or component from Models."),
            search: tr("Find a system"),
            nothing: tr("The model has no class and no component yet. Choose New class or New component in the menu of System boundary."),
            no_match: tr("No class or component matches. Type another name or package."),
            asks: None,
        }
    }

    fn offered(&self, store: &Store) -> Vec<(Obj, Option<String>)> {
        let systems = store.by_uuid(self.diagram).map(|d| archforge_uml::contexts::systems(store, d));
        systems.into_iter().flatten().map(|system| (system, None)).collect()
    }

    fn over(&self, store: &Store) -> Option<String> {
        store.by_uuid(self.diagram).is_none().then(|| tr("The diagram was removed, so no system was placed."))
    }

    fn chosen(&self, cx: &mut Ctx, id: Uuid) {
        if let Some(d) = cx.session.as_ref().and_then(|s| s.doc().by_uuid(self.diagram)) {
            UmlUseCaseKind.drop(cx, d, id, self.at);
        }
    }
}

pub(crate) fn place(cx: &mut Ctx, d: Obj, at: (f64, f64)) {
    let made = match chosen(cx.notation_states) {
        System::Existing => {
            let Some(diagram) = cx.session.as_ref().and_then(|s| s.doc().uuid(d).ok()) else { return };
            cx.canvas.tool = Tool::Select;
            return uml_choose::open(cx, Box::new(Existing { diagram, at }));
        }
        System::NewClass => uml_new_element::CLASS,
        System::NewComponent => uml_new_element::COMPONENT,
    };
    uml_new_element::open(cx, made, d, at);
}
