//! The engine against a toy notation: a list of named items, and a view that selects one.
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;

use archforge_engine::testing::round_trip;
use archforge_engine::{
    CommandError, CommandSpec, Ctx, Document, EngineError, Facts, JournalEntry, Options, Params, Reason, Registry, Replace, Revision, Session,
    Snapshot, Snapshotted, View, always, cmd, expected_revision, expected_revision_if_given, history_start, seed_histories,
};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Default)]
struct Items(Vec<String>);

/// The toy records by copying: the engine's own change-recording document is the MOF store.
type Doc = Snapshotted<Items>;

impl Snapshot for Items {
    /// Panics on an item named `boom-weight`, to prove a notation's panic changes nothing.
    #[allow(clippy::panic)]
    fn weight(&self) -> usize {
        if self.0.iter().any(|s| s == "boom-weight") {
            panic!("weight");
        }
        self.0.iter().map(|s| s.len() + 24).sum::<usize>() + 24
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Selection(Option<usize>);

impl View<Items> for Selection {
    /// Panics on an item named `boom-view`, likewise.
    #[allow(clippy::panic)]
    fn retain_valid(&mut self, doc: &Items) {
        if doc.0.iter().any(|s| s == "boom-view") {
            panic!("view");
        }
        if self.0.is_some_and(|i| i >= doc.0.len()) {
            self.0 = None;
        }
    }
}

type S = Session<Doc, Selection>;
const NOTHING_TO_REMOVE: &str = "There is nothing to remove.";

fn has_items(f: &Facts<'_, Doc, Selection>) -> Result<(), &'static str> {
    if f.doc.0.is_empty() { Err(NOTHING_TO_REMOVE) } else { Ok(()) }
}

fn index(ctx: &Ctx<'_, Doc, Selection>, p: &Params, key: &str) -> Result<usize, CommandError> {
    let i = p.integer(key).unwrap_or(0);
    usize::try_from(i).ok().filter(|i| *i < ctx.doc.0.len()).ok_or_else(|| CommandError::about(key, format!("there is no item {i}")))
}

fn add(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    let name = p.str("name").unwrap_or_default().to_string();
    ctx.doc.0.push(name);
    let at = ctx.doc.0.len() - 1;
    *ctx.view = Selection(Some(at));
    Ok(json!({ "index": at }))
}

fn rename(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    let i = index(ctx, p, "index")?;
    ctx.doc.0[i] = p.str("name").unwrap_or_default().to_string();
    Ok(json!({ "index": i }))
}

fn remove(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    let i = index(ctx, p, "index")?;
    ctx.doc.0.remove(i);
    Ok(json!({ "removed": i }))
}

fn move_item(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    let from = index(ctx, p, "from")?;
    let to = index(ctx, p, "to")?;
    let item = ctx.doc.0.remove(from);
    ctx.doc.0.insert(to, item);
    Ok(json!({ "to": to }))
}

fn select(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    *ctx.view = Selection(Some(index(ctx, p, "index")?));
    Ok(Value::Null)
}

/// How many items there are; given an `expected_revision`, only on that revision.
fn count(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    expected_revision_if_given(ctx, p)?;
    Ok(json!(ctx.doc.0.len()))
}

fn fail(_: &mut Ctx<'_, Doc, Selection>, _: &Params) -> Result<Value, CommandError> {
    Err(CommandError::new("it always fails"))
}

#[allow(clippy::panic)]
fn explode(ctx: &mut Ctx<'_, Doc, Selection>, _: &Params) -> Result<Value, CommandError> {
    ctx.doc.0.push("half".into());
    panic!("boom")
}

fn sneak(ctx: &mut Ctx<'_, Doc, Selection>, _: &Params) -> Result<Value, CommandError> {
    ctx.doc.0.push("unseen".into());
    Ok(Value::Null)
}

/// Adds an item named after a fresh id from the counter, failing afterwards when asked to.
fn tag(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    let n = ctx.fresh().ok_or_else(|| CommandError::new("no ids left"))?;
    ctx.doc.0.push(format!("t{n}"));
    if p.bool("fail").unwrap_or(false) {
        return Err(CommandError::new("asked to fail"));
    }
    Ok(json!({ "id": format!("t{n}") }))
}

/// Takes an id and changes nothing: refused.
fn burn(ctx: &mut Ctx<'_, Doc, Selection>, _: &Params) -> Result<Value, CommandError> {
    ctx.fresh();
    Ok(Value::Null)
}

/// Renames an item to a fresh id's name when `text` is empty, else to `text`.
fn label(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    let i = index(ctx, p, "index")?;
    let text = p.str("text").unwrap_or_default();
    ctx.doc.0[i] = if text.is_empty() { format!("t{}", ctx.fresh().ok_or_else(|| CommandError::new("no ids left"))?) } else { text.to_string() };
    Ok(Value::Null)
}

/// Renames an item, only on the revision its caller read.
fn guarded(ctx: &mut Ctx<'_, Doc, Selection>, p: &Params) -> Result<Value, CommandError> {
    expected_revision(ctx, p)?;
    rename(ctx, p)
}

fn specs() -> Vec<CommandSpec<Doc, Selection>> {
    let mut s = archforge_engine::cmd::edit::specs();
    s.extend([
        cmd!("item.add", "Add item", &["Item"], Some("Ctrl+N"), "name: string = \"Item\"; the new item's name", always, add),
        cmd!("item.rename", "Rename item", &["Item"], None, "index: integer, 0..1000; which item\nname: string; its new name", has_items, rename),
        cmd!("item.remove", "Remove item", &["Item"], None, "index: integer = 0, 0..1000; which item", has_items, remove),
        cmd!(
            "item.move",
            "Move item",
            &["Item"],
            None,
            "from: integer, 0..1000; which item\nto: integer, 0..1000; where it goes",
            has_items,
            move_item
        ),
        cmd!(noundo "view.select", "Select", &["View"], None, "index: integer, 0..1000; which item", has_items, select),
        cmd!(query "item.count", "Count items", &["Item"], None, "expected_revision: object?; the history and revision read", always, count),
        cmd!("item.fail", "Fail", &["Item"], None, "", always, fail),
        cmd!("item.explode", "Explode", &["Item"], None, "", always, explode),
        cmd!(noundo "item.sneak", "Sneak", &["Item"], None, "", always, sneak),
        cmd!("item.tag", "Tag", &["Item"], None, "fail: bool = false; fail after taking an id", always, tag),
        cmd!("item.burn", "Burn", &["Item"], None, "", always, burn),
        cmd!(
            "item.label",
            "Label",
            &["Item"],
            None,
            "index: integer, 0..1000; which item\ntext: string; the name, a fresh id's when empty",
            has_items,
            label
        ),
        cmd!(
            "item.guarded",
            "Rename guarded",
            &["Item"],
            None,
            "index: integer, 0..1000; which item\nname: string; its new name\nexpected_revision: object?; the history and revision read",
            has_items,
            guarded
        ),
    ]);
    s
}

fn registry() -> Arc<Registry<Doc, Selection>> {
    Registry::new(specs()).unwrap()
}

fn session() -> S {
    Session::new(registry(), Doc::default(), 1, Options::default())
}

fn names(s: &S) -> Vec<&str> {
    s.doc().0.iter().map(String::as_str).collect()
}

/// The items now, owned, to compare with a delta's states.
fn items(s: &S) -> Vec<String> {
    s.doc().0.clone()
}

/// The items before and after each of a group's step deltas, in order.
fn steps_of(deltas: Option<Vec<Replace<Items>>>) -> Option<Vec<(Vec<String>, Vec<String>)>> {
    deltas.map(|ds| ds.into_iter().map(|d| (d.before.0, d.after.0)).collect())
}

/// Everything a refused call must leave as it was.
fn state(s: &S) -> (Doc, Selection, bool, bool, bool, usize) {
    (s.doc().clone(), s.view().clone(), s.can_undo(), s.can_redo(), s.is_dirty(), s.journal().count())
}

#[test]
fn the_registry_refuses_duplicate_and_malformed_ids_and_undocumented_parameters() {
    let reg = registry();
    let infos = reg.infos(&Facts { doc: &Doc::default(), view: &Selection::default(), can_undo: false, can_redo: false });
    assert!(infos.iter().all(|i| i.params.iter().all(|p| !p.meaning.is_empty())));
    let undo = infos.iter().find(|i| i.id == "edit.undo").unwrap();
    assert_eq!((undo.enabled, undo.disabled_reason), (false, Some(archforge_engine::cmd::edit::NOTHING_TO_UNDO)));
    let mut twice = specs();
    twice.push(cmd!("item.add", "Again", &["Item"], None, "", always, count));
    assert!(Registry::new(twice).is_err());
    assert!(Registry::new(vec![cmd!("add", "Add", &["Item"], None, "", always, count)]).is_err());
    assert!(Registry::new(vec![cmd!("item.x", "X", &["Item"], None, "n: integer", always, count)]).is_err(), "no meaning");
}

/// What a query is has one answer: neither journaled nor undoable and run by its own handler, so
/// undo and redo, which are neither too, are not queries; an unknown id has no answer.
#[test]
fn a_query_is_neither_journaled_nor_undoable_and_runs_its_own_handler() {
    let reg = registry();
    let queries: Vec<&str> = reg.ids().filter(|id| reg.is_query(id) == Some(true)).collect();
    assert_eq!(queries, vec!["item.count"]);
    for id in ["edit.undo", "edit.redo", "view.select", "item.sneak", "item.add"] {
        assert_eq!(reg.is_query(id), Some(false), "{id}");
    }
    assert_eq!(reg.is_query("item.nope"), None);
    // The session runs a query as one: it may run while nothing else may, and changes nothing.
    let mut s = session();
    s.execute("item.add", &json!({ "name": "a" })).unwrap();
    let before = state(&s);
    assert_eq!(s.execute("item.count", &json!({})).unwrap().value, json!(1));
    assert_eq!(state(&s), before);
}

#[test]
fn every_command_applies_undoes_and_redoes_to_the_identical_document() {
    let mut s = session();
    round_trip(&mut s, "item.add", &json!({ "name": "A" })).unwrap();
    round_trip(&mut s, "item.add", &json!({ "name": "B" })).unwrap();
    round_trip(&mut s, "item.rename", &json!({ "index": 0, "name": "A2" })).unwrap();
    round_trip(&mut s, "item.move", &json!({ "from": 0, "to": 1 })).unwrap();
    round_trip(&mut s, "item.remove", &json!({ "index": 1 })).unwrap();
    assert_eq!(names(&s), ["B"]);
}

#[test]
fn every_refusal_leaves_everything_untouched() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    let before = state(&s);
    let cases: Vec<(&str, Value)> = vec![
        ("item.nope", json!({})),
        ("item.add", json!([1])),
        ("item.add", json!({ "name": "x".repeat(2 * 1024 * 1024) })),
        ("item.add", json!({ "name": "A", "colour": 1 })),
        ("item.count", json!({ "coalesce": "k" })),
        ("item.rename", json!({ "name": "B" })),
        ("item.rename", json!({ "index": "0", "name": "B" })),
        ("item.rename", json!({ "index": 0.5, "name": "B" })),
        ("item.rename", json!({ "index": 5000, "name": "B" })),
        ("item.rename", json!({ "index": 0, "name": "x".repeat(70_000) })),
        ("item.rename", json!({ "index": 9, "name": "B" })),
        ("item.fail", json!({})),
        ("item.explode", json!({})),
        ("item.sneak", json!({})),
    ];
    for (id, params) in &cases {
        assert!(s.execute(id, params).is_err(), "{id} {params}");
        assert_eq!(state(&s), before, "{id} changed something");
    }
    let mut deep = json!(1);
    for _ in 0..40 {
        deep = json!([deep]);
    }
    assert!(matches!(s.execute("item.add", &json!({ "name": deep })), Err(EngineError::TooDeep { .. })));
    match s.execute("item.add", &json!({ "colour": 1 })) {
        Err(EngineError::UnknownKey { accepted, .. }) => assert_eq!(accepted, ["name", "coalesce"]),
        other => panic!("{other:?}"),
    }
    assert!(matches!(s.execute("item.explode", &json!({})), Err(EngineError::Internal { message, .. }) if message == "boom"));
    match s.execute("item.ad", &json!({})) {
        Err(EngineError::UnknownCommand { close, .. }) => assert!(close.contains(&"item.add".to_string())),
        other => panic!("{other:?}"),
    }
    let mut empty = session();
    assert!(matches!(empty.execute("item.remove", &json!({})), Err(EngineError::Disabled { reason: NOTHING_TO_REMOVE, .. })));
}

#[test]
fn the_view_is_never_undone_and_never_names_what_is_gone() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    s.execute("item.add", &json!({ "name": "B" })).unwrap();
    s.mark_saved().unwrap();
    s.execute("view.select", &json!({ "index": 0 })).unwrap();
    assert!(!s.is_dirty(), "a view-only change keeps the project clean");
    assert_eq!(s.undo_label(), Some("Add item"), "selecting made no step");
    s.undo().unwrap();
    assert_eq!(*s.view(), Selection(Some(0)), "undo leaves the selection");
    // Adding selects the new item; undoing the add drops that selection.
    s.execute("item.add", &json!({ "name": "C" })).unwrap();
    assert_eq!(*s.view(), Selection(Some(1)));
    s.undo().unwrap();
    assert_eq!(*s.view(), Selection(None));
}

#[test]
fn unsaved_changes_follow_save_undo_and_redo() {
    let mut s = session();
    assert!(!s.is_dirty());
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    assert!(s.is_dirty());
    s.mark_saved().unwrap();
    assert!(!s.is_dirty());
    s.execute("item.add", &json!({ "name": "B" })).unwrap();
    assert!(s.is_dirty());
    s.undo().unwrap();
    assert!(!s.is_dirty(), "undo back to the saved state is clean");
    s.undo().unwrap();
    assert!(s.is_dirty(), "undo past it is not");
    s.redo().unwrap();
    assert!(!s.is_dirty(), "redo back to the saved state is clean");
    // The same document reached by new edits has a new state, so it is unsaved.
    s.execute("item.add", &json!({ "name": "B" })).unwrap();
    s.execute("item.remove", &json!({ "index": 1 })).unwrap();
    assert_eq!(names(&s), ["A"]);
    assert!(s.is_dirty());
}

#[test]
fn coalescing_merges_only_into_the_step_the_previous_call_made() {
    let mut s = session();
    for name in ["A", "B", "C"] {
        s.execute("item.add", &json!({ "name": name })).unwrap();
    }
    let steps_before = 3;
    s.execute("item.move", &json!({ "from": 0, "to": 1, "coalesce": "drag" })).unwrap();
    s.execute("item.move", &json!({ "from": 1, "to": 2, "coalesce": "drag" })).unwrap();
    let mut undos = 0;
    while s.can_undo() {
        s.undo().unwrap();
        undos += 1;
    }
    assert_eq!(undos, steps_before + 1, "two moves with one key are one step");
    while s.can_redo() {
        s.redo().unwrap();
    }
    // A different key, or an undo in between, breaks the chain.
    s.execute("item.move", &json!({ "from": 0, "to": 1, "coalesce": "a" })).unwrap();
    s.execute("item.move", &json!({ "from": 0, "to": 1, "coalesce": "b" })).unwrap();
    s.undo().unwrap();
    s.execute("item.move", &json!({ "from": 0, "to": 1, "coalesce": "a" })).unwrap();
    assert_eq!(s.undo_label(), Some("Move item"));
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(names(&s), ["B", "C", "A"], "the first 'a' move was not merged into");
    // A merge back to the saved start removes the step and is clean.
    s.mark_saved().unwrap();
    s.execute("item.move", &json!({ "from": 0, "to": 1, "coalesce": "back" })).unwrap();
    s.execute("item.move", &json!({ "from": 1, "to": 0, "coalesce": "back" })).unwrap();
    assert!(!s.is_dirty());
    assert_eq!(names(&s), ["B", "C", "A"]);
    // Going on after that is a step of its own: undone, only the gesture is taken back.
    s.execute("item.move", &json!({ "from": 0, "to": 2, "coalesce": "back" })).unwrap();
    s.execute("item.move", &json!({ "from": 1, "to": 0, "coalesce": "back" })).unwrap();
    s.undo().unwrap();
    assert!(!s.is_dirty(), "the step before the gesture stayed its own");
    assert_eq!(names(&s), ["B", "C", "A"]);
    // A save in between breaks the chain too.
    s.execute("item.move", &json!({ "from": 0, "to": 1, "coalesce": "s" })).unwrap();
    s.mark_saved().unwrap();
    s.execute("item.move", &json!({ "from": 0, "to": 1, "coalesce": "s" })).unwrap();
    s.undo().unwrap();
    assert!(!s.is_dirty(), "the step after the save stayed its own");
}

#[test]
fn a_step_made_for_an_origin_carries_it_through_undo_and_redo_and_never_merges_across_origins() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    assert_eq!((s.undo_label(), s.undo_origin()), (Some("Add item"), None), "the user's own step has no origin");
    s.execute_from("item.add", &json!({ "name": "B" }), Some("Chat 1")).unwrap();
    assert_eq!((s.undo_label(), s.undo_origin()), (Some("Chat 1: Add item"), Some("Chat 1")));
    s.batch_from("Add two", Some("Chat 1"), |b| {
        b.execute("item.add", &json!({ "name": "C" }))?;
        b.execute("item.add", &json!({ "name": "D" }))?;
        Ok(())
    })
    .unwrap();
    assert_eq!((s.undo_label(), s.undo_origin()), (Some("Chat 1: Add two"), Some("Chat 1")));
    // Undo and redo keep the origin with its step.
    s.undo().unwrap();
    assert_eq!((s.redo_label(), s.redo_origin()), (Some("Chat 1: Add two"), Some("Chat 1")));
    assert_eq!(s.undo_origin(), Some("Chat 1"));
    s.redo().unwrap();
    assert_eq!(s.undo_label(), Some("Chat 1: Add two"));
    // A gesture's coalescing key never joins steps of two origins: the user's drag after the chat's
    // is a step of its own, and so is another chat's.
    s.execute_from("item.move", &json!({ "from": 0, "to": 1, "coalesce": "drag" }), Some("Chat 1")).unwrap();
    s.execute("item.move", &json!({ "from": 1, "to": 2, "coalesce": "drag" })).unwrap();
    assert_eq!((s.undo_label(), s.undo_origin()), (Some("Move item"), None));
    s.execute_from("item.move", &json!({ "from": 2, "to": 3, "coalesce": "drag" }), Some("Chat 2")).unwrap();
    assert_eq!(s.undo_origin(), Some("Chat 2"));
    s.undo().unwrap();
    assert_eq!(s.undo_origin(), None, "the user's move stayed its own step");
    s.undo().unwrap();
    assert_eq!(s.undo_label(), Some("Chat 1: Move item"), "and the chat's too");
    // The same origin and key still merge, as the user's own do.
    s.execute_from("item.move", &json!({ "from": 0, "to": 1, "coalesce": "g" }), Some("Chat 1")).unwrap();
    s.execute_from("item.move", &json!({ "from": 1, "to": 2, "coalesce": "g" }), Some("Chat 1")).unwrap();
    s.undo().unwrap();
    assert_eq!(s.undo_label(), Some("Chat 1: Move item"), "two moves of one origin and key were one step");
    // The batch label's cap is the label's own, the origin aside.
    let long = "x".repeat(256);
    assert!(s.batch_from(&long, Some("Chat 1"), |b| b.execute("item.add", &json!({ "name": "E" })).map(|_| ())).is_ok());
    assert!(s.batch_from(&format!("{long}x"), Some("Chat 1"), |b| b.execute("item.add", &json!({ "name": "F" })).map(|_| ())).is_err());
}

/// An origin's group is one undo step of its changes, ended by anyone else's change, and capped.
#[test]
fn a_group_makes_one_step_of_its_origins_changes_and_never_takes_anyone_elses() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "Mine" })).unwrap();
    assert!(s.end_group("Chat 1").is_none(), "no group, nothing to end");
    s.begin_group("Chat 1", "Turn 1").unwrap();
    assert!(s.grouping("Chat 1") && !s.grouping("Chat 2"));
    let before = s.revision();
    s.execute_from("item.add", &json!({ "name": "A" }), Some("Chat 1")).unwrap();
    s.execute_from("item.rename", &json!({ "index": 1, "name": "A2" }), Some("Chat 1")).unwrap();
    s.batch_from("Add two", Some("Chat 1"), |b| {
        b.execute("item.add", &json!({ "name": "B" }))?;
        b.execute("item.add", &json!({ "name": "C" }))?;
        Ok(())
    })
    .unwrap();
    // A query of the origin changes nothing and joins nothing.
    s.execute_from("item.count", &json!({}), Some("Chat 1")).unwrap();
    assert_eq!((s.undo_label(), s.undo_origin()), (Some("Chat 1: Turn 1"), Some("Chat 1")));
    assert_eq!(s.undo_revision(), Some(before), "one step, from the state before the group's first change");
    let after = s.revision();
    let end = s.end_group("Chat 1").unwrap();
    assert_eq!((end.before, end.after, end.steps, end.changes), (before, after, 1, 4));
    assert_eq!(
        steps_of(end.deltas),
        Some(vec![(vec!["Mine".to_string()], vec!["Mine".to_string(), "A2".into(), "B".into(), "C".into()])]),
        "the whole of what it changed, as its one step"
    );
    // One undo takes the group back, and only the group: the user's own item stays.
    s.undo().unwrap();
    assert_eq!(names(&s), ["Mine"]);
    s.redo().unwrap();
    assert_eq!(names(&s), ["Mine", "A2", "B", "C"]);
    // Once ended, the origin's changes are steps of their own again.
    s.execute_from("item.add", &json!({ "name": "D" }), Some("Chat 1")).unwrap();
    assert_eq!(s.undo_label(), Some("Chat 1: Add item"));

    // Anyone else's change in between ends the group's step there; the group's next change starts
    // another, so undoing it never takes the change in between.
    s.begin_group("Chat 1", "Turn 2").unwrap();
    let before = s.revision();
    let start = items(&s);
    s.execute_from("item.add", &json!({ "name": "E" }), Some("Chat 1")).unwrap();
    let first = items(&s);
    s.execute("item.add", &json!({ "name": "Yours" })).unwrap();
    s.execute_from("item.add", &json!({ "name": "F" }), Some("Chat 2")).unwrap();
    let between = items(&s);
    s.execute_from("item.add", &json!({ "name": "G" }), Some("Chat 1")).unwrap();
    let end = s.end_group("Chat 1").unwrap();
    assert_eq!((end.before, end.steps, end.changes), (before, 2, 2));
    // Each step's own delta, never put together across the person's and Chat 2's changes between.
    assert_eq!(steps_of(end.deltas), Some(vec![(start, first), (between, items(&s))]), "neither Yours nor F is the group's");
    assert_ne!(s.undo_revision(), Some(end.before), "its last step does not start where the group did");
    s.undo().unwrap();
    assert_eq!(s.undo_origin(), Some("Chat 2"), "Chat 2's step stayed its own");
    s.undo().unwrap();
    assert_eq!(s.undo_label(), Some("Add item"), "and the user's too");

    // Undone and changed again: the undone step is gone from the group as from the history, and what
    // the group gives is its one step still applied, from the state it started at.
    s.begin_group("Chat 3", "Turn 1").unwrap();
    s.execute_from("item.add", &json!({ "name": "H" }), Some("Chat 3")).unwrap();
    s.undo().unwrap();
    let before = s.revision();
    let start = items(&s);
    s.execute_from("item.add", &json!({ "name": "I" }), Some("Chat 3")).unwrap();
    let end = s.end_group("Chat 3").unwrap();
    assert_eq!((end.before, end.after, end.steps, end.changes), (before, s.revision(), 1, 1), "the undone change is not counted");
    assert_eq!(s.undo_revision(), Some(end.before), "one undo takes the group back");
    assert_eq!(steps_of(end.deltas), Some(vec![(start, items(&s))]), "H is in neither state");
    // Undone and redone before the next change: still applied, and joined by what follows.
    s.begin_group("Chat 9", "Turn 1").unwrap();
    let before = s.revision();
    s.execute_from("item.add", &json!({ "name": "M" }), Some("Chat 9")).unwrap();
    s.undo().unwrap();
    s.redo().unwrap();
    s.execute_from("item.add", &json!({ "name": "N" }), Some("Chat 9")).unwrap();
    let end = s.end_group("Chat 9").unwrap();
    assert_eq!((end.before, end.steps, end.changes), (before, 1, 2));
    // A group that changed nothing ends with nothing; a bad group is refused.
    s.begin_group("Chat 4", "Turn 1").unwrap();
    assert!(s.end_group("Chat 4").is_none());
    // A step that cancels out mid-group no longer counts: what follows is still one step.
    s.begin_group("Chat 7", "Turn 1").unwrap();
    let before = s.revision();
    s.execute_from("item.add", &json!({ "name": "K" }), Some("Chat 7")).unwrap();
    let last = s.doc().0.len() - 1;
    s.execute_from("item.remove", &json!({ "index": last }), Some("Chat 7")).unwrap();
    s.execute_from("item.add", &json!({ "name": "L" }), Some("Chat 7")).unwrap();
    assert_eq!(s.undo_revision(), Some(before));
    let end = s.end_group("Chat 7").unwrap();
    assert_eq!((end.before, end.steps), (before, 1));
    s.undo().unwrap();
    // Changes that cancel out leave nothing to undo, and no group.
    s.begin_group("Chat 6", "Turn 1").unwrap();
    s.execute_from("item.add", &json!({ "name": "J" }), Some("Chat 6")).unwrap();
    let last = s.doc().0.len() - 1;
    s.execute_from("item.remove", &json!({ "index": last }), Some("Chat 6")).unwrap();
    assert!(s.end_group("Chat 6").is_none());
    assert!(s.begin_group("", "Turn 1").is_err());
    assert!(s.begin_group("Chat 5", &"x".repeat(257)).is_err());
    for n in 0..archforge_engine::MAX_GROUPS {
        s.begin_group(&format!("G{n}"), "Turn 1").unwrap();
    }
    assert!(s.begin_group("one more", "Turn 1").is_err(), "the open groups are capped");
    assert!(s.begin_group("G0", "Turn 2").is_ok(), "an origin's group opened again replaces its own");
}

/// Undo and redo know a group's own steps: the step on top, or the step to redo, is the running
/// group's only when the group made it, never when an earlier group of the same origin, another
/// origin or the person did.
#[test]
fn undo_and_redo_tell_the_running_groups_steps_from_an_earlier_groups() {
    let mut s = session();
    s.begin_group("Chat 1", "Turn 1").unwrap();
    s.execute_from("item.add", &json!({ "name": "A" }), Some("Chat 1")).unwrap();
    assert!(s.undo_in_group("Chat 1") && !s.redo_in_group("Chat 1"));
    s.end_group("Chat 1").unwrap();
    assert!(!s.undo_in_group("Chat 1"), "no group open");
    // The next turn: the earlier turn's step on top carries the same origin, but is not this turn's.
    s.begin_group("Chat 1", "Turn 2").unwrap();
    assert_eq!(s.undo_origin(), Some("Chat 1"));
    assert!(!s.undo_in_group("Chat 1"), "an earlier turn's step");
    s.execute_from("item.add", &json!({ "name": "B" }), Some("Chat 1")).unwrap();
    assert!(s.undo_in_group("Chat 1"), "the turn's own step");
    assert!(!s.undo_in_group("Chat 2"), "never another origin's");
    s.undo().unwrap();
    assert!(s.redo_in_group("Chat 1"), "its own step undone");
    assert!(!s.undo_in_group("Chat 1"), "under it, the earlier turn's step again");
    s.redo().unwrap();
    assert!(s.undo_in_group("Chat 1") && !s.redo_in_group("Chat 1"));
    // The person's step on top, and then undone: neither is the turn's.
    s.execute("item.add", &json!({ "name": "Yours" })).unwrap();
    assert!(!s.undo_in_group("Chat 1"));
    s.undo().unwrap();
    assert!(!s.redo_in_group("Chat 1") && s.undo_in_group("Chat 1"));
    s.end_group("Chat 1").unwrap();
    // An earlier turn's step undone by the person: the next turn may not redo it.
    s.undo().unwrap();
    s.begin_group("Chat 1", "Turn 3").unwrap();
    assert_eq!(s.redo_origin(), Some("Chat 1"));
    assert!(!s.redo_in_group("Chat 1"), "an earlier turn's step to redo");
}

/// A group keeps what it changed on every path the history takes: a merge or a step of its own
/// that clears the whole history, a step undone and then cleared from redo by someone else's
/// change, undo and redo just before the group ends, a step cancelled out after someone else's
/// change, and the oldest steps dropped by the caps. A step cancelled out or cleared from redo is
/// gone from the group, its weight included; with another chat's or the person's change between,
/// each step's own delta is given, nothing of theirs.
#[test]
fn a_group_keeps_its_changes_on_every_path_the_history_takes() {
    // A merge heavier than the whole cap clears the history; the change it merged stays the group's.
    let options = Options { max_weight: 1_000, ..Options::default() };
    let mut s = Session::new(registry(), Doc::default(), 1, options);
    s.begin_group("Chat 1", "Turn 1").unwrap();
    let before = s.revision();
    s.execute_from("item.add", &json!({ "name": "a" }), Some("Chat 1")).unwrap();
    assert!(s.can_undo(), "the first change fits the cap");
    let out = s.execute_from("item.add", &json!({ "name": "x".repeat(2_000) }), Some("Chat 1")).unwrap();
    assert!(out.history_cleared && !s.can_undo());
    let end = s.end_group("Chat 1").unwrap();
    assert_eq!((end.before, end.after, end.steps, end.changes), (before, s.revision(), 1, 2), "both changes, up to the state now");
    assert!(end.deltas.is_none(), "what it changed outgrew the cap");

    // A step of its own heavier than the cap clears the history too: still the group's, and the
    // next change is a step after it.
    let mut s = Session::new(registry(), Doc::default(), 1, options);
    s.begin_group("Chat 2", "Turn 1").unwrap();
    let before = s.revision();
    let out = s.execute_from("item.add", &json!({ "name": "x".repeat(2_000) }), Some("Chat 2")).unwrap();
    assert!(out.history_cleared);
    s.execute_from("item.add", &json!({ "name": "b" }), Some("Chat 2")).unwrap();
    let end = s.end_group("Chat 2").unwrap();
    assert_eq!((end.before, end.after, end.steps, end.changes), (before, s.revision(), 2, 2));

    // Undone, then cleared from redo by someone else's change: nothing of the group is left.
    let mut s = session();
    s.begin_group("Chat 3", "Turn 1").unwrap();
    s.execute_from("item.add", &json!({ "name": "c" }), Some("Chat 3")).unwrap();
    s.undo().unwrap();
    s.execute("item.add", &json!({ "name": "Yours" })).unwrap();
    assert!(!s.can_redo());
    assert!(s.end_group("Chat 3").is_none(), "the step cleared from redo is gone from the group");
    // Undone just before the group ends: not applied, so nothing; redone: applied again.
    s.begin_group("Chat 4", "Turn 1").unwrap();
    s.execute_from("item.add", &json!({ "name": "d" }), Some("Chat 4")).unwrap();
    s.undo().unwrap();
    assert!(s.end_group("Chat 4").is_none(), "an undone step is not the group's change");
    s.begin_group("Chat 5", "Turn 1").unwrap();
    let before = s.revision();
    s.execute_from("item.add", &json!({ "name": "e" }), Some("Chat 5")).unwrap();
    s.undo().unwrap();
    s.redo().unwrap();
    let end = s.end_group("Chat 5").unwrap();
    assert_eq!((end.before, end.after, end.steps, end.changes), (before, s.revision(), 1, 1));

    // Cancelled out after someone else's change: only that step goes, the one before stays.
    s.begin_group("Chat 6", "Turn 1").unwrap();
    let before = s.revision();
    let start = items(&s);
    s.execute_from("item.add", &json!({ "name": "f" }), Some("Chat 6")).unwrap();
    let first = s.revision();
    let made = items(&s);
    s.execute("item.add", &json!({ "name": "Mine" })).unwrap();
    s.execute_from("item.add", &json!({ "name": "g" }), Some("Chat 6")).unwrap();
    let last = s.doc().0.len() - 1;
    s.execute_from("item.remove", &json!({ "index": last }), Some("Chat 6")).unwrap();
    let end = s.end_group("Chat 6").unwrap();
    assert_eq!((end.before, end.after, end.steps, end.changes), (before, first, 1, 1));
    assert_eq!(steps_of(end.deltas), Some(vec![(start, made)]));
    // A step cancelled out leaves nothing in the group, its weight included: what follows is
    // still known.
    let mut s = Session::new(registry(), Doc::default(), 1, Options { max_weight: 1_000, ..Options::default() });
    s.execute("item.add", &json!({ "name": "p".repeat(250) })).unwrap();
    s.begin_group("Chat 8", "Turn 1").unwrap();
    s.execute_from("item.add", &json!({ "name": "j" }), Some("Chat 8")).unwrap();
    s.execute_from("item.remove", &json!({ "index": 1 }), Some("Chat 8")).unwrap();
    let start = items(&s);
    s.execute_from("item.add", &json!({ "name": "k" }), Some("Chat 8")).unwrap();
    let end = s.end_group("Chat 8").unwrap();
    assert_eq!((end.steps, end.changes), (1, 1));
    assert_eq!(steps_of(end.deltas), Some(vec![(start, items(&s))]), "the step cancelled out weighs nothing in the group");
    // Likewise a step undone and cleared from redo: gone from the group, its weight included.
    s.begin_group("Chat 9", "Turn 1").unwrap();
    s.execute_from("item.add", &json!({ "name": "l" }), Some("Chat 9")).unwrap();
    s.undo().unwrap();
    s.execute("item.add", &json!({ "name": "u" })).unwrap();
    let start = items(&s);
    s.execute_from("item.add", &json!({ "name": "m" }), Some("Chat 9")).unwrap();
    let end = s.end_group("Chat 9").unwrap();
    assert_eq!((end.steps, end.changes), (1, 1));
    assert_eq!(steps_of(end.deltas), Some(vec![(start, items(&s))]), "the step cleared from redo weighs nothing in the group");

    // Another chat's change between two of the group's, and then the person's: each step's own
    // delta, nothing of theirs.
    let mut s = session();
    s.begin_group("Chat 10", "Turn 1").unwrap();
    let a = items(&s);
    s.execute_from("item.add", &json!({ "name": "n" }), Some("Chat 10")).unwrap();
    let b = items(&s);
    s.execute_from("item.add", &json!({ "name": "Theirs" }), Some("Chat 11")).unwrap();
    let c = items(&s);
    s.execute_from("item.add", &json!({ "name": "o" }), Some("Chat 10")).unwrap();
    let d = items(&s);
    s.execute("item.add", &json!({ "name": "Yours" })).unwrap();
    let e = items(&s);
    s.execute_from("item.add", &json!({ "name": "q" }), Some("Chat 10")).unwrap();
    let end = s.end_group("Chat 10").unwrap();
    assert_eq!((end.steps, end.changes), (3, 3));
    assert_eq!(steps_of(end.deltas), Some(vec![(a, b), (c, d), (e, items(&s))]));

    // The caps drop the group's oldest steps from the history, never from the group: the
    // document still holds them.
    let options = Options { max_steps: 1, ..Options::default() };
    let mut s = Session::new(registry(), Doc::default(), 1, options);
    s.begin_group("Chat 7", "Turn 1").unwrap();
    let before = s.revision();
    s.execute_from("item.add", &json!({ "name": "h" }), Some("Chat 7")).unwrap();
    s.execute("item.add", &json!({ "name": "Yours" })).unwrap();
    s.execute_from("item.add", &json!({ "name": "i" }), Some("Chat 7")).unwrap();
    assert_eq!(s.undo_origin(), Some("Chat 7"));
    let end = s.end_group("Chat 7").unwrap();
    assert_eq!((end.before, end.after, end.steps, end.changes), (before, s.revision(), 2, 2));
}

#[test]
fn a_batch_is_one_step_and_one_entry_or_nothing() {
    let mut s = session();
    s.batch("Add two", |b| {
        b.execute("item.add", &json!({ "name": "A" }))?;
        b.execute("item.rename", &json!({ "index": 0, "name": "A2", "coalesce": "x" }))?;
        b.execute("item.add", &json!({ "name": "B" }))?;
        b.execute("item.count", &json!({}))?;
        Ok(())
    })
    .unwrap();
    assert_eq!(names(&s), ["A2", "B"]);
    assert_eq!(s.undo_label(), Some("Add two"));
    let entry = s.journal().last().cloned().unwrap();
    match &entry {
        JournalEntry::Batch { commands, .. } => {
            assert_eq!(commands.len(), 3, "the query is not journaled");
            assert!(commands.iter().all(|(_, p)| p.get("coalesce").is_none()));
        }
        other => panic!("{other:?}"),
    }
    let before = state(&s);
    assert!(
        s.batch("Fails", |b| {
            b.execute("item.add", &json!({ "name": "X" }))?;
            b.execute("item.fail", &json!({}))?;
            Ok(())
        })
        .is_err()
    );
    assert!(
        s.batch("Panics", |b| {
            b.execute("item.add", &json!({ "name": "X" }))?;
            b.execute("item.explode", &json!({}))?;
            Ok(())
        })
        .is_err()
    );
    assert!(matches!(
        s.batch("Undo inside", |b| {
            b.execute("edit.undo", &json!({}))?;
            Ok(())
        }),
        Err(EngineError::NotInBatch { .. })
    ));
    assert!(
        s.batch("Sneaks", |b| {
            b.execute("item.sneak", &json!({}))?;
            Ok(())
        })
        .is_err()
    );
    assert_eq!(state(&s), before);
    // The entry replays to the same document on a fresh session.
    let mut fresh = session();
    fresh.replay(&entry).unwrap();
    assert_eq!(fresh.doc(), s.doc());
    s.undo().unwrap();
    assert!(names(&s).is_empty(), "one undo takes the whole batch back");
}

#[test]
fn a_gesture_previews_freely_and_commits_one_step() {
    let mut s = session();
    for name in ["A", "B", "C"] {
        s.execute("item.add", &json!({ "name": name })).unwrap();
    }
    let start = s.doc().clone();
    assert!(matches!(s.preview(&json!({})), Err(EngineError::NoInteraction)));
    s.begin_interaction("item.move").unwrap();
    assert!(matches!(s.begin_interaction("item.move"), Err(EngineError::InteractionRunning)));
    s.preview(&json!({ "from": 0, "to": 1 })).unwrap();
    s.preview(&json!({ "from": 0, "to": 2 })).unwrap();
    assert_eq!(names(&s), ["B", "C", "A"], "a preview runs on the state before the gesture");
    assert_eq!(s.execute("item.count", &json!({})).unwrap().value, json!(3), "a query runs meanwhile");
    for refused in [
        s.execute("item.add", &json!({})).err(),
        s.execute("view.select", &json!({ "index": 0 })).err(),
        s.undo().err(),
        s.redo().err(),
        s.mark_saved().err(),
    ] {
        assert!(matches!(refused, Some(EngineError::InteractionRunning)), "{refused:?}");
    }
    assert!(s.batch("x", |_| Ok(())).is_err());
    // A failing or panicking preview shows the state before the gesture.
    assert!(s.preview(&json!({ "from": 9, "to": 0 })).is_err());
    assert_eq!(*s.doc(), start);
    s.preview(&json!({ "from": 0, "to": 2 })).unwrap();
    s.commit().unwrap();
    assert_eq!(names(&s), ["B", "C", "A"]);
    s.undo().unwrap();
    assert_eq!(*s.doc(), start, "the whole gesture was one step");
    // An unchanged gesture records nothing; a cancelled one restores the start.
    let steps = s.can_redo();
    s.begin_interaction("item.move").unwrap();
    s.preview(&json!({ "from": 0, "to": 0 })).unwrap();
    s.commit().unwrap();
    assert_eq!(s.can_redo(), steps, "nothing was recorded, the redo stays");
    s.begin_interaction("item.move").unwrap();
    s.preview(&json!({ "from": 0, "to": 2 })).unwrap();
    s.cancel().unwrap();
    assert_eq!(*s.doc(), start);
    assert!(matches!(s.commit(), Err(EngineError::NoInteraction)));
}

#[test]
fn the_caps_drop_the_oldest_and_a_step_too_heavy_clears_the_history() {
    let options = Options { max_steps: 3, max_weight: 10_000, max_journal: 4, max_journal_bytes: 1_000_000 };
    let mut s = Session::new(registry(), Doc::default(), 1, options);
    for i in 0..6 {
        s.execute("item.add", &json!({ "name": format!("{i}") })).unwrap();
    }
    let mut undos = 0;
    while s.can_undo() {
        s.undo().unwrap();
        undos += 1;
    }
    assert_eq!(undos, 3);
    assert_eq!(s.journal().count(), 4);
    assert!(s.dropped().steps >= 3 && s.dropped().journal >= 2);
    while s.can_redo() {
        s.redo().unwrap();
    }
    let out = s.execute("item.add", &json!({ "name": "x".repeat(20_000) })).unwrap();
    assert!(out.history_cleared, "a step whose delta is over the whole cap clears the history");
    assert!(!s.can_undo() && !s.can_redo());
    let out = s.execute("item.add", &json!({ "name": "y" })).unwrap();
    assert!(out.history_cleared, "every later delta carries the heavy state too");
    // The journal's byte cap.
    let options = Options { max_journal_bytes: 300, ..Options::default() };
    let mut s = Session::new(registry(), Doc::default(), 1, options);
    for _ in 0..5 {
        s.execute("item.add", &json!({ "name": "z".repeat(100) })).unwrap();
    }
    assert!(s.journal().count() < 5 && s.dropped().journal > 0);
}

#[test]
fn a_panic_in_the_notations_own_code_changes_nothing_even_in_undo() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    let before = state(&s);
    assert!(matches!(s.execute("item.add", &json!({ "name": "boom-view" })), Err(EngineError::Internal { message, .. }) if message == "view"));
    assert_eq!(state(&s), before);
    // A step whose delta cannot be weighed is rolled back whole.
    assert!(matches!(s.execute("item.add", &json!({ "name": "boom-weight" })), Err(EngineError::Internal { message, .. }) if message == "weight"));
    assert_eq!(state(&s), before);
    s.undo().unwrap();
    assert!(names(&s).is_empty(), "undo works on stored weights and never weighs again");
}

#[test]
fn the_sweep_reports_a_contained_panic() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    let found = archforge_engine::testing::sweep(&mut s, &["0", "1", "t1"]).unwrap_err();
    assert!(found.starts_with("item.explode") && found.contains("panicked"), "{found}");
}

#[test]
fn the_id_counter_is_never_undone_and_a_replay_makes_the_same_ids() {
    let mut s = session();
    let first = s.execute("item.tag", &json!({})).unwrap().value;
    s.undo().unwrap();
    let second = s.execute("item.tag", &json!({})).unwrap().value;
    assert_ne!(first, second, "an id freed by undo is not given again");
    let counter = s.counter();
    assert!(s.execute("item.tag", &json!({ "fail": true })).is_err());
    assert_eq!(s.counter(), counter, "a failed call leaves the counter");
    s.batch("Tags", |b| {
        b.execute("item.tag", &json!({}))?;
        b.execute("item.tag", &json!({}))?;
        Ok(())
    })
    .unwrap();
    let entries: Vec<JournalEntry> = s.journal().cloned().collect();
    let mut fresh = session();
    for e in &entries {
        fresh.replay(e).unwrap();
    }
    assert_eq!(fresh.doc(), s.doc(), "the same ids, from the same start counter");
    assert_eq!(fresh.counter(), s.counter());
}

#[test]
fn the_counter_moves_only_with_a_change_that_is_kept() {
    let mut s = session();
    let c0 = s.counter();
    assert!(matches!(s.execute("item.burn", &json!({})), Err(EngineError::Failed { .. })), "an id taken for nothing is refused");
    assert_eq!(s.counter(), c0);
    // A batch keeps its counter only whole.
    assert!(
        s.batch("half", |b| {
            b.execute("item.tag", &json!({}))?;
            b.execute("item.fail", &json!({}))?;
            Ok(())
        })
        .is_err()
    );
    assert_eq!(s.counter(), c0);
    // Every preview starts from the gesture's counter; commit keeps the last one's, cancel restores.
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    let c1 = s.counter();
    s.begin_interaction("item.label").unwrap();
    s.preview(&json!({ "index": 0, "text": "" })).unwrap();
    s.preview(&json!({ "index": 0, "text": "" })).unwrap();
    assert_eq!((names(&s), s.counter()), (vec![format!("t{c1}").as_str()], c1 + 1));
    s.cancel().unwrap();
    assert_eq!((names(&s), s.counter()), (vec!["A"], c1));
    s.begin_interaction("item.label").unwrap();
    s.preview(&json!({ "index": 0, "text": "A" })).unwrap();
    s.commit().unwrap();
    assert_eq!(s.counter(), c1, "a gesture that changed nothing restores the counter");
    s.begin_interaction("item.label").unwrap();
    s.preview(&json!({ "index": 0, "text": "" })).unwrap();
    s.commit().unwrap();
    assert_eq!(s.counter(), c1 + 1);
    // A coalesced chain that merges back to its start keeps the advanced counter.
    s.mark_saved().unwrap();
    let before = s.counter();
    s.execute("item.label", &json!({ "index": 0, "text": "", "coalesce": "k" })).unwrap();
    s.execute("item.label", &json!({ "index": 0, "text": format!("t{c1}"), "coalesce": "k" })).unwrap();
    assert!(!s.is_dirty());
    assert_eq!(s.counter(), before + 1, "the id taken is not handed out again");
}

#[test]
fn a_session_opened_over_unsaved_changes_stays_unsaved_until_a_save() {
    let mut s = session();
    s.mark_unsaved();
    assert!(s.is_dirty());
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    s.undo().unwrap();
    assert!(s.is_dirty(), "undo back to the opened state is still unsaved");
    s.mark_saved().unwrap();
    assert!(!s.is_dirty());
}

#[test]
fn a_counter_only_call_is_refused_inside_a_batch_too() {
    let mut s = session();
    let c = s.counter();
    assert!(
        s.batch("burns", |b| {
            b.execute("item.tag", &json!({}))?;
            b.execute("item.burn", &json!({}))?;
            Ok(())
        })
        .is_err()
    );
    assert_eq!(s.counter(), c);
}

#[test]
fn a_trimmed_journal_says_where_its_counter_starts() {
    let options = Options { max_journal: 2, ..Options::default() };
    let mut s = Session::new(registry(), Doc::default(), 1, options);
    for _ in 0..4 {
        s.execute("item.tag", &json!({})).unwrap();
    }
    assert_eq!(s.journal().count(), 2);
    assert_eq!(s.journal_start_counter(), 3, "the two kept entries took ids 3 and 4");
}

#[test]
fn a_call_that_changes_nothing_keeps_a_gesture_one_step() {
    let mut s = session();
    for name in ["A", "B", "C"] {
        s.execute("item.add", &json!({ "name": name })).unwrap();
    }
    s.mark_saved().unwrap();
    s.execute("item.move", &json!({ "from": 0, "to": 1, "coalesce": "k" })).unwrap();
    s.execute("item.move", &json!({ "from": 1, "to": 1, "coalesce": "k" })).unwrap();
    s.execute("item.move", &json!({ "from": 1, "to": 2, "coalesce": "k" })).unwrap();
    s.undo().unwrap();
    assert!(!s.is_dirty(), "the three moves were one step");
}

#[test]
fn undo_and_redo_run_as_commands_and_say_why_when_there_is_nothing() {
    let mut s = session();
    assert!(matches!(s.execute("edit.undo", &json!({})), Err(EngineError::Disabled { reason: archforge_engine::cmd::edit::NOTHING_TO_UNDO, .. })));
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(names(&s).is_empty());
    s.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(names(&s), ["A"]);
    assert!(matches!(s.execute("edit.redo", &json!({})), Err(EngineError::Disabled { .. })));
    // Undo called directly, as a shortcut would, is journaled as the command is.
    let n = s.journal().count();
    s.undo().unwrap();
    assert_eq!(s.journal().count(), n + 1);
    s.redo().unwrap();
    // A journal that was never trimmed replays to the same document.
    let entries: Vec<JournalEntry> = s.journal().cloned().collect();
    let mut fresh = session();
    for e in &entries {
        fresh.replay(e).unwrap();
    }
    assert_eq!(fresh.doc(), s.doc());
}

/// A small fixed-seed generator, so the property test needs no dependency and always runs the
/// same sequences.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

#[test]
fn random_sequences_undo_to_the_start_and_redo_to_the_end_and_clean_means_saved() {
    for seed in 1..=40u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = session();
        let start = s.doc().clone();
        let mut saved = s.doc().clone();
        for _ in 0..60 {
            let len = s.doc().0.len() as u64;
            let r = match rng.below(9) {
                0 | 1 => s.execute("item.add", &json!({ "name": format!("n{}", rng.below(5)) })).map(|_| ()),
                2 if len > 0 => s.execute("item.rename", &json!({ "index": rng.below(len), "name": format!("r{}", rng.below(5)) })).map(|_| ()),
                3 if len > 0 => s.execute("item.remove", &json!({ "index": rng.below(len) })).map(|_| ()),
                4 if len > 0 => s
                    .execute("item.move", &json!({ "from": rng.below(len), "to": rng.below(len), "coalesce": format!("k{}", rng.below(2)) }))
                    .map(|_| ()),
                5 => s.undo().map(|_| ()),
                6 => s.redo().map(|_| ()),
                7 => s.mark_saved().map(|_| {
                    saved = s.doc().clone();
                }),
                _ if len > 0 => s.execute("view.select", &json!({ "index": rng.below(len) })).map(|_| ()),
                _ => Ok(()),
            };
            let _ = r;
            if !s.is_dirty() {
                assert_eq!(*s.doc(), saved, "seed {seed}: clean but not the saved document");
            }
            assert!(s.view().0.is_none_or(|i| i < s.doc().0.len()), "seed {seed}: the view names a missing item");
        }
        // A sequence may end after undos: the newest state is at the top of the redo stack.
        while s.can_redo() {
            s.redo().unwrap();
        }
        let end = s.doc().clone();
        let mut undone = 0;
        while s.can_undo() {
            s.undo().unwrap();
            undone += 1;
        }
        if undone > 0 && s.dropped().steps == 0 {
            assert_eq!(*s.doc(), start, "seed {seed}: undo all");
        }
        while s.can_redo() {
            s.redo().unwrap();
        }
        assert_eq!(*s.doc(), end, "seed {seed}: redo all");
    }
}

/// A session holding one item, with a step to undo, a step to redo and that item selected.
fn with_history() -> S {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    s.execute("item.add", &json!({ "name": "B" })).unwrap();
    s.undo().unwrap();
    s.execute("view.select", &json!({ "index": 0 })).unwrap();
    s
}

/// What an edit that was refused must leave as it was: the items, the view, the counter, the
/// revision, whether unsaved, and the labels of the steps to undo and redo.
type Held = (Vec<String>, Selection, u64, u64, bool, Option<String>, Option<String>);

/// The session's [`Held`] state now.
fn held(s: &S) -> Held {
    (
        s.doc().0.clone(),
        s.view().clone(),
        s.counter(),
        s.revision(),
        s.is_dirty(),
        s.undo_label().map(str::to_string),
        s.redo_label().map(str::to_string),
    )
}

/// Every way to change the document is refused as read-only, by name, and changes nothing.
#[test]
fn a_read_only_session_refuses_every_change_and_leaves_everything_as_it_was() {
    let mut s = with_history();
    s.set_read_only(true).unwrap();
    assert!(s.read_only());
    let before = held(&s);
    let add = json!({ "name": "C" });
    let entry = JournalEntry::Command { id: "item.add".into(), params: add.clone() };
    let refused = [
        ("execute", s.execute("item.add", &add).err()),
        ("execute_from", s.execute_from("item.add", &add, Some("Chat 1")).err()),
        ("the undo command", s.execute("edit.undo", &json!({})).err()),
        ("the redo command", s.execute("edit.redo", &json!({})).err()),
        ("undo", s.undo().err()),
        ("redo", s.redo().err()),
        ("replay", s.replay(&entry).err()),
        ("a batch", s.batch("Add", |b| b.execute("item.add", &add).map(|_| ())).err()),
        ("a gesture", s.begin_interaction("item.move").err()),
    ];
    for (what, error) in refused {
        assert!(matches!(error, Some(EngineError::ReadOnly)), "{what}: {error:?}");
    }
    assert_eq!(held(&s), before);
    // A batch that looks first and changes after is taken back whole.
    let mixed = s.batch("Select and add", |b| {
        b.execute("view.select", &json!({ "index": 0 }))?;
        b.execute("item.add", &json!({ "name": "D" })).map(|_| ())
    });
    assert!(matches!(mixed, Err(EngineError::ReadOnly)));
    assert_eq!(held(&s), before);
    // A command that says it changes only the view and then changes the document is still refused.
    assert!(matches!(s.execute("item.sneak", &json!({})), Err(EngineError::Failed { .. })));
    assert_eq!(held(&s), before);
}

/// Looking goes on while the document is held still: view commands and queries run.
#[test]
fn a_read_only_session_runs_view_commands_and_queries() {
    let mut s = with_history();
    s.execute("item.add", &json!({ "name": "B" })).unwrap();
    s.set_read_only(true).unwrap();
    let (items, revision) = (s.doc().0.clone(), s.revision());
    s.execute("view.select", &json!({ "index": 0 })).unwrap();
    assert_eq!(s.view(), &Selection(Some(0)));
    assert_eq!(s.execute("item.count", &json!({})).unwrap().value, json!(2));
    s.batch("Look", |b| b.execute("view.select", &json!({ "index": 1 })).map(|_| ())).unwrap();
    assert_eq!(s.view(), &Selection(Some(1)), "a batch of view commands runs too");
    assert_eq!((s.doc().0.clone(), s.revision()), (items, revision), "and the document did not move");
}

/// Undo is refused for being read-only even with nothing to undo: the state decides, not the history.
#[test]
fn a_read_only_session_says_so_when_there_is_nothing_to_undo_either() {
    let mut s = session();
    s.set_read_only(true).unwrap();
    assert!(matches!(s.execute("edit.undo", &json!({})), Err(EngineError::ReadOnly)));
    assert!(matches!(s.execute("edit.redo", &json!({})), Err(EngineError::ReadOnly)));
}

/// Read-only is a state the session comes back from with its history whole.
#[test]
fn a_session_let_go_again_edits_and_undoes_as_before() {
    let mut s = with_history();
    s.set_read_only(true).unwrap();
    assert!(matches!(s.undo(), Err(EngineError::ReadOnly)));
    s.set_read_only(false).unwrap();
    assert!(!s.read_only());
    assert_eq!(s.undo().unwrap(), "Add item", "the step refused before is still there");
    assert!(s.doc().0.is_empty());
    s.execute("item.add", &json!({ "name": "C" })).unwrap();
    assert_eq!(s.doc().0, ["C"]);
}

/// A gesture under way would end in a change, so the session can't be made read-only during it.
#[test]
fn a_session_is_not_made_read_only_during_a_gesture() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "A" })).unwrap();
    s.execute("item.add", &json!({ "name": "B" })).unwrap();
    s.begin_interaction("item.move").unwrap();
    assert!(matches!(s.set_read_only(true), Err(EngineError::InteractionRunning)));
    assert!(!s.read_only(), "the refusal leaves the flag as it was");
    s.cancel().unwrap();
    s.set_read_only(true).unwrap();
    assert!(s.read_only());
}

/// The point in `s`'s history it is at now, as a caller reads it and as a refusal names it.
fn read(s: &S) -> (Value, Revision) {
    let at = s.token();
    (json!({ "history": at.history, "revision": at.revision }), at)
}

/// `item.guarded` renaming item 0 to `name` for the revision `token`.
fn guarded_call(s: &mut S, name: &str, token: Value) -> Result<archforge_engine::Outcome, EngineError> {
    s.execute("item.guarded", &json!({ "index": 0, "name": name, "expected_revision": token }))
}

/// A change made for the revision its caller read runs. One made for another revision, another
/// history, a token of another shape, a null one or none is refused, typed, about
/// `expected_revision`, and leaves no undo step (AR-574).
#[test]
fn a_change_runs_only_on_the_revision_its_caller_read() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "a" })).unwrap();
    let (token, at) = read(&s);
    let later = Revision { revision: at.revision + 1, ..at };
    let other = Revision { history: at.history + 1, ..at };
    for (given, expected) in [
        (json!({ "history": later.history, "revision": later.revision }), Some(later)),
        (json!({ "history": other.history, "revision": other.revision }), Some(other)),
        (json!({ "history": at.history }), None),
        (json!({ "history": at.history, "revision": -1 }), None),
        (Value::Null, None),
    ] {
        let before = state(&s);
        let Err(EngineError::Failed { error, .. }) = guarded_call(&mut s, "b", given.clone()) else { panic!("{given} ran") };
        let stale = Reason::StaleRevision { expected, current: at };
        assert_eq!((error.key.as_deref(), error.reason), (Some("expected_revision"), Some(stale)), "{given}");
        assert_eq!(state(&s), before, "{given}");
    }
    let before = state(&s);
    let Err(EngineError::Failed { error, .. }) = s.execute("item.guarded", &json!({ "index": 0, "name": "b" })) else { panic!("ran without") };
    assert_eq!(error.reason, Some(Reason::StaleRevision { expected: None, current: at }));
    assert_eq!(state(&s), before);
    guarded_call(&mut s, "b", token.clone()).unwrap();
    assert_eq!((names(&s), s.undo_label()), (vec!["b"], Some("Rename guarded")));
    assert!(guarded_call(&mut s, "c", token).is_err(), "the token read before the change is stale now");
}

/// A token from another session never matches, though both are at the same revision: each session
/// has its own history (AR-574).
#[test]
fn a_token_from_another_session_is_refused() {
    let (mut one, mut two) = (session(), session());
    for s in [&mut one, &mut two] {
        s.execute("item.add", &json!({ "name": "a" })).unwrap();
    }
    assert_eq!(one.revision(), two.revision());
    let before = state(&two);
    assert!(guarded_call(&mut two, "b", read(&one).0).is_err());
    assert_eq!(state(&two), before);
    let own = read(&two).0;
    guarded_call(&mut two, "b", own).unwrap();
}

/// A command tried says what it does and leaves nothing behind: the document, the view, the id
/// counter, the revision, what undo and redo offer and the journal are as before, whether it runs, is
/// refused, panics or what looks at it panics; and what is refused of a command run is refused of one
/// tried, as a query, a command without an undo step and a gesture under way are.
#[test]
fn a_command_tried_shows_what_it_does_and_leaves_nothing_behind() {
    let mut s = session();
    for name in ["A", "B", "C"] {
        s.execute("item.add", &json!({ "name": name })).unwrap();
    }
    s.undo().unwrap();
    let state = |s: &S| {
        let journal: Vec<String> = s.journal().map(|e| format!("{e:?}")).collect();
        (s.doc().clone(), s.view().clone(), s.counter(), s.token(), s.undo_label().map(str::to_string), s.redo_label().map(str::to_string), journal)
    };
    let before = state(&s);
    let removed = |doc: &Doc, delta: Option<&<Doc as Document>::Delta>| (doc.0.clone(), delta.is_some());
    assert_eq!(s.trial("item.remove", &json!({ "index": 0 }), removed).unwrap(), (vec!["B".to_string()], true), "what the command leaves");
    assert!(state(&s) == before, "the steps undone still there to redo");
    assert_eq!(s.trial("item.tag", &json!({}), removed).unwrap(), (vec!["A".into(), "B".into(), format!("t{}", before.2)], true));
    assert!(state(&s) == before, "the id taken is free again");
    // What `execute` refuses is refused the same way, and nothing looks at it.
    for (id, params) in [
        ("item.remove", json!({ "index": 9 })),
        ("item.remove", json!({ "nothing": 1 })),
        ("item.fail", json!({})),
        ("item.burn", json!({})),
        ("item.explode", json!({})),
        ("item.none", json!({})),
    ] {
        let tried = s.trial(id, &params, |_, _| panic!("{id} is refused, so nothing looks at it")).unwrap_err();
        assert_eq!(tried.to_string(), s.execute(id, &params).unwrap_err().to_string(), "{id}");
        assert!(state(&s) == before, "{id}");
    }
    for id in ["item.count", "view.select", "item.sneak"] {
        assert!(s.trial(id, &json!({ "index": 0 }), |_, _| ()).is_err(), "{id} makes no undo step");
        assert!(state(&s) == before, "{id}");
    }
    assert!(matches!(s.trial("item.remove", &json!({}), |_, _| panic!("a look that fails")), Err::<(), _>(EngineError::Internal { .. })));
    assert!(state(&s) == before, "a look that panics takes the command back too");
    s.begin_interaction("item.move").unwrap();
    assert!(matches!(s.trial("item.remove", &json!({}), |_, _| ()), Err(EngineError::InteractionRunning)));
    s.cancel().unwrap();
    s.set_read_only(true).unwrap();
    assert!(matches!(s.trial("item.remove", &json!({}), |_, _| ()), Err(EngineError::ReadOnly)));
}

/// A token read while a gesture shows a preview names that preview, never the state it previews
/// from: once the gesture is cancelled it is refused, though the preview left the revision as it
/// was, and so after a commit; a token read before the gesture, or while a refused preview shows the
/// state before, matches after a cancel (AR-574).
#[test]
fn a_token_read_from_a_preview_never_matches() {
    let mut s = session();
    for name in ["a", "b"] {
        s.execute("item.add", &json!({ "name": name })).unwrap();
    }
    let (before, at) = read(&s);
    s.begin_interaction("item.remove").unwrap();
    s.preview(&json!({ "index": 0 })).unwrap();
    let (previewed, shown) = read(&s);
    assert_eq!((names(&s), s.revision()), (vec!["b"], at.revision), "the preview leaves the revision as it was");
    assert_ne!(shown, at);
    s.preview(&json!({ "index": 5 })).unwrap_err();
    assert_eq!(read(&s).1, at, "a refused preview shows the state before again");
    s.preview(&json!({ "index": 0 })).unwrap();
    s.cancel().unwrap();
    let held = state(&s);
    assert!(guarded_call(&mut s, "x", previewed).is_err());
    assert_eq!(state(&s), held);
    guarded_call(&mut s, "x", before).unwrap();
    assert_eq!(names(&s), ["x", "b"]);
    s.begin_interaction("item.remove").unwrap();
    s.preview(&json!({ "index": 0 })).unwrap();
    let previewed = read(&s).0;
    s.commit().unwrap();
    assert!(guarded_call(&mut s, "y", previewed).is_err(), "nor after a commit");
}

/// A query run while a gesture shows a preview runs on the preview's own revision: a token read
/// before the gesture is refused then, and matches again once it is cancelled. The gesture's own
/// command runs on the state before it, so a token read before the gesture matches each preview
/// and the commit.
#[test]
fn a_query_during_a_preview_runs_on_the_preview() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "a" })).unwrap();
    let (token, at) = read(&s);
    let count = |s: &mut S, token: &Value| s.execute("item.count", &json!({ "expected_revision": token })).map(|o| o.value);
    s.begin_interaction("item.remove").unwrap();
    s.preview(&json!({ "index": 0 })).unwrap();
    let Err(EngineError::Failed { error, .. }) = count(&mut s, &token) else { panic!("a token read before the preview matched it") };
    assert_eq!(error.reason, Some(Reason::StaleRevision { expected: Some(at), current: s.token() }));
    let shown = read(&s).0;
    assert_eq!(count(&mut s, &shown).unwrap(), json!(0), "the preview's own token matches");
    s.cancel().unwrap();
    assert_eq!(count(&mut s, &token).unwrap(), json!(1), "after a cancel, it matches again");
    s.begin_interaction("item.guarded").unwrap();
    for name in ["b", "c"] {
        s.preview(&json!({ "index": 0, "name": name, "expected_revision": token })).unwrap();
    }
    s.commit().unwrap();
    assert_eq!(names(&s), ["c"]);
}

/// Undo takes the model back to the earlier revision, so a token read before the undone change
/// matches again; inside a batch, a token names the revision the batch began on (AR-574).
#[test]
fn undo_brings_back_the_revision_a_token_was_read_at() {
    let mut s = session();
    s.execute("item.add", &json!({ "name": "a" })).unwrap();
    let (token, at) = read(&s);
    s.execute("item.rename", &json!({ "index": 0, "name": "x" })).unwrap();
    assert_ne!(read(&s).1, at);
    s.undo().unwrap();
    assert_eq!(read(&s).1, at);
    guarded_call(&mut s, "b", token).unwrap();
    let (token, _) = read(&s);
    s.batch("Both", |b| {
        b.execute("item.add", &json!({ "name": "c" }))?;
        b.execute("item.guarded", &json!({ "index": 0, "name": "d", "expected_revision": token })).map(|_| ())
    })
    .unwrap();
    assert_eq!(names(&s), ["d", "c"]);
}

/// Two processes seeded from different entropy, even one apart, as two starts of the app a
/// nanosecond apart, number their histories far apart, within the exact range of a JSON double.
/// Seeding moves the next number there and never back, so a seed given again repeats no number
/// (AR-574).
#[test]
fn histories_of_two_starts_do_not_meet() {
    let starts = [0, 1, 1 << 32, u64::MAX].map(history_start);
    for (i, a) in starts.iter().enumerate() {
        assert!((1..1 << 52).contains(a), "{a}");
        for b in &starts[i + 1..] {
            assert!(a.abs_diff(*b) > 1 << 32, "{a} and {b} start close");
        }
    }
    let entropy = 0x5eed;
    seed_histories(entropy);
    let first = session().history();
    assert!(first >= history_start(entropy), "{first}");
    seed_histories(entropy);
    assert!(session().history() > first, "seeding again gives no number twice");
}

thread_local! {
    /// How many times this test's thread ran the commit check.
    static CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The commit check's refusal: the toy holds at most two items once a change is kept.
fn too_many() -> CommandError {
    CommandError::new("the project holds at most two items")
}

/// A commit check that counts its runs and refuses a state of more than two items.
fn at_most_two(doc: &Doc, _: &Replace<Items>) -> Result<(), CommandError> {
    CHECKS.with(|c| c.set(c.get() + 1));
    if doc.0.len() > 2 { Err(too_many()) } else { Ok(()) }
}

/// A session whose registry checks every change with [`at_most_two`], holding `items` already.
fn checked(items: &[&str]) -> S {
    let registry = Registry::with_commit_check(specs(), at_most_two).unwrap();
    CHECKS.with(|c| c.set(0));
    Session::new(registry, Snapshotted::new(Items(items.iter().map(|i| i.to_string()).collect())), 1, Options::default())
}

/// The commit check's runs since the last call.
fn checks() -> usize {
    CHECKS.with(|c| c.replace(0))
}

/// Everything a refused commit must leave as it was, the counter, the revision, its token and the
/// top undo step included.
fn kept(s: &S) -> ((Doc, Selection, bool, bool, bool, usize), u64, u64, Revision, Option<String>) {
    (state(s), s.counter(), s.revision(), s.token(), s.undo_label().map(str::to_string))
}

/// A command the commit check accepts is kept as before; one it refuses is rolled back whole,
/// with no undo step, the counter, revision and token as they were, and the check's own refusal
/// given back. Queries, view commands, undo and redo are not checked (AR-629).
#[test]
fn a_commit_check_keeps_a_command_it_accepts_and_takes_back_one_it_refuses() {
    let mut s = checked(&[]);
    s.execute("item.add", &json!({ "name": "a" })).unwrap();
    assert_eq!((checks(), s.undo_label()), (1, Some("Add item")), "an accepted change is kept");
    s.execute("item.tag", &json!({})).unwrap();
    assert_eq!(checks(), 1);
    let before = kept(&s);
    for (id, params) in [("item.add", json!({ "name": "c" })), ("item.tag", json!({}))] {
        let Err(EngineError::Failed { id: refused, error }) = s.execute(id, &params) else { panic!("{id} was kept") };
        assert_eq!((refused.as_str(), error), (id, too_many()));
        assert_eq!((checks(), kept(&s)), (1, before.clone()), "{id}");
    }
    s.execute("item.count", &json!({})).unwrap();
    s.execute("view.select", &json!({ "index": 0 })).unwrap();
    s.undo().unwrap();
    s.redo().unwrap();
    assert_eq!(checks(), 0, "only a change about to be kept is checked");
}

/// A document that keeps at most two items by its own rule, whatever the registry checks, numbers its
/// states and cannot take back an item that is `stuck`.
#[derive(Debug, Default)]
struct Pair {
    items: Snapshotted<Items>,
    at: u64,
    given: u64,
}

impl Pair {
    fn numbered(&mut self) {
        self.given += 1;
        self.at = self.given;
    }
}

impl Document for Pair {
    type Delta = Replace<Items>;
    fn begin(&mut self) {
        self.items.begin();
    }
    fn end(&mut self) -> Option<Self::Delta> {
        self.items.end().inspect(|_| self.numbered())
    }
    fn apply(&mut self, delta: &Self::Delta) -> Result<(), String> {
        if self.items.0.iter().any(|item| item == "stuck") {
            return Err("nothing takes it back".into());
        }
        self.items.apply(delta).inspect(|()| self.numbered())
    }
    fn stamp(&self) -> u64 {
        self.at
    }
    fn back_at(&mut self, stamp: u64) {
        self.at = stamp;
    }
    fn invert(delta: &Self::Delta) -> Self::Delta {
        Doc::invert(delta)
    }
    fn compose(first: Self::Delta, then: Self::Delta) -> Self::Delta {
        Doc::compose(first, then)
    }
    fn is_empty(delta: &Self::Delta) -> bool {
        Doc::is_empty(delta)
    }
    fn weight(delta: &Self::Delta) -> usize {
        Doc::weight(delta)
    }
    fn may_keep(&self, _: &Self::Delta) -> Result<(), CommandError> {
        if self.items.0.len() > 2 { Err(too_many()) } else { Ok(()) }
    }
}

impl View<Pair> for () {
    fn retain_valid(&mut self, _: &Pair) {}
}

/// A session on an empty [`Pair`], in a registry that checks nothing itself.
fn pair() -> Session<Pair, ()> {
    fn add(ctx: &mut Ctx<'_, Pair, ()>, _: &Params) -> Result<Value, CommandError> {
        ctx.doc.items.0.push("x".into());
        Ok(json!({}))
    }
    fn remove(ctx: &mut Ctx<'_, Pair, ()>, _: &Params) -> Result<Value, CommandError> {
        ctx.doc.items.0.pop();
        Ok(json!({}))
    }
    #[allow(clippy::panic)]
    fn explode(ctx: &mut Ctx<'_, Pair, ()>, _: &Params) -> Result<Value, CommandError> {
        ctx.doc.items.0.push("x".into());
        panic!("half done")
    }
    fn stick(ctx: &mut Ctx<'_, Pair, ()>, _: &Params) -> Result<Value, CommandError> {
        ctx.doc.items.0[0] = "stuck".into();
        Ok(json!({}))
    }
    let specs = vec![
        cmd!("pair.stick", "Stick", &["Pair"], None, "", always, stick),
        cmd!("pair.add", "Add", &["Pair"], None, "", always, add),
        cmd!("pair.remove", "Remove", &["Pair"], None, "", always, remove),
        cmd!("pair.explode", "Explode", &["Pair"], None, "", always, explode),
    ];
    Session::new(Registry::new(specs).unwrap(), Pair::default(), 1, Options::default())
}

/// What a reader keeps by the number of the document's state is still good once a command was tried,
/// however that ended, and never taken for what a state tried was: that one's number goes to no other.
#[test]
fn a_command_tried_leaves_the_number_of_the_state_as_it_was() {
    let mut s = pair();
    s.execute("pair.add", &json!({})).unwrap();
    s.execute("pair.add", &json!({})).unwrap();
    let at = s.doc().stamp();
    let tried = s.trial("pair.remove", &json!({}), |doc, _| doc.stamp()).unwrap();
    assert_eq!(s.doc().stamp(), at, "it ran");
    // Refused by the document's own rule once it ran, by a panic half way, and before it ran.
    for id in ["pair.add", "pair.explode", "pair.nothing"] {
        assert!(s.trial(id, &json!({}), |_, _| ()).is_err());
        assert_eq!(s.doc().stamp(), at, "{id}");
    }
    assert!(matches!(s.trial("pair.remove", &json!({}), |_, _| panic!("a look that fails")), Err::<(), _>(EngineError::Internal { .. })));
    assert_eq!(s.doc().stamp(), at, "what looks at it panics");
    let mut given = std::collections::BTreeSet::from([at, tried]);
    s.execute("pair.remove", &json!({})).unwrap();
    assert!(given.insert(s.doc().stamp()), "a change after it has a number of its own");
    s.undo().unwrap();
    assert!(given.insert(s.doc().stamp()), "an undo too");
    // Past repair, the document is not what it was, and does not say so.
    assert!(s.trial("pair.stick", &json!({}), |_, _| ()).is_err());
    assert!(s.poisoned().is_some() && given.insert(s.doc().stamp()), "what could not be taken back");
}

/// A document's own rule takes back a command and a batch that break it, in a registry that checks
/// nothing itself; a batch may pass through what the rule refuses (AR-1001).
#[test]
fn a_documents_own_rule_takes_back_what_breaks_it() {
    let mut s = pair();
    s.execute("pair.add", &json!({})).unwrap();
    s.batch("Three, then two", |b| {
        b.execute("pair.add", &json!({}))?;
        b.execute("pair.add", &json!({}))?;
        b.execute("pair.remove", &json!({})).map(|_| ())
    })
    .unwrap();
    let revision = s.revision();
    let alone = s.execute("pair.add", &json!({})).map(|_| ());
    let batch = s.batch("One more", |b| b.execute("pair.add", &json!({})).map(|_| ()));
    for refused in [alone, batch.map(|_| ())] {
        assert!(matches!(&refused, Err(EngineError::Failed { error, .. }) if *error == too_many()), "{refused:?}");
    }
    assert_eq!((s.doc().items.0.len(), s.revision(), s.undo_label()), (2, revision, Some("Three, then two")));
}

/// A batch is checked once, as a whole: it may pass through a state the check refuses when it
/// ends in one it accepts, and one that ends refused is taken back whole, the coalescing chain
/// left as it was (AR-629).
#[test]
fn a_commit_check_sees_a_batch_once_at_its_end() {
    let mut s = checked(&["a", "b"]);
    s.batch("Swap", |b| {
        b.execute("item.add", &json!({ "name": "c" }))?;
        b.execute("item.add", &json!({ "name": "d" }))?;
        b.execute("item.remove", &json!({ "index": 0 }))?;
        b.execute("item.remove", &json!({ "index": 0 })).map(|_| ())
    })
    .unwrap();
    assert_eq!((checks(), names(&s), s.undo_label()), (1, vec!["c", "d"], Some("Swap")));
    let rename = |name: &str| json!({ "index": 0, "name": name, "coalesce": "k" });
    s.execute("item.rename", &rename("x")).unwrap();
    let before = kept(&s);
    let refused = s.batch("Grow", |b| {
        b.execute("item.remove", &json!({ "index": 0 }))?;
        b.execute("item.tag", &json!({}))?;
        b.execute("item.add", &json!({ "name": "e" })).map(|_| ())
    });
    let Err(EngineError::Failed { id, error }) = refused else { panic!("the batch was kept: {refused:?}") };
    assert_eq!((id.as_str(), error), ("a batch", too_many()));
    assert_eq!((checks(), kept(&s)), (2, before), "the rename and the batch");
    s.execute("item.rename", &rename("y")).unwrap();
    s.undo().unwrap();
    assert_eq!(names(&s), ["c", "d"], "a refused batch leaves a gesture's chain open, as a failing command does");
}

/// A gesture's previews are never checked, only its commit; a commit the check refuses ends the
/// gesture at the state before it, with no undo step (AR-629).
#[test]
fn a_commit_check_sees_a_gesture_only_when_it_commits() {
    let mut s = checked(&["a"]);
    s.begin_interaction("item.add").unwrap();
    s.preview(&json!({ "name": "b" })).unwrap();
    s.preview(&json!({ "name": "c" })).unwrap();
    assert_eq!(checks(), 0, "a preview is not checked");
    s.commit().unwrap();
    assert_eq!((checks(), names(&s)), (1, vec!["a", "c"]));
    let before = kept(&s);
    s.begin_interaction("item.add").unwrap();
    s.preview(&json!({ "name": "d" })).unwrap();
    assert_eq!((checks(), names(&s)), (0, vec!["a", "c", "d"]), "a preview may show a state the check refuses");
    let Err(EngineError::Failed { id, error }) = s.commit() else { panic!("the gesture was kept") };
    assert_eq!((id.as_str(), error), ("item.add", too_many()));
    assert_eq!((checks(), kept(&s), s.interacting()), (1, before, false));
}

/// Without a commit check, a change the check would refuse is kept, as before (AR-629).
#[test]
fn without_a_commit_check_every_change_is_kept_as_before() {
    let mut s = session();
    for name in ["a", "b", "c"] {
        s.execute("item.add", &json!({ "name": name })).unwrap();
    }
    s.batch("More", |b| b.execute("item.add", &json!({ "name": "d" })).map(|_| ())).unwrap();
    s.begin_interaction("item.add").unwrap();
    s.preview(&json!({ "name": "e" })).unwrap();
    s.commit().unwrap();
    assert_eq!((names(&s), checks()), (vec!["a", "b", "c", "d", "e"], 0));
}

/// A notation's control method reads its parameters as a command's documentation does, refused
/// naming the method when they do not parse, and is listed in a command's shape for the MCP server.
#[test]
fn a_control_method_lists_its_parameters_in_a_commands_shape() {
    let method = archforge_engine::MethodSpec {
        name: "sketch.job.status",
        label: "How it stands",
        params: "request: integer; the job's number",
        changes: false,
    };
    let info = serde_json::to_value(method.info().unwrap()).unwrap();
    assert_eq!((&info["id"], &info["journal"], &info["undoable"]), (&json!("sketch.job.status"), &json!(false), &json!(false)));
    assert_eq!(info["params"][0]["key"], "request");
    assert_eq!(info["params"][0]["kind"], "integer");
    let broken = archforge_engine::MethodSpec { params: "request integer", ..method };
    assert!(broken.info().unwrap_err().starts_with("sketch.job.status: "));
}

/// The reasons that end work started on a request carry the design's words, and no other does.
#[test]
fn the_reasons_that_end_a_request_carry_the_designs_words() {
    let limit = Reason::ResourceLimit(Box::new(archforge_engine::ResourceLimit { resource: "work", attempted: 2, cap: 1 }));
    let invalid = Reason::InvalidStoredModel(Box::new(archforge_engine::InvalidStoredModel { violations: Box::new([]), total: 0 }));
    let words: Vec<Option<&str>> = [
        limit,
        Reason::DeadlineExceeded,
        Reason::Cancelled,
        Reason::UnresolvedNamespaceResolution,
        invalid,
        Reason::ExpiredResult,
        Reason::ReviewRequired,
    ]
    .iter()
    .map(Reason::word)
    .collect();
    assert_eq!(
        words,
        [
            Some("resourceLimit"),
            Some("deadlineExceeded"),
            Some("cancelled"),
            Some("unresolvedNamespaceResolution"),
            Some("invalidStoredModel"),
            Some("expiredResult"),
            None
        ]
    );
}
