use archforge_shell_api::i18n::{set_language, tr};

#[test]
fn tr_registers_the_interfaces_catalogues() {
    assert!(set_language("de"));
    assert_eq!(tr("There is nothing to undo."), "Es gibt nichts rückgängig zu machen.");
}
