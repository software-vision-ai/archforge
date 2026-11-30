//! Relating packages: a package imports another (AR-589), UML's PackageImport, which makes the
//! imported package's members available in the importing one. A public import, written
//! «import», passes them onward to what imports the importing package; a private one, written
//! «access», keeps them to it. The visibility is one of the two, always given: UML's protected and
//! package visibilities are no import's.
//!
//! The import is held by its importing package (UML's `Namespace::packageImport`) and names the
//! imported package. Both ends are packages of the project's model: a classifier, a profile, a
//! package outside the model and UML's own library are refused, as a dependency's ends are, and a
//! package does not import itself. Imports are not among the classifier relationships
//! ([`crate::RELATIONSHIPS`]) but among [`crate::PACKAGE_RELATIONSHIPS`].
//!
//! An import is changed in place (AR-590): its visibility, and either end onto another package,
//! keeping its id. A new importing package holds it in the old one's place, and its lines follow
//! its ends on every diagram. Moved onto the two packages another import joins in the same
//! direction, it is refused: the two are never merged into one, as a dependency's are not.
//!
//! An import added between two packages that one joins already in that direction is reused
//! rather than repeated (AR-602), matched as a dependency is ([`crate::matches`]), as Archforge's
//! rule, not UML's: its visibility is never changed by it.

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, End, Params, Reason, cmd, expected_revision};
use archforge_mof::{Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{a_what, fail, has_packages, id_of, name_of, refuse, text, uuid_of, what};
use crate::matches::{Kind, candidate_json, existing_matches};
use crate::{DEPENDENCY, PACKAGE, PACKAGE_IMPORT, VisibilityKind, dependency, namespace, package_import};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The visibilities a package import takes: public, «import», and private, «access».
pub const IMPORT_VISIBILITIES: [VisibilityKind; 2] = [VisibilityKind::Public, VisibilityKind::Private];

/// The import's end under `key`: a package of the project's model, never UML's own library;
/// anything else is refused as the wrong `end`, and one outside the model as a dependency's is.
fn import_end(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    crate::relations::model_end(store, p, key, end, "package import", |c| c == PACKAGE, "packages")
}

/// The visibility the import `i` has, when it holds one of an import's two.
pub fn visibility_of(store: &Store, i: Obj) -> Option<VisibilityKind> {
    let Ok(Value::Enum(v)) = store.get(i, package_import::VISIBILITY) else { return None };
    VisibilityKind::from_index(v).filter(|v| IMPORT_VISIBILITIES.contains(v))
}

/// The visibility under `visibility`, public or private; a word outside them, which the
/// parameter's choices refuse before the handler runs, is still refused here rather than read as
/// another visibility.
fn visibility(p: &Params) -> Result<VisibilityKind, CommandError> {
    let word = text(p, "visibility");
    IMPORT_VISIBILITIES.into_iter().find(|v| v.literal() == word).ok_or_else(|| refuse("visibility", format!("{word:?} is not public or private")))
}

/// The live relationships that touch the package `pkg`, each once and in a stable order: the
/// imports it holds, the imports of it, and the dependencies it is the client or the supplier of
/// (AR-590).
pub fn relationships_of(store: &Store, pkg: Obj) -> Vec<Obj> {
    let by = |(r, prop): &(Obj, archforge_mof::PropId)| match store.class_of(*r) {
        Ok(c) if c == PACKAGE_IMPORT => *prop == package_import::IMPORTED_PACKAGE,
        Ok(c) if c == DEPENDENCY => *prop == dependency::CLIENT || *prop == dependency::SUPPLIER,
        _ => false,
    };
    let mut out: Vec<Obj> = store.referrers(pkg).into_iter().filter(by).map(|(r, _)| r).collect();
    out.extend(store.list(pkg, namespace::PACKAGE_IMPORT).unwrap_or_default().iter().filter_map(Value::as_ref));
    out.retain(|r| store.is_alive(*r));
    out.sort();
    out.dedup();
    out
}

/// The import's answer: its id, its two packages and its visibility as it holds it, null for one no
/// import takes, as only a project edited by hand holds.
fn answer(store: &Store, i: Obj, importing: Obj, imported: Obj) -> R {
    Ok(json!({
        "id": uuid_of(store, i)?,
        "importing_package": uuid_of(store, importing)?,
        "imported_package": uuid_of(store, imported)?,
        "visibility": visibility_of(store, i).map(VisibilityKind::literal),
    }))
}

/// [`answer`] for the import `i`, with how the call came to it, its `outcome`, and its
/// `candidates` (AR-602).
fn answer_with(store: &Store, i: Obj, (importing, imported): (Obj, Obj), outcome: &str, candidates: Vec<Json>) -> R {
    let mut out = answer(store, i, importing, imported)?;
    if let Some(fields) = out.as_object_mut() {
        fields.insert("outcome".into(), outcome.into());
        fields.insert("candidates".into(), candidates.into());
    }
    Ok(out)
}

/// `uml.package-import.add`: the importing package imports the imported package, publicly or
/// privately, on the revision its caller read. The import is one undo step, held by the importing
/// package and selected; the answer gives its id, its two packages and its visibility.
///
/// An import that joins the two packages in that order already is reused rather than repeated
/// (AR-602), as Archforge's rule, not UML's, once every check a new one meets has passed: one is
/// selected as it is, its visibility kept though another is asked, changing nothing in the model
/// and leaving no undo step; several make the caller choose one, under `existing`, with nothing
/// changed. A choice that no longer joins the two is refused, naming those that do. Every result
/// has `id`, null only while a choice is needed, its `outcome` and its `candidates`, as
/// `uml.dependency.add`'s: every import that joins the two while a choice is needed, the one
/// selected after a selection, none after one is added; an import selected or added is answered
/// as before besides.
fn package_import_add(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let importing = import_end(ctx.doc, p, "importing_package", End::Source)?;
    let imported = import_end(ctx.doc, p, "imported_package", End::Target)?;
    if importing == imported {
        let why = Reason::Itself { relationship: "package import", kind: "package" };
        return Err(refuse("imported_package", "a package cannot import itself").because(why));
    }
    let visibility = visibility(p)?;
    let ends = (importing, imported);
    let found = existing_matches(ctx.doc, Kind::PackageImport, importing, imported);
    // A choice is checked before any candidate is written out, as for a dependency.
    let reused = match p.str("existing") {
        Some(chosen) => Some(crate::relations::chosen_match(ctx.doc, Kind::PackageImport, &found, chosen, ends)?),
        None => found.first().copied().filter(|_| found.len() == 1),
    };
    let candidate = |i: &Obj| candidate_json(ctx.doc, Kind::PackageImport, *i, ["importing_package", "imported_package"]);
    if let Some(i) = reused {
        let chosen = candidate(&i)?;
        ctx.view.selection = vec![i];
        return answer_with(ctx.doc, i, ends, "selected", vec![chosen]);
    }
    if !found.is_empty() {
        let candidates = found.iter().map(candidate).collect::<Result<Vec<Json>, _>>()?;
        return Ok(json!({ "id": Json::Null, "outcome": "choiceRequired", "candidates": candidates }));
    }
    let i = ctx.doc.create(PACKAGE_IMPORT).map_err(fail)?;
    ctx.doc.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).map_err(fail)?;
    ctx.doc.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).map_err(fail)?;
    ctx.doc.push(importing, namespace::PACKAGE_IMPORT, Value::Ref(i)).map_err(fail)?;
    ctx.view.selection = vec![i];
    answer_with(ctx.doc, i, ends, "created", Vec::new())
}

/// `uml.package-import.set`: the import under `relationship` changed on the revision its caller
/// read, keeping its id: its visibility, its importing package, which then holds it in the old
/// one's place, and its imported package, each left out kept. Its lines follow its ends; a diagram
/// that does not show a new end loses the line. Moved onto the two packages another import joins
/// in the same direction, it is refused, naming that one. The import is selected; a change of
/// nothing leaves no undo step. The answer gives its id, its two packages and its visibility, as
/// `uml.package-import.add`'s does.
fn package_import_set(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let key = "relationship";
    let i = id_of(ctx.doc, p, key, PACKAGE_IMPORT, "a package import")?;
    let (importing, imported) = crate::figures::ends(ctx.doc, i).ok_or_else(|| refuse(key, "the package import joins no two packages"))?;
    let end = |doc: &Store, k, e, kept| if p.str(k).is_some() { import_end(doc, p, k, e) } else { Ok(kept) };
    let to_importing = end(ctx.doc, "importing_package", End::Source, importing)?;
    let to_imported = end(ctx.doc, "imported_package", End::Target, imported)?;
    let moved = (to_importing, to_imported) != (importing, imported);
    // A loaded document may hold an import whose end that stays is no package of the model: that
    // is the import's fault, said under `relationship` with the end's parameter to give as well, and
    // it is not changed at all, its visibility alone neither, until that end is. An end given
    // passed the same check already.
    let ends = [(to_importing, "importing_package", End::Source), (to_imported, "imported_package", End::Target)];
    for (o, given, at) in ends {
        if ctx.doc.class_of(o).ok() != Some(PACKAGE) || !crate::constraints::in_model(ctx.doc, o) {
            let why = Reason::WrongEnd { relationship: "package import", end: at, kind: what(ctx.doc, o) };
            let message = format!("the import's {given} is {}, no package of this model; give its {given} as well", a_what(ctx.doc, o));
            return Err(refuse(key, message).because(why));
        }
    }
    if moved && to_importing == to_imported {
        let at = if to_imported == imported { "importing_package" } else { "imported_package" };
        let why = Reason::Itself { relationship: "package import", kind: "package" };
        return Err(refuse(at, "a package cannot import itself").because(why));
    }
    // A visibility left out is kept; one a loaded document gives that is no import's is never
    // read as another.
    let visibility = match (p.str("visibility"), visibility_of(ctx.doc, i)) {
        (Some(_), _) => visibility(p)?,
        (None, Some(kept)) => kept,
        (None, None) => return Err(refuse("visibility", "the import's visibility is neither public nor private; give one of the two")),
    };
    // Another import of the same two packages, the same way round, would be repeated by the move.
    if moved && let Some(&other) = existing_matches(ctx.doc, Kind::PackageImport, to_importing, to_imported).first() {
        // A private import is a package access, a public one a package import, as the user reads it.
        let relationship = if visibility_of(ctx.doc, other) == Some(VisibilityKind::Private) { "package access" } else { "package import" };
        let message = format!("the {relationship} {} joins these two packages this way already; select that one instead", uuid_of(ctx.doc, other)?);
        // An import has no name: the refusal's words give its packages as its line runs, its
        // message its id.
        let existing = format!("{} → {}", name_of(ctx.doc, to_importing), name_of(ctx.doc, to_imported)).into();
        return Err(refuse(key, message).because(Reason::ConnectionExists { relationship, existing }));
    }
    if to_importing != importing {
        ctx.doc.remove_value(importing, namespace::PACKAGE_IMPORT, &Value::Ref(i)).map_err(fail)?;
        ctx.doc.push(to_importing, namespace::PACKAGE_IMPORT, Value::Ref(i)).map_err(fail)?;
    }
    ctx.doc.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(to_imported)).map_err(fail)?;
    ctx.doc.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).map_err(fail)?;
    // Only a move redraws: a loaded document may draw a line elsewhere, which a change of nothing
    // or of the visibility alone leaves as it is.
    if moved {
        crate::relations::follow_ends(ctx.doc, i)?;
    }
    ctx.view.selection = vec![i];
    answer(ctx.doc, i, to_importing, to_imported)
}

/// Relating packages' commands.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.package-import.add",
            "Add package import",
            &["Package import"],
            None,
            concat!(
                "importing_package: string; the id of the package that imports, which holds the import; a package of the model, never a classifier, a profile or UML's own library\n",
                "imported_package: string; the id of the package whose members it imports; a package of the model, never the importing package itself\n",
                "visibility: string, public|private; public («import») passes the imported members onward to what imports the importing package, private («access») keeps them to it; an import reused keeps its own\n",
                "existing: string?; the id of the package import to reuse among the candidates a call gave, one that joins the importing package to the imported package in that order; refused when it no longer does (removed or changed since), naming the ones that do; left out or null, a single import that joins them already is reused, several give outcome choiceRequired, with nothing changed, and none adds one\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_import_add
        ),
        cmd!(
            "uml.package-import.set",
            "Set package import",
            &["Package import"],
            None,
            concat!(
                "relationship: string; the package import's id, which it keeps; every field left out keeps its value\n",
                "visibility: string?, public|private; public («import») passes the imported members onward, private («access») keeps them to the importing package; left out, kept\n",
                "importing_package: string?; the package that imports instead, which then holds the import; a package of the model, never a classifier, a profile or UML's own library; left out, kept\n",
                "imported_package: string?; the package imported instead; a package of the model, never the importing package itself; left out, kept; the two never the importing and imported package of another import, refused naming that one\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_import_set
        ),
    ]
}
