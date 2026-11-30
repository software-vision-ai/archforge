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

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, End, Params, Reason, cmd, expected_revision};
use archforge_mof::{Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{fail, has_packages, refuse, text, uuid_of};
use crate::{PACKAGE, PACKAGE_IMPORT, VisibilityKind, namespace, package_import};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The visibilities a package import takes: public, «import», and private, «access».
pub const IMPORT_VISIBILITIES: [VisibilityKind; 2] = [VisibilityKind::Public, VisibilityKind::Private];

/// The import's end under `key`: a package of the project's model, never UML's own library;
/// anything else is refused as the wrong `end`, and one outside the model as a dependency's is.
fn import_end(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    crate::relations::model_end(store, p, key, end, "package import", |c| c == PACKAGE, "packages")
}

/// `uml.package-import.add`: the importing package imports the imported package, publicly or
/// privately, on the revision its caller read. The import is one undo step, held by the importing
/// package and selected; the answer gives its id, its two packages and its visibility.
fn package_import_add(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let importing = import_end(ctx.doc, p, "importing_package", End::Source)?;
    let imported = import_end(ctx.doc, p, "imported_package", End::Target)?;
    if importing == imported {
        let why = Reason::Itself { relationship: "package import", kind: "package" };
        return Err(refuse("imported_package", "a package cannot import itself").because(why));
    }
    // The parameter's choices are checked before the handler runs; a word outside them is still
    // refused here rather than read as another visibility.
    let word = text(p, "visibility");
    let Some(visibility) = IMPORT_VISIBILITIES.into_iter().find(|v| v.literal() == word) else {
        return Err(refuse("visibility", format!("{word:?} is not public or private")));
    };
    let i = ctx.doc.create(PACKAGE_IMPORT).map_err(fail)?;
    ctx.doc.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).map_err(fail)?;
    ctx.doc.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).map_err(fail)?;
    ctx.doc.push(importing, namespace::PACKAGE_IMPORT, Value::Ref(i)).map_err(fail)?;
    ctx.view.selection = vec![i];
    Ok(json!({
        "id": uuid_of(ctx.doc, i)?,
        "importing_package": uuid_of(ctx.doc, importing)?,
        "imported_package": uuid_of(ctx.doc, imported)?,
        "visibility": visibility.literal(),
    }))
}

/// Relating packages' commands.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![cmd!(
        "uml.package-import.add",
        "Add package import",
        &["Package import"],
        None,
        concat!(
            "importing_package: string; the id of the package that imports, which holds the import; a package of the model, never a classifier, a profile or UML's own library\n",
            "imported_package: string; the id of the package whose members it imports; a package of the model, never the importing package itself\n",
            "visibility: string, public|private; public («import») passes the imported members onward to what imports the importing package, private («access») keeps them to it\n",
            "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
        ),
        has_packages,
        package_import_add
    )]
}
