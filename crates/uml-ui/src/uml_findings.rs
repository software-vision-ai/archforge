//! UML's findings in the user's words (400-10b): each finding of UML's one source
//! (`archforge_uml::findings`) said by its rule, as the Problems section and the canvas's badges
//! show it on the element it concerns first. A default-diagram binding's is said of its package
//! (396-K); an import's of the import, whose line the canvas badges; a packaged element's
//! visibility of the element; and an imported member a namespace leaves out, or cannot settle, of
//! the namespace (400-10a2); a package merge's by its rule's clause and its sources (401-20). Each
//! source is named by the display path the finding carries, from the snapshot it was read in, its
//! names joined as every path in the window is ([`shown`]). A rule not worded here shows nothing.

use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::panels::PATH_SEP;
use archforge_uml::findings::{Finding, FindingStatus, Site};

/// What the finding `f` says in the user's words, `element` being the element it concerns first
/// (its first source); none for a rule not worded here.
pub(crate) fn said(store: &Store, f: &Finding, element: Obj) -> Option<String> {
    let path = |i: usize| f.paths.get(i).map_or_else(String::new, shown);
    // The namespace, its candidate and what keeps the candidate out or unsettled, but the imports
    // it enters by, which the namespace's import lines show.
    let (namespace, member, others) = (path(0), path(1), named_after_candidate(store, f));
    let said = |text: String, args: &[(&str, &str)]| Some(fmt(&text, args));
    let unresolved = f.status == FindingStatus::Unresolved;
    match f.rule {
        rule if rule.starts_with("merge.") => Some(merge_said(rule, f.status.word(), &f.paths)),
        "ns.import.endpoint" if class_of(store, element) == Some(archforge_uml::ELEMENT_IMPORT) => {
            said(tr("{import} is held outside the model or imports nothing"), &[("import", &path(0))])
        }
        "ns.import.endpoint" => said(tr("{import} does not join two packages of the model"), &[("import", &path(0))]),
        "ns.import.self" => said(tr("{package} imports itself"), &[("package", &path(1))]),
        "ns.import.visibility" => said(tr("{import} is neither public nor private"), &[("import", &path(0))]),
        "pkg.visibility" => said(tr("{element} is neither public nor private"), &[("element", &path(0))]),
        "ns.members-distinguishable" if unresolved => {
            said(tr("Whether the members imported into {namespace} can be told apart could not be checked"), &[("namespace", &namespace)])
        }
        "ns.members-distinguishable" => said(
            tr("{member} is not imported into {namespace}: it cannot be told apart from {others}"),
            &[("member", &member), ("namespace", &namespace), ("others", &others)],
        ),
        "ns.shadowing" if unresolved => {
            said(tr("Whether members of {namespace} hide imported ones could not be checked"), &[("namespace", &namespace)])
        }
        "ns.shadowing" => said(
            tr("{member} is not imported into {namespace}: it is hidden by {others}"),
            &[("member", &member), ("namespace", &namespace), ("others", &others)],
        ),
        "ns.unresolved" => said(
            tr("Whether {member} is imported into {namespace} cannot be decided: the imports of {packages} go round in a cycle"),
            &[("member", &member), ("namespace", &namespace), ("packages", &others)],
        ),
        rule => {
            let fault = archforge_uml::defaults::fault_of_rule(rule)?;
            let text = if fault == archforge_engine::BindingFault::Missing {
                tr("{package} has no default diagram")
            } else {
                tr("{package} has no valid default diagram")
            };
            said(text, &[("package", &archforge_core::name_of(store, element))])
        }
    }
}

/// A package merge's finding of `rule`, its `status` as agents read it (`violation`, `unresolved`
/// or `diagnostic`), about the sources at `paths`, in the user's words: the rule by its clause
/// (`UML 2.5.1 §12.2.3.7 C1`), or by its id for one UML's catalogue does not hold, broken, not
/// checkable or only told, and its sources by their paths ([`shown`]). The Problems section, a
/// merge's Properties and Effective contents' unresolved checks say it alike.
pub(crate) fn merge_said(rule: &str, status: &str, paths: &[Site]) -> String {
    let clause = archforge_uml::merge::Rule::ALL.iter().find(|r| r.id() == rule).map_or(rule, |r| r.clause());
    let text = match status {
        "violation" => tr("Package merge rule {rule} is broken: {sources}"),
        "unresolved" => tr("Package merge rule {rule} could not be checked: {sources}"),
        _ => tr("Package merge rule {rule}: {sources}"),
    };
    let sources: Vec<String> = paths.iter().map(shown).collect();
    fmt(&text, &[("rule", clause), ("sources", &sources.join(" · "))])
}

/// Where `site` reads in the window: its names joined by [`PATH_SEP`], an import's or a merge's
/// two ends by ` → `, so a name holding `::` stays whole (399-L).
pub(crate) fn shown(site: &Site) -> String {
    site.joined(PATH_SEP).collect()
}

/// The metaclass of `o`, when it has one.
fn class_of(store: &Store, o: Obj) -> Option<archforge_mof::ClassId> {
    store.class_of(o).ok()
}

/// The display paths of the sources `f` names after a namespace's candidate (its third source on)
/// that are no import, joined by commas: the identities that keep the candidate out, or the
/// packages of the cycles that leave it unsettled.
fn named_after_candidate(store: &Store, f: &Finding) -> String {
    let import = |u: &Uuid| {
        store.by_uuid(*u).and_then(|o| class_of(store, o)).is_some_and(|c| c == archforge_uml::PACKAGE_IMPORT || c == archforge_uml::ELEMENT_IMPORT)
    };
    let named: Vec<String> = f.subjects.iter().zip(f.paths.iter()).skip(2).filter(|(u, _)| !import(u)).map(|(_, p)| shown(p)).collect();
    named.join(", ")
}
