//! UML's findings in the user's words (400-10b): each finding of UML's one source
//! (`archforge_uml::findings`) said by its rule, as the Problems section and the canvas's badges
//! show it on the element it concerns first. A default-diagram binding's is said of its package
//! (396-K); an import's of the import, whose line the canvas badges; a packaged element's
//! visibility of the element; and an imported member a namespace leaves out, or cannot settle, of
//! the namespace (400-10a2); a package merge's by its rule's clause and its sources (401-20); what a
//! snapshot has wrong of its object or its link (AR-939). Each source is named by the display path
//! the finding carries, from the snapshot it was read in, its names joined as every path in the window
//! is ([`shown`]). A rule not worded here shows nothing.
//!
//! Nor does a value of an object or a link the model cannot check against its type, an unresolved
//! finding of [`archforge_uml::object_findings`]: text of a data type is a right value, and a badge on
//! it would nag about a good example. Agents read it with its status.

use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::i18n::{fmt, tr, trn};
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
        rule if archforge_uml::object_findings::RULES.contains(&rule) => snapshot_said(store, f),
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

/// What the finding `f` of an object or a link says is wrong ([`archforge_uml::object_findings`]), its
/// feature's or end's type and bounds, or the object's classifiers, read from `store`; none for one that
/// cannot be told.
fn snapshot_said(store: &Store, f: &Finding) -> Option<String> {
    use archforge_uml::object_findings::{
        LINK_LINE, LINK_SHAPE, LINK_TYPE, LINK_UPPER, SLOT_FEATURE, SLOT_REPEATED, SLOT_TYPE, SLOT_UNIQUE, SLOT_UPPER, VALUE_TYPE,
    };
    if f.status != FindingStatus::Violation {
        return None;
    }
    let path = |i: usize| f.paths.get(i).map_or_else(String::new, shown);
    let live = |u: &Uuid| store.by_uuid(*u);
    // A built-in type by its name, any other by its path, as two packages may each have a `Status`.
    let type_said = |t| match archforge_uml::members::is_built_in(store, t) {
        true => archforge_core::name_of(store, t),
        false => shown(&archforge_uml::defaults::path_of(store, t).into()),
    };
    // The value, the last name of its path at `at`, or the instance it names, by its path after it.
    let value_at = |at: usize| match f.paths.get(at + 1) {
        Some(named) => shown(named),
        None => f.paths.get(at).and_then(|v| v.paths().first()?.parts().last()).map(ToString::to_string).unwrap_or_default(),
    };
    if f.rule == VALUE_TYPE {
        let classifiers: Vec<String> = archforge_uml::objects::classifiers_of(store, live(f.subjects.first()?)?).into_iter().map(type_said).collect();
        let said = value_type_said(u64::try_from(classifiers.len()).ok()?);
        return Some(fmt(&said, &[("object", &path(0)), ("value", &value_at(1)), ("classifiers", &classifiers.join(", "))]));
    }
    // The feature is the one property named, after its object, or after the objects an end joins.
    let at = f.subjects.iter().position(|u| live(u).and_then(|o| class_of(store, o)) == Some(archforge_uml::PROPERTY))?;
    let (feature, named) = (live(f.subjects.get(at)?)?, path(at));
    let ty = || archforge_uml::nary::end_type(store, feature).map(type_said).unwrap_or_default();
    let bounds = || {
        let (lower, upper) = archforge_uml::modifiers::bounds(store, feature);
        archforge_uml::applications::bounds_text(lower, upper)
    };
    let value = || value_at(3);
    let first = path(0);
    Some(match f.rule {
        SLOT_TYPE => fmt(
            &tr("{object} sets {feature} to {value}, which is no {type}"),
            &[("object", &first), ("feature", &named), ("value", &value()), ("type", &ty())],
        ),
        SLOT_UPPER => fmt(
            &tr("{object} sets more values of {feature} than its multiplicity {bounds} allows"),
            &[("object", &first), ("feature", &named), ("bounds", &bounds())],
        ),
        SLOT_UNIQUE => fmt(
            &tr("{object} sets {feature} to {value} more than once, though its values are unique"),
            &[("object", &first), ("feature", &named), ("value", &value())],
        ),
        SLOT_FEATURE => fmt(&tr("{object} has a slot for {feature}, which no classifier gives it"), &[("object", &first), ("feature", &named)]),
        SLOT_REPEATED => fmt(&tr("{object} has more than one slot for {feature}"), &[("object", &first), ("feature", &named)]),
        LINK_TYPE => fmt(
            &tr("{object} is no instance of {type}: {link} has it at {end}"),
            &[("object", &value()), ("type", &ty()), ("link", &first), ("end", &named)],
        ),
        LINK_UPPER => {
            let objects: Vec<String> = f.paths.iter().take(at).map(shown).collect();
            fmt(
                &tr("More links join {objects} to {end} than its multiplicity {bounds} allows"),
                &[("objects", &objects.join(", ")), ("end", &named), ("bounds", &bounds())],
            )
        }
        LINK_SHAPE => fmt(&tr("{link} does not name exactly one object at {end}"), &[("link", &first), ("end", &named)]),
        // The link, its end, the line, the card at its side that is elsewhere, or the line itself where
        // it has no card there, what that side should show, which carries the side, then what the card
        // shows where it shows something; a card of nothing, as a note, is told by its own path.
        LINK_LINE => {
            let shown_at = path(if f.paths.get(5).is_some() { 5 } else { 3 });
            let should = f.subjects.get(4);
            // The link itself at a leg's start, which starts at its own diamond; only a link of three
            // ends or more has legs, and no end holds it, as it is no object.
            let nary = f.subjects.first().and_then(live).is_some_and(|l| archforge_uml::links::is_nary(store, l));
            let at_diamond = nary && should.is_some() && should == f.subjects.first();
            if f.subjects.get(3).is_some() && f.subjects.get(3) == f.subjects.get(2) {
                let said = if at_diamond {
                    tr("A leg of {link} at its end {end} starts at no card, not at its own diamond")
                } else {
                    tr("A line of {link} ends at no card for its end {end}")
                };
                return Some(fmt(&said, &[("link", &first), ("end", &named)]));
            }
            if at_diamond {
                return Some(fmt(
                    &tr("A leg of {link} at its end {end} starts at {shown}, not at its own diamond"),
                    &[("link", &first), ("end", &named), ("shown", &shown_at)],
                ));
            }
            // The end itself where it names no object yet.
            if should.is_some() && should == f.subjects.get(1) {
                return Some(fmt(
                    &tr("A line of {link} ends at {shown}, though its end {end} names no object"),
                    &[("link", &first), ("shown", &shown_at), ("end", &named)],
                ));
            }
            fmt(
                &tr("A line of {link} ends at {shown}, though its end {end} names {object}"),
                &[("link", &first), ("shown", &shown_at), ("end", &named), ("object", &path(4))],
            )
        }
        _ => return None,
    })
}

/// What an object's own value of none of its `n` classifiers says (AR-926).
fn value_type_said(n: u64) -> String {
    trn("{object} has the value {value}, which is no {classifiers}", "{object} has the value {value}, which is none of {classifiers}", n)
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
