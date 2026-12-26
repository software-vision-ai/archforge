//! The UML use case diagram's kind (UML 2.5.1, 18) as the shell shows it: its card, its group and
//! its words, and how New diagram makes one. A use case diagram shows no element yet, so the kind
//! brings no tool and no gesture of its own: the canvas offers select, pan, zoom, notes and undo.

use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::{DiagramKind, Home, KindTool, MenuRow, ModelRow, OwnerFace, OwnerGone};
use egui::{Painter, Rect, Shape, Stroke, StrokeKind, vec2};
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_ui::{UmlKind, home_name, new_package};
use crate::ux::{Icon, Palette, icons};

/// The UML use case diagram in the shell. What it is of, its context, is chosen among the model's
/// packages and classifiers one may be of ([`archforge_uml::contexts`], AR-992).
pub struct UmlUseCaseKind;

/// The icon and the word of the element `o` a use case diagram may be of, by its metaclass.
fn context_face(store: &Store, o: Obj) -> OwnerFace {
    if let Some(kind) = Classifier::of(store, o) {
        return OwnerFace { icon: kind.icon(), word: kind.word() };
    }
    let (icon, word) = match store.class_of(o).ok() {
        Some(archforge_uml::MODEL) => (&icons::PACKAGE, tr("Model")),
        Some(archforge_uml::COMPONENT) => (&icons::COMPONENT, tr("Component")),
        Some(archforge_uml::USE_CASE) => (&icons::USE_CASE_DIAGRAM, tr("Use case")),
        Some(archforge_uml::ACTIVITY) => (&icons::ACTIVITY, tr("Activity")),
        Some(archforge_uml::INTERACTION) => (&icons::INTERACTION, tr("Interaction")),
        Some(archforge_uml::STATE_MACHINE) => (&icons::STATE_MACHINE, tr("State machine")),
        _ => (&icons::PACKAGE, tr("Package")),
    };
    OwnerFace { icon, word }
}

impl DiagramKind for UmlUseCaseKind {
    fn kind(&self) -> &'static str {
        archforge_uml::USE_CASE_DIAGRAM
    }

    fn tools(&self) -> &'static [KindTool] {
        &[]
    }

    fn menu_rows(&self) -> &'static [&'static [ModelRow]] {
        &[]
    }

    fn word(&self) -> String {
        tr("UML use case diagram")
    }

    fn group_word(&self) -> String {
        tr("UML use case diagrams")
    }

    fn description(&self) -> String {
        tr("Actors, goals and system boundaries.")
    }

    fn new_word(&self) -> String {
        tr("New UML use case diagram")
    }

    /// An actor joined to a goal inside a system's boundary.
    fn sketch(&self, paint: &Painter, p: &Palette, r: Rect) {
        let at = |x: f32, y: f32| r.center() + vec2(x - 83.0, y - 50.0);
        paint.rect_stroke(Rect::from_min_size(at(66.0, 19.0), vec2(80.0, 66.0)), 0.0, Stroke::new(1.0, p.text_secondary), StrokeKind::Inside);
        let ink = Stroke::new(1.5, p.text);
        paint.circle_stroke(at(29.0, 36.0), 4.25, ink);
        for (from, to) in [
            ((29.0, 42.0), (29.0, 57.0)),
            ((19.0, 48.0), (39.0, 48.0)),
            ((21.0, 69.0), (29.0, 57.0)),
            ((29.0, 57.0), (37.0, 69.0)),
            ((39.0, 48.0), (78.0, 52.0)),
        ] {
            paint.line_segment([at(from.0, from.1), at(to.0, to.1)], ink);
        }
        let (goal, radius) = (at(106.0, 52.0), vec2(27.25, 11.25));
        paint.add(Shape::ellipse_filled(goal, radius, p.surface));
        paint.add(Shape::ellipse_stroke(goal, radius, Stroke::new(1.5, p.accent)));
    }

    fn icon(&self) -> &'static Icon {
        &icons::USE_CASE_DIAGRAM
    }

    fn owner_word(&self) -> String {
        tr("Context")
    }

    fn new_owner(&self) -> String {
        UmlKind.new_owner()
    }

    fn new_owner_in(&self, store: &Store) -> String {
        UmlKind.new_owner_in(store)
    }

    fn home(&self, store: &Store) -> Option<Home> {
        UmlKind.home(store)
    }

    fn owners(&self, store: &Store) -> Vec<Obj> {
        archforge_uml::contexts::all(store)
    }

    fn owner_face(&self) -> Option<fn(&Store, Obj) -> OwnerFace> {
        Some(context_face)
    }

    /// A context removed while New diagram is open is never swapped for another: the dialog asks.
    fn owner_gone(&self, called: &str) -> Option<OwnerGone> {
        let why = fmt(&tr("{name} was removed. Choose another context."), &[("name", called)]);
        Some(OwnerGone { ask: tr("Choose a context"), why })
    }

    /// The element selected, or the nearest one holding it that a diagram may be of.
    fn owner_of(&self, store: &Store, selected: Obj) -> Option<Obj> {
        archforge_uml::contexts::nearest(store, selected)
    }

    fn add_owner(&self, cx: &mut Ctx, name: &str) -> Result<String, String> {
        UmlKind.add_owner(cx, name)
    }

    /// A package, or the project's root while the model has none, made with the diagram.
    fn new_owner_command(&self, store: &Store, name: &str) -> Option<(&'static str, serde_json::Value)> {
        Some(new_package(store, name))
    }

    /// The diagram is named after its context until the user types a name.
    fn name_follows_owner(&self) -> bool {
        true
    }

    /// The project's, for the root still to be made, which takes it.
    fn new_owner_name(&self, store: &Store) -> Option<String> {
        home_name(store)
    }

    fn takes_part(&self, _: &Store, _: Obj) -> bool {
        false
    }

    /// Nothing from Models goes on a use case diagram: `diagram.place` refuses it, and the canvas
    /// says why.
    fn drop(&self, cx: &mut Ctx, d: Obj, element: Uuid, (x, y): (f64, f64)) {
        let Some(diagram) = cx.session.as_ref().and_then(|s| s.doc().uuid(d).ok()) else { return };
        let params = json!({ "diagram": diagram.to_string(), "element": element.to_string(), "x": x.round(), "y": y.round() });
        cx.canvas.notice = archforge_shell_api::panels::run_cx(cx, "diagram.place", params).err();
    }

    fn place(&self, _: &mut Ctx, _: &'static str, _: Obj, _: f64, _: f64) {}

    fn connect(&self, _: &mut Ctx, _: &'static str, _: Obj, _: Uuid, _: Uuid) {}

    fn connect_to_new(&self, _: &mut Ctx, _: &'static str, _: Obj, _: Uuid, _: f64, _: f64) {}

    fn rename(&self, _: &mut Ctx, _: Uuid, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn open(&self, _: &mut Ctx, _: Uuid, _: Option<usize>) {}

    fn menu(&self, _: &Store, _: Obj, _: bool) -> Option<Vec<MenuRow>> {
        None
    }
}
