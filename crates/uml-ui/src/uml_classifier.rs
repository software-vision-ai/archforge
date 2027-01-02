use archforge_mof::{ClassId, Obj, Store};
use egui::Rect;

use crate::uml_state::{uml, uml_mut};
use crate::uml_tool_menu::{self, Row, ToolMenu};
use crate::ux::{self, Icon, Palette, icons};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::i18n::tr;
use archforge_shell_api::kinds::KindTool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Classifier {
    #[default]
    Class,
    Interface,
    Enumeration,
    DataType,
    PrimitiveType,
    AssociationClass,
}

impl Classifier {
    pub const ALL: [Classifier; 5] =
        [Classifier::Class, Classifier::Interface, Classifier::Enumeration, Classifier::DataType, Classifier::PrimitiveType];
    pub(crate) const EVERY: [Classifier; 6] = [
        Classifier::Class,
        Classifier::Interface,
        Classifier::Enumeration,
        Classifier::DataType,
        Classifier::PrimitiveType,
        Classifier::AssociationClass,
    ];

    pub fn word(self) -> String {
        match self {
            Classifier::Class => tr("Class"),
            Classifier::Interface => tr("Interface"),
            Classifier::Enumeration => tr("Enumeration"),
            Classifier::DataType => tr("Data type"),
            Classifier::PrimitiveType => tr("Primitive type"),
            Classifier::AssociationClass => tr("Association class"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Classifier::Class => "class",
            Classifier::Interface => "interface",
            Classifier::Enumeration => "enumeration",
            Classifier::DataType => "data-type",
            Classifier::PrimitiveType => "primitive-type",
            Classifier::AssociationClass => "association-class",
        }
    }

    pub(crate) fn stem(self) -> &'static str {
        match self {
            Classifier::Class => "Class",
            Classifier::Interface => "Interface",
            Classifier::Enumeration => "Enumeration",
            Classifier::DataType => "DataType",
            Classifier::PrimitiveType => "PrimitiveType",
            Classifier::AssociationClass => "AssociationClass",
        }
    }

    pub fn tool_icon(self) -> &'static Icon {
        match self {
            Classifier::Class => &icons::TOOL_CLASS,
            Classifier::Interface => &icons::TOOL_INTERFACE,
            Classifier::Enumeration => &icons::TOOL_ENUMERATION,
            Classifier::DataType => &icons::TOOL_DATA_TYPE,
            Classifier::PrimitiveType => &icons::TOOL_PRIMITIVE_TYPE,
            Classifier::AssociationClass => &icons::ASSOCIATION_CLASS,
        }
    }

    pub(crate) fn icon(self) -> &'static Icon {
        match self {
            Classifier::Class => &icons::CLASS,
            Classifier::Interface => &icons::INTERFACE,
            Classifier::Enumeration => &icons::ENUMERATION,
            Classifier::DataType => &icons::DATA_TYPE,
            Classifier::PrimitiveType => &icons::PRIMITIVE_TYPE,
            Classifier::AssociationClass => &icons::ASSOCIATION_CLASS,
        }
    }

    pub(crate) fn metaclass(self) -> ClassId {
        match self {
            Classifier::Class => archforge_uml::CLASS,
            Classifier::Interface => archforge_uml::INTERFACE,
            Classifier::Enumeration => archforge_uml::ENUMERATION,
            Classifier::DataType => archforge_uml::DATA_TYPE,
            Classifier::PrimitiveType => archforge_uml::PRIMITIVE_TYPE,
            Classifier::AssociationClass => archforge_uml::ASSOCIATION_CLASS,
        }
    }

    pub(crate) fn of(store: &Store, o: Obj) -> Option<Classifier> {
        let c = store.class_of(o).ok()?;
        Classifier::EVERY.into_iter().find(|k| k.metaclass() == c)
    }

    pub(crate) fn add_command(self) -> &'static str {
        match self {
            Classifier::Class => "uml.class.add",
            Classifier::Interface => "uml.interface.add",
            Classifier::Enumeration => "uml.enumeration.add",
            Classifier::DataType => "uml.data-type.add",
            Classifier::PrimitiveType => "uml.primitive-type.add",
            Classifier::AssociationClass => "uml.association-class.add",
        }
    }

    pub(crate) fn rename_command(self) -> (&'static str, &'static str) {
        match self {
            Classifier::Class => ("uml.class.rename", "class"),
            Classifier::Interface => ("uml.interface.rename", "interface"),
            Classifier::Enumeration => ("uml.enumeration.rename", "enumeration"),
            Classifier::DataType => ("uml.data-type.rename", "data_type"),
            Classifier::PrimitiveType => ("uml.primitive-type.rename", "primitive_type"),
            Classifier::AssociationClass => ("uml.association-class.rename", "association_class"),
        }
    }

    pub(crate) fn move_command(self) -> (&'static str, &'static str) {
        match self {
            Classifier::Class => ("uml.class.move", "class"),
            Classifier::Interface => ("uml.interface.move", "interface"),
            Classifier::Enumeration => ("uml.enumeration.move", "enumeration"),
            Classifier::DataType => ("uml.data-type.move", "data_type"),
            Classifier::PrimitiveType => ("uml.primitive-type.move", "primitive_type"),
            Classifier::AssociationClass => ("uml.association-class.move", "association_class"),
        }
    }

    pub(crate) fn add_step(self) -> String {
        match self {
            Classifier::Class => tr("Add class"),
            Classifier::Interface => tr("Add interface"),
            Classifier::Enumeration => tr("Add enumeration"),
            Classifier::DataType => tr("Add data type"),
            Classifier::PrimitiveType => tr("Add primitive type"),
            Classifier::AssociationClass => tr("Add association class"),
        }
    }

    pub(crate) fn takes_members(self) -> bool {
        !matches!(self, Classifier::Enumeration | Classifier::PrimitiveType)
    }

    pub(crate) fn has_members(self) -> bool {
        self != Classifier::PrimitiveType
    }

    pub(crate) fn size(self) -> (f64, f64) {
        if self == Classifier::PrimitiveType { archforge_uml::PRIMITIVE_TYPE_SIZE } else { archforge_uml::CLASS_SIZE }
    }

    pub(crate) fn place_step(self) -> String {
        match self {
            Classifier::Class => tr("Place class"),
            Classifier::Interface => tr("Place interface"),
            Classifier::Enumeration => tr("Place enumeration"),
            Classifier::DataType => tr("Place data type"),
            Classifier::PrimitiveType => tr("Place primitive type"),
            Classifier::AssociationClass => tr("Place association class"),
        }
    }
}

pub(crate) fn tool_face(cx: &CtxRef, paint: &egui::Painter, b: Rect, ink: ux::Colour) {
    ux::icon_in(paint, b, uml(cx.notation_states).map(|uml| uml.classifier).unwrap_or_default().tool_icon(), ink);
}

#[derive(Clone, Copy)]
enum Pick {
    Kind(Classifier),
    Tool(&'static KindTool),
}

impl Pick {
    fn row(self) -> Row {
        match self {
            Pick::Kind(kind) => Row { key: kind.key(), word: kind.word(), icon: kind.icon() },
            Pick::Tool(tool) => Row { key: tool.key, word: tr(tool.hint), icon: tool.icon },
        }
    }
}

pub(crate) fn popover(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, anchor: Rect, also: &'static [KindTool]) {
    let picks: Vec<Pick> = Classifier::ALL.into_iter().map(Pick::Kind).chain(also.iter().map(Pick::Tool)).collect();
    let chosen = uml(cx.notation_states).map(|uml| uml.classifier).unwrap_or_default();
    let armed = picks.iter().position(|pick| matches!(pick, Pick::Tool(tool) if tool.arms() == cx.canvas.tool));
    let current = armed.or_else(|| picks.iter().position(|pick| matches!(pick, Pick::Kind(kind) if *kind == chosen))).unwrap_or(0);
    let menu = ToolMenu {
        id: "workspace.classifier",
        heading: Some(tr("Classifier")),
        width: 224.0,
        step: 36.0,
        rows: &picks.iter().map(|pick| pick.row()).collect::<Vec<_>>(),
        line_above: (!also.is_empty()).then_some(Classifier::ALL.len()),
        current,
    };
    let Some(pick) = uml_tool_menu::draw(cx, ui, p, r, anchor, &menu).and_then(|i| picks.get(i).copied()) else { return };
    cx.canvas.tool = match pick {
        Pick::Kind(kind) => {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.classifier = kind;
            }
            archforge_shell_api::canvas::Tool::Place(TOOL)
        }
        Pick::Tool(tool) => tool.arms(),
    };
}

pub(crate) fn takes_keys(key: &str) -> bool {
    key == KINDS
}

pub const KINDS: &str = "classifier-kinds";

pub const TOOL: &str = "classifier";
