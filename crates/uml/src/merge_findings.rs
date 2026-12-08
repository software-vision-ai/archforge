//! The merges' findings for UML's one findings source (401-20): every merge rule checked over the
//! merges of each package that receives one, as `uml.package-merge.add`, `uml.package-merge.findings`
//! and a merge's status read check them ([`crate::package_relationships`]), each finding read at the
//! revision the source collects at. So the Problems section and the canvas's badges show a merge's
//! findings on the elements they concern, and agents' listings name them, as every other rule's.
//!
//! A receiving package whose check cannot finish, past its limits or over a model it cannot read,
//! gets one unresolved `merge.general.C5` about its merges instead, never nothing, which would pass
//! for merges with nothing found: whether they hold every rule they need could not be checked.

use archforge_mof::{Obj, Store, Value};

use crate::defaults::path_of;
use crate::effective::{Inspected, Path};
use crate::findings::{Finding, FindingStatus, Site};
use crate::merge::Rule;
use crate::package_relationships::{UNKEPT, validated};
use crate::{PACKAGE, package};

/// The merges' findings in `store` read at `at`: those of each receiving package's check, in the
/// order the store holds the packages, which the source sorts.
pub fn findings(store: &Store, at: &Inspected) -> Vec<Finding> {
    let mut out = Vec::new();
    for receiving in store.alive().filter(|p| store.class_of(*p).ok() == Some(PACKAGE)) {
        let merges = held(store, receiving);
        if merges.is_empty() {
            continue;
        }
        match validated(store, receiving, UNKEPT, "") {
            Ok(checked) => out.extend(checked.findings.into_iter().map(|f| Finding { inspected: at.clone(), ..f })),
            Err(_) => out.extend(unchecked(store, receiving, &merges, at)),
        }
    }
    out
}

/// The live merges `pkg` holds, in the order it holds them.
fn held(store: &Store, pkg: Obj) -> Vec<Obj> {
    let merges = store.list(pkg, package::PACKAGE_MERGE).unwrap_or_default();
    merges.iter().filter_map(Value::as_ref).filter(|m| store.is_alive(*m)).collect()
}

/// The unresolved `merge.general.C5` of the merges of `receiving` whose check could not finish:
/// about each merge, as C5 names them, `Receiving → Merged`; none for a merge without an id.
fn unchecked(store: &Store, receiving: Obj, merges: &[Obj], at: &Inspected) -> Option<Finding> {
    let subjects = merges.iter().map(|m| store.uuid(*m).ok()).collect::<Option<Box<_>>>()?;
    let from = path_of(store, receiving);
    let merged = |m: &Obj| crate::figures::ends(store, *m).map_or_else(Path::default, |(_, merged)| path_of(store, merged));
    let paths = merges.iter().map(|m| Site::Between([from.clone(), merged(m)])).collect();
    Some(Finding { rule: Rule::GeneralC5.id(), status: FindingStatus::Unresolved, subjects, paths, inspected: at.clone() })
}
