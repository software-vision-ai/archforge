# archforge-mof

**Purpose.** The MOF core: the meta-metamodel a metamodel is described in, the store that holds
objects of every metamodel in one id space, change sets with exact inverses, the semantics the
store enforces on every change, the indexes it keeps, the order of lists as two branches may
change it, and the reflective access generic tools use.
It knows no metamodel of its own: generated code (one crate per metamodel) brings the typed slabs
and a `Reflect` per metaclass.

**Layer.** 4, above the engine; pure, builds for the portable target. The shared core
metamodel comes at 5, the notations' generated metamodels at 6.

**Binding rules.** MOF 2.5.1, EMOF plus subsets,
derived unions, read-only redefinition resolution and association-owned ends; no operations,
package merge, OCL or profiles. Every change is an op with an exact inverse, recorded between
`begin` and `end` as the engine's delta; applying a delta is all or nothing. Before anything
changes the store refuses: a wrong kind of value, a reference that does not conform, an upper
bound, a duplicate in a unique list, a write to a derived or read-only property, a dead handle, a
containment cycle, a non-finite real, a string over 65,535 characters. On every change it keeps:
one container per object (setting a composite reference moves the child, MOF 12.5.5), opposites
consistent in the same change set (12.5.6), a stored subsetting property's values also in its
stored subsetted properties, derived unions computed on read. Every semantic operation is atomic: a refusal half way
is taken back by the inverse ops, inside or outside the engine; if taking back fails the store
marks itself corrupt and refuses every change until the project is opened again. Lower bounds are
not enforced per change (a half-built object is legal while editing): `validate` reports them, with
duplicate sibling names. Reference lists must be unique (the builder refuses `is_unique = false` on
a reference), since the referrer index is a set. Ids are UUIDv7 from the host's clock and randomness, or given to
`create_with_uuid`: a saved object's, or a fixed id of the caller's (a diagram type tag's), which a live object
must not hold, though one whose object is gone may be taken again. `create_once` takes the id of what a step makes from
the step, for a step that makes a thing only where there is none yet or in the place of another: two branches that take
it make one object, not two. Handles never leave the process. Caps: 10 million live objects, 1 million ops per change set, 1 million values per list.

**The order of lists.** The store keeps, beside each list, what lets two branches of a project each
add to it and refuses what they may not both do (AR-995). An element a list holds has a rank, and the
list's entries stand in the order of rank and id; what a single property holds has none, as it comes and
goes with its holder's value. An addition to a list that takes additions touches no other entry. In a
list decided as a whole a rank is the entry's position, so one content has one set of ranks, whichever
entries were moved to reach it, and a command that adds, moves or removes an entry gives another rank to
each whose position changed.
A list has a mark once its order was changed, an element that was there before the command joined it or,
where it is decided as a whole, anything inside one of its entries changed; the tree has one once an element
that can hold holders got another owner. A mark is a digest of the mark before it and of what was
done, so the same step on two branches gives one mark and two different steps give two. For a list
decided as a whole it is a digest of all that is inside the list by then, at any depth, so what an
entry went through before it came there counts too; lists that say one thing together share the mark
of one of them. Which of the three rules a list has, which lists share a mark, and which classes cannot
help close a loop of owners, is given with `Store::with_rules`; a list without a rule is decided as a whole, and with the
feature `testing` a command that writes one in a store that was given rules panics, so a notation's
tests name the missing rule where they run on such a store. Ranks and marks are
worked out once, at the end of a command, and recorded as `Op::Placed` in the same change set, so
undo and redo bring back exactly what was there. They are no content: `Store::changes`, `is_empty`
and `compare` do not count them.

**Public API.**

| Item | Signature |
|---|---|
| `Builder` | describes one metamodel: `class`, `data_type`, `property(PropertySpec)`, `finish() -> Arc<Metamodel>` |
| `Universe::new` | `pub fn new(metamodels: Vec<Arc<Metamodel>>) -> Result<Universe, MetaError>`: one id space, inheritance flattened, subsets and opposites checked |
| `Universe::{class, prop, data_type, info, conforms, has}` | lookups and type conformance |
| `Store::new` | `pub fn new(universe: Arc<Universe>, slabs: Box<dyn Slabs>, ids: Box<dyn FnMut() -> Uuid + Send>) -> Store` |
| `Store::{create, set, push, insert, remove_at, remove_value, move_item, destroy}` | the semantic level; every refusal is an `Invalid` naming its cause |
| `Store::{get, list, owned_elements, container, contains, referrers, by_name, by_prefix, by_uuid, uuid, class_of, reflect}` | reading, including derived unions and the indexes |
| `Store::{validate, validate_all}` | lower bounds and sibling names |
| `Store::apply_delta` | a delta outside a recording, all or nothing |
| `places::{ListRules, ListRule, Inside}` | what two branches may do to each list, as data of the crates that own them: `Additions` (each may add, an order is one branch's alone), `NoOrder` (no order is stored, it reads in the order of its values' ids), `Whole` (one branch alone changes it or anything inside its entries), where the same changes on both are no clash; the lists that share the mark of another (`ListRules::{sharing, marked_as}`); the classes that are in no loop of owners; what counts as inside what names it, as a data value in its slot |
| `places::{Rank, before, MAX_RANK, Mark}` | `Rank::new(bytes) -> Option<Rank>` (at most `MAX_RANK`, 4,096 bytes), `Rank::bytes`; `before(a, b)`, the order of two entries: rank and id joined, byte by byte; a mark's 16 bytes |
| `Store::{with_rules, rules, rank, mark}`, `Marked`, `Placing`, `Op::Placed` | the rules a store places and marks by, given while it is empty; the rank of an element in the list that holds it; the mark of a list or of the tree; what a change set did to both |
| `rows::Order` | the ranks and marks as `Rows::order`, beside the rows they are of |
| `digest::Digest` | a digest of words one after another, each with its length, for marks, for the host's claims and, as `Digest::element`, for the id of what a step makes |
| `Store::create_once` | `pub fn create_once(&mut self, class: ClassId, step: Digest) -> R<Obj>`: a new object under the id the step fixes, a version 8 UUID, so never one of the id source; the next id of a row the step fixes where a live object has it. Made again after it went, it stands in its list where it is put, and no mark says so |
| `Store::recorded`, `Store::as_before` | `pub fn recorded(&self) -> Option<&[Op]>`: the ops the recording holds so far, whose length before a change marks where its ops start; `pub fn as_before<T>(&mut self, mark: usize, read: impl FnOnce(&Store) -> T) -> R<T>`: what `read` reads of the state before the ops since the mark, taken back unrecorded and applied again, so the store, its recording and its count of changes end as they were, ops that cannot be taken back leaving them as they were too, at a cost of those ops alone (UML sizes a link object's card by what its rows asked before a command) |
| `Store::freeze`, `Frozen::rows` | `pub fn freeze(&self) -> Frozen`: the objects as they are now, copied in bulk (the registry's arrays and each slab, text shared) into a `Send` copy with no indexes; `Frozen::rows(tables, junctions)` builds on another thread exactly the rows `rows::snapshot` gave at the copy, and later edits never reach it |
| `Frozen::account`, `rows::account`, `rows::Account` | `pub fn account(&self, tables, junctions, caps: Account) -> R<Account>`: the reference edges and accounted bytes (every row, cell and text, and the rank and mark that go with the lists) of the rows `Frozen::rows` would build, counted object by object without building a row, the walk stopping after the first object that takes a count past its cap in `caps`; plain counts, which the caller holds against its own limits (an effective-result worker's snapshot, 398-C) |
| `rows::restore_into_empty_ticked`, `rows::Halted` | `restore_into_empty` asking a tick before each object is made and before its values are set; an error the tick gives stops the restore with no store given back, as `Halted::Stopped`, and refused rows are `Halted::Refused` |
| `rows::MAX_NESTING`, `rows::NESTED` | how deep an object may lie in its containers: rows past it are refused as they are read, and a change that puts an object deeper is refused before it is kept (`Document::may_keep`), as a `Reason::TooDeep` about `NESTED` |
| `store::frozen_here` | feature `testing`: how many times `Store::freeze` ran on the calling thread, for tests that no copy was taken |
| `Store::changes` | `pub fn changes(&self) -> u64`: the number of the state the store is in, which every op raises, rollbacks, undo and redo included, `Op::Placed` left out; while it reads the same, nothing changed, so a reader may keep what it worked out at that count (UML's findings source does). A state only looked at and taken back, by `Store::as_before` or a session's trial, has a count no other state is given, and leaves the one before it its own (`Document::{stamp, back_at}`) |
| `Reflect`, `Slabs` | what generated code implements; `Slabs::duplicate` is the copy `freeze` takes |
| `Op`, `Delta`, `Invalid`, `Problem`, `Value`, `Uuid` | the data; `Op::obj`, the object a change is to, none for `Op::Placed` |
| `schema::{Table, Column, Junction}` | the storage schema a metamodel's generated code describes, as data for the project crate |
| `name_key`, `same_name`, `first_twice` | when two names are one, whatever the case of any letter: the one rule the name index, the check of a model as it opens, a project's claims and every command that asks whether a name is taken ask. `pub fn name_key(name: &str) -> String` is what a name is told apart by; `pub fn same_name(a: &str, b: &str) -> bool`; `pub fn first_twice<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'a str>`: the first of names given together that an earlier one has already |
| `claims::{Claims, Claim, Key, Listed}` | what may exist once in a model, as data for the project crate, so that a merge of two branches keeps it: names by `NameKind`, an element told apart by a `Key` of several parts, an entry of the lists a mark marks; `claims::Rest`: what an element rests on, another whose name and owner say what it is or where it must be: its owner where it has one of certain names, or what a reference of a reference names |
| `rows::built_here` | feature `testing`: how many times rows were built on the calling thread, for tests of which thread builds them |
| `toy` | feature `testing`: a twenty-metaclass metamodel in the generated shape, for tests; `tests/toy.xmi` is the same metamodel as XMI, and the generator's fidelity test proves they agree |

**Engine.** `Store` implements `archforge_engine::Document`: `begin`, `end`, `apply`, `invert`,
`compose`, `is_empty` (ops that cancel are dropped, and values set and set back, of however many
objects, are nothing), `weight`.

**Measured** (release, M4 Max): a million objects in 190 MB; 10,000 random edits with undo, edit
p99 186 µs; undoing all 10,000 in 59 ms. Freezing an ER model of 19,002 objects takes 0.14 to 0.31 ms, against 5 ms to build its 38,003 rows.

**Tests.** `tests/mof.rs`: the universe's resolution and its refusals, every op and its inverse
back to the identical store, each refusal naming its cause and changing nothing, containment moves
and cycles, opposites both ways, subsets and derived unions, destroy with required and optional
referrers, indexes exact against a rebuild after random sequences with undo back to empty, and the
store as the engine's document (rollback on panic and on failure, batch, gesture, sweep), and the state before a recording's ops read and left as it was.
`tests/places.rs`: what each kind of change does to ranks and marks, the same step twice, undo and
redo to the identical store, one mark only ever for one content, one set of ranks for one order of a
list decided as a whole, and what a store without rules leaves alone; the unit tests of `places` hold
ranks between any two others. Rows with their order,
written and read back, are the app's to test (`saved_model`), with real notations.

**Known lacks.** A destroyed object keeps its slot until the store is dropped: the engine does not
yet tell the document when a history step is gone. `validate_all` over many
same-named siblings in one container is quadratic; `first_problem` is the linear check, and
`first_problem_by` the same with the notation's name kinds (`NameKind`), which `name_clash` asks of one
name.
A value set into a single-valued subset (such as
`InterfaceRealization::contract`) does not reach its stored superset, though it leaves the subset when it
leaves the superset. Redefinitions resolve the property table; a redefining property with a different type is not
checked further.

**Non-goals.** The generator, XMI, storage in Dolt, any real metamodel, OCL,
operations, profiles, package merge, user-defined metamodels (the `Reflect` trait leaves the door
open).
