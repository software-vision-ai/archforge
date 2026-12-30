use archforge_shell_api::i18n::{Rows, register, set_language, tr, trn};

static LATER: &[Rows] = &[Rows { code: "de", catalogue: "later.tsv", text: "str\t\tThere is nothing to undo.\tLater row\n" }];

#[test]
fn trn_registers_the_interfaces_catalogues() {
    assert!(set_language("de"));
    assert_eq!(trn("{n} unregistered day", "{n} unregistered days", 2), "2 unregistered days");
    assert_eq!(register(LATER), Ok(()));
    assert_eq!(tr("There is nothing to undo."), "Later row", "the interfaces' table was registered before the later one");
}
