# Package import, merge and Effective contents

A person relates packages: an import makes another package's members usable by name (public or
private), a merge combines a package into the receiving one, and Effective contents shows what a
package holds once its imports and merges apply, with where each member comes from and any merge
findings. Manual: `docs/manual/05-uml-class-model.md` (chapter 5's imports, merges and Effective
contents sections).

Status: not yet driven end to end. The commands and parameters below are from
`archforge-cli describe`; prove each step and update this file the first time it runs.

## Sub-features

- PR-1: add a package import, public or private.
- PR-2: add a package merge.
- PR-3: request a package's Effective contents and page through its members.
- PR-4: read merge findings.
- PR-5: open Effective contents from a package diagram.

## How to get to it (user POV)

- On a structure diagram that shows packages, the relationship tool between two packages, choosing
  import or merge.
- The **Effective contents** button at the top right of a package's diagram.
- Agents: `uml_package_import_add`, `uml_package_merge_add` and the `uml_package_effective_*`
  tools.

## Driving it with verify-archforge

Preconditions: a run with a project open and two packages, `A` and `B`, with a class in `B`
(`uml.package.add`, `uml.class.add`).

- PR-1: `$V exec uml.package-import.add '{"importing_package":"<A>","imported_package":"<B>","visibility":"public"}'`;
  check with a read of A's imports (`uml.package.list` or `uml.relationship.list`).
- PR-2: `$V exec uml.package-merge.add '{"receiving_package":"<A>","merged_package":"<B>"}'`, then
  `$V exec uml.package-merge.findings '{...}'` (PR-4; read its parameters with `describe`).
- PR-3: `$V app uml.package.effective.request '{...}'`, poll `uml.package.effective.status` until
  ready, then `uml.package.effective.members` for a page. Take the parameters from the bridge's
  `tools/list` entries `uml_package_effective_*`.
- PR-5: open A's diagram by clicking (structure-diagrams.md, SD-5), `$V where` the Effective
  contents button (its id from `$V app ui.inspect '{}'`), click it, and `$V shot effective`.

## Gotchas

- `uml.package-import.add` and `uml.package-merge.add` list `existing`, `diagram`, `source`,
  `target` and `expected_revision` with a `null` default in `describe`; check which a call really
  needs on the first run and correct this file.
- Effective contents is computed off the frame: a request is pending until `status` says it is
  ready.
