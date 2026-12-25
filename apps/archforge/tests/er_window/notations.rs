//! The window tests that ask both notations: the shell asking ER and UML the same thing, each
//! answering its own way (their kinds' presses, keys, overlays, removals and badges, their words
//! and refusals), and the shell's own behaviour shown on both.

use super::*;

/// A draft left on the element selected before and refused when the selection moves on names
/// that element at the panel's foot, so it is not read as about the one shown, until the selection
/// moves again; a description's draft stays on its element. An association's ends too, which have
/// no name. In light and dark (AR-417).
#[test]
fn a_draft_refused_as_the_selection_moves_on_names_its_element() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _host, class, table) = described_project(theme);
        let select = |h: &mut Harness<'static, Shell>, id: String| {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
            h.run();
        };
        select(&mut h, class.to_string());
        h.state_mut().panels.description =
            Some(archforge_shell_api::panels::DescriptionDraft { target: class, text: "a\u{7}b".into(), refused: false });
        select(&mut h, table.to_string());
        let notice = h.state().panels.notice.clone().unwrap_or_default();
        assert!(notice.starts_with("Not kept on Order: ") && notice.contains("control"), "{theme:?}: {notice}");
        assert!(painted(&h).contains(&notice), "{theme:?}: at the panel's foot");
        assert!(h.state().panels.description.as_ref().is_some_and(|d| d.target == class && d.refused), "{theme:?}: the draft stays");
        select(&mut h, class.to_string());
        assert_eq!(h.state().panels.notice, None, "{theme:?}: gone with the next selection");
        let (mut h, made) = modifiers_sample(theme);
        select(&mut h, made["holds"].clone());
        uml_of_mut(h.state_mut()).ends.as_mut().unwrap().role[1] = "a\u{7}b".into();
        select(&mut h, made["Order"].clone());
        let notice = h.state().panels.notice.clone().unwrap_or_default();
        assert!(notice.starts_with("Not kept on the element selected before: "), "{theme:?}: {notice}");
    }
}

/// The diagram commands' refusals are said in the chosen language: placing with no diagram, an
/// element a class diagram does not show, one outside it and one shown already, a text set on a box
/// that shows an element or on an element that is no box, and a note's link routed; so are the
/// other ids and kinds, places, sizes, nesting, bends and a notation's elements it does not remove.
/// In a window of the design's height, in light and dark (AR-439).
#[test]
fn a_diagram_refusal_is_said_in_the_chosen_language() {
    use archforge_engine::Reason;
    use archforge_ui_egui::i18n::{fmt, tr};
    use serde_json::json;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let run = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| archforge_ui_egui::testing::run(h.state_mut(), cmd, p);
        let refused = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| run(h, cmd, p).err().unwrap_or_default();
        let id = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| run(h, cmd, p).unwrap()["id"].as_str().unwrap().to_string();
        let order = named(&h, archforge_uml::CLASS, "Order").to_string();
        let d = h.state().canvas.active.unwrap().to_string();
        let place = |element: &str| json!({ "diagram": d, "element": element, "x": 0, "y": 0 });
        let no_diagram = refused(&mut h, "diagram.place", json!({ "diagram": "", "element": order }));
        assert_eq!(no_diagram, "Es ist kein Diagramm angegeben. Geben Sie seine ID an.", "{theme:?}: the language is German");
        let status = id(&mut h, "uml.attribute.add", json!({ "class": order, "name": "status" }));
        let unshown = fmt(&tr("A diagram of this kind does not show {name}."), &[("name", "status")]);
        assert_eq!(refused(&mut h, "diagram.place", place(&status)), unshown, "{theme:?}");
        let profile = id(&mut h, "uml.profile.add", json!({ "name": "Persistence" }));
        let entity = id(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
        let outside = fmt(&tr("{name} is outside what this diagram shows."), &[("name", "Entity")]);
        assert_eq!(refused(&mut h, "diagram.place", place(&entity)), outside, "{theme:?}");
        let shown = fmt(&tr("This diagram shows {name} already."), &[("name", "Order")]);
        assert_eq!(refused(&mut h, "diagram.place", place(&order)), shown, "{theme:?}");
        let own = tr("This box shows an element and draws its text. Only a note takes a text of its own.");
        assert_eq!(refused(&mut h, "diagram.set-text", json!({ "node": nodes["Order"], "text": "x" })), own, "{theme:?}");
        let not_box = fmt(&tr("{name} is not a box on a diagram."), &[("name", "Order")]);
        assert_eq!(refused(&mut h, "diagram.set-text", json!({ "node": order, "text": "x" })), not_box, "{theme:?}");
        let note = id(&mut h, "diagram.note", json!({ "diagram": d, "text": "Hinweis", "x": 0, "y": 0 }));
        let link = id(&mut h, "diagram.link-note", json!({ "diagram": d, "note": note, "target": nodes["Order"] }));
        let straight = tr("A note's link is a straight line and does not bend.");
        assert_eq!(refused(&mut h, "diagram.route", json!({ "edge": link, "points": [] })), straight, "{theme:?}");
        // The rest, which a file or a caller gives, said from the reason alone.
        let said = |r: Reason| archforge_shell_api::panels::said(SCREENS.notation_uis(), &r).unwrap_or_default();
        let size = [("min", "20"), ("max", "10000")];
        for (reason, words) in [
            (Reason::IdEmpty { kind: "node" }, tr("No box is given. Give its id.")),
            (Reason::IdEmpty { kind: "edge" }, tr("No line is given. Give its id.")),
            (Reason::IdEmpty { kind: "label" }, tr("No label is given. Give its id.")),
            (Reason::NotA { kind: "diagram", name: "N".into() }, fmt(&tr("{name} is not a diagram."), &[("name", "N")])),
            (Reason::NotA { kind: "edge", name: "N".into() }, fmt(&tr("{name} is not a line on a diagram."), &[("name", "N")])),
            (Reason::NotA { kind: "label", name: "N".into() }, fmt(&tr("{name} is not a label on a line."), &[("name", "N")])),
            (Reason::CoordinateNotANumber { axis: "x" }, fmt(&tr("The {axis} is not a number."), &[("axis", "x")])),
            (
                Reason::CoordinateTooFar { axis: "y" },
                fmt(&tr("The {axis} is farther than {max} from the origin."), &[("axis", "y"), ("max", "1000000")]),
            ),
            (Reason::SizeOutOfRange { side: "width" }, fmt(&tr("The width is not between {min} and {max}."), &size)),
            (Reason::SizeOutOfRange { side: "height" }, fmt(&tr("The height is not between {min} and {max}."), &size)),
            (Reason::OtherDiagram, tr("That box is on another diagram.")),
            (Reason::TooMany { kind: "nesting level", max: 16 }, fmt(&tr("Boxes nest at most {max} deep."), &[("max", "16")])),
            (Reason::TooMany { kind: "waypoint", max: 256 }, fmt(&tr("A line bends at most {max} times."), &[("max", "256")])),
            (Reason::NotRemovable { notation: "ER" }, fmt(&tr("{notation} elements cannot be removed yet."), &[("notation", "ER")])),
        ] {
            assert_eq!(said(reason), words, "{theme:?}");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// A list of elements selected or removed, or an element described, that a shared command refuses
/// is said in the chosen language: no list of ids, an empty id, an empty list to remove, an element
/// named twice, an id of no element, and a diagram, which belongs to no notation, removed or
/// described; a notation's elements it does not describe said from the reason alone. In light and
/// dark (AR-517).
#[test]
fn a_shared_commands_element_refused_is_said_in_the_chosen_language() {
    use serde_json::json;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let order = named(&h, archforge_uml::CLASS, "Order").to_string();
        let d = h.state().canvas.active.unwrap();
        let st = h.state().session.as_ref().unwrap().doc();
        let not_of = format!("{} ist kein Element einer Notation dieses Projekts.", archforge_core::name_of(st, st.by_uuid(d).unwrap()));
        let d = d.to_string();
        let mut refused = |cmd: &str, p: serde_json::Value| archforge_ui_egui::testing::run(h.state_mut(), cmd, p).err().unwrap_or_default();
        assert_eq!(refused("view.select", json!({ "ids": [7] })), "Geben Sie die Elemente als Liste von IDs an.", "{theme:?}");
        assert_eq!(refused("view.select", json!({ "ids": [""] })), "Es ist kein Element angegeben. Geben Sie seine ID an.", "{theme:?}");
        assert_eq!(refused("element.remove", json!({ "ids": [] })), "Geben Sie mindestens ein Element an.", "{theme:?}");
        let twice = "Ein Element ist zweimal genannt. Jedes Element nur einmal nennen.";
        assert_eq!(refused("element.remove", json!({ "ids": [&order, &order] })), twice, "{theme:?}");
        assert_eq!(refused("element.describe", json!({ "element": "nope" })), "Es gibt kein Element mit der ID nope.", "{theme:?}");
        assert_eq!(refused("element.remove", json!({ "ids": [&d] })), not_of, "{theme:?}");
        assert_eq!(refused("element.describe", json!({ "element": &d })), not_of, "{theme:?}");
        let undescribed = archforge_shell_api::panels::said(SCREENS.notation_uis(), &archforge_engine::Reason::NotDescribable { notation: "ER" });
        assert_eq!(undescribed.as_deref(), Some("ER-Elemente lassen sich noch nicht beschreiben."), "{theme:?}");
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// The engine's own refusals are said in the chosen language: a command not available now by its
/// reason, a reason the catalogues don't hold in the engine's words, a gesture under way, undo
/// inside another change and a session that could not be put back, each in its sentence, and an
/// unknown command, a parameter refused and an internal error as one sentence that repeats no
/// engine text. In light and dark (AR-440). A change made for another revision of the model, or for
/// none, is said in its sentence too (AR-574), as is each way a package's default diagram binding
/// can be unsound, with the choice that mends it (AR-576), and a diagram a package's binding keeps,
/// its own default or another element's diagram, with the package named (AR-578), as are a nested
/// package's diagrams that cannot move up to a parent with no UML structure diagram yet or no valid default
/// (AR-673). Each package move
/// or rename the root package or the package Types refuses is said in its own sentence (AR-563), as
/// is a default diagram chosen for no package, for something that is none or among another
/// element's diagrams (AR-580), and a default's replacement that is the diagram removed, is no
/// other diagram of the same kind of its package, or is named for a diagram that is no default,
/// each in a sentence of its own that speaks of replacing, not of choosing a default (AR-640), and
/// one given both as another diagram and as a new one, or a new one's name that is no text (AR-641).
/// A relationship chosen to reuse that does not join its two elements, or no longer does, is said
/// with the choice to make again when others remain, and as such when none does (AR-699).
#[test]
fn an_engine_refusal_is_said_in_the_chosen_language() {
    use archforge_engine::EngineError;
    use serde_json::json;
    let internal = "Dies war wegen eines internen Fehlers nicht möglich. Es wurde nichts geändert.";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let refused = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| {
            archforge_ui_egui::testing::run(h.state_mut(), cmd, p).err().unwrap_or_default()
        };
        let fill = json!({ "ids": [&nodes["Order"]], "fill": "#3366cc" });
        archforge_ui_egui::testing::run(h.state_mut(), "diagram.style", fill.clone()).unwrap();
        assert_eq!(refused(&mut h, "edit.redo", json!({})), "Es gibt nichts zu wiederholen.", "{theme:?}");
        let unheld = EngineError::Disabled { id: "edit.redo".into(), reason: "a reason no catalogue holds" };
        assert_eq!(archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &unheld), "A reason no catalogue holds.", "{theme:?}");
        let session = h.state_mut().session.as_mut().unwrap();
        let in_batch = session.batch("Undo inside", |b| b.execute("edit.undo", &json!({})).map(|_| ())).unwrap_err();
        assert!(matches!(in_batch, EngineError::NotInBatch { .. }), "{theme:?}: {in_batch:?}");
        let said = "Rückgängig und Wiederholen können nicht Teil einer anderen Änderung sein.";
        assert_eq!(archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &in_batch), said, "{theme:?}");
        session.begin_interaction("er.schema.add").unwrap();
        let running = "Eine andere Änderung läuft noch. Versuchen Sie es erneut, sobald sie beendet ist.";
        assert_eq!(refused(&mut h, "diagram.style", fill.clone()), running, "{theme:?}");
        h.state_mut().session.as_mut().unwrap().cancel().unwrap();
        let poisoned = EngineError::Poisoned { message: "the rollback failed".into() };
        let reopen = "Das Modell konnte nach einem Fehler nicht wiederhergestellt werden. Öffnen Sie das Projekt erneut, um fortzufahren.";
        assert_eq!(archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &poisoned), reopen, "{theme:?}");
        assert_eq!(refused(&mut h, "no.such.command", json!({})), internal, "{theme:?}");
        assert_eq!(refused(&mut h, "diagram.style", json!({ "ids": [&nodes["Order"]], "shade": 1 })), internal, "{theme:?}");
        let stopped = EngineError::Internal { id: "diagram.style".into(), message: "a handler panicked".into() };
        assert_eq!(archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &stopped), internal, "{theme:?}");
        let at = archforge_engine::Revision { history: 2, revision: 5 };
        let stale = |expected| {
            let reason = archforge_engine::Reason::StaleRevision { expected, current: at };
            let error = archforge_engine::CommandError::about("expected_revision", "stale").because(reason);
            archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &EngineError::Failed { id: "uml.package.default.set".into(), error })
        };
        let changed = "Das Modell hat sich geändert, seit es gelesen wurde, oder ein anderes Projekt wurde gelesen. \
                       Lesen Sie es erneut und versuchen Sie es noch einmal. Es wurde nichts geändert.";
        assert_eq!(stale(Some(archforge_engine::Revision { revision: 4, ..at })), changed, "{theme:?}");
        let none = "Die Änderung gibt nicht an, für welchen Stand des Modells sie gedacht ist. \
                    Lesen Sie das Modell und versuchen Sie es noch einmal. Es wurde nichts geändert.";
        assert_eq!(stale(None), none, "{theme:?}");
        use archforge_engine::BindingFault::{DeadTarget, Duplicate, Missing, WrongKind, WrongOwner};
        let unsound = [Missing, Duplicate, DeadTarget, WrongKind, WrongOwner].map(|fault| {
            let error =
                archforge_engine::CommandError::about("package", "unsound").because(archforge_engine::Reason::InvalidBinding { fault, own: true });
            archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &EngineError::Failed { id: "uml.package.default.get".into(), error })
        });
        let missing = "Das Paket hat UML-Strukturdiagramme, aber keines ist sein Standarddiagramm. Wählen Sie eines davon als Standarddiagramm.";
        assert_eq!(unsound[0], missing, "{theme:?}");
        let mut distinct = unsound.to_vec();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), 5, "{theme:?}: each fault its own sentence {unsound:?}");
        assert!(unsound.iter().all(|s| s.contains("Standarddiagramm")), "{theme:?}: {unsound:?}");
        let kept = |fault| {
            let reason = archforge_engine::Reason::DefaultDiagramOf { package: "Vertrieb".into(), fault, own: true };
            let error = archforge_engine::CommandError::about("diagram", "kept").because(reason);
            archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &EngineError::Failed { id: "diagram.remove".into(), error })
        };
        let own = "Dieses Diagramm ist das Standarddiagramm von Vertrieb. \
                   Wählen Sie zuerst ein anderes UML-Strukturdiagramm als Standarddiagramm von Vertrieb.";
        assert_eq!(kept(None), own, "{theme:?}");
        let foreign = "Vertrieb hat das Diagramm eines anderen Elements als Standarddiagramm, daher bleibt dieses Diagramm. \
                       Wählen Sie zuerst eines seiner eigenen UML-Strukturdiagramme.";
        assert_eq!(kept(Some(WrongOwner)), foreign, "{theme:?}");
        // A nested package's diagrams that cannot move up: a parent with no UML structure diagram yet, or with no valid default (AR-673).
        let up = |fault, own| {
            let error = archforge_engine::CommandError::about("ids", "up").because(archforge_engine::Reason::ParentDefaultUnsound {
                parent: "Vertrieb".into(),
                fault,
                own,
            });
            archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &EngineError::Failed { id: "element.remove".into(), error })
        };
        let none_yet = "Vertrieb hat noch kein UML-Strukturdiagramm, das die Diagramme dieses Pakets aufnehmen kann. Erstellen Sie zuerst ein UML-Strukturdiagramm dafür. Es wurde nichts geändert.";
        let invalid = "Vertrieb hat kein gültiges Standarddiagramm, das die Diagramme dieses Pakets aufnehmen kann. Wählen Sie zuerst sein Standarddiagramm. Es wurde nichts geändert.";
        let sound = [up(None, false), up(Some(Missing), true), up(Some(WrongOwner), true)];
        assert_eq!(sound, [none_yet, invalid, invalid], "{theme:?}");
        // With none of its own to choose, one is made first (AR-755).
        let nothing_to_choose = "Vertrieb hat kein gültiges Standarddiagramm, das die Diagramme dieses Pakets aufnehmen kann. Erstellen Sie ein UML-Strukturdiagramm dafür und wählen Sie es dann aus. Es wurde nichts geändert.";
        assert_eq!(up(Some(WrongOwner), false), nothing_to_choose, "{theme:?}");
        // A dependency moved onto the client and supplier another has (AR-697).
        let exists = "Diese Verbindung besteht bereits: die Abhängigkeit zahlt. Wählen Sie die bestehende Beziehung aus.";
        let repeated = archforge_engine::Reason::ConnectionExists { relationship: "dependency", existing: "zahlt".into() };
        assert_eq!(archforge_shell_api::panels::said(SCREENS.notation_uis(), &repeated), Some(exists.to_string()), "{theme:?}");
        // A package import changed onto the two packages another joins the same way (AR-590).
        let imported = "Diese Verbindung besteht bereits: der Paketimport Vertrieb → Gemeinsam. Wählen Sie die bestehende Beziehung aus.";
        let repeated = archforge_engine::Reason::ConnectionExists { relationship: "package import", existing: "Vertrieb → Gemeinsam".into() };
        assert_eq!(archforge_shell_api::panels::said(SCREENS.notation_uis(), &repeated), Some(imported.to_string()), "{theme:?}");
        // A private one is a package access, in a sentence of its own.
        let accessed = "Diese Verbindung besteht bereits: der Paketzugriff Vertrieb → Gemeinsam. Wählen Sie die bestehende Beziehung aus.";
        let repeated = archforge_engine::Reason::ConnectionExists { relationship: "package access", existing: "Vertrieb → Gemeinsam".into() };
        assert_eq!(archforge_shell_api::panels::said(SCREENS.notation_uis(), &repeated), Some(accessed.to_string()), "{theme:?}");
        // A relationship chosen to reuse that does not join the two (any more): none left, or some to choose among (AR-699).
        let stale = "Die gewählte Beziehung verbindet diese beiden Elemente nicht oder nicht mehr. \
                     Wählen Sie erneut unter denen, die sie verbinden. Es wurde nichts geändert.";
        let none_left = "Die gewählte Beziehung verbindet diese beiden Elemente nicht oder nicht mehr, und keine andere tut es jetzt. \
                         Es wurde nichts geändert.";
        let chosen = [Box::default(), vec!["d-2".into()].into_boxed_slice()]
            .map(|candidates| archforge_shell_api::panels::said(SCREENS.notation_uis(), &archforge_engine::Reason::StaleChoice { candidates }));
        assert_eq!(chosen, [Some(none_left.to_string()), Some(stale.to_string())], "{theme:?}: none left, or some to choose among");
        // A default diagram chosen for no package, for something that is none, or among another's diagrams (AR-580).
        use archforge_engine::Reason::{IdEmpty, NotA, NotOwnDiagram};
        let other = NotOwnDiagram { diagram: "Rechnungen".into(), package: "Vertrieb".into(), own: true };
        let chosen = [IdEmpty { kind: "package" }, NotA { kind: "package", name: "Vertrieb".into() }, other]
            .map(|r| archforge_shell_api::panels::said(SCREENS.notation_uis(), &r));
        let theirs = "Rechnungen ist keines der Diagramme von Vertrieb. Wählen Sie eines seiner eigenen UML-Strukturdiagramme als Standarddiagramm.";
        let chosen_said = ["Es ist kein Paket angegeben. Geben Sie seine ID an.", "Vertrieb ist kein Paket.", theirs].map(|s| Some(s.to_string()));
        assert_eq!(chosen, chosen_said, "{theme:?}");
        // Without a diagram of its own to choose, one is made first (AR-1015).
        use archforge_engine::Reason::{DefaultDiagramOf, InvalidBinding};
        let none_own = [
            InvalidBinding { fault: DeadTarget, own: false },
            DefaultDiagramOf { package: "Vertrieb".into(), fault: Some(WrongOwner), own: false },
            NotOwnDiagram { diagram: "Rechnungen".into(), package: "Vertrieb".into(), own: false },
        ];
        for reason in none_own {
            let said = archforge_shell_api::panels::said(SCREENS.notation_uis(), &reason).unwrap_or_default();
            assert!(said.contains("Erstellen Sie") && said.contains("und wählen Sie es"), "{theme:?}: {said}");
        }
        // A replacement that is the diagram removed, or one named for a diagram that is no default (AR-640).
        use archforge_engine::Reason::{NotReplacement, ReplacementIsRemoved, ReplacementNotNeeded};
        let foreign = NotReplacement { diagram: "Rechnungen".into(), package: "Vertrieb".into() };
        let replaced = [ReplacementIsRemoved, ReplacementNotNeeded { diagram: "Rechnungen".into() }, foreign]
            .map(|r| archforge_shell_api::panels::said(SCREENS.notation_uis(), &r));
        let itself = "Ein Diagramm kann sich beim Entfernen nicht selbst ersetzen. Wählen Sie ein anderes Diagramm als Ersatz.";
        let not_needed = "Rechnungen ist kein Standarddiagramm und wird daher ohne Ersatz entfernt.";
        let not_own = "Rechnungen ist kein anderes Diagramm derselben Art von Vertrieb und kann das zu entfernende Diagramm daher nicht ersetzen.";
        assert_eq!(replaced, [itself, not_needed, not_own].map(|s| Some(s.to_string())), "{theme:?}");
        let both = "Wählen Sie als Ersatz entweder ein vorhandenes Diagramm oder ein neues, nicht beides.";
        assert_eq!(
            archforge_shell_api::panels::said(SCREENS.notation_uis(), &archforge_engine::Reason::OneReplacement),
            Some(both.to_string()),
            "{theme:?}"
        );
        assert_eq!(
            archforge_shell_api::panels::said(SCREENS.notation_uis(), &archforge_engine::Reason::NameNotText),
            Some("Ein Name muss Text sein.".to_string()),
            "{theme:?}"
        );
        // A package move or rename the root package or the package Types refuses, each its own sentence.
        use archforge_engine::Reason::{HoldsBuiltInName, RootPackageStays, TypesPackageExists, TypesPackageKept};
        let held = HoldsBuiltInName { kind: "class", name: "String".into() };
        let package = [RootPackageStays, TypesPackageKept, TypesPackageExists, held]
            .map(|r| archforge_shell_api::panels::said(SCREENS.notation_uis(), &r).unwrap_or_default());
        let mut distinct = package.to_vec();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), 4, "{theme:?}: each its own sentence {package:?}");
        assert!(package.iter().all(|s| s.contains("Paket")), "{theme:?}: in German {package:?}");
        assert!(package[3].contains("eine Klasse den Namen String"), "{theme:?}: {}", package[3]);
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// A name another element has, whatever the case, is said in the chosen language with that
/// element's kind and name, never in the engine's English: an attribute of a class, a column of a
/// table, and a skill on one subject, renamed and added. In light and dark (AR-435).
#[test]
fn a_name_another_member_column_or_skill_has_is_said_in_the_chosen_language() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let mut id =
            |cmd: &str, p: serde_json::Value| archforge_ui_egui::testing::run(h.state_mut(), cmd, p).unwrap()["id"].as_str().unwrap().to_string();
        let sales = id("uml.package.add", serde_json::json!({ "name": "Sales" }));
        let order = id("uml.class.add", serde_json::json!({ "package": sales, "name": "Order" }));
        id("uml.attribute.add", serde_json::json!({ "class": order, "name": "status" }));
        let schema = id("er.schema.add", serde_json::json!({ "name": "Shop" }));
        let table = id("er.entity.add", serde_json::json!({ "schema": schema, "name": "Kunde" }));
        id("er.attribute.add", serde_json::json!({ "entity": table, "name": "id", "type": "BIGINT" }));
        id("skill.add", serde_json::json!({ "subject": sales, "name": "Naming" }));
        let style = id("skill.add", serde_json::json!({ "subject": sales, "name": "Style" }));
        for (cmd, params, kind, name) in [
            ("uml.attribute.add", serde_json::json!({ "class": order, "name": "STATUS" }), "an attribute", "status"),
            ("er.attribute.add", serde_json::json!({ "entity": table, "name": "ID", "type": "TEXT" }), "a column", "id"),
            ("skill.rename", serde_json::json!({ "skill": style, "name": "naming" }), "a skill", "Naming"),
            ("skill.add", serde_json::json!({ "subject": sales, "name": "NAMING" }), "a skill", "Naming"),
        ] {
            let what = archforge_ui_egui::i18n::tr_ctx("refusal", kind);
            assert_ne!(what, kind, "{theme:?}: the catalogue has the kind in German");
            let said = archforge_ui_egui::i18n::fmt(
                &archforge_ui_egui::i18n::tr("There is {what} named {name} already."),
                &[("what", &what), ("name", name)],
            );
            let refused = archforge_ui_egui::testing::run(h.state_mut(), cmd, params).err().unwrap_or_default();
            assert_eq!(refused.to_lowercase(), said.to_lowercase(), "{theme:?} {cmd}: the kind and the other's name in German");
            assert!(refused.starts_with(char::is_uppercase) && refused.contains(name), "{theme:?} {cmd}: a sentence naming {name}: {refused}");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// A refusal names each kind of element in its catalogue row, with its article, as before the
/// notations said their own (AR-785): the shell's for the kinds the core, the diagrams or both
/// notations name, and one notation's for each of the rest; a kind no row names is none.
#[test]
fn each_kind_a_refusal_names_is_said_by_the_shell_or_one_notation() {
    // The app's shell registers its notations' catalogues, whose rows this says.
    let _shell = archforge_ui_egui::Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
    use archforge_ui_egui::i18n::{set_language, tr_ctx};
    let uis = SCREENS.notation_uis();
    let own = [("element", "an element"), ("constraint", "a constraint"), ("skill", "a skill")];
    let er = [
        ("schema", "a schema"),
        ("table", "a table"),
        ("column", "a column"),
        ("relationship", "a relationship"),
        ("domain", "a domain"),
        ("enum type", "an enum type"),
        ("sequence", "a sequence"),
        ("view", "a view"),
        ("primary key", "a primary key"),
        ("unique constraint", "a unique constraint"),
        ("foreign key", "a foreign key"),
        ("check", "a check"),
        ("index", "an index"),
        ("subtype", "a subtype"),
        ("key", "a key"),
        ("key column", "a key column"),
    ];
    let uml = [
        ("class", "a class"),
        ("association class", "an association class"),
        ("interface", "an interface"),
        ("enumeration", "an enumeration"),
        ("data type", "a data type"),
        ("primitive type", "a primitive type"),
        ("package", "a package"),
        ("profile", "a profile"),
        ("stereotype", "a stereotype"),
        ("attribute", "an attribute"),
        ("operation", "an operation"),
        ("literal", "a literal"),
        ("qualifier", "a qualifier"),
        ("template parameter", "a template parameter"),
        ("generalization set", "a generalization set"),
        ("association end", "an association end"),
    ];
    set_language("de");
    assert_ne!(tr_ctx("refusal", "a table"), "a table", "the rows checked are really translations");
    for (owner, kinds) in [(None, &own[..]), (Some(archforge_er::INDEX), &er[..]), (Some(archforge_uml::INDEX), &uml[..])] {
        for (kind, row) in kinds {
            assert_eq!(archforge_shell_api::panels::a_kind(SCREENS.notation_uis(), kind), Some(tr_ctx("refusal", row)), "{kind}");
            let by: Vec<u16> = uis.iter().filter(|ui| ui.a_kind(kind).is_some()).map(|ui| ui.metamodel()).collect();
            assert_eq!(by, owner.into_iter().collect::<Vec<_>>(), "{kind} is said by the notations of the metamodels {by:?}");
        }
    }
    for kind in ["waypoint", "nesting level", "Table", ""] {
        assert_eq!(archforge_shell_api::panels::a_kind(SCREENS.notation_uis(), kind), None, "{kind:?}");
    }
    set_language("en");
}

/// What the shell asks a notation's state: whether something is being edited or drawn, what holds
/// the canvas's keys, what a project set aside ends, and what moving the selection closes, a
/// binding's menu in the shell's one menu slot among it; an editor opened this frame stays (AR-787).
#[test]
fn a_notation_s_state_answers_what_is_edited_held_set_aside_and_closed() {
    use archforge_shell_api::notation_ui::NotationStates;
    let uis = SCREENS.notation_uis();
    let id = archforge_mof::Uuid([7; 16]);
    let mut states = NotationStates::new(uis);
    uml_state::uml_mut(&mut states).unwrap().line_menu = Some(egui::pos2(1.0, 1.0));
    assert!(states.holds_keys() && !states.editing(), "the generalization lines' menu holds the keys and edits nothing");
    let uml = uml_state::uml_mut(&mut states).unwrap();
    (uml.line_menu, uml.nary_menu) = (None, Some((egui::pos2(1.0, 1.0), id)));
    assert!(states.holds_keys(), "an n-ary association's menu holds the keys");
    uml_state::uml_mut(&mut states).unwrap().nary = Some(uml_nary::Nary::AddEnd { diagram: id, association: id });
    assert!(states.editing(), "an n-ary association under way is being drawn");
    states.set_aside();
    let uml = uml_state::uml(&states).unwrap();
    assert!(uml.nary.is_none() && uml.nary_menu.is_none(), "a drawing and its menu end with the project set aside");
    assert!(!states.editing() && !states.holds_keys());

    let key = |opened| er_keys::KeyEdit {
        target: None,
        entity: id,
        primary: false,
        name: String::new(),
        columns: Vec::new(),
        nulls_distinct: true,
        refused: None,
        opened,
    };
    er_state::er_mut(&mut states).unwrap().role = Some(er_relation::RoleEdit { target: id, end: 0, text: "buyer".into() });
    assert!(states.editing(), "a relationship's role is being typed");
    er_state::er_mut(&mut states).unwrap().role = None;

    er_state::er_mut(&mut states).unwrap().key = Some(key(true));
    let uml = uml_state::uml_mut(&mut states).unwrap();
    uml.nary_remove = Some(uml_nary::RemoveAsk { association: id, end: 0, opened: true });
    uml.final_refused = Some(id);
    uml.stereotypes.filter = "Ent".into();
    uml.template_in_use = Some(uml_templates::InUse { parameter: id, why: "bound".into(), binding: None });
    assert!(states.editing(), "an editor card and a question are open");
    let mut menu = Some(uml_state::menus::BINDING_TEMPLATE);
    states.close_editors(&mut menu);
    assert_eq!(menu, None, "a binding's menu closes with the editors");
    assert_eq!(er_state::er(&states).unwrap().key, Some(key(true)), "an editor opened this frame stays");
    let uml = uml_state::uml(&states).unwrap();
    assert!(uml.nary_remove.is_none() && uml.final_refused.is_none() && uml.template_in_use.is_none(), "the question and the refusals close");
    assert_eq!(uml.stereotypes, uml_stereotypes::Stereotypes::default(), "the Stereotypes picker's filter goes with them");
    er_state::er_mut(&mut states).unwrap().key = Some(key(false));
    let mut menu = Some(er_state::menus::KEY_COLUMN);
    states.close_editors(&mut menu);
    assert_eq!(menu, Some(er_state::menus::KEY_COLUMN), "another menu is not the editors' to close");
    assert!(er_state::er(&states).unwrap().key.is_none(), "an editor shown already closes");
    assert!(!states.editing());
}

/// A shell keeps the states of the notations whose screens parts it is given and of no other: given
/// ER's part alone, ER keeps its state and UML keeps none; given UML's alone, the other way round.
/// The shell's own test of the parts it is given, on the fake notation, cannot name ER or UML (ADR
/// 0005), so this half of it is checked here, where both exist.
#[test]
fn a_shell_keeps_no_state_for_a_notation_whose_screens_part_it_is_not_given() {
    static ER_ALONE: archforge_shell_api::screens::ScreensRegistry = archforge_shell_api::screens::ScreensRegistry::new(&[archforge_er_ui::ER]);
    static UML_ALONE: archforge_shell_api::screens::ScreensRegistry = archforge_shell_api::screens::ScreensRegistry::new(&[archforge_uml_ui::UML]);
    let shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &ER_ALONE);
    let states = archforge_ui_egui::testing::notation_states_of(&shell);
    assert!(er_state::er(states).is_some(), "ER keeps its state");
    assert!(uml_state::uml(states).is_none(), "UML keeps no state when its part is not given");
    let shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &UML_ALONE);
    let states = archforge_ui_egui::testing::notation_states_of(&shell);
    assert!(uml_state::uml(states).is_some(), "UML keeps its state");
    assert!(er_state::er(states).is_none(), "ER keeps no state when its part is not given");
}

/// Only a notation's own menu that takes typing keeps the keys from the canvas and the Models tree:
/// UML's Stereotypes picker does; another of its menus, or a menu of another owner under the
/// picker's key, does not (AR-135, AR-787).
#[test]
fn only_a_notation_s_typed_menu_takes_the_keys() {
    use archforge_shell_api::notation_ui::NotationStates;
    let uis = SCREENS.notation_uis();
    use archforge_shell_api::notation_ui::MenuId;
    let states = NotationStates::new(uis);
    let pick = uml_state::menus::STEREOTYPE_PICK;
    assert!(states.menu_takes_keys(Some(pick)), "the Stereotypes picker takes the keys");
    assert!(!states.menu_takes_keys(None), "no menu open takes nothing");
    assert!(!states.menu_takes_keys(Some(uml_state::menus::STEREOTYPE_PROFILE)), "a select of UML's leaves the keys");
    assert!(!states.menu_takes_keys(Some(MenuId::of(archforge_er::INDEX, pick.key))), "ER's menu under the picker's key is not the picker");
    assert!(!states.menu_takes_keys(Some(MenuId::shell(pick.key))), "nor is the shell's");
    assert!(!states.menu_takes_keys(Some(pick.at(1))), "the picker is shown once");

    let mut binding = Some(uml_state::menus::BINDING_ARGUMENT.at(2));
    let mut states = NotationStates::new(uis);
    states.close_editors(&mut binding);
    assert_eq!(binding, None, "a binding's argument menu closes with the editors, whichever parameter it is on");
    let theirs = MenuId::of(archforge_er::INDEX, uml_state::menus::BINDING_TEMPLATE.key);
    let mut other = Some(theirs);
    states.close_editors(&mut other);
    assert_eq!(other, Some(theirs), "UML closes only its own binding menus, not another owner's of the same key");
}

/// A name of nothing but spaces is refused before it is sent, except for a diagram and for what a
/// notation's rename command may leave unnamed: a relationship's, in ER and in UML (AR-786).
#[test]
fn an_empty_name_is_refused_unless_the_rename_may_leave_it_unnamed() {
    archforge_ui_egui::i18n::set_language("en");
    let mut shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
    for cmd in ["diagram.rename", "er.relationship.rename", "uml.relationship.rename"] {
        assert!(
            !archforge_ui_egui::testing::cx(&mut shell, |cx| archforge_shell_api::panels::refuse_empty_name_cx(cx, cmd, "  ")),
            "{cmd} may leave its element unnamed"
        );
        assert_eq!(shell.panels.notice, None, "{cmd}");
    }
    for cmd in ["er.schema.rename", "uml.class.rename"] {
        assert!(
            archforge_ui_egui::testing::cx(&mut shell, |cx| archforge_shell_api::panels::refuse_empty_name_cx(cx, cmd, "  ")),
            "{cmd} needs a name"
        );
        assert_eq!(shell.panels.notice.take().as_deref(), Some("A name can't be empty."), "{cmd}");
    }
}

/// A row dropped in Models runs as its notation runs it (AR-788): UML moves a package dropped into
/// another as Properties' Parent package does, with a toast offering Undo; ER's notation, which
/// keeps the default, runs the same command plainly, with no toast. In light and dark.
#[test]
fn a_drop_in_models_runs_as_its_notation_runs_it() {
    use archforge_shell_api::notation_ui::NotationUi;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        let s = h.state_mut().session.as_mut().unwrap();
        let mut add =
            |name: &str| s.execute("uml.package.add", &serde_json::json!({ "name": name })).unwrap().value["id"].as_str().unwrap().to_string();
        let (sales, orders, billing) = (add("Sales"), add("Orders"), add("Billing"));
        let parent = |shell: &Shell, package: &str| {
            let st = shell.session.as_ref().unwrap().doc();
            let p = archforge_uml::commands::package_of(st, st.by_uuid(archforge_mof::Uuid::parse(package).unwrap()).unwrap()).unwrap();
            archforge_core::name_of(st, p)
        };
        let shell = h.state_mut();
        let params = |package: &str| serde_json::json!({ "package": package, "to": sales });
        archforge_ui_egui::testing::cx(shell, |cx| er_ui::ErUi.run_drop(cx, "uml.package.move", params(&orders))).unwrap();
        assert_eq!((parent(shell, &orders).as_str(), shell.canvas.toast.is_none()), ("Sales", true), "{theme:?}: run plainly");
        archforge_ui_egui::testing::cx(shell, |cx| uml_ui::UmlUi.run_drop(cx, "uml.package.move", params(&billing))).unwrap();
        assert_eq!(parent(shell, &billing), "Sales", "{theme:?}");
        assert_eq!(shell.canvas.toast.as_ref().map(|t| t.text.as_str()), Some("Billing moved into Sales"), "{theme:?}: as Properties moves it");
        assert_eq!(shell.session.as_ref().unwrap().undo_label(), Some("Move package"), "{theme:?}");
        let refused = archforge_ui_egui::testing::cx(shell, |cx| {
            uml_ui::UmlUi.run_drop(cx, "uml.package.move", serde_json::json!({ "package": sales, "to": billing }))
        });
        assert!(refused.is_err(), "{theme:?}: into a package it holds, refused in words: {refused:?}");
    }
}

/// Every notation answers which page Properties shows for its elements: ER a column's table and
/// any other element its own, UML each element its own.
#[test]
fn each_notation_answers_the_page_of_its_elements() {
    let mut n: u128 = 0;
    let ids = Box::new(move || {
        n += 1;
        archforge_mof::Uuid(n.to_le_bytes())
    });
    let mut s = archforge_notations::NOTATIONS.new_project_session("P", ids).unwrap();
    let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
    let schema = id(s.execute("er.schema.add", &serde_json::json!({ "name": "Shop" })).unwrap().value);
    let table = id(s.execute("er.entity.add", &serde_json::json!({ "schema": schema, "name": "Customer" })).unwrap().value);
    let column = id(s.execute("er.attribute.add", &serde_json::json!({ "entity": table, "name": "id", "type": "BIGINT" })).unwrap().value);
    let root = id(s.execute("uml.model.root", &serde_json::json!({})).unwrap().value);
    let store = s.doc();
    let obj = |id: &str| store.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    let er = archforge_shell_api::notation_ui::of(SCREENS.notation_uis(), store, obj(&table)).unwrap();
    assert_eq!(er.page(store, obj(&column)), Some(obj(&table)), "a column's page is its table's");
    assert_eq!(er.page(store, obj(&table)), Some(obj(&table)));
    assert_eq!(er.page(store, obj(&schema)), Some(obj(&schema)));
    let uml = archforge_shell_api::notation_ui::of(SCREENS.notation_uis(), store, obj(&root)).unwrap();
    assert_eq!(uml.page(store, obj(&root)), Some(obj(&root)));
}

/// The app's screens parts, ER's before UML's, give a shell the lists the shell knew before it
/// was given parts: ER's notation and kind, then UML's two, each the part's own.
#[test]
fn the_apps_screens_parts_give_a_shell_er_then_uml() {
    let shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
    let metamodels = |uis: &[&dyn archforge_shell_api::notation_ui::NotationUi]| uis.iter().map(|ui| ui.metamodel()).collect::<Vec<_>>();
    assert_eq!(
        metamodels(archforge_ui_egui::testing::notation_uis(&shell)),
        metamodels(&[archforge_er_ui::ER.ui, archforge_uml_ui::UML.ui]),
        "ER's notation, then UML's"
    );
    assert_eq!(metamodels(archforge_ui_egui::testing::notation_uis(&shell)), [archforge_er::INDEX, archforge_uml::INDEX]);
    let kinds = |kinds: &[&dyn archforge_shell_api::kinds::DiagramKind]| kinds.iter().map(|k| k.kind()).collect::<Vec<_>>();
    assert_eq!(
        kinds(archforge_ui_egui::testing::kinds(&shell)),
        kinds(&[archforge_er_ui::ER.kinds, archforge_uml_ui::UML.kinds].concat()),
        "ER's kind, then UML's"
    );
    let named = [archforge_er::DIAGRAM_KIND, archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM];
    assert_eq!(kinds(archforge_ui_egui::testing::kinds(&shell)), named);
}

/// An ER project's New diagram starts at ER and makes a class diagram beside its ER diagrams when
/// asked, and an agent's command makes one too.
#[test]
fn an_er_project_makes_a_class_diagram_beside_its_er_diagrams_and_an_agent_makes_one_too() {
    let (mut h, _customer, er_diagram) = diagram_harness();
    let at = rect_of(&h, "workspace.tabs.add").center();
    click(&mut h, at);
    assert_eq!(h.state().diagrams.new.as_ref().unwrap().kind, archforge_er::DIAGRAM_KIND, "an ER project starts at ER");
    let at = rect_of(&h, "workspace.new-diagram.type.uml.structure").center();
    click(&mut h, at);
    for _ in 0..2 {
        let at = rect_of(&h, "workspace.new-diagram.continue").center();
        click(&mut h, at);
    }
    h.state_mut().diagrams.new.as_mut().unwrap().name = "Domain".into();
    let at = rect_of(&h, "workspace.new-diagram.create").center();
    click(&mut h, at);
    assert_eq!(class_diagram_shown(&h).0, archforge_uml::STRUCTURE_DIAGRAM);
    assert_eq!(h.state().canvas.tabs.len(), 2, "beside the ER diagram's tab");
    assert!(h.state().canvas.tabs.contains(&archforge_mof::Uuid::parse(&er_diagram).unwrap()));
    // An agent, through the control channel's commands, as its MCP tools call them.
    let mut call = |command: &str, params: serde_json::Value| {
        let out = archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &serde_json::json!({ "command": command, "params": params }))
            .unwrap_or_else(|e| panic!("{command}: {e}"));
        out["result"]["id"].as_str().unwrap_or_default().to_string()
    };
    let pkg = call("uml.package.add", serde_json::json!({ "name": "Billing" }));
    let d = call("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "Billing" }));
    let invoice = call("uml.class.add", serde_json::json!({ "package": pkg, "name": "Invoice" }));
    call("diagram.place", serde_json::json!({ "diagram": d, "element": invoice, "x": 100, "y": 100 }));
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(archforge_mof::Uuid::parse(&d).unwrap()).expect("the agent's class diagram");
    assert_eq!(st.list(d, archforge_diagram::diagram::NODE).unwrap().len(), 1);
}

/// A project opened again resumes its tabs, the diagram it showed and its view.
#[test]
fn a_project_opened_again_resumes_its_tabs_the_diagram_it_showed_and_its_view() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
    h.run();
    let class_diagram = h.state().canvas.active.expect("the sample's class diagram");
    // An ER diagram beside it, then the class diagram shown again, panned and zoomed.
    let er = {
        let s = h.state_mut().session.as_mut().unwrap();
        let schema = s.execute("er.schema.add", &serde_json::json!({ "name": "shop" })).unwrap().value["id"].as_str().unwrap().to_string();
        let d =
            s.execute("diagram.add", &serde_json::json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Shop" })).unwrap().value;
        archforge_mof::Uuid::parse(d["id"].as_str().unwrap()).unwrap()
    };
    archforge_ui_egui::canvas::open(h.state_mut(), er);
    h.run();
    archforge_ui_egui::canvas::open(h.state_mut(), class_diagram);
    h.run();
    h.state_mut().canvas.zoom = 1.5;
    h.state_mut().canvas.pan = egui::vec2(-120.0, 40.0);
    h.run();
    let path = h.state().project.as_ref().unwrap().path.clone();
    let kept = h.state().state.view_of(&path).cloned().expect("the view is kept with the recent entry");
    assert_eq!(kept.tabs, [class_diagram.to_string(), er.to_string()]);
    assert_eq!((kept.active.as_deref(), kept.zoom, kept.pan), (Some(class_diagram.to_string().as_str()), 1.5, [-120.0, 40.0]));
    assert_eq!(kept.label, "Commerce", "the shown diagram's name, for Home");
    // Home's recent row says it.
    h.state_mut().go_home();
    h.run();
    assert!(painted(&h).iter().any(|t| t.ends_with("Last view: Commerce")), "{:?}", painted(&h));
    let at = rect_of(&h, "workspace.header.project.0").center();
    click(&mut h, egui::pos2(at.x - 20.0, at.y));
    h.run();
    // Saved, closed and opened again in a new window with the same preferences: the same tabs,
    // the same diagram shown, panned and zoomed as it was, and nothing changed or undoable.
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let rows = std::sync::Arc::new(archforge_mof::rows::snapshot(h.state().session.as_ref().unwrap().doc(), &tables, &junctions).unwrap());
    let reopen = |state: archforge_ui_egui::state::UiState| {
        let mut shell = Shell::new(Services { ids: Some(test_ids()), ..Services::default() }, &archforge_notations::NOTATIONS, &SCREENS);
        shell.state = state;
        shell.open_project(archforge_ui_egui::Opened {
            name: "Commerce platform".into(),
            path: path.clone(),
            model: Some(rows.clone()),
            unsaved: false,
            notice: None,
        });
        harness_over(shell)
    };
    let back = reopen(h.state().state.clone());
    let canvas = &back.state().canvas;
    assert_eq!((canvas.tabs.clone(), canvas.active), (vec![class_diagram, er], Some(class_diagram)));
    assert_eq!((canvas.zoom, canvas.pan), (1.5, egui::vec2(-120.0, 40.0)));
    let session = back.state().session.as_ref().unwrap();
    assert!(!session.can_undo() && !session.is_dirty(), "resuming the view changes nothing");
    // A tab whose diagram is gone is left out; a view that does not read opens on no tab.
    let mut state = h.state().state.clone();
    let gone = archforge_mof::Uuid::v7(1_761_670_900_000, [5; 10]).to_string();
    state.keep_view(
        &path,
        archforge_ui_egui::state::SavedView {
            tabs: vec![gone.clone(), er.to_string()],
            active: Some(gone),
            pan: [0.0, 0.0],
            zoom: 1.0,
            label: String::new(),
        },
    );
    let back = reopen(state.clone());
    assert_eq!((back.state().canvas.tabs.clone(), back.state().canvas.active), (vec![er], Some(er)));
    state.keep_view(
        &path,
        archforge_ui_egui::state::SavedView { tabs: vec!["not an id".into()], active: None, pan: [f32::NAN, 0.0], zoom: 99.0, label: String::new() },
    );
    state.sanitize();
    assert!(state.view_of(&path).is_none());
    assert!(reopen(state).state().canvas.tabs.is_empty());
}

/// A class diagram's menu closes on an ER tab, so the arrows nudge there.
#[test]
fn a_menu_left_open_on_a_class_diagram_closes_on_an_er_tab_and_the_arrows_nudge_there() {
    let (mut h, customer, er_diagram) = diagram_harness();
    let uml = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let pkg = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Billing" })).unwrap().value);
        let d = id(s
            .execute("diagram.add", &serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "Billing" }))
            .unwrap()
            .value);
        let invoice = id(s.execute("uml.class.add", &serde_json::json!({ "package": pkg, "name": "Invoice" })).unwrap().value);
        s.execute("diagram.place", &serde_json::json!({ "diagram": d, "element": invoice, "x": 100, "y": 100 })).unwrap();
        archforge_mof::Uuid::parse(&d).unwrap()
    };
    archforge_ui_egui::canvas::open(h.state_mut(), uml);
    h.run();
    let node_at = |h: &Harness<'static, Shell>| {
        let id = node_ids(h).into_iter().next().expect("a node");
        (id.clone(), rect_of(h, &id))
    };
    // With the Relationship menu open, the arrows still nudge the selected card, as before.
    let (invoice, was) = node_at(&h);
    click(&mut h, was.center());
    let at = rect_of(&h, "workspace.tools.relationship-kinds").center();
    click(&mut h, at);
    assert_eq!(h.state().canvas.popover, Some("relationship-kinds"));
    key(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
    assert!(rect_of(&h, &invoice).left() > was.left(), "the card moved");
    assert_eq!(h.state().canvas.popover, Some("relationship-kinds"));
    // The ER tab: the class diagram's menu closes, though ER's tool has the same key.
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&er_diagram).unwrap());
    h.run();
    assert_eq!((h.state().canvas.popover, h.state().canvas.menu_focus), (None, None));
    let node = node_ids(&h)
        .into_iter()
        .find(|n| {
            let st = h.state().session.as_ref().unwrap().doc();
            let o = st.by_uuid(archforge_mof::Uuid::parse(n.trim_start_matches("workspace.canvas.node.")).unwrap()).unwrap();
            st.get(o, archforge_diagram::node::ELEMENT).unwrap().as_ref().and_then(|e| st.uuid(e).ok()).map(|u| u.to_string())
                == Some(customer.clone())
        })
        .expect("Customer's node");
    let was = rect_of(&h, &node);
    click(&mut h, was.center());
    key(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
    assert!(rect_of(&h, &node).left() > was.left(), "the arrows nudge on the ER canvas");
}

/// What each notation says of a removal of its own (AR-789), worked out before it runs: UML the
/// generalization sets a line alone made up and what it does to the constraints, and its toast
/// for the line naming those sets; ER nothing beyond `{what} removed`. In light and dark.
#[test]
fn each_notation_says_what_a_removal_of_its_own_does() {
    use archforge_shell_api::explorer::{Delete, Taken};
    use archforge_shell_api::notation_ui::NotationUi;
    use archforge_shell_api::notation_ui::Removal;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, gens, _) = sample_with_a_set_and_a_rule(theme);
        let uis = archforge_ui_egui::testing::notation_uis(h.state());
        let s = h.state_mut().session.as_mut().unwrap();
        let mut said_of = |id: &str| {
            let o = s.doc().by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
            Delete::of(uis, s, &[o], Vec::new()).unwrap().removal
        };
        let (said, plain) = (said_of(&gens[1]), said_of(&gens[0]));
        let want = Removal {
            went: vec!["Kinds".into()],
            along: vec!["1 generalization set goes with it: Kinds.".into()],
            after: Some("settled now constrains Payment only".into()),
            handed_up: Vec::new(),
        };
        assert_eq!(said, want, "{theme:?}");
        let text = uml_ui::UmlUi.removed_text("Generalization", &said);
        assert_eq!(text, "Generalization removed · Kinds had no other member and went too", "{theme:?}");
        // CardPayment's generalization is in no set and no rule names it.
        assert_eq!(plain, Removal::default(), "{theme:?}");
        assert_eq!(uml_ui::UmlUi.removed_text("Generalization", &plain), "Generalization removed", "{theme:?}");
        // ER says nothing before, and its toast names no set even when given one.
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(er_ui::ErUi.before_removal(st, &Taken::default()), Removal::default(), "{theme:?}");
        assert_eq!(er_ui::ErUi.removed_text("Relationship", &want), "Relationship removed", "{theme:?}");
    }
}

/// An enumeration that holds the most literals it may takes no more: Properties' editor says so in
/// the user's words and writes nothing; the cap is ER's enum types' too. In light and dark.
#[test]
fn an_enumeration_at_its_literal_cap_says_so_and_takes_no_more() {
    assert_eq!(archforge_uml::members::MAX_LITERALS, archforge_er::rules::MAX_LITERALS, "one rule across the notations");
    let names: Vec<String> = (0..archforge_uml::members::MAX_LITERALS).map(|i| format!("C{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, status, _) = literal_sample(theme, &names);
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let revision = h.state().session.as_ref().unwrap().revision();
        let at = rect_of(&h, "workspace.properties.literals.add").center();
        click(&mut h, at);
        h.event(egui::Event::Text("More".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let refused = uml_of(h.state()).member.as_ref().and_then(|e| e.refused.clone()).expect("refused");
        assert_eq!(refused, "An enumeration holds at most 256 literals.");
        assert_eq!((literal_names(&h, status).len(), h.state().session.as_ref().unwrap().revision()), (256, revision), "nothing written");
    }
}

/// The toast after a removal keeps clear of the minimap at every width, and its Undo still brings
/// the removed back.
#[test]
fn the_removal_toast_keeps_clear_of_the_minimap_at_every_width_and_its_undo_still_undoes() {
    let (mut h, _customer, _diagram) = diagram_harness();
    let schema = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::SCHEMA)).unwrap()).unwrap()
    };
    let tables = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_er::ENTITY)).count()
    };
    let before = tables(&h);
    h.state_mut()
        .session
        .as_mut()
        .unwrap()
        .execute("er.entity.add", &serde_json::json!({ "schema": schema.to_string(), "name": "Invoice" }))
        .unwrap();
    // A long message, as a translation makes it, on the toast the removal would show.
    let text = "Orders entfernt; was es enthielt, wurde nach Commerce UML verschoben, mit allen Klassen und Beziehungen".to_string();
    let mut beside_minimap = Vec::new();
    // The report's 1505-point window among them; at the narrower ones the minimap folds away.
    for size in [egui::vec2(1600.0, 1000.0), egui::vec2(1505.0, 1040.0), egui::vec2(1420.0, 900.0), egui::vec2(980.0, 900.0)] {
        h.set_size(size);
        let undo_label = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
        let until = h.state().frames + 1000;
        h.state_mut().canvas.toast = Some(archforge_shell_api::canvas::Toast { text: text.clone(), until, undo_label });
        h.run();
        let toast = rect_of(&h, "workspace.toast");
        let undo = rect_of(&h, "workspace.toast.undo");
        assert!(toast.contains_rect(undo), "{size:?}: Undo {undo:?} lies within the toast {toast:?}");
        if ids(&h).iter().any(|i| i == "workspace.minimap") {
            let minimap = rect_of(&h, "workspace.minimap");
            assert!(!toast.intersects(minimap), "{size:?}: the toast {toast:?} is clear of the minimap {minimap:?}");
            beside_minimap.push(size);
        }
        assert!(painted(&h).iter().any(|t| t.starts_with("Orders entfernt") && t.ends_with("Beziehungen")), "{size:?}: the whole message shows");
    }
    // The minimap showed at the wider widths, so the check above ran there.
    assert!(beside_minimap.len() >= 2, "{beside_minimap:?}");
    // Its Undo, at the narrowest width, undoes what the toast is about.
    let at = rect_of(&h, "workspace.toast.undo").center();
    click(&mut h, at);
    assert_eq!(tables(&h), before, "Undo took the table back");
}

/// AR-790: a project saved before each notation answered its own open-time steps, holding both
/// shapes an opening puts right (a table box too short for its two columns, and two packages from
/// before the root package), opens to the very model, boxes and history the shell made of it
/// before: ER's boxes grown as the rows are read, then UML's root package as one step that can be
/// undone.
#[test]
fn a_project_saved_before_the_open_time_hooks_opens_to_the_same_model_and_boxes() {
    // Ids of their own while the older project is made, so none is given again as it opens.
    let ids = |at: u64| -> Box<dyn FnMut() -> archforge_mof::Uuid + Send> {
        let mut n: u64 = 0;
        Box::new(move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(at, r)
        })
    };
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let snap = |s: &archforge_notations::Session| archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut made = archforge_notations::NOTATIONS.new_project_session("Commerce platform", ids(1_761_670_700_000)).unwrap();
    let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
    let schema = id(made.execute("er.schema.add", &serde_json::json!({ "name": "shop" })).unwrap().value);
    let account = id(made.execute("er.entity.add", &serde_json::json!({ "schema": schema, "name": "Account" })).unwrap().value);
    for name in ["employee_id", "employee_id_2"] {
        made.execute("er.attribute.add", &serde_json::json!({ "entity": account, "name": name, "type": "UUID" })).unwrap();
    }
    let diagram =
        id(made.execute("diagram.add", &serde_json::json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Shop" })).unwrap().value);
    made.execute("diagram.place", &serde_json::json!({ "diagram": diagram, "element": account, "x": 0, "y": 0, "width": 240, "height": 72 }))
        .unwrap();
    // The packages as older projects saved them: at the top level, with no root package.
    let older = archforge_notations::NOTATIONS
        .session_from_rows_repaired(&snap(&made), ids(1_761_670_710_000), |st| {
            let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
            for name in ["Commerce", "Billing"] {
                let p = st.create(archforge_uml::PACKAGE).unwrap();
                st.set(p, archforge_uml::named_element::NAME, archforge_mof::Value::str(name)).unwrap();
                st.push(model, archforge_core::model::MEMBER, archforge_mof::Value::Ref(p)).unwrap();
            }
        })
        .unwrap();
    let rows = snap(&older);
    // What the shell made of it before: the boxes fitted as the rows were read, then the root.
    // The shell's ids are the harness's, from the first.
    let shells = test_ids();
    let mut before = archforge_notations::NOTATIONS.session_from_rows_repaired(&rows, Box::new(move || shells()), er_place::fit_tables).unwrap();
    before.execute("uml.model.root", &serde_json::json!({})).unwrap();
    let opened = archforge_ui_egui::Opened { model: Some(std::sync::Arc::new(rows)), ..commerce() };
    let (h, _host) = saving_harness(Some(opened), None);
    let session = h.state().session.as_ref().expect("the older project opens");
    assert_eq!(snap(session), snap(&before), "the same model and the same boxes");
    assert_eq!((session.undo_label(), session.is_dirty()), (before.undo_label(), true), "the root package is one step, to be written");
    // Both steps were taken: the box shows both columns, and the packages sit in the root.
    let st = session.doc();
    let node = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_diagram::NODE)).unwrap();
    assert_eq!(archforge_diagram::grid::bounds_of(st, node).height, er_place::content_height(2));
    let root = archforge_uml::commands::root_package(st).expect("the root is made on opening");
    let held: Vec<String> = archforge_uml::commands::subpackages(st, root).into_iter().map(|p| archforge_core::name_of(st, p)).collect();
    assert_eq!(held, ["Commerce", "Billing"]);
}

/// The Relationship tool armed with N-ary association draws by clicks on a class diagram only: not
/// on an ER diagram, whose own Relationship tool has the same key, and not with no diagram open
/// (AR-128).
#[test]
fn the_n_ary_tool_is_armed_on_a_class_diagram_only() {
    let (mut h, _) = related_sample_in(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let class_diagram = h.state().canvas.active.expect("the class diagram is open");
    let er_diagram = {
        let s = h.state_mut().session.as_mut().unwrap();
        let shop = s.execute("er.schema.add", &serde_json::json!({ "name": "shop" })).unwrap().value["id"].as_str().unwrap().to_string();
        let d = s.execute("diagram.add", &serde_json::json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Shop" })).unwrap().value;
        archforge_mof::Uuid::parse(d["id"].as_str().unwrap()).unwrap()
    };
    let armed_on = |shell: &mut Shell, d: Option<archforge_mof::Uuid>| {
        shell.canvas.active = d;
        shell.canvas.tool = archforge_shell_api::canvas::Tool::Connect("relationship");
        uml_of_mut(shell).relation = uml_relate::Relate::NAry;
        uml_nary::armed(&archforge_ui_egui::testing::cx_ref(shell))
    };
    let shell = h.state_mut();
    assert!(armed_on(shell, Some(class_diagram)), "on the class diagram");
    assert!(!armed_on(shell, Some(er_diagram)), "not on an ER diagram");
    assert!(!armed_on(shell, None), "not with no diagram open");
}

/// The diagram's kind reads a press of the primary button first (AR-789): with UML's N-ary
/// association tool armed, a click on a card is the drawing's next end, a press that is no click
/// is still the drawing's (no line starts), and a click on empty canvas cancels it; with Select
/// while Add end waits, a click on a card gives the association its new end. With nothing of UML's
/// under way, and from ER's kind always, the press is left to the shared gestures. In light and
/// dark.
#[test]
fn the_kind_reads_a_press_first_and_ers_leaves_it() {
    use archforge_shell_api::kinds::DiagramKind;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = nary_sample(theme, true);
        let shell = h.state_mut();
        let customer = node_here(shell, &ids["Customer"]);
        let ask = |shell: &Shell, kind: &dyn DiagramKind, node, clicked| {
            pressed_with(shell, node, None, clicked, |p| answered(kind.pointer(&archforge_ui_egui::testing::cx_ref(shell), p)))
        };
        assert_eq!(ask(shell, &uml_ui::UmlKind, Some(customer), true).0, "none", "{theme:?}: nothing under way");
        shell.canvas.tool = archforge_shell_api::canvas::Tool::Connect("relationship");
        uml_of_mut(shell).relation = uml_relate::Relate::NAry;
        assert_eq!(ask(shell, &er_kind::ErKind, Some(customer), true).0, "none", "{theme:?}: ER's kind leaves it");
        assert_eq!(ask(shell, &uml_ui::UmlKind, Some(customer), false).0, "nothing", "{theme:?}: no line starts");
        let (word, run) = ask(shell, &uml_ui::UmlKind, Some(customer), true);
        assert_eq!(word, "own", "{theme:?}");
        archforge_ui_egui::testing::cx(shell, |cx| run.unwrap()(cx));
        let ends = |shell: &Shell| match &uml_of(shell).nary {
            Some(uml_nary::Nary::Draft { ends, .. }) => ends.len(),
            _ => 0,
        };
        assert_eq!(ends(shell), 1, "{theme:?}: Customer is the first end");
        let (word, run) = ask(shell, &uml_ui::UmlKind, None, true);
        assert_eq!(word, "own", "{theme:?}");
        archforge_ui_egui::testing::cx(shell, |cx| run.unwrap()(cx));
        assert!(uml_of(shell).nary.is_none() && shell.canvas.tool == archforge_shell_api::canvas::Tool::Select, "{theme:?}: empty canvas cancels");
        // Add end waits on a class.
        let st = shell.session.as_ref().unwrap().doc();
        let association = st.alive().find(|o| archforge_uml::nary::is_nary(st, *o)).unwrap();
        let (association, diagram) = (st.uuid(association).unwrap(), shell.canvas.active.unwrap());
        uml_of_mut(shell).nary = Some(uml_nary::Nary::AddEnd { diagram, association });
        assert_eq!(ask(shell, &er_kind::ErKind, Some(customer), true).0, "none", "{theme:?}: ER's kind leaves it");
        assert_eq!(ask(shell, &uml_ui::UmlKind, Some(customer), false).0, "none", "{theme:?}: a drag may start");
        let (word, run) = ask(shell, &uml_ui::UmlKind, Some(customer), true);
        assert_eq!(word, "own", "{theme:?}");
        archforge_ui_egui::testing::cx(shell, |cx| run.unwrap()(cx));
        let st = shell.session.as_ref().unwrap().doc();
        let ends = archforge_uml::nary::ends(st, st.by_uuid(association).unwrap()).len();
        assert_eq!((ends, uml_of(shell).nary.is_none()), (4, true), "{theme:?}: a fourth end, at Customer");
    }
}

/// A right click means what the diagram's kind says first (AR-789): UML opens an n-ary
/// association's menu from its diamond, the association selected, and the set actions from a
/// generalization's line, the line selected first unless its generalization was; on a card it
/// leaves the click to the element menu, and ER's kind leaves every right click to it. In light
/// and dark.
#[test]
fn the_kind_reads_a_right_click_first_and_ers_leaves_it() {
    use archforge_shell_api::kinds::DiagramKind;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = nary_sample(theme, true);
        let shell = h.state_mut();
        let st = shell.session.as_ref().unwrap().doc();
        let a = st.alive().find(|o| archforge_uml::nary::is_nary(st, *o)).unwrap();
        let a_id = st.uuid(a).unwrap();
        let diamond = node_here(shell, &a_id.to_string());
        let customer = node_here(shell, &ids["Customer"]);
        let ask = |shell: &Shell, kind: &dyn DiagramKind, node, line| {
            pressed_with(shell, node, line, false, |p| answered(kind.secondary_click(&archforge_ui_egui::testing::cx_ref(shell), p)))
        };
        assert_eq!(ask(shell, &er_kind::ErKind, Some(diamond), None).0, "none", "{theme:?}: ER's kind leaves it");
        assert_eq!(ask(shell, &uml_ui::UmlKind, Some(customer), None).0, "none", "{theme:?}: a card's menu is the element menu");
        let (word, run) = ask(shell, &uml_ui::UmlKind, Some(diamond), None);
        assert_eq!(word, "own", "{theme:?}");
        archforge_ui_egui::testing::cx(shell, |cx| run.unwrap()(cx));
        assert_eq!(uml_of(shell).nary_menu, Some((PRESSED_AT, a_id)), "{theme:?}: its menu, where pressed");
        let st = shell.session.as_ref().unwrap().doc();
        assert_eq!(shell.session.as_ref().unwrap().view().selection, vec![st.by_uuid(a_id).unwrap()], "{theme:?}: the association selected");
    }
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let (gens, _) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_payment_kinds).unwrap();
        h.run();
        let shell = h.state_mut();
        let st = shell.session.as_ref().unwrap().doc();
        let g = st.by_uuid(archforge_mof::Uuid::parse(&gens[0]).unwrap()).unwrap();
        let line = archforge_diagram::views_of(st, g).1[0];
        let ask = |shell: &Shell, kind: &dyn DiagramKind| {
            pressed_with(shell, None, Some(line), false, |p| answered(kind.secondary_click(&archforge_ui_egui::testing::cx_ref(shell), p)))
        };
        assert_eq!(ask(shell, &er_kind::ErKind).0, "none", "{theme:?}: ER's kind leaves it");
        let (word, run) = ask(shell, &uml_ui::UmlKind);
        assert_eq!(word, "own", "{theme:?}");
        archforge_ui_egui::testing::cx(shell, |cx| run.unwrap()(cx));
        assert_eq!(uml_of(shell).line_menu, Some(PRESSED_AT), "{theme:?}: the set actions, where pressed");
        assert_eq!(shell.session.as_ref().unwrap().view().selection, vec![g], "{theme:?}: the line selected first");
        uml_of_mut(shell).line_menu = None;
        shell.session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": gens })).unwrap();
        let run = ask(shell, &uml_ui::UmlKind).1.unwrap();
        archforge_ui_egui::testing::cx(shell, |cx| run(cx));
        assert_eq!(shell.session.as_ref().unwrap().view().selection.len(), 3, "{theme:?}: a selection holding it is kept");
    }
}

/// A drawing under way on the diagram's kind takes its keys first (AR-789): UML's n-ary
/// association drawing takes Escape, which drops it; with nothing drawn UML leaves the keys to
/// the canvas, and ER's kind always does. In light and dark.
#[test]
fn the_kind_takes_its_drawings_keys_first_and_ers_takes_none() {
    use archforge_shell_api::kinds::DiagramKind;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = nary_sample(theme, false);
        let shell = h.state_mut();
        let d = shell.session.as_ref().unwrap().doc().by_uuid(shell.canvas.active.unwrap()).unwrap();
        let escape = |shell: &mut Shell, kind: &dyn DiagramKind| {
            keyed_alone(shell, &[egui::Key::Escape], egui::Modifiers::NONE, |s, ui| archforge_ui_egui::testing::cx(s, |cx| kind.keys(cx, ui, d)))
        };
        assert!(!escape(shell, &uml_ui::UmlKind), "{theme:?}: nothing drawn");
        shell.canvas.tool = archforge_shell_api::canvas::Tool::Connect("relationship");
        uml_of_mut(shell).relation = uml_relate::Relate::NAry;
        let customer = node_here(shell, &ids["Customer"]);
        let node = shell.session.as_ref().unwrap().doc().uuid(customer).unwrap();
        archforge_ui_egui::testing::cx(shell, |cx| uml_nary::click(cx, d, node, false));
        assert!(uml_of(shell).nary.is_some(), "{theme:?}: a drawing under way");
        assert!(!escape(shell, &er_kind::ErKind), "{theme:?}: ER's kind takes none");
        assert!(uml_of(shell).nary.is_some(), "{theme:?}: and leaves the drawing");
        assert!(escape(shell, &uml_ui::UmlKind), "{theme:?}: UML takes Escape");
        assert!(uml_of(shell).nary.is_none(), "{theme:?}: the drawing dropped");
    }
}

/// A popover's menu holds the keys as the kind whose chevron it is says (AR-789): UML's
/// classifier kinds do, its relationship kinds do not, ER's relationship types do not; every kind
/// is asked, so the classifier kinds still hold the keys while an ER diagram shows, until the
/// toolbar closes them. In light and dark.
#[test]
fn a_popover_holds_the_keys_as_its_kind_says() {
    use archforge_shell_api::kinds::DiagramKind;
    let (uml, er) = (uml_ui::UmlKind, er_kind::ErKind);
    assert!(uml.popover_takes_keys(uml_classifier::KINDS));
    assert!(!uml.popover_takes_keys("relationship-kinds") && !uml.popover_takes_keys("relationship-types"));
    assert!(!er.popover_takes_keys("relationship-types") && !er.popover_takes_keys(uml_classifier::KINDS));
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = diagram_harness_in(theme);
        let shell = h.state_mut();
        assert!(!archforge_shell_api::kinds::popover_takes_keys(archforge_ui_egui::testing::kinds(shell), &shell.canvas), "{theme:?}: none open");
        shell.canvas.popover = Some("relationship-types");
        assert!(!archforge_shell_api::kinds::popover_takes_keys(archforge_ui_egui::testing::kinds(shell), &shell.canvas), "{theme:?}");
        shell.canvas.popover = Some(uml_classifier::KINDS);
        assert!(
            archforge_shell_api::kinds::popover_takes_keys(archforge_ui_egui::testing::kinds(shell), &shell.canvas),
            "{theme:?}: UML's, over an ER diagram"
        );
    }
}

/// Select all takes in what the diagram's kind adds beside its boxes and lines (AR-789): UML the
/// generalization set its generalizations belong to, ER's kind nothing. In light and dark.
#[test]
fn select_all_takes_in_what_the_kind_adds() {
    use archforge_shell_api::kinds::DiagramKind;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let (gens, _) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_payment_kinds).unwrap();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": gens })).unwrap();
        assert!(archforge_ui_egui::testing::cx(h.state_mut(), uml_sets::shortcut), "{theme:?}: a set made");
        let st = h.state().session.as_ref().unwrap().doc();
        let set = st.alive().find(|o| archforge_uml::generalization_sets::is_set(st, *o)).unwrap();
        let lines: Vec<archforge_mof::Obj> = gens.iter().map(|g| st.by_uuid(archforge_mof::Uuid::parse(g).unwrap()).unwrap()).collect();
        let class = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS)).unwrap();
        assert!(er_kind::ErKind.also_selects(st, &lines).is_empty(), "{theme:?}: ER's kind adds nothing");
        assert!(uml_ui::UmlKind.also_selects(st, &[class]).is_empty(), "{theme:?}: no generalization, no set");
        let added = uml_ui::UmlKind.also_selects(st, &lines);
        assert!(!added.is_empty() && added.iter().all(|o| *o == set), "{theme:?}: the set of its lines, {added:?}");
    }
}

/// Delete removes a notation's own selected element its own way, whatever the diagram (AR-789): ER
/// a relationship with its foreign key, without Shift; UML a generalization set, its
/// generalizations kept, Shift held or not; each leaves the other's element to it. In light and
/// dark.
#[test]
fn delete_removes_each_notations_own_selected_element_its_own_way() {
    use archforge_shell_api::notation_ui::NotationUi;
    let alive = |h: &Harness<'static, Shell>, o: archforge_mof::Obj| h.state().session.as_ref().unwrap().doc().is_alive(o);
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = diagram_harness_in(theme);
        let (rel, fk) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let st = s.doc();
            let rel = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::RELATIONSHIP)).unwrap();
            let fk = st.referrers(rel).into_iter().find(|(_, p)| *p == archforge_er::foreign_key::RELATIONSHIP).map(|(f, _)| f).unwrap();
            let id = st.uuid(rel).unwrap().to_string();
            s.execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
            (rel, fk)
        };
        assert!(!archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::UmlUi.canvas_delete(cx, false)), "{theme:?}: UML leaves a relationship");
        assert!(!archforge_ui_egui::testing::cx(h.state_mut(), |cx| er_ui::ErUi.canvas_delete(cx, true)), "{theme:?}: Shift leaves it to the dialog");
        assert!(alive(&h, rel), "{theme:?}");
        assert!(archforge_ui_egui::testing::cx(h.state_mut(), |cx| er_ui::ErUi.canvas_delete(cx, false)), "{theme:?}");
        assert!(!alive(&h, rel) && !alive(&h, fk), "{theme:?}: with its foreign key");
        assert_eq!(h.state().canvas.toast.as_ref().map(|t| t.text.as_str()), Some("places removed"), "{theme:?}");
    }
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let (gens, _) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_payment_kinds).unwrap();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": gens })).unwrap();
        assert!(archforge_ui_egui::testing::cx(h.state_mut(), uml_sets::shortcut), "{theme:?}: a set made, and selected");
        let st = h.state().session.as_ref().unwrap().doc();
        let set = st.alive().find(|o| archforge_uml::generalization_sets::is_set(st, *o)).unwrap();
        let g = st.by_uuid(archforge_mof::Uuid::parse(&gens[0]).unwrap()).unwrap();
        assert!(!archforge_ui_egui::testing::cx(h.state_mut(), |cx| er_ui::ErUi.canvas_delete(cx, false)), "{theme:?}: ER leaves a set");
        assert!(alive(&h, set), "{theme:?}");
        assert!(archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::UmlUi.canvas_delete(cx, true)), "{theme:?}: Shift held too");
        assert!(!alive(&h, set) && alive(&h, g), "{theme:?}: its generalizations kept");
    }
}

/// A notation's chord on the selection is its own (AR-789): ⌥⌘G with generalizations selected
/// makes UML's set and takes the keys; ER's notation takes no chord; without the chord UML takes
/// nothing. In light and dark.
#[test]
fn a_notations_chord_on_the_selection_is_its_own() {
    use archforge_shell_api::notation_ui::NotationUi;
    let chord = egui::Modifiers::COMMAND | egui::Modifiers::ALT;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let (gens, _) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_payment_kinds).unwrap();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": gens })).unwrap();
        let sets = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.alive().filter(|o| archforge_uml::generalization_sets::is_set(st, *o)).count()
        };
        let shell = h.state_mut();
        assert!(
            !keyed_alone(shell, &[egui::Key::G], chord, |s, ui| archforge_ui_egui::testing::cx(s, |cx| er_ui::ErUi.canvas_keys(cx, ui))),
            "{theme:?}: ER takes none"
        );
        assert!(
            !keyed_alone(shell, &[egui::Key::G], egui::Modifiers::COMMAND, |s, ui| archforge_ui_egui::testing::cx(s, |cx| uml_ui::UmlUi
                .canvas_keys(cx, ui))),
            "{theme:?}"
        );
        assert_eq!(sets(&h), 0, "{theme:?}");
        assert!(
            keyed_alone(h.state_mut(), &[egui::Key::G], chord, |s, ui| archforge_ui_egui::testing::cx(s, |cx| uml_ui::UmlUi.canvas_keys(cx, ui))),
            "{theme:?}: ⌥⌘G"
        );
        assert_eq!(sets(&h), 1, "{theme:?}: a set made");
    }
}

/// What a press and Escape on the canvas close is each notation's own (AR-789): a press closes
/// UML's menus of generalization lines and of an n-ary association, Escape ER's mapping table
/// offer; neither closes the other's.
#[test]
fn a_press_and_escape_close_each_notations_own() {
    use archforge_shell_api::notation_ui::NotationState;
    let id = archforge_mof::Uuid([7; 16]);
    let mut uml = uml_state::UmlState { line_menu: Some(PRESSED_AT), nary_menu: Some((PRESSED_AT, id)), ..Default::default() };
    let offer = || Some(er_connect::MappingOffer { relationship: id, name: "CustomerOrder".into(), refused: None });
    let mut er = er_state::ErState { mapping: offer(), ..Default::default() };
    uml.canvas_escape();
    er.canvas_pressed();
    assert!(uml.line_menu.is_some() && uml.nary_menu.is_some() && er.mapping.is_some(), "neither closes the other's");
    uml.canvas_pressed();
    er.canvas_escape();
    assert!(uml.line_menu.is_none() && uml.nary_menu.is_none() && er.mapping.is_none());
}

/// The card typed on is drawn with its row as UML's state says (AR-789): none while nothing is
/// typed, the class, its attributes' compartment and a new row once a member is typed on Catalog's
/// card; ER's state has no row of its own; the shell's states answer as UML's does. In light and
/// dark.
#[test]
fn a_card_draft_is_the_notations_row_typed_in_place() {
    use archforge_shell_api::notation_ui::NotationState;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let (class, catalog) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let node = st.by_uuid(archforge_mof::Uuid::parse(&nodes["Catalog"]).unwrap()).unwrap();
            let class = st.get(node, archforge_diagram::node::ELEMENT).unwrap().as_ref().unwrap();
            (st.uuid(class).unwrap(), class)
        };
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(uml_of(h.state()).card_draft(st), None, "{theme:?}");
        assert!(archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_inline::open(cx, class, uml_panel::MemberKind::Attribute, None)), "{theme:?}");
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(uml_of(h.state()).card_draft(st), Some((catalog, 0, None)), "{theme:?}: a new attribute on Catalog");
        assert_eq!(er_of(h.state()).card_draft(st), None, "{theme:?}: ER types no row on a card");
        assert_eq!(archforge_ui_egui::testing::notation_states_of(h.state()).card_draft(st), Some((catalog, 0, None)), "{theme:?}");
    }
}

/// A problem badge that offers a way out says and does what its element's notation answers
/// (AR-789): ER's many-to-many relationship offers its mapping table and a click opens the offer;
/// UML offers none. In light and dark.
#[test]
fn a_resolvable_badge_says_and_does_what_its_notation_answers() {
    use archforge_shell_api::notation_ui::NotationUi;
    assert_eq!(er_ui::ErUi.resolve_hint().as_deref(), Some("Many to many · add a mapping table"));
    assert_eq!(uml_ui::UmlUi.resolve_hint(), None);
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = diagram_harness_in(theme);
        let rel = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::RELATIONSHIP)).unwrap()).unwrap()
        };
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::UmlUi.resolve(cx, rel));
        assert!(er_of(h.state()).mapping.is_none(), "{theme:?}: UML opens nothing");
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| er_ui::ErUi.resolve(cx, rel));
        assert_eq!(er_of(h.state()).mapping.as_ref().map(|m| m.relationship), Some(rel), "{theme:?}: ER opens the offer");
    }
}

/// The words each notation's figures say reach the catalogue tests through that notation's own
/// list (AR-789): ER's and UML's, and no longer the canvas's.
#[test]
fn each_notations_figure_words_are_its_own() {
    assert!(archforge_er::figures::WORDS.iter().all(|w| er_ui::texts().any(|t| t == *w)));
    assert!(archforge_uml::WORDS.iter().all(|w| uml_ui::texts().any(|t| t == *w)));
    assert!(canvas_words().all(|t| t != "Entity · {schema}" && t != "Class · {package}"), "the canvas names neither");
}

/// Each notation answers for its own elements alone (AR-785): every class it creates is of its
/// metamodel, so the kind words find it; a schema, a table and a class are what Generate can be
/// about, a column and a package are not; and its limits are its commands'.
#[test]
fn each_notation_answers_the_words_and_limits_of_its_own_elements() {
    use archforge_shell_api::notation_ui::NotationUi;
    let uis = SCREENS.notation_uis();
    archforge_ui_egui::i18n::set_language("en");
    for ui in uis {
        assert!(!ui.created_classes().is_empty());
        for class in ui.created_classes() {
            assert_eq!(class.metamodel(), ui.metamodel(), "{class:?} is not of the metamodel {}", ui.metamodel());
        }
    }
    let (h, customer) = table_harness();
    let st = h.state().session.as_ref().unwrap().doc();
    let customer = st.by_uuid(archforge_mof::Uuid::parse(&customer).unwrap()).unwrap();
    let schema = archforge_er::rules::schema_of(st, customer).unwrap();
    let email = st.alive().find(|o| archforge_core::name_of(st, *o) == "email").unwrap();
    let er = er_ui::ErUi;
    assert_eq!(er.scope_word(st, schema).as_deref(), Some("Schema"));
    assert_eq!(er.scope_word(st, customer).as_deref(), Some("Table"));
    assert_eq!(er.scope_word(st, email), None, "a column is no scope");
    assert_eq!((er.name_limit(), er.description_limit()), (archforge_er::rules::MAX_NAME, archforge_er::rules::MAX_TEXT));
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let root = id(s.execute("uml.model.root", &serde_json::json!({})).unwrap().value);
        let sales = id(s.execute("uml.package.add", &serde_json::json!({ "parent": root, "name": "sales" })).unwrap().value);
        s.execute("uml.class.add", &serde_json::json!({ "package": sales, "name": "Party" })).unwrap();
    }
    let st = h.state().session.as_ref().unwrap().doc();
    let o = |name: &str| st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap();
    let uml = uml_ui::UmlUi;
    assert_eq!(uml.scope_word(st, o("Party")).as_deref(), Some("Class"));
    assert_eq!(uml.scope_word(st, o("sales")), None, "a package is no scope");
    assert_eq!((uml.name_limit(), uml.description_limit()), (archforge_uml::commands::MAX_NAME, archforge_uml::descriptions::MAX_DESCRIPTION));
}

/// The notations the shell knows are never none (AR-785): a description field for an element no
/// notation owns takes the most any of them takes, which is the 4096 characters every description
/// field took before the notations said their own, never a fallback over an empty list.
#[test]
fn the_shell_knows_notations_and_their_longest_description_is_the_old_limit() {
    let uis = SCREENS.notation_uis();
    assert!(!uis.is_empty());
    assert_eq!(uis.iter().map(|ui| ui.description_limit()).max(), Some(archforge_er::rules::MAX_TEXT));
    assert_eq!(archforge_er::rules::MAX_TEXT, 4096);
}

/// Each notation the shell knows starts with a state of its own that nothing is open in, reached
/// only as that notation's own type; a notation the shell does not know has none there. Every
/// Properties editor card is named by its notation and its own name, so no two cards meet (AR-787).
#[test]
fn each_notation_starts_with_a_state_of_its_own_and_its_cards_are_its_own() {
    use archforge_shell_api::notation_ui::NotationStates;
    let uis = SCREENS.notation_uis();
    let states = NotationStates::new(uis);
    assert!(er_state::er(&states).is_some(), "ER keeps its own state");
    assert!(uml_state::uml(&states).is_some(), "UML keeps its own state");
    assert!(!states.editing() && !states.holds_keys(), "nothing is open in a fresh state");
    let open = states.open_editors();
    assert!(open.iter().all(|(_, editor)| editor.is_none()), "no editor is open in a fresh state");
    let cards: Vec<_> = open.iter().map(|(card, _)| *card).collect();
    let er_cards: Vec<_> = cards.iter().filter(|c| c.notation == archforge_er::INDEX).map(|c| c.card).collect();
    let uml_cards: Vec<_> = cards.iter().filter(|c| c.notation == archforge_uml::INDEX).map(|c| c.card).collect();
    assert_eq!(er_cards, ["column", "key", "check", "index", "type", "object"]);
    assert_eq!(uml_cards, ["member", "constraint", "qualifier", "template", "profile", "nary-end"]);
    assert_eq!(cards.len(), er_cards.len() + uml_cards.len(), "every card is ER's or UML's");
    let sketch = NotationStates::new(ER_ALONE);
    assert!(er_state::er(&sketch).is_some(), "the sketch shell knows ER");
    assert!(uml_state::uml(&sketch).is_none(), "a notation the shell does not know keeps no state there");
}

/// A menu of the shell's one slot is its owner's alone: one of a kind shown per row is recognised
/// whatever its row, and a menu of the same key under another owner, the shell or another
/// notation, is never taken for it (AR-787).
#[test]
fn a_menu_is_recognised_only_by_its_owner_and_key() {
    use archforge_ui_egui::panels::MenuId;
    let (er, uml) = (archforge_er::INDEX, archforge_uml::INDEX);
    let pair = er_state::menus::PAIR;
    assert_eq!(pair.at(3).index_in(pair), Some(3), "a key pair's menu is ER's pair menu, by its row");
    assert_eq!(pair.at(3), MenuId::of(er, "pair").at(3), "the row changes the index alone");
    assert_eq!(MenuId::of(er, "points").index_in(pair), None, "another key of the same notation is another menu");
    assert_eq!(MenuId::of(uml, "pair").at(3).index_in(pair), None, "the same key of another notation is another menu");
    assert_eq!(MenuId::shell("pair").at(3).index_in(pair), None, "the same key of the shell is another menu");
    assert_ne!(pair.at(1), pair.at(2), "two rows' menus are two menus");

    let er_menus = {
        use archforge_er_ui::snapshot::er_state::menus::*;
        [
            KIND,
            POINTS,
            PAIR,
            ON_DELETE,
            ON_UPDATE,
            DEFERRABLE,
            MATCH,
            KEY_COLUMN,
            GENERATION,
            INDEX_COLUMN,
            INDEX_NULLS,
            TYPE_KIND,
            COLUMN_TYPE,
            SUBTYPE_ADD,
            DISCRIMINATOR,
            MAPPING,
            OWNED_BY,
        ]
    };
    let uml_menus = {
        use uml_state::menus::*;
        [
            MEMBER_VISIBILITY,
            MEMBER_TYPE,
            PARAM_TYPE,
            MEMBER_DEFAULT,
            MEMBER_SUBSETS,
            MEMBER_REDEFINES,
            INLINE_TYPE,
            END_AGGREGATION,
            END_MULTIPLICITY,
            END_DEFAULT,
            END_SUBSETS,
            END_REDEFINES,
            QUALIFIER_TYPE,
            TEMPLATE_KIND,
            TEMPLATE_CONSTRAINT,
            TEMPLATE_DEFAULT,
            BINDING_BOUND,
            BINDING_TEMPLATE,
            BINDING_ARGUMENT,
            NARY_END_TYPE,
            NARY_END_MULTIPLICITY,
            CLASS_OWNER,
            NESTED_KIND,
            PACKAGE_PARENT,
            SET_MEMBER,
            SET_JOIN,
            CONSTRAINT_LANGUAGE,
            CONSTRAINT_ELEMENT,
            STEREOTYPE_PROFILE,
            STEREOTYPE_EXTENDS,
            EXTENSION_METACLASS,
            APPLIED_PROFILE,
            STEREOTYPE_PICK,
            STEREOTYPE_VALUE,
        ]
    };
    let shell_menus = archforge_ui_egui::testing::shell_menus();
    for (owner, scope, menus) in [
        ("ER", MenuId::of(er, "").scope, &er_menus[..]),
        ("UML", MenuId::of(uml, "").scope, &uml_menus[..]),
        ("the shell", MenuId::shell("").scope, &shell_menus[..]),
    ] {
        for (i, m) in menus.iter().enumerate() {
            assert_eq!((m.scope, m.index), (scope, 0), "{owner}'s {} is {owner}'s, the first of its kind", m.key);
            let twins: Vec<&str> = menus[..i].iter().filter(|o| o.index_in(*m).is_some()).map(|o| o.key).collect();
            assert!(twins.is_empty(), "{owner}'s menu key {} names one menu, not {twins:?} too", m.key);
        }
    }
}

/// A notation's state belongs to its project, as the panels and the canvas do: a project opened
/// beside another starts fresh, the one parked keeps its tools' kinds when shown again while its
/// drawing under way ends, and a project opened after the last one closed starts fresh too (AR-787).
#[test]
fn a_notation_s_state_goes_with_its_project() {
    use uml_classifier::Classifier;
    let opened = |name: &str| archforge_ui_egui::Opened { name: name.into(), path: format!("/tmp/{name}.archforge").into(), ..Default::default() };
    let mut shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
    shell.open_project(opened("First"));
    uml_of_mut(&mut shell).classifier = Classifier::Interface;
    uml_of_mut(&mut shell).nary = Some(uml_nary::Nary::AddEnd { diagram: archforge_mof::Uuid([7; 16]), association: archforge_mof::Uuid([7; 16]) });
    shell.open_project(opened("Second"));
    assert_eq!(uml_of(&shell).classifier, Classifier::Class, "a project opened beside another starts fresh");
    uml_of_mut(&mut shell).classifier = Classifier::DataType;
    shell.activate(0);
    assert_eq!(uml_of(&shell).classifier, Classifier::Interface, "the parked project keeps its own");
    assert!(uml_of(&shell).nary.is_none(), "a drawing under way ended as its project was set aside");
    shell.activate(1);
    assert_eq!(uml_of(&shell).classifier, Classifier::DataType);
    shell.close_project();
    shell.close_project();
    assert!(shell.tabs.is_empty(), "both closed");
    shell.open_project(opened("Third"));
    assert_eq!(uml_of(&shell).classifier, Classifier::Class, "a project opened after the last closed starts fresh");
}

/// What a notation keeps about an element goes when the element does, and stays while it is there:
/// ER's editors, a role, the key card and the mapping offer once their table or schema is gone, and
/// UML's row typed in place, profile editor, its refusal and an association's ends once their
/// element is. A row typed in place is being edited and holds the canvas's keys (AR-787).
#[test]
fn a_notation_drops_what_it_keeps_about_an_element_once_the_element_is_gone() {
    use archforge_er_ui::snapshot::er_objects::ObjectKind;
    use archforge_er_ui::snapshot::er_types::TypeKind;
    let (mut h, nodes) = related_sample_in(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let s = h.state_mut();
    let session = s.session.as_mut().unwrap();
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let schema = id(session.execute("er.schema.add", &serde_json::json!({ "name": "Shop" })).unwrap().value);
    let table = id(session.execute("er.entity.add", &serde_json::json!({ "schema": schema.to_string(), "name": "Customer" })).unwrap().value);
    let store = session.doc();
    let node = store.by_uuid(archforge_mof::Uuid::parse(&nodes["Catalog"]).unwrap()).unwrap();
    let class = store.uuid(store.get(node, archforge_diagram::node::ELEMENT).unwrap().as_ref().unwrap()).unwrap();
    assert!(
        archforge_ui_egui::testing::cx(s, |cx| uml_inline::open(cx, class, uml_panel::MemberKind::Attribute, None)),
        "Catalog's card takes a row"
    );
    assert!(
        archforge_ui_egui::testing::notation_states(s).editing() && archforge_ui_egui::testing::notation_states(s).holds_keys(),
        "a row typed in place is edited and holds the keys"
    );
    archforge_ui_egui::testing::cx(s, |cx| er_table::open_column(cx, table, None));
    archforge_ui_egui::testing::cx(s, |cx| er_keys::open(cx, table, None));
    archforge_ui_egui::testing::cx(s, |cx| er_checks::open(cx, table, None));
    archforge_ui_egui::testing::cx(s, |cx| er_indexes::open(cx, table, None));
    archforge_ui_egui::testing::cx(s, |cx| er_types::open(cx, schema, TypeKind::Domain, None));
    archforge_ui_egui::testing::cx(s, |cx| er_objects::open(cx, schema, ObjectKind::Sequence, None));
    let er = er_of_mut(s);
    er.role = Some(er_relation::RoleEdit { target: table, end: 0, text: "buyer".into() });
    er.no_key_card = Some(table);
    er.mapping = Some(er_connect::MappingOffer { relationship: table, name: "CustomerCustomer".into(), refused: None });
    let modifiers = uml_relate::EndModifiers {
        is_static: false,
        default: String::new(),
        derived: false,
        read_only: false,
        ordered: false,
        unique: true,
        subsets: Vec::new(),
        redefines: Vec::new(),
    };
    let uml = uml_of_mut(s);
    uml.profile_edit = Some(uml_profiles::ProfileEdit { owner: class, target: None, choice: String::new(), opened: true });
    uml.profile_refused = Some(uml_profiles::ProfileRefusal { owner: class, why: "in use".into(), uses: Vec::new() });
    uml.ends = Some(uml_relate::EndsEdit {
        association: class,
        role: Default::default(),
        multiplicity: Default::default(),
        written_role: Default::default(),
        written: Default::default(),
        refused: Default::default(),
        role_tried: Default::default(),
        modifiers: [modifiers.clone(), modifiers.clone()],
        written_modifiers: [modifiers.clone(), modifiers],
        modifier_refused: Default::default(),
        modifiers_open: Default::default(),
        modifiers_last: None,
    });
    let kept = |s: &Shell| {
        let (er, uml) = (er_of(s), uml_of(s));
        [
            er.column.is_some(),
            er.key.is_some(),
            er.check.is_some(),
            er.index.is_some(),
            er.type_edit.is_some(),
            er.object_edit.is_some(),
            er.role.is_some(),
            er.no_key_card.is_some(),
            er.mapping.is_some(),
            uml.inline.is_some(),
            uml.profile_edit.is_some(),
            uml.profile_refused.is_some(),
            uml.ends.is_some(),
        ]
    };
    let retain = archforge_ui_egui::testing::retain_valid;
    retain(s);
    assert_eq!(kept(s), [true; 13], "everything stays while its element is there");
    let session = s.session.as_mut().unwrap();
    session.execute("er.schema.remove", &serde_json::json!({ "schema": schema.to_string() })).unwrap();
    session.execute("element.remove", &serde_json::json!({ "ids": [class.to_string()] })).unwrap();
    retain(s);
    assert_eq!(kept(s), [false; 13], "everything goes with its element");
}

/// Package navigation is UML's kind's (AR-788): before UML's kind draws a package's diagram it
/// lands the entry still pending, at 100 % with the content centred, and after drawing it shows the
/// path bar and gives the room it takes; ER's kind, which keeps the defaults, leaves the landing
/// pending and the view as it is, draws no path bar and takes no room. In light and dark.
#[test]
fn package_navigation_is_umls_kinds_and_ers_does_none() {
    use archforge_shell_api::kinds::DiagramKind;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        let (_, first, sales, sales_d) = first_and_sales(&mut h);
        archforge_ui_egui::canvas::open(h.state_mut(), first);
        h.run();
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_package_nav::enter(cx, sales, 0.0));
        (h.state_mut().canvas.zoom, h.state_mut().canvas.pan) = (0.5, egui::vec2(33.0, 44.0));
        let shell = h.state_mut();
        let d = shell.session.as_ref().unwrap().doc().by_uuid(sales_d).unwrap();
        let p = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark);
        let view = |shell: &Shell| (shell.canvas.zoom, shell.canvas.pan, uml_of(shell).nav.centre);
        archforge_ui_egui::testing::recorded_alone(shell, |shell, ui| {
            archforge_ui_egui::testing::cx(shell, |cx| er_kind::ErKind.before_draw(cx, ui, CANVAS, d))
        });
        assert_eq!(view(shell), (0.5, egui::vec2(33.0, 44.0), true), "{theme:?}: the default lands nothing");
        archforge_ui_egui::testing::recorded_alone(shell, |shell, ui| {
            archforge_ui_egui::testing::cx(shell, |cx| uml_ui::UmlKind.before_draw(cx, ui, CANVAS, d))
        });
        assert_eq!(view(shell), (uml_package_nav::LANDING, egui::Vec2::ZERO, false), "{theme:?}: UML lands the entry");
        let mut room = (0.0, 0.0);
        let er = archforge_ui_egui::testing::recorded_alone(shell, |shell, ui| {
            room.0 = archforge_ui_egui::testing::cx(shell, |cx| er_kind::ErKind.after_draw(cx, ui, p, CANVAS, d, None))
        });
        let uml = archforge_ui_egui::testing::recorded_alone(shell, |shell, ui| {
            room.1 = archforge_ui_egui::testing::cx(shell, |cx| uml_ui::UmlKind.after_draw(cx, ui, p, CANVAS, d, None))
        });
        assert!(er.is_empty() && room.0 == 0.0, "{theme:?}: the default draws nothing: {er:?}");
        assert!(uml.iter().any(|i| i == "workspace.canvas.path") && room.1 > 0.0, "{theme:?}: UML's path bar: {uml:?} {room:?}");
    }
}

/// A package's card is drawn by the kind that draws packages whatever the scene's own kind: on a
/// scene of UML's kind, of a kind that leaves the card to the canvas (ER's) and of no kind, its tab
/// and thumbnail are drawn alike, as a stored project may put the card anywhere it opens; with no
/// kind asked at all, the canvas's own card is all there is. In light and dark.
#[test]
fn a_package_card_is_drawn_by_the_kind_that_draws_packages_whatever_the_scenes_kind() {
    let (mut h, top, _, card, _, _) = package_preview_harness(ThemeKind::Light);
    let session = h.state_mut().session.take().unwrap();
    drop(h);
    let (none, clean) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    let (tab, preview) = (format!("workspace.canvas.node.{card}.tab"), format!("workspace.canvas.node.{card}.preview"));
    let uml: &'static dyn archforge_shell_api::kinds::DiagramKind = &uml_ui::UmlKind;
    let er: &'static dyn archforge_shell_api::kinds::DiagramKind = &er_kind::ErKind;
    for dark in [false, true] {
        for scene in [Some(uml), Some(er), None] {
            let (texts, at, _) =
                archforge_ui_egui::testing::drawn_alone_at(&session, &top.to_string(), (scene, SCREENS.kinds()), dark, 1000.0, &none, &clean);
            let ids: Vec<&String> = at.iter().map(|(i, _)| i).collect();
            let named = scene.map(|k| k.kind());
            assert!(ids.contains(&&tab) && ids.contains(&&preview), "{dark} {named:?}: the package's card: {ids:?}");
            assert!(texts.iter().any(|t| t == "Sales"), "{dark} {named:?}: its name in its tab");
        }
        let (_, at, _) = archforge_ui_egui::testing::drawn_alone_at(&session, &top.to_string(), (None, &[]), dark, 1000.0, &none, &clean);
        assert!(at.iter().all(|(i, _)| *i != tab && *i != preview), "{dark}: the canvas's own card, no tab: {at:?}");
        assert!(at.iter().any(|(i, _)| *i == format!("workspace.canvas.node.{card}")), "{dark}: the card still drawn");
    }
}

/// What each notation draws over the canvas goes at its own layer (AR-789): ER's mapping table
/// offer over the fade, under the toast, and nothing at the drafts, rows and menus; UML, with
/// nothing of its own open, draws nothing at any layer. In light and dark.
#[test]
fn ers_overlay_is_its_mapping_offer_at_the_offers_layer() {
    use archforge_shell_api::notation_ui::Layer;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = diagram_harness_in(theme);
        let rel = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::RELATIONSHIP)).unwrap()).unwrap()
        };
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| er_connect::offer_mapping(cx, rel));
        let (shapes, ids) = overlaid(&mut h, &er_ui::ErUi, Layer::Offers);
        assert!(shapes > 0 && ids.iter().any(|i| i == "workspace.mapping.name"), "{theme:?}: the offer, {ids:?}");
        for layer in [Layer::Drafts, Layer::Rows, Layer::Menus] {
            assert_eq!(overlaid(&mut h, &er_ui::ErUi, layer), (0, Vec::new()), "{theme:?}: ER draws nothing at {layer:?}");
        }
        for layer in [Layer::Drafts, Layer::Rows, Layer::Menus, Layer::Offers] {
            assert_eq!(overlaid(&mut h, &uml_ui::UmlUi, layer), (0, Vec::new()), "{theme:?}: UML draws nothing at {layer:?}");
        }
        assert!(er_of(h.state()).mapping.is_some(), "{theme:?}: the offer is still open");
    }
}

/// What UML draws over the canvas goes at its own layers (AR-789): a template binding's draft at
/// the drafts, a member typed in place on its card at the rows, the menu of generalization lines at
/// the menus, each at that layer alone, and nothing at the offers; ER, with nothing of its own open,
/// draws nothing at any layer. In light and dark.
#[test]
fn umls_overlays_go_at_their_layers() {
    use archforge_shell_api::notation_ui::Layer;
    let all = [Layer::Drafts, Layer::Rows, Layer::Menus, Layer::Offers];
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        // A binding drawn and not applied: its draft's dashed line, which records no control.
        let (mut h, _, (from, to)) = binding_sample(theme);
        uml_of_mut(h.state_mut()).relation = uml_relate::Relate::TemplateBinding;
        let d = h.state().session.as_ref().unwrap().doc().by_uuid(h.state().canvas.active.unwrap()).unwrap();
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_relate::connect(cx, d, from, to));
        h.run();
        for layer in all {
            let (shapes, ids) = overlaid(&mut h, &uml_ui::UmlUi, layer);
            assert_eq!(shapes > 0, layer == Layer::Drafts, "{theme:?}: the draft is drawn at {layer:?} alone");
            assert!(ids.is_empty(), "{theme:?}: {layer:?} {ids:?}");
            assert_eq!(overlaid(&mut h, &er_ui::ErUi, layer), (0, Vec::new()), "{theme:?}: ER draws nothing at {layer:?}");
        }
        // A member typed on Catalog's card, and the menu of three selected generalization lines.
        let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let (gens, _) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_payment_kinds).unwrap();
        let class = {
            let st = h.state().session.as_ref().unwrap().doc();
            let node = st.by_uuid(archforge_mof::Uuid::parse(&nodes["Catalog"]).unwrap()).unwrap();
            st.uuid(st.get(node, archforge_diagram::node::ELEMENT).unwrap().as_ref().unwrap()).unwrap()
        };
        assert!(
            archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_inline::open(cx, class, uml_panel::MemberKind::Attribute, None)),
            "{theme:?}: the row opens"
        );
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": gens })).unwrap();
        h.run();
        uml_of_mut(h.state_mut()).line_menu = Some(rect_of(&h, "workspace.canvas").center());
        for layer in all {
            let (_, ids) = overlaid(&mut h, &uml_ui::UmlUi, layer);
            let row = ids.iter().any(|i| i.starts_with("workspace.canvas.member."));
            let menu = ids.iter().any(|i| i.starts_with("workspace.canvas.contextMenu"));
            assert_eq!((row, menu), (layer == Layer::Rows, layer == Layer::Menus), "{theme:?}: at {layer:?}, {ids:?}");
            assert_eq!(overlaid(&mut h, &er_ui::ErUi, layer), (0, Vec::new()), "{theme:?}: ER draws nothing at {layer:?}");
        }
    }
}

/// The canvas starts each line where the diagram's kind says (AR-788): drawn with UML's kind, an
/// n-ary association's legs that leave the diamond's node away from a corner reach on to its outline, so each leg's drawn
/// extent holds the one drawn with ER's kind, which starts lines at the node's border, and at least
/// one leg reaches further. In light and dark.
#[test]
fn the_canvas_starts_n_ary_legs_where_umls_kind_says() {
    let (mut h, ids) = nary_sample(ThemeKind::Light, true);
    let mut session = h.state_mut().session.take().unwrap();
    drop(h);
    // Customer moves under the diamond beside Catalog: their two legs share the diamond's lower
    // side, spread along it, so they leave its node away from the diamond's corner.
    session.execute("diagram.move", &serde_json::json!({ "nodes": [ids["customer"]], "dx": 0.0, "dy": 480.0 })).unwrap();
    let legs: Vec<String> = {
        let st = session.doc();
        let diamond = st.by_uuid(archforge_mof::Uuid::parse(&ids["diamond"]).unwrap()).unwrap();
        let d = st.by_uuid(archforge_mof::Uuid::parse(&ids["diagram"]).unwrap()).unwrap();
        st.list(d, archforge_diagram::diagram::EDGE)
            .unwrap()
            .into_iter()
            .filter_map(|v| v.as_ref())
            .filter(|e| st.get(*e, archforge_diagram::edge::SOURCE).ok().and_then(|v| v.as_ref()) == Some(diamond))
            .map(|e| format!("workspace.canvas.edge.{}", st.uuid(e).unwrap()))
            .collect()
    };
    assert_eq!(legs.len(), 3, "three legs");
    let (none, clean) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    for dark in [false, true] {
        let leg_rects = |kind: &'static dyn archforge_shell_api::kinds::DiagramKind| {
            let (_, at, _) =
                archforge_ui_egui::testing::drawn_alone_at(&session, &ids["diagram"], (Some(kind), SCREENS.kinds()), dark, 1000.0, &none, &clean);
            legs.iter().map(|l| at.iter().find(|(id, _)| id == l).map(|(_, r)| *r).unwrap()).collect::<Vec<_>>()
        };
        let (uml, er) = (leg_rects(&uml_ui::UmlKind), leg_rects(&er_kind::ErKind));
        assert!(uml.iter().zip(&er).all(|(u, e)| u.contains_rect(*e)), "{dark}: {uml:?} hold {er:?}");
        assert!(uml.iter().zip(&er).any(|(u, e)| u != e), "{dark}: a leg reaches on to the diamond: {uml:?} {er:?}");
    }
}

/// The n-ary hint bar is its diagram's kind's (AR-788): with an n-ary association being drawn, UML's
/// kind draws it at the canvas's top; ER's kind, which keeps the default, draws none in the same
/// state. In light and dark.
#[test]
fn the_n_ary_hint_bar_is_umls_kinds_and_ers_draws_none() {
    use archforge_shell_api::kinds::DiagramKind;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = nary_sample(theme, false);
        arm_nary(&mut h);
        let at = card(&h, &ids["customer"]);
        click(&mut h, at);
        let hinted = |kind: &dyn DiagramKind, shell: &mut Shell| {
            let p = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark);
            let ids = archforge_ui_egui::testing::recorded_alone(shell, |shell, ui| {
                archforge_ui_egui::testing::cx(shell, |cx| kind.hint_bar(cx, ui, p, CANVAS, 0.0))
            });
            ids.iter().any(|i| i == "workspace.canvas.gestureHint")
        };
        assert!(hinted(&uml_ui::UmlKind, h.state_mut()), "{theme:?}: UML's kind draws the hint");
        assert!(!hinted(&er_kind::ErKind, h.state_mut()), "{theme:?}: the default draws none");
    }
}

/// What goes with a removal and what keeps one from happening name an element without a name by its
/// kind as the notations the shell registered name it, not the app's own list: deleting a class
/// says that «Trace» on its unnamed association goes with it, and removing the stereotype Trace is
/// refused for that use, each asked of the class's or the stereotype's notation as the delete
/// dialog and Models ask, in the worded notation's word when it is registered first and in UML's
/// otherwise.
#[test]
fn what_goes_with_a_removal_is_worded_by_the_notations_the_shell_registered() {
    use serde_json::json;
    archforge_ui_egui::i18n::set_language("en");
    let mut s = archforge_notations::NOTATIONS
        .new_project_session(
            "Shop",
            Box::new({
                let ids = test_ids();
                move || ids()
            }),
        )
        .unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
    let commerce = run("uml.package.add", json!({ "name": "Commerce" }));
    let order = run("uml.class.add", json!({ "package": commerce, "name": "Order" }));
    let customer = run("uml.class.add", json!({ "package": commerce, "name": "Customer" }));
    let audit = run("uml.profile.add", json!({ "name": "Audit" }));
    let trace = run("uml.stereotype.add", json!({ "profile": audit, "name": "Trace", "extends": ["Association"] }));
    run("uml.profile.apply", json!({ "package": commerce, "profile": audit }));
    let link = run("uml.association.add", json!({ "from": order, "to": customer }));
    s.execute("uml.stereotype.apply", &json!({ "element": link, "stereotype": trace })).unwrap();
    let at = |id: &str| s.doc().by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    let (order, trace) = (at(&order), at(&trace));
    let mut shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
    let mut worded = |shell: &Shell| {
        let uis = archforge_ui_egui::testing::notation_uis(shell);
        let mut asked = |o| archforge_shell_api::explorer::Delete::of(uis, &mut s, &[o], Vec::new());
        (asked(order).unwrap().consequences, asked(trace).unwrap_err())
    };
    let said = |what: &str| {
        let along = vec!["1 relationship goes with it.".to_string(), format!("1 stereotype application goes with it: «Trace» on {what}.")];
        (along, format!("Trace is in use: «Trace» on {what}. Remove those first."))
    };
    assert_eq!(worded(&shell), said("an association"), "the app's notations");
    archforge_ui_egui::testing::set_notation_uis(&mut shell, WORDS_UIS);
    assert_eq!(worded(&shell), said(WORDED_ASSOCIATION), "the worded notation first");
}

/// A diagram's kind draws its own figures beyond what the notations describe (AR-788): UML's kind
/// draws an association class's tie to its card, its name at its line's middle on a diagram without
/// the card, and a generalization set's line and label across its member's line; ER's kind, which
/// keeps the defaults, draws none of them on the same diagram, while the lines and cards stay. In
/// light and dark.
#[test]
fn a_diagrams_kind_draws_its_own_figures_and_ers_draws_none() {
    use archforge_er_ui::snapshot::er_kind::ErKind;
    use uml_ui::UmlKind;
    let mut r = reviews(ThemeKind::Light);
    let (_, edge, card) = r.review();
    let (d, customer, package) = (r.diagram.clone(), r.ids["Customer"].clone(), r.package.clone());
    let s = r.h.state_mut().session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let member = run("uml.class.add", serde_json::json!({ "package": package, "name": "Member" }));
    run("diagram.place", serde_json::json!({ "diagram": d, "element": member, "x": 80, "y": 160, "width": 240, "height": 136 }));
    let g = run("uml.generalization.add", serde_json::json!({ "specific": member, "general": customer }));
    run("diagram.connect-all", serde_json::json!({ "diagram": d }));
    let set = run("uml.generalization-set.add", serde_json::json!({ "generalizations": [g], "name": "Kinds" }));
    let mut session = r.h.state_mut().session.take().unwrap();
    drop(r);
    let (none, clean) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    let (tie, name) = (format!("workspace.canvas.edge.{edge}.tie"), format!("workspace.canvas.edge.{edge}.name"));
    let sets = [format!("workspace.canvas.generalizationSet.{set}"), format!("workspace.canvas.generalizationSet.{set}.line")];
    for dark in [false, true] {
        let (texts, uml, _) = drawn_alone(&session, &d, Some(&UmlKind), dark, 1000.0, &none, &clean);
        assert!(uml.contains(&tie) && !uml.contains(&name), "{dark}: UML ties the line to its card: {uml:?}");
        assert!(sets.iter().all(|i| uml.contains(i)) && texts.iter().any(|t| t == "Kinds"), "{dark}: UML draws the set: {uml:?}");
        let (texts, er, _) = drawn_alone(&session, &d, Some(&ErKind), dark, 1000.0, &none, &clean);
        assert!(!er.contains(&tie) && !er.contains(&name) && sets.iter().all(|i| !er.contains(i)), "{dark}: the default draws none: {er:?}");
        assert!(!texts.iter().any(|t| t == "Kinds"), "{dark}: no set label: {texts:?}");
        assert!(er.contains(&format!("workspace.canvas.edge.{edge}")) && texts.iter().any(|t| t == "Review"), "{dark}: the line and card stay");
    }
    // Without its card the line goes too, and comes back alone.
    session.execute("diagram.unplace", &serde_json::json!({ "nodes": [card] })).unwrap();
    session.execute("diagram.connect-all", &serde_json::json!({ "diagram": d })).unwrap();
    let (tie, name) = {
        let st = session.doc();
        let ac = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION_CLASS)).unwrap();
        let edge = st.uuid(archforge_diagram::views_of(st, ac).1[0]).unwrap();
        (format!("workspace.canvas.edge.{edge}.tie"), format!("workspace.canvas.edge.{edge}.name"))
    };
    for dark in [false, true] {
        let (_, uml, _) = drawn_alone(&session, &d, Some(&UmlKind), dark, 1000.0, &none, &clean);
        assert!(uml.contains(&name) && !uml.contains(&tie), "{dark}: UML names the line without its card: {uml:?}");
        let (texts, er, _) = drawn_alone(&session, &d, Some(&ErKind), dark, 1000.0, &none, &clean);
        assert!(!er.contains(&name) && !texts.iter().any(|t| t == "Review"), "{dark}: the default names nothing: {texts:?}");
    }
}

/// Each refusal belongs to one notation (AR-786): no typed reason, no reason a command is not
/// available, in a project without a model root or in a new one, and no rename command that may
/// leave its element unnamed is claimed by two of the registered notations. Some notation claims at
/// least one of each of the three, so the samples reach the hooks.
#[test]
fn no_two_notations_claim_the_same_refusal() {
    use archforge_shell_api::notation_ui::NotationUi;
    let uis = SCREENS.notation_uis();
    archforge_ui_egui::i18n::set_language("en");
    let claimants = |claims: &dyn Fn(&dyn NotationUi) -> bool| uis.iter().filter(|ui| claims(**ui)).map(|ui| ui.metamodel()).collect::<Vec<_>>();
    let mut claimed = [0; 3];
    for reason in every_reason() {
        let by = claimants(&|ui| ui.said(uis, &reason).is_some());
        assert!(by.len() <= 1, "{reason:?} is said by the notations of the metamodels {by:?}");
        claimed[0] += by.len();
    }
    let ids = || {
        let mut n: u128 = 0;
        Box::new(move || {
            n += 1;
            archforge_mof::Uuid(n.to_le_bytes())
        })
    };
    let rootless = archforge_notations::NOTATIONS.store(ids()).unwrap();
    let options = archforge_engine::Options::default();
    let rootless = archforge_engine::Session::with_view(
        archforge_notations::NOTATIONS.registry().unwrap(),
        rootless,
        1,
        options,
        archforge_notations::NOTATIONS.view(),
    );
    let new = archforge_notations::NOTATIONS.new_project_session("Shop", ids()).unwrap();
    for info in [&rootless, &new].into_iter().flat_map(|session| session.registry().infos(&session.facts())) {
        if let Some(reason) = info.disabled_reason {
            let by = claimants(&|ui| ui.disabled(reason).is_some());
            assert!(by.len() <= 1, "{reason:?} is said by the notations of the metamodels {by:?}");
            claimed[1] += by.len();
        }
        let by = claimants(&|ui| ui.may_be_unnamed(info.id));
        assert!(by.len() <= 1, "{} may leave its element unnamed for the notations of the metamodels {by:?}", info.id);
        claimed[2] += by.len();
    }
    assert!(claimed.iter().all(|n| *n > 0), "claims of typed reasons, reasons not available and renames: {claimed:?}");
}

/// Every reason a UML command types has its words (AR-1052): each `Reason` the sources of
/// `archforge_uml` name is among [`every_reason`]'s samples and said by the shell with the app's
/// notations, one with a kind written beside it as said of that kind. A new reason without words, which
/// a screen would show in the engine's English in every language, fails here. Only what a command given
/// by hand can meet needs none: a cursor into a listing that is gone, and an object's classifiers given
/// as no ids or one of them twice.
#[test]
fn every_reason_a_uml_command_types_has_its_words() {
    archforge_ui_egui::i18n::set_language("en");
    let samples: Vec<(String, bool)> =
        every_reason().iter().map(|r| (format!("{r:?}"), archforge_shell_api::panels::said(SCREENS.notation_uis(), r).is_some())).collect();
    let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/uml/src")];
    let mut named = std::collections::BTreeSet::new();
    while let Some(dir) = dirs.pop() {
        for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let code = std::fs::read_to_string(path).unwrap();
            let code = code.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
            for (at, reason) in code.match_indices("Reason::") {
                let rest = &code[at + reason.len()..];
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect();
                let kind = rest[name.len()..].trim_start_matches([' ', '{', '\n']).strip_prefix("kind: \"").map(|k| k.split('"').next().unwrap());
                named.insert((name, kind.map(str::to_string)));
            }
        }
    }
    assert!(named.len() > 80, "the scan reads the reasons: {}", named.len());
    let said = |(name, kind): &(String, Option<String>)| {
        samples.iter().any(|(sample, said)| {
            let rest = sample.strip_prefix(name.as_str()).filter(|rest| !rest.starts_with(char::is_alphanumeric));
            *said && rest.is_some_and(|rest| kind.as_ref().is_none_or(|k| rest.starts_with(&format!(" {{ kind: {k:?}"))))
        })
    };
    let by_hand = [("ExpiredResult", None), ("IdEmpty", Some("classifier")), ("IdsExpected", Some("classifier")), ("NamedTwice", Some("classifier"))];
    let unsaid: Vec<_> = named.iter().filter(|reason| !said(reason)).map(|(name, kind)| (name.as_str(), kind.as_deref())).collect();
    assert_eq!(unsaid, by_hand, "no sample, or no words");
}

/// In a narrow window, New diagram's kind cards stand one above the other.
#[test]
fn in_a_narrow_window_the_kinds_cards_stand_one_above_the_other() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(520.0, 900.0));
    h.state_mut().state.explorer_collapsed = true;
    h.run();
    archforge_ui_egui::diagrams::open_new(h.state_mut());
    h.run();
    let (er, class) = (rect_of(&h, "workspace.new-diagram.type.er"), rect_of(&h, "workspace.new-diagram.type.uml.structure"));
    assert!(er.bottom() < class.top() && (er.left() - class.left()).abs() < 0.5, "{er:?} {class:?}");
    let window = h.ctx.content_rect();
    assert!(window.contains_rect(er) && window.contains_rect(class), "both fit");
}

/// New diagram's steps, in light and dark: the cards, their names and the title read out
/// (AR-554), the arrow keys, a UML structure diagram's type (AR-957), Back, Cancel, a refused name
/// and a group's `+`.
#[test]
fn new_diagram_asks_the_kind_first_then_its_details_and_back_keeps_what_was_typed() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        let elements = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().doc().alive().count();
        let before = elements(&h);
        let step = |h: &Harness<'static, Shell>| h.state().diagrams.new.as_ref().map(|n| n.step);
        // Step 1: a card for each kind, side by side, the first chosen.
        let at = rect_of(&h, "workspace.tabs.add").center();
        click(&mut h, at);
        assert_eq!(step(&h), Some(archforge_ui_egui::diagrams::Step::Kind));
        let (er, class) = (rect_of(&h, "workspace.new-diagram.type.er"), rect_of(&h, "workspace.new-diagram.type.uml.structure"));
        assert!(er.right() < class.left() && (er.top() - class.top()).abs() < 0.5, "{theme:?}: side by side");
        assert!(er.width() >= 240.0, "{theme:?}: room for the card to read");
        assert!(painted(&h).iter().any(|t| t == "Step 1 of 2 · Choose what the diagram shows"));
        assert_eq!(h.state().diagrams.new.as_ref().unwrap().kind, archforge_er::DIAGRAM_KIND);
        // The UML structure diagram's card: its name and what it shows painted, its name read out
        // as the choice's; the dialog's title read out as its heading (AR-554).
        let found = painted(&h);
        let said = "Classes, packages and the relationships between them.";
        assert!(found.iter().any(|t| t == "UML structure diagram") && found.iter().any(|t| t == said), "{theme:?}: {found:?}");
        assert_eq!(h.get_by_label("UML structure diagram").accesskit_node().role(), egui::accesskit::Role::RadioButton, "{theme:?}");
        assert_eq!(headings(&h), ["New diagram"], "{theme:?}");
        // Found where it is painted: over the painted title, above the cards, from their left edge.
        let title = h.get_by_role_and_label(egui::accesskit::Role::Heading, "New diagram").accesskit_node().bounding_box().expect("bounds");
        let shown = painted_at(&h, "New diagram").expect("the title painted").center();
        assert!(title.contains(egui::accesskit::Point::new(shown.x.into(), shown.y.into())), "{theme:?}: {title:?} over {shown:?}");
        assert!((title.x0 as f32 - er.left()).abs() < 0.5 && title.y1 as f32 <= er.top(), "{theme:?}: {title:?}");
        // The arrow keys move the choice; the name the dialog gave follows the kind, and a kind with
        // types counts a step more.
        key(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(h.state().diagrams.new.as_ref().unwrap().kind, archforge_uml::STRUCTURE_DIAGRAM);
        assert!(painted(&h).iter().any(|t| t == "Step 1 of 3 · Choose what the diagram shows"));
        key(&mut h, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(h.state().diagrams.new.as_ref().unwrap().kind, archforge_er::DIAGRAM_KIND);
        // Cancel makes nothing.
        let at = rect_of(&h, "workspace.new-diagram.cancel").center();
        click(&mut h, at);
        assert!(h.state().diagrams.new.is_none());
        assert_eq!(elements(&h), before, "{theme:?}: nothing made");
        // The class card, then Enter: its types, a card for each, Class diagram chosen, read out as
        // choices, and the arrow keys move the choice among them.
        let at = rect_of(&h, "workspace.tabs.add").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.new-diagram.type.uml.structure").center();
        click(&mut h, at);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(step(&h), Some(archforge_ui_egui::diagrams::Step::Type));
        assert_eq!(headings(&h), ["New UML structure diagram"], "{theme:?}: the title read out");
        let cards: Vec<egui::Rect> =
            archforge_uml::STRUCTURE_TYPES.iter().map(|t| rect_of(&h, &format!("workspace.new-diagram.diagram-type.{t}"))).collect();
        assert!(cards.windows(2).all(|w| w[0].right() < w[1].left()), "{theme:?}: side by side, {cards:?}");
        let found = painted(&h);
        for t in ["Step 2 of 3 · Choose the type of diagram", "Class diagram", "Package diagram", "Object diagram"] {
            assert!(found.iter().any(|f| f == t), "{theme:?}: {t} in {found:?}");
        }
        assert_eq!(h.get_by_label("Package diagram").accesskit_node().role(), egui::accesskit::Role::RadioButton, "{theme:?}");
        let chosen = |h: &Harness<'static, Shell>| h.state().diagrams.new.as_ref().and_then(|n| n.ty);
        assert_eq!(chosen(&h), Some(archforge_uml::CLASS_DIAGRAM_TYPE));
        key(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(chosen(&h), Some(archforge_uml::PACKAGE_DIAGRAM_TYPE));
        key(&mut h, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(chosen(&h), Some(archforge_uml::CLASS_DIAGRAM_TYPE));
        // Enter again: its details, titled for the type, the root package named after the project.
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(step(&h), Some(archforge_ui_egui::diagrams::Step::Details));
        let found = painted(&h);
        assert!(found.iter().any(|t| t == "New class diagram") && found.iter().any(|t| t == "Commerce platform"), "{found:?}");
        assert!(found.iter().any(|t| t == "Step 3 of 3 · Name it and say what it is of"), "{found:?}");
        assert_eq!(headings(&h), ["New class diagram"], "{theme:?}: the title read out");
        // A name typed survives Back, to the types then the kinds, and another kind; an empty name
        // is refused, and Back clears it.
        h.state_mut().diagrams.new.as_mut().unwrap().name = "Domain".into();
        h.run();
        let at = rect_of(&h, "workspace.new-diagram.back").center();
        click(&mut h, at);
        assert_eq!(step(&h), Some(archforge_ui_egui::diagrams::Step::Type));
        let at = rect_of(&h, "workspace.new-diagram.back").center();
        click(&mut h, at);
        assert_eq!(step(&h), Some(archforge_ui_egui::diagrams::Step::Kind));
        let at = rect_of(&h, "workspace.new-diagram.type.er").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.new-diagram.continue").center();
        click(&mut h, at);
        assert_eq!(h.state().diagrams.new.as_ref().map(|n| (n.kind, n.name.as_str())), Some((archforge_er::DIAGRAM_KIND, "Domain")));
        h.state_mut().diagrams.new.as_mut().unwrap().name = "  ".into();
        let at = rect_of(&h, "workspace.new-diagram.create").center();
        click(&mut h, at);
        let refused = h.state().diagrams.new.as_ref().and_then(|n| n.refusal().map(str::to_string)).expect("the empty name is refused");
        read_out(&h, &refused, "workspace.new-diagram.notice");
        assert_eq!(elements(&h), before, "{theme:?}: a refusal makes nothing, no schema either");
        let at = rect_of(&h, "workspace.new-diagram.back").center();
        click(&mut h, at);
        assert!(h.state().diagrams.new.as_ref().is_some_and(|n| n.refusal().is_none()));
        assert!(egui_kittest::kittest::Queryable::query_by_label(&h, &refused).is_none(), "{theme:?}: no longer read out");
        // A double click on a card goes straight on, to the types, then on a type's to the details;
        // Create opens the diagram in its group.
        let at = rect_of(&h, "workspace.new-diagram.type.uml.structure").center();
        // Past egui's double-click window, so the clicks before don't count with these two.
        for _ in 0..40 {
            h.step();
        }
        double_click(&mut h, at);
        assert_eq!(step(&h), Some(archforge_ui_egui::diagrams::Step::Type));
        let at = rect_of(&h, "workspace.new-diagram.diagram-type.package").center();
        for _ in 0..40 {
            h.step();
        }
        double_click(&mut h, at);
        assert_eq!(step(&h), Some(archforge_ui_egui::diagrams::Step::Details));
        assert_eq!(h.state().diagrams.new.as_ref().and_then(|n| n.ty), Some(archforge_uml::PACKAGE_DIAGRAM_TYPE));
        h.state_mut().diagrams.new.as_mut().unwrap().name = "Domain".into();
        let at = rect_of(&h, "workspace.new-diagram.create").center();
        click(&mut h, at);
        assert!(h.state().diagrams.new.is_none());
        let at = rect_of(&h, "workspace.explorers.diagrams").center();
        click(&mut h, at);
        let row = |depth: u8, label: &str, count: usize| (depth, label.to_string(), count);
        let groups = [row(0, "ER diagrams", 0), row(0, "UML structure diagrams", 1), row(1, "Domain", 0), row(0, "UML use case diagrams", 0)];
        assert_eq!(diagram_rows(&h), groups);
        assert!(h.state().canvas.active.is_some(), "it opens at once");
        // A group's + has chosen the kind: the dialog opens on the details, Back before them.
        let at = rect_of(&h, "workspace.diagrams.group.er.add").center();
        click(&mut h, at);
        assert_eq!(
            h.state().diagrams.new.as_ref().map(|n| (n.step, n.kind)),
            Some((archforge_ui_egui::diagrams::Step::Details, archforge_er::DIAGRAM_KIND))
        );
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().diagrams.new.is_none());
    }
}

/// A diagram a binding keeps as its element's default is said by the notation whose diagrams take
/// one, among the notations the shell is handed: UML's, of a package and its UML structure diagrams. The
/// shell has no words of its own for it, so among notations whose diagrams take none, or none at
/// all, nothing says it.
#[test]
fn a_kept_default_diagram_is_said_by_the_notations_handed() {
    use archforge_engine::{BindingFault, Reason};
    archforge_ui_egui::i18n::set_language("en");
    let kept = |fault| Reason::DefaultDiagramOf { package: "Sales".into(), fault, own: true };
    let own = "This diagram is the default diagram of Sales. Choose another UML structure diagram as the default of Sales first.";
    assert_eq!(archforge_shell_api::panels::said(SCREENS.notation_uis(), &kept(None)).as_deref(), Some(own));
    let foreign = "Sales has another element's diagram as its default, so that diagram stays. Choose one of its own UML structure diagrams first.";
    assert_eq!(archforge_shell_api::panels::said(SCREENS.notation_uis(), &kept(Some(BindingFault::WrongOwner))).as_deref(), Some(foreign));
    for fault in [None, Some(BindingFault::WrongOwner)] {
        assert_eq!(archforge_shell_api::panels::said(ER_ALONE, &kept(fault)), None, "{fault:?}: ER and the sketch take no default diagram");
        assert_eq!(archforge_shell_api::panels::said(&[], &kept(fault)), None, "{fault:?}: the shell alone has no words for it");
    }
}

/// What a skill aims at is said by the notation the shell registered for its kind, not the app's
/// own list: over the app's notations each of ER's and UML's kinds in its notation's words, a
/// column's type pattern in place of its word and a skill that names no kind with nothing; over ER
/// alone, for every kind of UML's, which it has no words for, the shell's: nothing, as the skill
/// has no type pattern. ER, which both lists hold, still says its own. The Skills panel's row says
/// the same. In light and dark.
#[test]
fn a_skills_target_is_said_by_the_notation_the_shell_registered() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        skill_targets_ask_the_notation(theme);
    }
}

/// [`a_skills_target_is_said_by_the_notation_the_shell_registered`] in one appearance: skills of
/// the whole model, one for each kind, and one on the sample class diagram's package.
fn skill_targets_ask_the_notation(theme: ThemeKind) {
    let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let add = |h: &mut Harness<'static, Shell>, subject: &str, name: &str, applies: &str, pattern: &str| {
        let params = serde_json::json!({ "subject": subject, "name": name, "applies_to": applies, "type_pattern": pattern });
        let out = h.state_mut().session.as_mut().unwrap().execute("skill.add", &params).unwrap();
        archforge_mof::Uuid::parse(out.value["id"].as_str().unwrap()).unwrap()
    };
    let cases = [
        ("table", "", "every table"),
        ("relationship", "", "every relationship"),
        ("column", "", "every column"),
        ("column", "VARCHAR", "VARCHAR"),
        ("class", "", "every class"),
        ("interface", "", "every interface"),
        ("enumeration", "", "every enumeration"),
        ("data type", "", "every data type"),
        ("primitive type", "", "every primitive type"),
        ("association class", "", "every association class"),
        ("attribute", "", "every attribute"),
        ("operation", "", "every operation"),
        ("association", "", "every association"),
        ("", "", ""),
    ];
    let skills: Vec<_> =
        cases.iter().enumerate().map(|(i, (applies, pattern, _))| add(&mut h, "", &format!("Skill {i}"), applies, pattern)).collect();
    let said = |h: &Harness<'static, Shell>, uis: &[&'static dyn archforge_shell_api::notation_ui::NotationUi]| {
        let st = h.state().session.as_ref().unwrap().doc();
        skills
            .iter()
            .map(|s| archforge_ui_egui::testing::skill_target_word(h.state().session.as_ref().unwrap().view(), uis, st, st.by_uuid(*s).unwrap()))
            .collect::<Vec<_>>()
    };
    assert_eq!(said(&h, archforge_ui_egui::testing::notation_uis(h.state())), cases.map(|(_, _, w)| w), "{theme:?}: the app's notations");
    let sketched = said(&h, ER_ALONE);
    let want = ["every table", "every relationship", "every column", "VARCHAR", "", "", "", "", "", "", "", "", "", ""];
    assert_eq!(sketched, want, "{theme:?}: ER alone");
    // The panel's row, on the package of the sample's classes.
    let pkg = {
        let st = h.state().session.as_ref().unwrap().doc();
        let order = st.by_uuid(named(&h, archforge_uml::CLASS, "Order")).unwrap();
        st.uuid(st.container(order).unwrap().unwrap().0).unwrap()
    };
    add(&mut h, &pkg.to_string(), "Classes", "class", "");
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [pkg.to_string()] })).unwrap();
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Skills);
    h.run();
    assert!(painted(&h).iter().any(|t| t == "every class"), "{theme:?}: {:?}", painted(&h));
    archforge_ui_egui::testing::set_notation_uis(h.state_mut(), ER_ALONE);
    h.run();
    let texts = painted(&h);
    assert!(!texts.iter().any(|t| t == "every class"), "{theme:?}: {texts:?}");
}

/// A badge whose figure offers a way out shows the plus only where its element's notation says
/// one (AR-789): an ER relationship's does, with no "!"; a UML class's, which UML offers none for,
/// stays a plain badge with its "!". In light and dark.
#[test]
fn a_badge_shows_a_way_out_only_where_its_notation_offers_one() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = diagram_harness_in(theme);
        let rel = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::RELATIONSHIP)).unwrap()).unwrap()
        };
        assert!(!badge_texts(h.state_mut(), rel, true).contains(&"!".to_string()), "{theme:?}: ER's plus");
        assert!(badge_texts(h.state_mut(), rel, false).contains(&"!".to_string()), "{theme:?}: a plain badge");
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let class = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS)).unwrap()).unwrap()
        };
        assert!(badge_texts(h.state_mut(), class, true).contains(&"!".to_string()), "{theme:?}: UML offers no way out");
    }
}

/// The Diagrams explorer groups the diagrams by kind, each group named, with its `+`, and opens each
/// diagram with its package.
#[test]
fn the_diagrams_explorer_groups_the_diagrams_by_kind_and_opens_each_with_its_package() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        let at = rect_of(&h, "workspace.explorers.diagrams").center();
        click(&mut h, at);
        // Every kind the shell knows has its group, by name, empty or not, with its +: UML
        // structure diagrams after ER diagrams (AR-554), then UML use case diagrams.
        let row = |depth: u8, label: &str, count: usize| (depth, label.to_string(), count);
        let use_cases = row(0, "UML use case diagrams", 0);
        assert_eq!(diagram_rows(&h), vec![row(0, "ER diagrams", 0), row(0, "UML structure diagrams", 0), use_cases.clone()]);
        let found = painted(&h);
        assert_eq!(found.iter().filter(|t| *t == "UML structure diagrams").count(), 1, "{theme:?}: {found:?}");
        let (er, structure) =
            (rect_of(&h, "workspace.diagrams.group.er"), rect_of(&h, &format!("workspace.diagrams.group.{}", archforge_uml::STRUCTURE_DIAGRAM)));
        assert!(er.bottom() <= structure.top(), "{theme:?}: ER diagrams above");
        // By their names, not by the order the shell lists the kinds in.
        {
            let reversed: Vec<&dyn archforge_shell_api::kinds::DiagramKind> =
                archforge_ui_egui::testing::kinds(h.state()).iter().rev().copied().collect();
            let labels: Vec<String> = archforge_ui_egui::testing::diagram_rows(h.state(), &reversed, None).0.into_iter().map(|r| r.1).collect();
            assert_eq!(labels, ["ER diagrams", "UML structure diagrams", "UML use case diagrams"], "{theme:?}");
        }
        // The groups are every kind a project can hold, so no diagram is left without one.
        let mut shown: Vec<&str> = archforge_ui_egui::testing::kinds(h.state()).iter().map(|k| k.kind()).collect();
        let mut held = archforge_notations::NOTATIONS.kinds();
        shown.sort_unstable();
        held.sort_unstable();
        assert_eq!(shown, held);
        let found = ids(&h);
        for id in [
            "workspace.diagrams.group.uml.structure",
            "workspace.diagrams.group.uml.structure.add",
            "workspace.diagrams.group.er",
            "workspace.diagrams.group.er.add",
        ] {
            assert!(found.iter().any(|i| i == id), "{id} in {found:?}");
        }
        // A group's + opens the New diagram dialog on its kind.
        let at = rect_of(&h, "workspace.diagrams.group.uml.structure.add").center();
        click(&mut h, at);
        assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.kind), Some(archforge_uml::STRUCTURE_DIAGRAM));
        h.state_mut().diagrams.new = None;
        let at = rect_of(&h, "workspace.diagrams.group.er.add").center();
        click(&mut h, at);
        assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.kind), Some(archforge_er::DIAGRAM_KIND));
        h.state_mut().diagrams.new = None;
        // A diagram of a nested package and one of a schema land in their groups at once.
        let (orders_package, orders) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
            let schema = id(s.execute("er.schema.add", &serde_json::json!({ "name": "Shop" })).unwrap().value);
            let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
            let orders_package = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Orders", "parent": sales })).unwrap().value);
            s.execute("diagram.add", &serde_json::json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Shop" })).unwrap();
            s.execute("diagram.add", &serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" })).unwrap();
            let orders = id(s
                .execute("diagram.add", &serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": orders_package, "name": "Orders" }))
                .unwrap()
                .value);
            (orders_package, orders)
        };
        h.run();
        assert_eq!(
            diagram_rows(&h),
            vec![
                row(0, "ER diagrams", 1),
                row(1, "Shop", 0),
                row(0, "UML structure diagrams", 2),
                row(1, "Sales", 0),
                row(1, "Orders", 0),
                use_cases.clone()
            ]
        );
        // Grouping is the explorer's alone: the model keeps each diagram once, where it was.
        {
            let st = h.state().session.as_ref().unwrap().doc();
            let model = archforge_core::skills::model_of(st).unwrap();
            let held = st
                .list(model, archforge_core::model::MEMBER)
                .unwrap()
                .iter()
                .filter_map(archforge_mof::Value::as_ref)
                .filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM))
                .count();
            assert_eq!(held, 3);
        }
        // The count and the walk each have a budget of visits: past it the tree says it stopped short.
        {
            assert!(!archforge_ui_egui::testing::diagram_rows(h.state(), archforge_ui_egui::testing::kinds(h.state()), None).1);
            let short = archforge_ui_egui::testing::diagram_rows(h.state(), archforge_ui_egui::testing::kinds(h.state()), Some(2));
            assert!(short.1, "{short:?}");
        }
        // The row opens the diagram; it says where its package sits, as the footer does.
        let at = rect_of(&h, &format!("workspace.diagrams.row.{orders}")).center();
        click(&mut h, at);
        assert_eq!(h.state().canvas.active.map(|a| a.to_string()), Some(orders.clone()));
        {
            let st = h.state().session.as_ref().unwrap().doc();
            let package = st.by_uuid(archforge_mof::Uuid::parse(&orders_package).unwrap()).unwrap();
            // The project, then the packages holding Orders; a root package named like the project
            // is said once.
            assert_eq!(archforge_ui_egui::diagrams::trail(st, "Commerce platform", package), "Commerce platform / Sales / Orders");
        }
        // A group folds and opens with a click.
        let at = rect_of(&h, "workspace.diagrams.group.uml.structure").center();
        click(&mut h, at);
        assert_eq!(diagram_rows(&h), vec![row(0, "ER diagrams", 1), row(1, "Shop", 0), row(0, "UML structure diagrams", 2), use_cases]);
        assert!(!ids(&h).iter().any(|i| i == &format!("workspace.diagrams.row.{orders}")));
        let at = rect_of(&h, "workspace.diagrams.group.uml.structure").center();
        click(&mut h, at);
        assert_eq!(diagram_rows(&h).len(), 6);
        // The filter narrows the diagrams, or shows a whole group named by it; groups with no match go.
        h.state_mut().diagrams.filter = "ord".into();
        h.run();
        assert_eq!(diagram_rows(&h), vec![row(0, "UML structure diagrams", 1), row(1, "Orders", 0)]);
        h.state_mut().diagrams.filter = "structure".into();
        h.run();
        assert_eq!(diagram_rows(&h), vec![row(0, "UML structure diagrams", 2), row(1, "Sales", 0), row(1, "Orders", 0)]);
        h.state_mut().diagrams.filter = "zzz".into();
        h.run();
        assert!(diagram_rows(&h).is_empty());
    }
}

/// Typing a group's name in the Diagrams explorer's filter opens the folded folders its diagrams sit
/// in.
#[test]
fn typing_a_groups_name_opens_the_folded_folders_its_diagrams_sit_in() {
    use egui_kittest::kittest::Queryable as _;
    // A model with a folder holding a class diagram, as a project may keep one.
    let minted = |at: u64| -> Box<dyn FnMut() -> archforge_mof::Uuid + Send> {
        let mut n: u64 = 0;
        Box::new(move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(at, r)
        })
    };
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let fresh = archforge_notations::NOTATIONS.new_project_session("Commerce platform", minted(1_761_670_800_000)).unwrap();
    let rows = archforge_mof::rows::snapshot(fresh.doc(), &tables, &junctions).unwrap();
    let foldered = archforge_notations::NOTATIONS
        .session_from_rows_repaired(&rows, minted(1_761_670_810_000), |st| {
            use archforge_mof::Value;
            let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
            let package = st.create(archforge_uml::PACKAGE).unwrap();
            st.set(package, archforge_uml::named_element::NAME, Value::str("Sales")).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(package)).unwrap();
            let folder = st.create(archforge_core::FOLDER).unwrap();
            st.set(folder, archforge_core::named_element::NAME, Value::str("Views")).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(folder)).unwrap();
            let d = st.create(archforge_diagram::DIAGRAM).unwrap();
            st.set(d, archforge_diagram::diagram::KIND, Value::str(archforge_uml::STRUCTURE_DIAGRAM)).unwrap();
            st.set(d, archforge_diagram::diagram::NAME, Value::str("Sales")).unwrap();
            st.set(d, archforge_diagram::diagram::ELEMENT, Value::Ref(package)).unwrap();
            st.push(folder, archforge_core::folder::MEMBER, Value::Ref(d)).unwrap();
            // And an ER diagram beside it, so the folder shows in both groups.
            let schema = st.create(archforge_er::SCHEMA).unwrap();
            st.set(schema, archforge_er::named_element::NAME, Value::str("Shop")).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(schema)).unwrap();
            let e = st.create(archforge_diagram::DIAGRAM).unwrap();
            st.set(e, archforge_diagram::diagram::KIND, Value::str(archforge_er::DIAGRAM_KIND)).unwrap();
            st.set(e, archforge_diagram::diagram::NAME, Value::str("Shop")).unwrap();
            st.set(e, archforge_diagram::diagram::ELEMENT, Value::Ref(schema)).unwrap();
            st.push(folder, archforge_core::folder::MEMBER, Value::Ref(e)).unwrap();
        })
        .unwrap();
    let rows = archforge_mof::rows::snapshot(foldered.doc(), &tables, &junctions).unwrap();
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    h.state_mut().open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/Users/robin/Documents/Archforge/Foldered.archforge".into(),
        model: Some(std::sync::Arc::new(rows)),
        ..Default::default()
    });
    h.run();
    let row = |depth: u8, label: &str, count: usize| (depth, label.to_string(), count);
    assert_eq!(
        diagram_rows(&h),
        vec![
            row(0, "ER diagrams", 1),
            row(1, "Views", 1),
            row(2, "Shop", 0),
            row(0, "UML structure diagrams", 1),
            row(1, "Views", 1),
            row(2, "Sales", 0),
            row(0, "UML use case diagrams", 0)
        ]
    );
    // The folder's row in each group is a control of its own.
    let folder = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::FOLDER)).and_then(|f| st.uuid(f).ok()).unwrap()
    };
    let at = rect_of(&h, "workspace.explorers.diagrams").center();
    click(&mut h, at);
    let found = ids(&h);
    for (kind, group) in [(archforge_uml::STRUCTURE_DIAGRAM, "UML structure diagrams"), (archforge_er::DIAGRAM_KIND, "ER diagrams")] {
        let id = format!("workspace.diagrams.group.{kind}.folder.{folder}");
        assert_eq!(found.iter().filter(|i| **i == id).count(), 1, "{id} once in {found:?}");
        // A screen reader tells the two apart by their groups.
        assert_eq!(h.get_by_label(&format!("Views · {group}")).rect(), rect_of(&h, &id), "{id}");
    }
    // Folded shut, the folder hides its diagrams; typing a group's name opens it again.
    h.state_mut().diagrams.collapsed.insert(folder);
    let groups =
        [row(0, "ER diagrams", 1), row(1, "Views", 1), row(0, "UML structure diagrams", 1), row(1, "Views", 1), row(0, "UML use case diagrams", 0)];
    assert_eq!(diagram_rows(&h), groups);
    h.state_mut().diagrams.filter = "structure".into();
    assert_eq!(diagram_rows(&h), vec![row(0, "UML structure diagrams", 1), row(1, "Views", 1), row(2, "Sales", 0)]);
}

/// A diagram row's menu deletes a diagram that is no package's default at once, as one undo step:
/// the class it showed stays, its tab goes to the one before, and the toast's Undo brings it back
/// with its boxes (AR-644). On a package's default it opens the default-deletion dialog, which
/// offers the package's other UML structure diagram alone, and Cancel deletion writes nothing
/// (AR-646).
#[test]
fn a_diagram_rows_menu_deletes_the_diagram_at_once_and_undo_brings_it_back() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [order, default, details, _]) = deletable_diagrams(theme);
        assert_eq!((h.state().canvas.active, boxes_of(&h, details)), (Some(details), 1), "{theme:?}");
        // While the menu is open the canvas takes none of its keys: Delete would take Order off.
        let node = ids(&h).into_iter().find(|i| i.starts_with("workspace.canvas.node.") && i.matches('.').count() == 3).unwrap();
        let (node, at) = (rect_of(&h, &node).center(), rect_of(&h, &format!("workspace.diagrams.row.{details}")).center());
        click(&mut h, node);
        right_click(&mut h, at);
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!(boxes_of(&h, details), 1, "{theme:?}: the box stays");
        // The menu goes with the explorer, and so does its hold on the keys.
        h.state_mut().state.show_explorer(archforge_ui_egui::state::Explorer::Models);
        h.run();
        click(&mut h, node);
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!(boxes_of(&h, details), 0, "{theme:?}: once the menu is gone, it does");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.state_mut().state.show_explorer(archforge_ui_egui::state::Explorer::Diagrams);
        h.run();
        // Nor while the default-deletion dialog is open, with nothing holding the keyboard.
        click(&mut h, node);
        archforge_ui_egui::diagram_delete::open(h.state_mut(), default);
        h.run();
        h.ctx.memory_mut(|m| {
            if let Some(f) = m.focused() {
                m.surrender_focus(f);
            }
        });
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!(boxes_of(&h, details), 1, "{theme:?}: the box stays behind the dialog");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().diagrams.delete.is_none(), "{theme:?}");
        right_click(&mut h, at);
        let item = rect_of(&h, "workspace.diagrams.contextMenu.delete").center();
        click(&mut h, item);
        assert!(!alive_in(&h, details), "{theme:?}: deleted at once, with no question");
        assert!(alive_in(&h, order), "{theme:?}: the class stays in the model");
        assert_eq!((h.state().canvas.tabs.clone(), h.state().canvas.active), (vec![default], Some(default)), "{theme:?}");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Remove diagram"), "{theme:?}: one undo step");
        assert_eq!(painted_times(&h, "Sales details deleted"), 1, "{theme:?}: {:?}", painted(&h));
        let undo = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, undo);
        assert!(alive_in(&h, details) && boxes_of(&h, details) == 1, "{theme:?}: back with its box");
        // A package's default: Delete diagram opens the default-deletion dialog, which names it
        // and Sales and offers Sales details alone, not the ER diagram nor the default itself, then
        // a new empty diagram.
        let undo_label = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
        let before = undo_label(&h);
        let at = rect_of(&h, &format!("workspace.diagrams.row.{default}")).center();
        right_click(&mut h, at);
        let item = rect_of(&h, "workspace.diagrams.contextMenu.delete").center();
        click(&mut h, item);
        assert_eq!(h.state().diagrams.delete.as_ref().map(|d| d.diagram), Some(default), "{theme:?}: the dialog opens");
        assert_eq!((painted_times(&h, "Delete Sales?"), painted_times(&h, "This is the default diagram of Sales.")), (1, 1), "{theme:?}");
        let select = rect_of(&h, "workspace.diagrams.delete.default.replacement").center();
        click(&mut h, select);
        let offered: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.diagrams.delete.default.replacement.")).collect();
        let item = |i: usize| format!("workspace.diagrams.delete.default.replacement.{i}");
        assert_eq!(offered, [item(0), item(1)], "{theme:?}");
        assert_eq!(painted_times(&h, "Create empty replacement…"), 1, "{theme:?}: the last item");
        let choice = rect_of(&h, "workspace.diagrams.delete.default.replacement.0").center();
        click(&mut h, choice);
        assert_eq!(h.state().diagrams.delete.as_ref().and_then(|d| d.replacement), Some(details), "{theme:?}");
        // Cancel deletion closes it: the default, its class and the history are as they were.
        let cancel = rect_of(&h, "workspace.diagrams.delete.default.cancel").center();
        click(&mut h, cancel);
        assert!(h.state().diagrams.delete.is_none() && alive_in(&h, default) && alive_in(&h, details), "{theme:?}");
        assert_eq!(undo_label(&h), before, "{theme:?}: nothing new to undo");
    }
}

/// On a focused diagram row Delete or Backspace deletes the diagram, an ER one alike, and ⇧F10
/// opens the menu with its row reached for Enter; Escape gives the row the keyboard back (AR-644).
/// On a package's default Backspace opens the default-deletion dialog, in English and in German,
/// and Escape closes it with nothing written (AR-646).
#[test]
fn a_focused_diagram_row_deletes_its_diagram_by_key_and_asks_for_a_defaults_replacement() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [order, default, details, shop]) = deletable_diagrams(theme);
        let row = |d: archforge_mof::Uuid| archforge_ui_egui::widgets::egui_id(&format!("workspace.diagrams.row.{d}"));
        // Only Shop open: once it goes no diagram shows, and the toast shows over the empty centre.
        archforge_ui_egui::canvas::close_tab(h.state_mut(), default);
        archforge_ui_egui::canvas::close_tab(h.state_mut(), details);
        archforge_ui_egui::canvas::open(h.state_mut(), shop);
        h.run();
        h.ctx.memory_mut(|m| m.request_focus(row(shop)));
        h.run();
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        assert!(!alive_in(&h, shop), "{theme:?}: the ER diagram is deleted alike");
        assert_eq!(h.state().canvas.active, None, "{theme:?}");
        assert_eq!(painted_times(&h, "Shop deleted"), 1, "{theme:?}: {:?}", painted(&h));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert!(alive_in(&h, shop), "{theme:?}");
        // ⇧F10 opens the menu, its row reached: Enter deletes.
        h.ctx.memory_mut(|m| m.request_focus(row(details)));
        h.run();
        key(&mut h, egui::Key::F10, egui::Modifiers::SHIFT);
        assert_eq!(h.state().diagrams.menu.as_ref().map(|m| (m.diagram, m.reached)), Some((details, true)), "{theme:?}");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(!alive_in(&h, details) && alive_in(&h, order), "{theme:?}");
        // Escape closes the menu and hands the row the keyboard back.
        h.ctx.memory_mut(|m| m.request_focus(row(default)));
        h.run();
        key(&mut h, egui::Key::F10, egui::Modifiers::SHIFT);
        assert!(h.state().diagrams.menu.is_some(), "{theme:?}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().diagrams.menu.is_none(), "{theme:?}");
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(row(default)), "{theme:?}");
        // Backspace on a package's default opens the dialog; Escape closes it, nothing written.
        let undo = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
        for (language, heading) in [("en", "Delete Sales?"), ("de", "Sales löschen?")] {
            h.state_mut().state.language = language.into();
            h.ctx.memory_mut(|m| m.request_focus(row(default)));
            h.run();
            key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
            assert_eq!(h.state().diagrams.delete.as_ref().map(|d| d.diagram), Some(default), "{theme:?} {language}");
            assert_eq!(painted_times(&h, heading), 1, "{theme:?} {language}: {:?}", painted(&h));
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(h.state().diagrams.delete.is_none() && alive_in(&h, default), "{theme:?} {language}");
            assert_eq!(h.state().session.as_ref().unwrap().undo_label().map(str::to_string), undo, "{theme:?} {language}");
            assert_eq!(h.state().diagrams.notice, None, "{theme:?} {language}: no refusal said");
        }
        h.state_mut().state.language = "en".into();
        archforge_ui_egui::i18n::set_language("en");
    }
}

/// A package's default replaced in the default-deletion dialog by its second diagram (AR-648):
/// Sales's card on Top previews Sales until Replace default and delete diagram, then Sales details,
/// and the toast's Undo brings Sales back to it. In light and dark.
#[test]
fn replacing_a_default_in_the_dialog_moves_the_packages_thumbnail_until_undone() {
    use egui_kittest::kittest::Queryable;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [_, default, details, _]) = deletable_diagrams(theme);
        let (top, path) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
            let root = id(s.execute("uml.model.root", &serde_json::json!({})).unwrap().value);
            let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Top" });
            let top = id(s.execute("diagram.add", &p).unwrap().value);
            let st = s.doc();
            let sales = st.uuid(archforge_ui_egui::diagrams::owner_of(st, st.by_uuid(default).unwrap()).unwrap()).unwrap();
            let path = format!("{} › Sales", archforge_core::name_of(st, st.by_uuid(root).unwrap()));
            let at = serde_json::json!({ "diagram": top.to_string(), "element": sales.to_string(), "x": 120, "y": 160, "width": 400, "height": 260 });
            s.execute("diagram.place", &at).unwrap();
            (top, path)
        };
        // What Sales's card on Top previews, as a screen reader hears it.
        let previews = |h: &mut Harness<'static, Shell>, d: &str| {
            archforge_ui_egui::canvas::open(h.state_mut(), top);
            h.state_mut().canvas.fit_pending = false;
            (h.state_mut().canvas.zoom, h.state_mut().canvas.pan) = (1.0, egui::Vec2::ZERO);
            h.run();
            h.query_all_by_label(&format!("Diagram preview of {d}, owned by {path}")).next().is_some()
        };
        assert!(previews(&mut h, "Sales"), "{theme:?}: the default first");
        let at = rect_of(&h, &format!("workspace.diagrams.row.{default}")).center();
        right_click(&mut h, at);
        let item = rect_of(&h, "workspace.diagrams.contextMenu.delete").center();
        click(&mut h, item);
        for part in ["replacement", "replacement.0", "confirm"] {
            let at = rect_of(&h, &format!("workspace.diagrams.delete.default.{part}")).center();
            click(&mut h, at);
        }
        assert!(h.state().diagrams.delete.is_none() && !alive_in(&h, default) && alive_in(&h, details), "{theme:?}");
        assert!(previews(&mut h, "Sales details"), "{theme:?}: the replacement once it is confirmed");
        let undo = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, undo);
        assert!(alive_in(&h, default) && previews(&mut h, "Sales"), "{theme:?}: Undo brings Sales back");
    }
}

/// A package whose default is its one UML structure diagram (AR-649): the default-deletion dialog
/// offers a new empty diagram at once, and Replace default and delete diagram with the name typed
/// makes it Sales's default, so Sales's card on Top previews it, an empty diagram, as AR-583 shows
/// one; the toast's Undo removes it and brings Sales back to the card. In light and dark.
#[test]
fn a_new_empty_replacement_made_in_the_dialog_is_previewed_empty_until_undone() {
    use egui_kittest::kittest::Queryable;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [order, default, details, _]) = deletable_diagrams(theme);
        let (top, path) = {
            let s = h.state_mut().session.as_mut().unwrap();
            // Sales's one diagram, its default, shows Order.
            s.execute("diagram.remove", &serde_json::json!({ "diagram": details.to_string() })).unwrap();
            let place =
                serde_json::json!({ "diagram": default.to_string(), "element": order.to_string(), "x": 0, "y": 0, "width": 240, "height": 72 });
            s.execute("diagram.place", &place).unwrap();
            let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
            let root = id(s.execute("uml.model.root", &serde_json::json!({})).unwrap().value);
            let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Top" });
            let top = id(s.execute("diagram.add", &p).unwrap().value);
            let st = s.doc();
            let sales = st.uuid(archforge_ui_egui::diagrams::owner_of(st, st.by_uuid(default).unwrap()).unwrap()).unwrap();
            let path = format!("{} › Sales", archforge_core::name_of(st, st.by_uuid(root).unwrap()));
            let at = serde_json::json!({ "diagram": top.to_string(), "element": sales.to_string(), "x": 120, "y": 160, "width": 400, "height": 260 });
            s.execute("diagram.place", &at).unwrap();
            (top, path)
        };
        // What Sales's card on Top previews, as a screen reader hears it, and whether it says the
        // diagram is empty.
        let previews = |h: &mut Harness<'static, Shell>, d: &str| {
            archforge_ui_egui::canvas::open(h.state_mut(), top);
            h.state_mut().canvas.fit_pending = false;
            (h.state_mut().canvas.zoom, h.state_mut().canvas.pan) = (1.0, egui::Vec2::ZERO);
            h.run();
            (h.query_all_by_label(&format!("Diagram preview of {d}, owned by {path}")).next().is_some(), painted_times(h, "Empty diagram"))
        };
        assert_eq!(previews(&mut h, "Sales"), (true, 0), "{theme:?}: the default first");
        let at = rect_of(&h, &format!("workspace.diagrams.row.{default}")).center();
        right_click(&mut h, at);
        let item = rect_of(&h, "workspace.diagrams.contextMenu.delete").center();
        click(&mut h, item);
        assert!(ids(&h).contains(&"workspace.diagrams.delete.default.newName".to_string()), "{theme:?}: offered at once");
        h.event(egui::Event::Text("Sales overview".into()));
        h.run();
        let confirm = rect_of(&h, "workspace.diagrams.delete.default.confirm").center();
        click(&mut h, confirm);
        assert!(h.state().diagrams.delete.is_none() && !alive_in(&h, default), "{theme:?}");
        assert_eq!(previews(&mut h, "Sales overview"), (true, 1), "{theme:?}: the new default, empty");
        let undo = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, undo);
        assert!(alive_in(&h, default) && previews(&mut h, "Sales") == (true, 0), "{theme:?}: Undo brings Sales back");
        let st = h.state().session.as_ref().unwrap().doc();
        let named = |d: &archforge_mof::Obj| archforge_ui_egui::diagrams::diagram_name(st, *d) == "Sales overview";
        assert!(
            !st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).any(|d| named(&d)),
            "{theme:?}: and the new one goes"
        );
    }
}

/// What a notation says inside its own refusals, a reason it holds or a kind it names, is said by
/// the notations the shell registered, not the app's own list: with the worded notation registered
/// before ER and UML, ER's sentences say why a key, a foreign key, a column, a table or a literal
/// would break in its words, and UML's name an association, which no name names, by its word, each
/// through an engine's refusal as the shell says it; over the app's notations, ER's and UML's own
/// words.
#[test]
fn a_notations_refusals_say_their_parts_by_the_notations_the_shell_registered() {
    use archforge_engine::{AppliedTo, CommandError, EngineError, InUse, LiteralValued, Named, Reason, Used};
    archforge_ui_egui::i18n::set_language("en");
    let mut shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
    archforge_ui_egui::testing::set_notation_uis(&mut shell, WORDS_UIS);
    let no_literal = || Box::new(Reason::TooFew { kind: "enum literal", min: 1 });
    let unnamed = || Named::Unnamed { kind: "association" };
    let types = archforge_uml::members::TYPES;
    let reasons = || {
        [
            Reason::WouldBreak { kind: "primary key", name: "pk".into(), why: no_literal() },
            Reason::WouldBreak { kind: "foreign key", name: "fk".into(), why: no_literal() },
            Reason::WouldBreak { kind: "column", name: "id".into(), why: no_literal() },
            Reason::WouldBreak { kind: "table", name: "Order".into(), why: no_literal() },
            Reason::LiteralName { name: "x".into(), why: no_literal() },
            Reason::DependsOnItself { kind: "association" },
            Reason::HoldsBuiltInName { kind: "association", name: "String".into() },
            Reason::BuiltInTaken { kind: "association", name: "String".into() },
            Reason::OwnPackageTaken { kind: "association", name: "Shop".into() },
            Reason::TypesNoStereotypeProperty { name: "Trace".into(), kind: "association" },
            Reason::InUse(Box::new(InUse { what: Used::Element("Trace".into()), uses: vec![("Trace".into(), vec![unnamed()], 1)] })),
            Reason::LiteralValued(Box::new(LiteralValued {
                literal: "lazy".into(),
                property: "fetch".into(),
                stereotype: "Entity".into(),
                element: AppliedTo::Element(unnamed()),
            })),
        ]
    };
    let failed = |reason| EngineError::Failed { id: "element.add".into(), error: CommandError::new("refused in English").because(reason) };
    let sentences = |what: &str, why: &str| {
        [
            format!("The key pk would break: {why}"),
            format!("The foreign key fk would break: {why}"),
            format!("The column id would break: {why}"),
            format!("The table Order would break: {why}"),
            format!("The literal \"x\" is not a valid name. {why}"),
            format!("{}{} cannot depend on itself.", what[..1].to_uppercase(), &what[1..]),
            format!("The package holds {what} named String, a built-in type's name, which in {types} would mean that type. Rename String first."),
            format!("The package {types} holds {what} named String, where that built-in type is kept: rename it to use the built-in type."),
            format!("There is {what} named Shop where Archforge would make a package of its own. Rename Shop first."),
            format!("Trace is {what}. A stereotype's property is typed by a primitive type, an enumeration or a data type."),
            format!("Trace is in use: «Trace» on {what}. Remove those first."),
            format!("The literal lazy is the value of fetch in «Entity» on {what}. Set another value there first."),
        ]
    };
    let said = archforge_ui_egui::testing::cx(&mut shell, |cx| reasons().map(|r| archforge_shell_api::panels::refusal(cx.notation_uis, &failed(r))));
    assert_eq!(said, sentences(WORDED_ASSOCIATION, WORDED_LITERALS));
    let app = reasons().map(|r| archforge_shell_api::panels::refusal(SCREENS.notation_uis(), &failed(r)));
    assert_eq!(app, sentences("an association", "An enum type needs at least one literal."));
}

/// The problems the shell shows are said by the notations it registered, not the app's own list:
/// an enum type without literals is ER's problem, said in the worded notation's words when it is
/// registered before ER, in ER's over the app's notations.
#[test]
fn a_notations_problems_are_said_by_the_notations_the_shell_registered() {
    archforge_ui_egui::i18n::set_language("en");
    let mut st = archforge_notations::NOTATIONS
        .store(Box::new({
            let ids = test_ids();
            move || ids()
        }))
        .unwrap();
    let schema = st.create(archforge_er::SCHEMA).unwrap();
    st.set(schema, archforge_er::named_element::NAME, archforge_mof::Value::str("shop")).unwrap();
    let status = st.create(archforge_er::ENUM_TYPE).unwrap();
    st.set(status, archforge_er::named_element::NAME, archforge_mof::Value::str("Status")).unwrap();
    st.push(schema, archforge_er::schema::ENUM_TYPE, archforge_mof::Value::Ref(status)).unwrap();
    let mut shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
    let said = |shell: &Shell| {
        problems_all(archforge_ui_egui::testing::notation_uis(shell), &st).into_iter().map(|p| (p.element, p.text)).collect::<Vec<_>>()
    };
    assert_eq!(said(&shell), [(status, "Status: An enum type needs at least one literal.".to_string())], "the app's notations");
    archforge_ui_egui::testing::set_notation_uis(&mut shell, WORDS_UIS);
    assert_eq!(said(&shell), [(status, format!("Status: {WORDED_LITERALS}"))], "the worded notation first");
}

/// A model's kind words ask the notations the shell registered, not the app's own list: over the
/// app's notations UML's attribute is an Attribute, its interface an Interface and its class a
/// Class; over ER alone, which does not know UML's classes, each is an Element.
#[test]
fn a_models_kind_words_ask_the_notations_the_shell_registered() {
    archforge_ui_egui::i18n::set_language("en");
    let universe = archforge_notations::NOTATIONS.universe().unwrap();
    let mut shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
    let classes = [archforge_uml::PROPERTY, archforge_uml::INTERFACE, archforge_uml::CLASS];
    let words =
        |shell: &Shell| classes.map(|c| archforge_ui_egui::model_words::kind_label(archforge_ui_egui::testing::notation_uis(shell), &universe, c));
    assert_eq!(words(&shell), ["Attribute", "Interface", "Class"], "the app's notations");
    archforge_ui_egui::testing::set_notation_uis(&mut shell, ER_ALONE);
    assert_eq!(words(&shell), ["Element", "Element", "Element"], "ER alone");
}
