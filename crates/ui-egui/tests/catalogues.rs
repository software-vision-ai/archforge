use archforge_engine::EngineError;
use archforge_shell_api::i18n::set_language;
use archforge_shell_api::notation_ui::Subject;
use archforge_shell_api::panels::refusal;
use archforge_shell_api::screens::ScreensRegistry;
use archforge_ui_egui::{Services, Shell};

static SCREENS: ScreensRegistry = ScreensRegistry::new(&[]);

#[test]
fn a_refusal_said_before_any_other_lookup_is_translated() {
    assert!(set_language("de"));
    let german = "Das Modell kann gerade nicht geändert werden; nichts wurde geändert.";
    assert_eq!(refusal(&[], &EngineError::ReadOnly), german, "the interfaces' own row is in before a shell is made");
    let root = Subject::root("Demo");
    assert_eq!((root.kind.as_str(), root.word.as_str()), ("Modell · die Wurzel des Projekts", "Model"), "the shell's catalogue is not in yet");
    let _shell = Shell::new(Services::default(), &archforge_notations::fake::NOTATIONS, &SCREENS);
    assert_eq!(Subject::root("Demo").word, "Modell", "the shell registered its catalogue");
    assert_eq!(refusal(&[], &EngineError::ReadOnly), german);
}
