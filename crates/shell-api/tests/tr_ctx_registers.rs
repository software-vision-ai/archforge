use archforge_shell_api::i18n::{set_language, tr_ctx};

#[test]
fn tr_ctx_registers_the_interfaces_catalogues() {
    assert!(set_language("de"));
    assert_eq!(tr_ctx("refusal", "a skill"), "ein Skill");
}
