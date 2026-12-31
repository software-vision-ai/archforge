use archforge_uml::{classifier, extend};

use super::*;

#[test]
fn what_two_branches_change_of_use_cases_is_all_there_or_refused() {
    let all = crate::use_cases::full(&schema());
    let e = Do(&all.1);
    let add = |owner: &str, name: &str| vec![("uml.use-case.add", json!({ "owner": e.id(owner), "name": name }))];
    let offer = |name: &str, subject: &str| vec![("uml.use-case.subject.add", json!({ "use_case": e.id(name), "subject": e.id(subject) }))];
    let points = |names: &[&str]| vec![("by hand", json!({ "element": e.id("extend"), "points": e.ids(names) }))];
    let moved = vec![("uml.use-case.move", json!({ "use_case": e.id("Check the card"), "owner": e.id("Kiosk") }))];
    let renamed = vec![("uml.use-case.rename", json!({ "use_case": e.id("Check the card"), "name": "Check the member" }))];
    let owned = reads(e.id("Kiosk"), classifier::OWNED_USE_CASE, "Renew a loan Pay a fee Print a receipt");
    let located = reads(e.id("extend"), extend::EXTENSION_LOCATION, "Too many books Card expired");
    let pairs: Vec<Pair> = vec![
        ("a use case more in one class", vec![], [add("Kiosk", "Pay a fee"), add("Kiosk", "Print a receipt")], owned),
        ("one name in one class", vec![], [add("Kiosk", "Pay a fee"), add("Kiosk", "pay a fee")], Want::Refused("model_claim")),
        ("moved / renamed", vec![], [moved, renamed], Want::Refused("model_part")),
        ("an extend at one point more / a subject", vec![], [points(&["too many", "expired"]), offer("Check the card", "App")], located),
        ("an extend at one point more / at another", vec![], [points(&["too many", "expired"]), points(&["expired"])], Want::Refused("model_order")),
    ];
    hold("merge-goals", &all, &pairs);
}
