use archforge_mof::{Obj, Store, Value};

use crate::defaults::path_of;
use crate::effective::{Inspected, Path};
use crate::findings::{Finding, FindingStatus, Site};
use crate::merge::Rule;
use crate::package_relationships::{UNKEPT, validated};
use crate::{PACKAGE, package};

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

fn held(store: &Store, pkg: Obj) -> Vec<Obj> {
    let merges = store.list(pkg, package::PACKAGE_MERGE).unwrap_or_default();
    merges.iter().filter_map(Value::as_ref).filter(|m| store.is_alive(*m)).collect()
}

fn unchecked(store: &Store, receiving: Obj, merges: &[Obj], at: &Inspected) -> Option<Finding> {
    let subjects = merges.iter().map(|m| store.uuid(*m).ok()).collect::<Option<Box<_>>>()?;
    let from = path_of(store, receiving);
    let merged = |m: &Obj| crate::figures::ends(store, *m).map_or_else(Path::default, |(_, merged)| path_of(store, merged));
    let paths = merges.iter().map(|m| Site::Between([from.clone(), merged(m)])).collect();
    Some(Finding { rule: Rule::GeneralC5.id(), status: FindingStatus::Unresolved, subjects, paths, inspected: at.clone() })
}
