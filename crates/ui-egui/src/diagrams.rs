//! The Diagrams explorer (slice W4 of the workspace chrome, from the design's "Diagram navigation"
//! frame and the card "New diagram (dialog)"; the groups from "Workspace · Diagrams grouped by type
//! · AR-103"): the tree of the open project's diagrams, a group for each diagram kind, in the
//! folders the model keeps them in, with the model behind the open diagram named under the tree.
//! A click opens the diagram in the centre and selects it, so Properties shows it; a diagram of a
//! kind with types says its type, muted, at its row's right (AR-957). The `+`, like the one in the
//! tab strip, opens the New diagram dialog: the kind, its type when the kind has types, a name and
//! the element the diagram is of, or a new one when the model has none yet (owner decision).
//! A diagram row's menu, or Delete on the row, deletes a diagram that is no element's default at
//! once, with Undo in a toast (AR-644); on its own element's default it opens the default-deletion
//! dialog ([`crate::diagram_delete`], AR-646), and on a default another element's binding names,
//! which no replacement mends, the row says why it stays.
//! Every change goes through the engine, so undo and redo cover it.
//!
//! The geometry is the Models tree's: rows 34 px apart from y 119, a level 13 px deeper than its
//! parent, the chevron at x 13, the icon at x 31 and the name at x 53 of the first level; the
//! footer 128 px above the column's bottom.

use std::collections::{BTreeSet, HashMap};

use archforge_diagram::{DIAGRAM, diagram};
use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid, Value};
use egui::text::{CCursor, CCursorRange};
use egui::{Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

pub use archforge_shell_api::editing::owner_of;

use crate::home::{control, off_words};
use crate::home_search::Typed;
use crate::i18n::tr;
pub use crate::new_diagram_owner::Of;
use crate::new_diagram_owner::{self, Asked as OwnerAsked, Owners};
use crate::notation_ui::{NotationUi, path_names};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

const FIRST_ROW: f32 = 119.0;
const ROW: f32 = 34.0;
const ROW_HEIGHT: f32 = 32.0;
const INDENT: f32 = 13.0;
/// The most rows the tree draws and the deepest folder level it enters.
const MAX_ROWS: usize = 2000;
const MAX_DEPTH: u8 = 32;
/// The most characters a diagram's name may have: the diagram rule's.
const MAX_NAME: usize = archforge_diagram::rules::MAX_NAME;
/// The footer's lines, from the column's bottom.
const FOOTER_LINE: f32 = 128.0;
const FOOTER_TITLE: f32 = 105.0;
const FOOTER_TEXT: f32 = 80.0;
/// How many rows show at least between the filter and a refusal above the footer: with less room the
/// refusal takes the footer's place, so that it reads whole and rows still show.
const ROWS_OVER_REFUSAL: f32 = 3.0;
/// A row menu's width and the height of its row, as the Models explorer's.
const MENU_WIDTH: f32 = 232.0;
const MENU_ROW: f32 = 30.0;

/// What the explorer keeps between frames: nothing the model holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// The folders folded shut; everything else is open.
    pub collapsed: BTreeSet<Uuid>,
    /// The groups folded shut, by their diagram kind.
    pub folded: BTreeSet<&'static str>,
    /// The filter field's text.
    pub filter: String,
    /// The New diagram dialog, while it is open.
    pub new: Option<NewDiagram>,
    /// The last refusal, shown under the tree until the next action.
    pub notice: Option<String>,
    /// How far the tree is scrolled, and the row it last brought into view.
    pub scroll: crate::explorer::TreeScroll,
    /// A diagram row's menu, while it is open (AR-644).
    pub menu: Option<RowMenu>,
    /// The default-deletion dialog, while it is open (AR-646).
    pub delete: Option<crate::diagram_delete::DeleteDefault>,
    /// What the diagram in Properties is of, as they last read it.
    pub(crate) context: crate::diagram_context::Kept,
}

impl State {
    /// Whether one of the explorer's dialogs is open over the window, New diagram or the
    /// default-deletion dialog, which take the keys and clicks from what is behind them.
    pub fn dialog_open(&self) -> bool {
        self.new.is_some() || self.delete.is_some()
    }
}

/// A diagram row's menu: the diagram, where it opens, and whether the keyboard has reached its one
/// row, Delete diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct RowMenu {
    pub diagram: Uuid,
    pub at: egui::Pos2,
    pub reached: bool,
}

/// The New diagram dialog's fields: the step it is at, the name, the kind, the type within it, what the
/// diagram is of, the select that is open, what Create was refused last. The rules it follows stand at
/// the dialog's code, in one place.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDiagram {
    pub step: Step,
    pub name: String,
    /// The name the dialog gave, none once the user has typed in the field: what tells a name typed from
    /// one given.
    pub given: Option<Given>,
    pub kind: &'static str,
    /// The key of the type chosen among the kind's ([`DiagramKind::types`](crate::kinds::DiagramKind::types)),
    /// its default until another is chosen; none for a kind without types.
    pub ty: Option<&'static str>,
    /// What the diagram is of: an element, a new one, or nothing where the one chosen was removed.
    pub of: Of,
    pub menu: Option<Field>,
    /// The elements the diagram may be of, and their list while it is open.
    pub owners: Owners,
    /// What Create was refused last. It is shown only while it stands ([`refusal`](Self::refusal)).
    pub refused: Option<Refused>,
    /// True until the details step has been drawn with the keyboard in it, which its name is given.
    pub opened: bool,
    /// The card last brought into view where a step's cards scroll, by its step and its place, and
    /// how the cards stood then.
    pub in_view: Option<(Step, usize, Laid)>,
}

/// A name of the dialog's own: the one it put in the field, and the one it gives by now. They differ where
/// what the diagram is of got another name while the field held something else, not typed yet: what is being
/// composed with an input method.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    pub put: String,
    pub now: String,
}

impl Given {
    fn new(name: &str) -> Given {
        Given { put: name.to_string(), now: name.to_string() }
    }
}

/// What Create was asked for: a diagram of a kind and a type, under a name, and what it is of, by what its
/// row is known by, so that the kind's home is one thing before it is made and after.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub kind: &'static str,
    pub ty: Option<&'static str>,
    pub name: String,
    pub of: String,
}

/// A refusal of Create: why, in plain words, and what was wanted then.
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub why: String,
    pub wanted: Wanted,
    said: SaidOf,
}

/// What a refusal is said of: the model, as the refused Create left it, and in which language.
type SaidOf = (Option<Revision>, &'static str);

impl NewDiagram {
    /// What Create would make as the dialog stands.
    fn wanted(&self) -> Wanted {
        Wanted { kind: self.kind, ty: self.ty, name: self.name.trim().to_string(), of: new_diagram_owner::known_by(&self.of) }
    }

    /// The refusal of just what the dialog wants, where Create was refused that last.
    fn refused_now(&self) -> Option<&Refused> {
        self.refused.as_ref().filter(|refused| refused.wanted == self.wanted())
    }

    /// Follows the model where it has changed: what the diagram may be of is read again, and what was
    /// chosen is followed into it ([`Owners::follow`]). The name the dialog gave goes along with an
    /// element that has another name now, for a kind that names its diagrams after them. It stays where the
    /// element was removed, where a name was typed, and where the field was emptied to type another. While
    /// one is being composed the field is left alone, and goes along once that is called off.
    ///
    /// A refusal that is not on screen while the model or the language is another than the one it was said of
    /// is forgotten: nobody knows whether it still holds. One on screen stays, as Create's last answer.
    fn follow(
        &mut self,
        ctx: &egui::Context,
        uis: &[&'static dyn NotationUi],
        session: &archforge_notations::Session,
        kind: &dyn crate::kinds::DiagramKind,
    ) {
        let (store, now) = (session.doc(), said_of(Some(session)));
        if self.refused.as_ref().is_some_and(|refused| refused.said != now) && self.refused_now().is_none() {
            self.refused = None;
        }
        if let Some(before) = self.owners.read(uis, store, session.token(), kind) {
            let (of, renamed) = self.owners.follow(&self.of, &before, store, kind);
            self.of = of;
            if let Some(given) = self.given.as_mut().filter(|_| renamed && kind.name_follows_owner()) {
                given.now = given_name(store, kind, self.of.element().and_then(|id| store.by_uuid(id)));
            }
        }
        let due = self.given.as_ref().filter(|given| given.put == self.name && given.now != given.put);
        if let Some(name) = due.map(|given| given.now.clone()) {
            self.give_name(ctx, || name);
        }
    }

    /// Why Create makes nothing: what the diagram was to be of was removed, until another is chosen; else
    /// why it was refused, while the dialog wants the same, also where its name or what the diagram is of was
    /// another meanwhile and the model is the one that refused it.
    pub fn refusal(&self) -> Option<&str> {
        match &self.of {
            Of::Gone(gone) => Some(&gone.why),
            _ => self.refused_now().map(|refused| refused.why.as_str()),
        }
    }

    /// Whether the user typed the name, one the dialog would give among them. A name emptied is
    /// typed no longer.
    fn name_typed(&self) -> bool {
        !self.name.trim().is_empty() && self.given.as_ref().is_none_or(|given| given.put != self.name)
    }

    /// Names the diagram `name`, asked for only while the user has typed none. What the user has selected in
    /// the name before stays selected in this one ([`selected_in`]). With the keyboard elsewhere the field
    /// forgets where its cursor was, and so has it at the end, as when the dialog opens.
    fn give_name(&mut self, ctx: &egui::Context, name: impl FnOnce() -> String) {
        if self.name_typed() {
            return;
        }
        let name = name();
        let field = widgets::egui_id(NAME);
        if name != self.name
            && let Some(mut state) = egui::text_edit::TextEditState::load(ctx, field)
        {
            let selected = state.cursor.char_range().filter(|_| ctx.memory(|m| m.has_focus(field)));
            state.cursor.set_char_range(selected.map(|range| selected_in(range, &self.name, &name)));
            state.store(ctx, field);
        }
        self.given = Some(Given::new(&name));
        self.name = name;
    }
}

/// Where `range`, selected in the name `before`, stands in `after`, the name put in its place: an end of it
/// at the end of the one is at the end of the other, so that all of it stays all of it, and any other keeps
/// its place, as far as the name reaches. A cursor is such a range too, with both ends in one place.
fn selected_in(range: CCursorRange, before: &str, after: &str) -> CCursorRange {
    let [was, is] = [before, after].map(|name| CCursor::end_of_str(name).index);
    let at = |end: CCursor| CCursor::new(if end.index < was { end.index.min(is) } else { is });
    CCursorRange::two(at(range.secondary), at(range.primary))
}

/// The New diagram dialog's steps: the kind first, on a card for each, then its type, on a card
/// for each, for a kind with types (AR-957), then its name and what it is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Kind,
    Type,
    Details,
}

/// The dialog's selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Owner,
}

/// What a row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The group of a diagram kind's diagrams, by the kind; "" for the kinds the shell doesn't know.
    Group(&'static str),
    /// A folder, in the group of the kind named: a folder holding diagrams of two kinds shows in
    /// both groups, a row in each.
    Folder(&'static str),
    Diagram,
}

/// One row of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: Uuid,
    pub obj: Obj,
    pub depth: u8,
    pub kind: Kind,
    pub label: String,
    pub expandable: bool,
    pub expanded: bool,
    /// The diagrams a group or folder holds, as the filter stands.
    pub count: usize,
}

/// A diagram's name as stored, or nothing.
pub fn diagram_name(store: &Store, d: Obj) -> String {
    store.get(d, diagram::NAME).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// What a diagram is called in the Diagrams list, its tab and the search, and a skill's subject or
/// origin: a diagram by its name, or "Unnamed diagram" when it has none; any other element by its name.
pub fn subject_name(store: &Store, o: Obj) -> String {
    if store.class_of(o).ok() != Some(archforge_diagram::DIAGRAM) {
        return archforge_core::name_of(store, o);
    }
    crate::notation_ui::diagram_called(&diagram_name(store, o))
}

fn members(store: &Store, owner: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(owner, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|o| store.is_alive(*o)).collect()
}

/// The id a group's row carries: a group is no element of the model.
const GROUP_ID: Uuid = Uuid([0; 16]);

/// The kind a diagram is of, as the diagram metamodel keeps it.
fn kind_word(store: &Store, d: Obj) -> String {
    store.get(d, diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// The most members of the model the tree visits in a frame, once to count and once to walk; a
/// model past it gets the filter.
const MAX_VISITS: usize = 200_000;

/// The tree's rows, and whether the walk stopped short of the model: at `MAX_ROWS` rows,
/// `MAX_VISITS` visits or `MAX_DEPTH` levels.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Tree {
    pub rows: Vec<Row>,
    pub cut: bool,
}

/// A group of the tree: its diagram kind, its name and whether its diagrams answer to the typed
/// filter (not when the filter names the group). Every diagram has its group: the shell knows
/// every kind the notations know, and a model holding a diagram of any other kind is refused when
/// it is read (AR-547), so no group is kept for unknown kinds (AR-554).
struct Group {
    kind: &'static str,
    label: String,
    filtered: bool,
}

impl Group {
    /// Whether a diagram of `kind` shows in the group, `named` saying whether its name holds the
    /// typed filter; asked only for a diagram of the group's kind in a group the filter narrows.
    fn shows(&self, kind: &str, named: impl FnOnce() -> bool) -> bool {
        kind == self.kind && (!self.filtered || named())
    }
}

/// The diagrams the model's folders hold for each group, from one visit of the model, and the
/// typed filter, folded.
struct Tally {
    folders: HashMap<(Obj, usize), usize>,
    left: usize,
    cut: bool,
    typed: Typed,
}

/// Counts the diagrams under `owner` that show in each group, noting each folder's counts in
/// `t`; every member visited is taken from its budget.
fn tally(store: &Store, owner: Obj, prop: archforge_mof::PropId, groups: &[Group], depth: u8, t: &mut Tally) -> Vec<usize> {
    let mut here = vec![0; groups.len()];
    if depth >= MAX_DEPTH {
        t.cut = true;
        return here;
    }
    for m in members(store, owner, prop) {
        if t.left == 0 {
            t.cut = true;
            break;
        }
        t.left -= 1;
        match store.class_of(m).ok() {
            Some(c) if c == archforge_core::FOLDER => {
                let held = tally(store, m, archforge_core::folder::MEMBER, groups, depth.saturating_add(1), t);
                for (i, n) in held.into_iter().enumerate().filter(|(_, n)| *n > 0) {
                    t.folders.insert((m, i), n);
                    here[i] += n;
                }
            }
            Some(c) if c == DIAGRAM => {
                let (kind, mut named) = (kind_word(store, m), None);
                for (i, g) in groups.iter().enumerate() {
                    here[i] += usize::from(g.shows(&kind, || *named.get_or_insert_with(|| t.typed.in_any(&[&subject_name(store, m)]))));
                }
            }
            _ => {}
        }
    }
    here
}

/// The tree's rows: a group for each kind the shell knows, in the order of their names, holding
/// that kind's diagrams in the folders the model keeps them in, in the model's order. Grouping is
/// the explorer's alone: the model keeps each diagram once, where it was. A filter shows the
/// diagrams whose name holds it (whatever its capitals and accents), or every diagram of a group
/// whose name holds it, with their folders and groups, all open; without one every group shows,
/// empty or not.
pub(crate) fn rows(store: &Store, state: &State, kinds: &[&dyn crate::kinds::DiagramKind]) -> Tree {
    rows_within(store, state, kinds, MAX_VISITS)
}

/// The tree's rows, visiting at most `visits` members of the model to count them and as many to
/// walk them.
pub(crate) fn rows_within(store: &Store, state: &State, kinds: &[&dyn crate::kinds::DiagramKind], visits: usize) -> Tree {
    let typed = Typed::trimmed(&state.filter);
    let open = !typed.is_empty();
    let mut tree = Tree::default();
    let Some(model) = archforge_core::skills::model_of(store) else { return tree };
    let mut groups: Vec<Group> = kinds.iter().map(|k| Group { kind: k.kind(), label: k.group_word(), filtered: false }).collect();
    groups.sort_by_key(|g| g.label.to_lowercase());
    for g in &mut groups {
        g.filtered = !typed.in_any(&[&g.label]);
    }
    let mut t = Tally { folders: HashMap::new(), left: visits, cut: false, typed };
    let counts = tally(store, model, archforge_core::model::MEMBER, &groups, 0, &mut t);
    tree.cut = t.cut;
    let mut left = visits;
    for (i, g) in groups.iter().enumerate() {
        let count = counts[i];
        if count == 0 && open {
            continue;
        }
        if tree.rows.len() >= MAX_ROWS {
            tree.cut = true;
            break;
        }
        let expanded = count > 0 && (open || !state.folded.contains(g.kind));
        tree.rows.push(Row {
            id: GROUP_ID,
            obj: model,
            depth: 0,
            kind: Kind::Group(g.kind),
            label: g.label.clone(),
            expandable: count > 0,
            expanded,
            count,
        });
        if expanded {
            let walk = Walk { store, state, open, group: i, g, folders: &t.folders, typed: &t.typed };
            if walk.walk(model, archforge_core::model::MEMBER, 1, &mut tree.rows, &mut left) {
                tree.cut = true;
                break;
            }
        }
    }
    tree
}

/// What a group's walk reads: the model, the explorer's state, whether a filter is typed (which
/// opens every folder), the group, the counts and the typed filter.
struct Walk<'a> {
    store: &'a Store,
    state: &'a State,
    open: bool,
    group: usize,
    g: &'a Group,
    folders: &'a HashMap<(Obj, usize), usize>,
    typed: &'a Typed,
}

impl Walk<'_> {
    /// Adds the group's rows under `owner`: each folder holding a diagram the group shows, open
    /// unless folded shut (a typed filter opens it), and the group's diagrams. True when it stopped
    /// short, at `MAX_ROWS` rows or with `left` spent.
    fn walk(&self, owner: Obj, prop: archforge_mof::PropId, depth: u8, out: &mut Vec<Row>, left: &mut usize) -> bool {
        if depth >= MAX_DEPTH {
            return true;
        }
        for m in members(self.store, owner, prop) {
            if out.len() >= MAX_ROWS || *left == 0 {
                return true;
            }
            *left -= 1;
            let Ok(id) = self.store.uuid(m) else { continue };
            match self.store.class_of(m).ok() {
                Some(c) if c == archforge_core::FOLDER => {
                    let Some(&count) = self.folders.get(&(m, self.group)) else { continue };
                    let label = archforge_core::name_of(self.store, m);
                    let expanded = self.open || !self.state.collapsed.contains(&id);
                    out.push(Row { id, obj: m, depth, kind: Kind::Folder(self.g.kind), label, expandable: true, expanded, count });
                    if expanded && self.walk(m, archforge_core::folder::MEMBER, depth.saturating_add(1), out, left) {
                        return true;
                    }
                }
                Some(c) if c == DIAGRAM => {
                    let label = subject_name(self.store, m);
                    if self.g.shows(&kind_word(self.store, m), || self.typed.in_any(&[&label])) {
                        out.push(Row { id, obj: m, depth, kind: Kind::Diagram, label, expandable: false, expanded: false, count: 0 });
                    }
                }
                _ => {}
            }
        }
        false
    }
}

/// Where the element `of` sits, for the footer and a diagram's hover text: the project, then the
/// elements holding it from the model down, then it. The model's root carries the
/// project's name, so the name is said once.
pub fn trail(store: &Store, project: &str, of: Obj) -> String {
    let mut names = path_names(store, of);
    if !project.is_empty() && names.first().is_some_and(|n| n == project) {
        names.remove(0);
    }
    let head = (!project.is_empty()).then(|| project.to_string());
    head.into_iter().chain(names).collect::<Vec<_>>().join(" / ")
}

/// Runs a command on the open project's session; a refusal comes back in Properties' plain words
/// ([`crate::panels::refusal`]).
fn run(shell: &mut Shell, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    crate::panels::run(shell, id, params)
}

/// The kind the dialog makes a diagram of.
fn kind_named(shell: &Shell, kind: &str) -> Option<&'static dyn crate::kinds::DiagramKind> {
    shell.kinds.iter().copied().find(|k| k.kind() == kind)
}

/// What New diagram starts from: what the first thing selected stands for
/// ([`archforge_shell_api::editing::stands_for`]).
fn selected_first(session: &archforge_notations::Session) -> Option<Obj> {
    let store = session.doc();
    session.view().selection.first().copied().filter(|o| store.is_alive(*o)).map(|o| archforge_shell_api::editing::stands_for(store, o))
}

/// Opens the New diagram dialog at its first step, the kind: the kind and what it is of start from
/// the selection (the element a kind takes it to be of), else the first kind and its first
/// element, else a new one named like the diagram.
pub fn open_new(shell: &mut Shell) {
    open_new_of(shell, None);
}

/// Opens the New diagram dialog on the kind `kind` when it is given (a group's `+`), at the step
/// after the kind's (its type for a kind with types, else its details), else as `open_new` does, at
/// its first; what the diagram is of starts from the selection when it fits the kind.
pub(crate) fn open_new_of(shell: &mut Shell, kind: Option<&'static dyn crate::kinds::DiagramKind>) {
    let from_group = kind.is_some();
    let Some(session) = shell.session.as_ref() else { return };
    let store = session.doc();
    let from_selection = selected_first(session)
        .and_then(|o| shell.kinds.iter().filter(|k| kind.is_none_or(|w| w.kind() == k.kind())).find_map(|k| k.owner_of(store, o).map(|of| (*k, of))));
    let Some(kind) = from_selection.map(|(k, _)| k).or(kind).or_else(|| shell.kinds.first().copied()) else { return };
    let mut owners = Owners::default();
    owners.read(shell.notation_uis, store, session.token(), kind);
    let owner = from_selection.and_then(|(_, of)| store.uuid(of).ok()).or_else(|| owners.first());
    let name = given_name(store, kind, owner.and_then(|id| store.by_uuid(id)));
    // A group's + has chosen the kind already: the dialog opens on the step after it, Back before
    // it.
    let ty = default_type(kind);
    let step = match (from_group, ty) {
        (false, _) => Step::Kind,
        (true, Some(_)) => Step::Type,
        (true, None) => Step::Details,
    };
    let given = Some(Given::new(&name));
    let of = owners.choice(owner);
    shell.diagrams.new =
        Some(NewDiagram { step, name, given, kind: kind.kind(), ty, of, menu: None, owners, refused: None, opened: true, in_view: None });
    shell.diagrams.notice = None;
}

/// The type a new diagram of `kind` has until another is chosen: its kind's default, the first of
/// its types; none for a kind without types.
fn default_type(kind: &dyn crate::kinds::DiagramKind) -> Option<&'static str> {
    kind.types().first().map(|t| t.key)
}

/// The name the dialog gives a diagram of `owner`: the element's own, for a new one (none) the one
/// its kind says it takes, else a free "Diagram" name.
fn given_name(store: &Store, kind: &dyn crate::kinds::DiagramKind, owner: Option<Obj>) -> String {
    let name = match owner {
        Some(o) => Some(archforge_core::name_of(store, o)).filter(|n| !n.trim().is_empty()),
        None => kind.new_owner_name(store),
    };
    name.unwrap_or_else(|| free_name(store))
}

#[cfg(test)]
thread_local! {
    /// How many times this thread has looked through a model for a free name ([`free_name`]).
    pub(crate) static FREE_NAMES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A "Diagram" name no diagram of the model has. It reads the whole model, so it is asked for only
/// where no other name does.
fn free_name(store: &Store) -> String {
    #[cfg(test)]
    FREE_NAMES.set(FREE_NAMES.get() + 1);
    let taken = store.alive().filter(|o| store.class_of(*o).ok() == Some(DIAGRAM)).map(|d| diagram_name(store, d));
    crate::explorer::fresh_name(&tr("Diagram"), taken, false).unwrap_or_default()
}

/// Creates the diagram the dialog describes: what it is of first when a new one is asked for, then
/// the diagram of it, of the type chosen when its kind has types, opened in the centre. A kind that
/// names the command for a new one
/// ([`DiagramKind::new_owner_command`](crate::kinds::DiagramKind::new_owner_command)) has both made
/// in one undo step. The dialog stays with a refusal and says it, its list closed.
///
/// What the diagram is of is looked for in the model once more. Where a change since the frame began made
/// it another, nothing is made: the dialog shows what it is instead, or asks for another. Renamed or moved
/// it is the same, and the diagram is made under the name the dialog gives by then. A change before that the
/// dialog has followed as the frame began, and Create makes what it shows since: of a new schema or package,
/// where one is taken for the one removed.
pub(crate) fn create(shell: &mut Shell, ctx: &egui::Context) {
    let Some(edit) = shell.diagrams.new.as_mut() else { return };
    edit.menu = None;
    let shown = edit.of.clone();
    follow(shell, ctx);
    let Some(edit) = shell.diagrams.new.clone().filter(|edit| edit.of.is_still(&shown)) else { return };
    let name = edit.name.trim().to_string();
    if name.is_empty() {
        refuse(shell, tr("Name the diagram"));
        return;
    }
    let Some(kind) = kind_named(shell, edit.kind) else { return };
    let fresh_owner = edit.of.element().is_none();
    let mut params = json!({ "kind": kind.kind(), "name": &name });
    if let Some(ty) = edit.ty {
        params["type"] = json!(ty);
    }
    let command = shell.session.as_ref().filter(|_| fresh_owner).and_then(|s| kind.new_owner_command(s.doc(), &name));
    let made = if let Some(command) = command {
        create_with_owner(shell, command, params)
    } else {
        let owner = match edit.of.element() {
            Some(id) => Ok(id.to_string()),
            None => shell.cx(|cx| kind.add_owner(cx, &name)),
        };
        owner.and_then(|owner| {
            params["element"] = json!(&owner);
            let made = run(shell, "diagram.add", params);
            // An owner made for a diagram that was then refused goes again, so nothing is left behind.
            if made.is_err() && fresh_owner {
                let _ = run(shell, "element.remove", json!({ "ids": [owner] }));
            }
            made
        })
    };
    match made {
        Ok(v) => {
            shell.diagrams.new = None;
            if let Some(id) = v.get("id").and_then(|i| i.as_str()).and_then(Uuid::parse) {
                crate::canvas::open(shell, id);
            }
        }
        Err(why) => refuse(shell, why),
    }
}

/// Has the open New diagram dialog say that what it wants is refused, with why.
fn refuse(shell: &mut Shell, why: String) {
    let said = said_of(shell.session.as_ref());
    if let Some(new) = shell.diagrams.new.as_mut() {
        new.refused = Some(Refused { why, wanted: new.wanted(), said });
    }
}

fn said_of(session: Option<&archforge_notations::Session>) -> SaidOf {
    (session.map(archforge_notations::Session::token), crate::i18n::language())
}

/// Makes a new element with `command` and its params, then a diagram of it with `diagram`, the
/// params of `diagram.add` but for the element, as one undo step; either one refused, neither is
/// made. What `diagram.add` answers, or the refusal in plain words ([`crate::panels::refusal`]).
fn create_with_owner(
    shell: &mut Shell,
    (command, owner): (&str, serde_json::Value),
    mut diagram: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let Some(session) = shell.session.as_mut() else { return Err(tr("The model could not be opened")) };
    let made = session.batch(&tr("Add diagram"), |b| {
        diagram["element"] = b.execute(command, &owner)?["id"].clone();
        b.execute("diagram.add", &diagram).map(|_| ())
    });
    made.map(|o| o.value[1].clone()).map_err(|e| crate::panels::refusal(shell.notation_uis, &e))
}

/// Has the open New diagram dialog follow the model ([`NewDiagram::follow`]).
fn follow(shell: &mut Shell, ctx: &egui::Context) {
    let Some(kind) = shell.diagrams.new.as_ref().and_then(|new| kind_named(shell, new.kind)) else { return };
    if let (Some(session), Some(new)) = (shell.session.as_ref(), shell.diagrams.new.as_mut()) {
        new.follow(ctx, shell.notation_uis, session, kind);
    }
}

/// Drops what the store no longer has: the default-deletion dialog of a diagram gone closes, and
/// says so under the tree (AR-652). New diagram follows the model as it is drawn (`follow`).
pub fn retain_valid(state: &mut State, store: &Store) {
    state.collapsed.retain(|id| store.by_uuid(*id).is_some());
    if state.delete.as_ref().is_some_and(|d| !store.by_uuid(d.diagram).is_some_and(|o| store.is_alive(o))) {
        already_deleted(state);
    }
}

/// Closes the default-deletion dialog, its diagram deleted by another hand while it was open, and
/// says under the tree that it was already deleted (AR-652).
pub(crate) fn already_deleted(state: &mut State) {
    if let Some(open) = state.delete.take() {
        state.notice = Some(crate::i18n::fmt(&tr("{name} was already deleted."), &[("name", open.shown_name())]));
    }
}

/// Draws the Diagrams explorer into `r`: the title with `+`, the filter field, the tree and the
/// model behind the open diagram.
pub fn draw(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) {
    let paint = ui.painter().clone();
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    ux::text(&paint, at(20.0, 25.0), &tr("Diagrams").to_uppercase(), types::EYEBROW, p.text, Some((r.width() - 80.0).max(0.0)));
    let add = Rect::from_min_size(pos2(r.right() - 40.0, r.top() + 20.0), Vec2::splat(24.0));
    ux::icon_in(&paint, Rect::from_center_size(add.center(), Vec2::splat(16.0)), &icons::PLUS, p.text_secondary);
    let live = shell.session.is_some() && !shell.looking_only();
    if control(shell, ui, "workspace.diagrams.add", "button", add, live).on_hover_text(tr("New diagram")).clicked() {
        open_new(shell);
    }
    filter_field(shell, ui, p, Rect::from_min_max(at(16.0, 65.0), pos2(r.right() - 16.0, r.top() + 97.0)));
    let Tree { rows, cut } = match &shell.session {
        Some(s) => rows(s.doc(), &shell.diagrams, shell.kinds),
        None => Tree::default(),
    };
    let active = shell.canvas.active;
    let notice = shell.diagrams.notice.clone();
    let tree = Rect::from_min_max(at(0.0, FIRST_ROW - 12.0), r.max);
    let over = tree.with_max_y(r.bottom() - FOOTER_LINE);
    let fits = |words: &String| crate::explorer::refusal_fits(ui, p, words, over, ROW, ROWS_OVER_REFUSAL);
    let footer = active.is_some() && notice.as_ref().is_none_or(fits);
    let tree = if footer { over } else { tree };
    // Why a diagram stays, under the tree and above the footer, whole (AR-644, AR-1013).
    let tree = crate::explorer::refusal_at_foot(ui, p, &mut shell.registry, "workspace.diagrams.notice", notice.as_deref(), tree, ROW);
    // Under the groups, while no group holds a diagram: no diagram yet, or none matching.
    if rows.iter().all(|row| row.count == 0) {
        let empty = if Typed::trimmed(&shell.diagrams.filter).is_empty() { tr("No diagrams yet") } else { tr("Nothing matches the filter") };
        let y = FIRST_ROW + rows.len() as f32 * ROW;
        ux::text(&paint, at(36.0, y), &empty, types::SMALL, p.text_muted, Some((r.width() - 52.0).max(0.0)));
    }
    // The rows scroll under the filter; the diagram newly opened is brought into view.
    let follow = active.and_then(|a| rows.iter().position(|row| row.id == a).zip(Some(a)));
    let tail = if cut { 40.0 } else { 12.0 };
    let wheel = !shell.diagrams.dialog_open();
    // The rows and a group's + take the keyboard, and the tree follows it (AR-478).
    let ids = |i: usize| {
        let row = &rows[i];
        let add = if let Kind::Group(k) = row.kind { Some(widgets::egui_id(&add_id(k))) } else { None };
        std::iter::once(widgets::egui_id(&row_id(row))).chain(add).collect()
    };
    crate::explorer::follow_keys(ui, rows.len(), ids, (tree, r.top() + FIRST_ROW, ROW), &mut shell.diagrams.scroll);
    let offset = crate::explorer::scroll_tree(ui, p, tree, r.top() + FIRST_ROW, rows.len(), ROW, tail, wheel, follow, &mut shell.diagrams.scroll);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
    clip.set_clip_rect(tree);
    for (i, row) in rows.iter().enumerate() {
        let y = r.top() + FIRST_ROW + i as f32 * ROW - offset;
        // A row past either edge is laid out too, so that Tab and Shift+Tab reach it; only what
        // shows is listed.
        if y + ROW_HEIGHT + ROW < tree.top() || y - 7.0 - ROW > tree.bottom() {
            continue;
        }
        tree_row(shell, &mut clip, p, r, y, row, active == Some(row.id));
    }
    crate::explorer::keys_moved(ui, &shell.diagrams.scroll);
    if cut {
        let y = r.top() + FIRST_ROW + rows.len() as f32 * ROW - offset;
        ux::text(
            &clip.painter().clone(),
            pos2(r.left() + 36.0, y),
            &tr("Narrow the filter to see more"),
            types::SMALL,
            p.text_muted,
            Some((r.width() - 52.0).max(0.0)),
        );
    }
    if footer {
        footer_lines(shell, &paint, p, r);
    }
    row_menu(shell, ui, p);
    // One said or gone since it was laid out shows in the next frame.
    if shell.diagrams.notice != notice {
        ui.ctx().request_repaint();
    }
}

/// The model behind the open diagram: the project and where the element the diagram is of sits.
fn footer_lines(shell: &Shell, paint: &egui::Painter, p: &Palette, r: Rect) {
    let Some(session) = shell.session.as_ref() else { return };
    let store = session.doc();
    let Some(d) = shell.canvas.active.and_then(|id| store.by_uuid(id)) else { return };
    let project = shell.project.as_ref().map(|o| o.name.clone()).unwrap_or_default();
    let trail = owner_of(store, d).map_or_else(|| project.clone(), |s| trail(store, &project, s));
    paint.rect_filled(Rect::from_min_size(pos2(r.left() + 16.0, r.bottom() - FOOTER_LINE), vec2((r.width() - 32.0).max(0.0), 1.0)), 0.0, p.border);
    let room = Some((r.width() - 40.0).max(0.0));
    ux::text(
        paint,
        pos2(r.left() + 20.0, r.bottom() - FOOTER_TITLE),
        &tr("Model behind this diagram").to_uppercase(),
        types::EYEBROW,
        p.text_muted,
        room,
    );
    ux::text(paint, pos2(r.left() + 20.0, r.bottom() - FOOTER_TEXT), &trail, types::UI, p.text, room);
}

/// The filter field: a real text field narrowing the tree as it is typed.
fn filter_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, field: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 8.0, p.page);
    paint.rect_stroke(field, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_mid(&paint, pos2(field.left() + 17.0, field.center().y), &icons::SEARCH, p.text_secondary);
    widgets::record_visible(ui, &mut shell.registry, "workspace.diagrams.filter", "field", field);
    let inner = crate::panels::field_inner(ui, field.with_min_x(field.left() + 22.0));
    let edit = egui::TextEdit::singleline(&mut shell.diagrams.filter)
        .id(widgets::egui_id("workspace.diagrams.filter"))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .hint_text(egui::RichText::new(tr("Filter diagrams…")).color(p.text_secondary).font(types::SMALL.font()))
        .char_limit(MAX_NAME)
        .desired_width(inner.width());
    let _ = ui.put(inner, edit).accessible_name(tr("Filter diagrams…"));
}

/// The automation id of the `+` of the group of diagrams of `kind`.
pub(crate) fn add_id(kind: &str) -> String {
    format!("workspace.diagrams.group.{kind}.add")
}

/// The automation id of a row's own control.
pub(crate) fn row_id(row: &Row) -> String {
    match row.kind {
        Kind::Group(kind) => format!("workspace.diagrams.group.{kind}"),
        // A folder may show in two groups: each row its own control.
        Kind::Folder(kind) => format!("workspace.diagrams.group.{kind}.folder.{}", row.id),
        Kind::Diagram => format!("workspace.diagrams.row.{}", row.id),
    }
}

/// One row: its chevron, icon and name; a click on a diagram opens it, on a folder or a group
/// folds it, unless a typed filter holds them all open. A group also shows how many diagrams it
/// holds and, for a kind the shell knows, a `+` that opens the New diagram dialog on that kind; a
/// diagram's hover text says where what it is of sits, and a diagram of a kind with types says its
/// type at the row's right, muted (AR-957). A screen reader names a row by its name, then the count
/// or the type at its right, and what tells it from one named alike in another group where the row
/// shows neither: a diagram without a type says its kind, a folder and a `+` their group; and it
/// hears whether a folder or a group that folds is open (AR-1051).
fn tree_row(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, column: Rect, y: f32, row: &Row, is_active: bool) {
    let paint = ui.painter().clone();
    let indent = row.depth as f32 * INDENT;
    let hit = Rect::from_min_max(pos2(column.left() + 8.0, y - 7.0), pos2(column.right() - 8.0, y - 7.0 + ROW_HEIGHT));
    if is_active {
        paint.rect_filled(hit, 6.0, p.accent_tint);
    }
    let known = |kind: &str| shell.kinds.iter().copied().find(|k| k.kind() == kind);
    let label = row.label.clone();
    let ty = match (row.kind, shell.session.as_ref()) {
        (Kind::Diagram, Some(s)) => archforge_shell_api::kinds::diagram_type(shell.kinds, s.doc(), row.obj).map(|t| (t.word)()),
        _ => None,
    };
    let count = if matches!(row.kind, Kind::Group(_)) { row.count.to_string() } else { String::new() };
    let of = match (row.kind, shell.session.as_ref()) {
        (Kind::Diagram, Some(s)) => crate::kinds::diagram_word(shell.kinds, s.doc(), row.obj),
        (Kind::Folder(kind), _) => known(kind).map(|k| k.group_word()),
        _ => None,
    };
    let said = widgets::row_name([label.as_str(), &count, of.as_deref().unwrap_or_default()]);
    let id = row_id(row);
    let mut resp = control(shell, ui, &id, "row", hit, true).accessible_name(said);
    if row.kind == Kind::Diagram
        && let Some(s) = shell.session.as_ref()
        && let Some(of) = owner_of(s.doc(), row.obj)
    {
        let project = shell.project.as_ref().map(|o| o.name.clone()).unwrap_or_default();
        resp = resp.on_hover_text(trail(s.doc(), &project, of));
    }
    // A typed filter opens every group and folder, so none folds or says it could until it is cleared.
    let folds = row.expandable && Typed::trimmed(&shell.diagrams.filter).is_empty();
    if folds {
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_expanded(row.expanded));
    }
    if row.expandable {
        let chevron = Rect::from_center_size(pos2(column.left() + 21.0 + indent, hit.center().y), Vec2::splat(16.0));
        ux::icon_in(&paint, chevron, if row.expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, p.text_secondary);
    }
    let ink = if is_active { p.accent } else { p.text };
    let mid = hit.center().y;
    let icon_ink = if is_active { p.accent } else { p.text_secondary };
    let icon = match (row.kind, shell.session.as_ref()) {
        (Kind::Diagram, Some(s)) => crate::kinds::diagram_icon(shell.kinds, s.doc(), row.obj),
        (Kind::Diagram, None) => &icons::ER_DIAGRAM,
        (Kind::Group(kind), _) => known(kind).map_or(&icons::FOLDER, |k| k.icon()),
        (Kind::Folder(_), _) => &icons::FOLDER,
    };
    ux::icon_mid(&paint, pos2(column.left() + 38.5 + indent, mid), icon, icon_ink);
    let name_x = column.left() + 53.0 + indent;
    // A group keeps room at its right for its count and its +; a diagram's type, room for its words,
    // at most half the row's after the icon, cut at their end past it.
    let mut room = if matches!(row.kind, Kind::Group(_)) { 70.0 } else { 16.0 };
    if let Some(word) = ty {
        let g = ux::galley(&paint, &word, types::SMALL, p.text_muted, Some(((column.right() - name_x) / 2.0).max(0.0)));
        let at = pos2(column.right() - room - g.size().x, mid - g.size().y / 2.0);
        room += g.size().x + 12.0;
        paint.galley(at, g, p.text_muted.into());
    }
    ux::text_mid(&paint, name_x, mid, &label, types::UI, ink, Some((column.right() - room - name_x).max(0.0)));
    let mut add = None;
    if let Kind::Group(kind) = row.kind {
        ux::text_mid(&paint, column.right() - 62.0, mid, &count, types::SMALL, p.text_muted, Some(20.0));
        if let Some(k) = known(kind) {
            let plus = Rect::from_center_size(pos2(column.right() - 29.0, mid), Vec2::splat(24.0));
            ux::icon_in(&paint, Rect::from_center_size(plus.center(), Vec2::splat(16.0)), &icons::PLUS, p.text_secondary);
            let live = shell.session.is_some() && !shell.looking_only();
            let (key, word) = (add_id(kind), tr("New diagram"));
            let said = widgets::row_name([word.as_str(), &row.label]);
            let resp = control(shell, ui, &key, "button", plus, live).on_hover_text(word);
            // The tooltip is the start of its name, so it is no description beside it.
            resp.ctx.accesskit_node_builder(resp.id, |node| node.clear_description());
            if widgets::name_control(resp, &said, (!live).then(|| off_words(shell)).as_deref()).clicked() {
                add = Some(k);
            }
        }
    }
    if let Some(k) = add {
        open_new_of(shell, Some(k));
        return;
    }
    // A dialog over the window takes the keys from the rows behind it.
    if row.kind == Kind::Diagram && !shell.looking_only() && !shell.diagrams.dialog_open() {
        row_keys(shell, ui, &resp, row.id, hit);
    }
    if resp.clicked() {
        match row.kind {
            Kind::Group(_) | Kind::Folder(_) if !folds => {}
            Kind::Group(kind) => {
                if row.expanded {
                    shell.diagrams.folded.insert(kind);
                } else {
                    shell.diagrams.folded.remove(kind);
                }
            }
            Kind::Folder(_) => {
                if row.expanded {
                    shell.diagrams.collapsed.insert(row.id);
                } else {
                    shell.diagrams.collapsed.remove(&row.id);
                }
            }
            Kind::Diagram => {
                shell.diagrams.notice = None;
                crate::canvas::open(shell, row.id);
            }
        }
    }
}

/// A diagram row's own keys and its menu (AR-644): on the focused row, Delete or Backspace pressed
/// alone deletes the diagram, the menu key or ⇧F10 opens its menu under it; a right click opens the
/// menu where it was pressed. The menu takes the keys while it is open, so the row gives the
/// keyboard up.
fn row_keys(shell: &mut Shell, ui: &egui::Ui, resp: &egui::Response, id: Uuid, hit: Rect) {
    let mut at = None;
    if resp.has_focus() && shell.diagrams.menu.is_none() {
        let shift_f10 = crate::actions::Keys { modifiers: egui::Modifiers::SHIFT, key: egui::Key::F10 };
        let (delete, menu) = ui.input_mut(|k| {
            let delete = crate::actions::take_alone(k, egui::Key::Delete) || crate::actions::take_alone(k, egui::Key::Backspace);
            (delete, crate::actions::take_alone(k, egui::Key::Menu) || crate::actions::take(k, &shift_f10))
        });
        if delete {
            delete_diagram(shell, id);
            return;
        }
        at = menu.then(|| (pos2(hit.left() + 45.0, hit.bottom()), true));
    }
    if resp.secondary_clicked() {
        at = Some((ui.input(|i| i.pointer.interact_pos()).unwrap_or(hit.center()), false));
    }
    if let Some((at, reached)) = at {
        ui.memory_mut(|m| m.surrender_focus(resp.id));
        shell.diagrams.menu = Some(RowMenu { diagram: id, at, reached });
    }
}

/// Why the diagram `d` is not deleted from the explorer, in the user's words, as the notations of
/// `uis` say a refusal: another element's binding names it as its default, which no replacement
/// mends ([`archforge_diagram::defaults`]). Its own element's default is no such diagram: the
/// default-deletion dialog asks for its replacement (AR-646).
pub(crate) fn kept_because(uis: &[&'static dyn NotationUi], store: &Store, d: Obj) -> Option<String> {
    if crate::diagram_delete::owner_of_default(store, d).is_some() {
        return None;
    }
    let refused = archforge_diagram::defaults::diagram_removal_problem(store, d, "diagram", |_| false)?;
    Some(refused.reason.as_ref().and_then(|r| crate::panels::said(uis, r)).unwrap_or(refused.message))
}

/// Deletes the diagram `id` at once, as one undo step, and says so in a toast with Undo; what it
/// showed stays in the model. Its own element's default opens the default-deletion dialog instead
/// (AR-646); a default another element's binding names is kept: the engine refuses it, and its
/// reason is said under the tree.
pub(crate) fn delete_diagram(shell: &mut Shell, id: Uuid) {
    shell.diagrams.menu = None;
    shell.diagrams.notice = None;
    let Some(store) = shell.session.as_ref().map(|s| s.doc()).filter(|_| !shell.looking_only()) else { return };
    let Some(d) = store.by_uuid(id).filter(|d| store.is_alive(*d) && store.class_of(*d).ok() == Some(DIAGRAM)) else { return };
    if crate::diagram_delete::owner_of_default(store, d).is_some() {
        crate::diagram_delete::open(shell, id);
        return;
    }
    let name = subject_name(store, d);
    match run(shell, "diagram.remove", json!({ "diagram": id.to_string() })) {
        Ok(_) => deleted(shell, &name),
        Err(e) => shell.diagrams.notice = Some(e),
    }
}

/// Says that the diagram `name` was deleted, in the toast with Undo for the step just taken.
pub(crate) fn deleted(shell: &mut Shell, name: &str) {
    let text = crate::i18n::fmt(&tr("{name} deleted"), &[("name", name)]);
    let undo_label = shell.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
    shell.canvas.toast = Some(crate::canvas::Toast { text, until: shell.frames.saturating_add(300), undo_label });
}

/// The open row menu, at the place it was asked for and inside the window: Delete diagram, with
/// its key, or off with the reason when the diagram is an element's default. ↓ and ↑ reach the row,
/// Enter picks it and Escape closes the menu and gives the row the keyboard back, each pressed
/// alone; a press elsewhere closes it.
fn row_menu(shell: &mut Shell, ui: &egui::Ui, p: &Palette) {
    let Some(menu) = shell.diagrams.menu.clone() else { return };
    let store = shell.session.as_ref().map(|s| s.doc());
    let alive = store.and_then(|st| st.by_uuid(menu.diagram).filter(|d| st.is_alive(*d)).map(|d| (st, d)));
    let Some((store, d)) = alive.filter(|_| !shell.looking_only()) else {
        shell.diagrams.menu = None;
        return;
    };
    let why = kept_because(shell.notation_uis, store, d);
    let (down_up, enter, escape) = ui.input_mut(|i| {
        let down_up = crate::actions::take_alone(i, egui::Key::ArrowDown) | crate::actions::take_alone(i, egui::Key::ArrowUp);
        (down_up, crate::actions::take_alone(i, egui::Key::Enter), crate::actions::take_alone(i, egui::Key::Escape))
    });
    let row_id = widgets::egui_id(&format!("workspace.diagrams.row.{}", menu.diagram));
    if escape {
        shell.diagrams.menu = None;
        ui.memory_mut(|m| m.request_focus(row_id));
        return;
    }
    let reached = why.is_none() && (menu.reached || down_up);
    let window = ui.ctx().content_rect();
    let size = vec2(MENU_WIDTH, 8.0 + MENU_ROW);
    let x = menu.at.x.min(window.right() - size.x - 8.0).max(window.left() + 8.0);
    let m = Rect::from_min_size(pos2(x, menu.at.y.min(window.bottom() - size.y - 8.0).max(window.top() + 8.0)), size);
    let (key, label) = (crate::chat_delete::delete_key(ui.ctx()), tr("Delete diagram"));
    let p2 = *p;
    let clicked = ux::overlay(ui, widgets::egui_id("workspace.diagrams.contextMenu.layer"), m, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, m, 8.0, p2.shadow);
        paint.rect_filled(m, 8.0, p2.surface);
        paint.rect_stroke(m, 8.0, Stroke::new(1.0, p2.border), StrokeKind::Inside);
        let row = Rect::from_min_size(m.min + vec2(4.0, 4.0), vec2(m.width() - 8.0, MENU_ROW));
        let id = "workspace.diagrams.contextMenu.delete";
        let resp = match &why {
            None => control(shell, ui, id, "menu-item", row, true),
            Some(why) => {
                widgets::record_visible(ui, &mut shell.registry, id, "menu-item", row);
                let resp = ui.interact(row, widgets::egui_id(id), Sense::hover());
                ui.ctx().accesskit_node_builder(widgets::egui_id(id), |node| {
                    node.set_role(egui::accesskit::Role::MenuItem);
                    node.set_disabled();
                    node.set_description(why.clone());
                });
                resp.on_hover_text(why.as_str())
            }
        }
        .accessible_name(label.as_str());
        if why.is_none() && (resp.hovered() || reached) {
            paint.rect_filled(row, 5.0, p2.accent_tint);
        }
        let detail = ux::galley(&paint, key, types::CAPTION, p2.text_muted, None);
        let dw = detail.size().x;
        paint.galley(pos2(row.right() - 10.0 - dw, row.center().y - detail.size().y / 2.0), detail, p2.text_muted.into());
        let ink = if why.is_none() { p2.danger } else { p2.text_muted };
        ux::text_mid(&paint, row.left() + 10.0, row.center().y, &label, types::SMALL, ink, Some((row.width() - 28.0 - dw).max(0.0)));
        why.is_none() && resp.clicked()
    });
    if clicked || (enter && reached) {
        delete_diagram(shell, menu.diagram);
        return;
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos)));
    shell.diagrams.menu = (!outside).then_some(RowMenu { reached, ..menu });
}

// The New diagram dialog. What its fields, keys and buttons do follows seven rules, each kept in one
// place:
//
// - A key. The dialog is given one at a time, before anything of a frame is drawn, and Enter, Space
//   and Escape held down count once ([`dialog_keys`](crate::dialog_keys)). So a step reads its keys as
//   if there were no other: the control that has the keyboard as the frame begins is the one a press
//   is for, and what a press leads to is not pressed with it.
// - The keyboard. Tab and Shift+Tab take it round the step's own controls ([`walk`]). On a button, a
//   card or the select Enter is that control's own press. In the name it is Create; on a step of cards,
//   with no button reached, it goes on ([`cards_step`]). An arrow key on such a step moves the choice,
//   and the keyboard with it, so Enter never goes on with another card than the one marked. The details
//   give it to the name as they open, whichever way that is, and again after a Create that makes
//   nothing, but for one that has nothing to be of: that gives it to the field that asks for another.
// - The name. It is the dialog's to give until the user types one, and again once the field is
//   emptied ([`NewDiagram::give_name`]): a name typed is never replaced, whatever it says and
//   whichever kind is chosen, and one given always is, by the kind chosen next and, for a kind whose
//   name follows it, by what the diagram is of. As long as the field holds the name given, that is brought
//   in line, so while one is composed it waits for that to be called off. What is typed next goes on at the
//   end of the name given, or, given while the field has the keyboard, where the cursor or the selection
//   was ([`selected_in`]). A key that changes nothing types nothing, nor does a composition called off
//   ([`typed_in`]). Its undo is the user's: it goes back to what the dialog opened with, what it brings back
//   is typed, and it goes with the dialog.
// - What the diagram is of ([`Of`]). It is followed as the model changes ([`Owners::follow`]): renamed or
//   moved, it stays chosen. Removed, it is another only where the kind does not ask: a new one. Where the
//   kind asks, nothing is chosen from then on, the name stays, the dialog says what was removed, in place of
//   any refusal, and Create makes nothing, until the person picks another; an undo that brings it back picks
//   nothing. The project's own package ([`Of::Home`]) is the exception: it stays chosen as such, made or not,
//   also where a switch of the branch or a restore brings another one. Another kind picks what it is of anew.
// - A refusal. It is Create's last answer, to just what was wanted, and is shown while the dialog wants that
//   ([`NewDiagram::refusal`]), until Back leaves the details. It was judged against one model and said in one
//   language. Once either is another, a refusal on screen stays, as most changes have no bearing on it and
//   words that go by themselves would read as a yes; one that is not on screen, or leaves it after, is
//   forgotten ([`NewDiagram::follow`]). So none comes back that may hold no more. The next Create judges anew.
// - The list of what the diagram is of ([`Owners`]). It opens at the element chosen. While it is open
//   its field keeps the keyboard, so no key reaches a control behind it: the arrows and Tab go round
//   its rows, Enter picks the one reached, and what is typed narrows it where the kind tells its
//   elements apart; elsewhere Space picks as Enter does. A pick, Escape, a press elsewhere and a second
//   press of its field close it, the first two leaving the keyboard with the field; Create and Back
//   close it too, so it is open over the details alone, and what Create answers is seen at once. A change of
//   the model leaves it open and narrowed as it is, one that removes what was chosen too.
// - The cards. They stand side by side while each shows its name whole, else one above the other, as
//   high as the longest of their sentences needs, and scroll where the window is too low for them
//   ([`lay_cards`]); the title and the buttons always show. The card the keys choose or reach is
//   brought into view, and the one chosen again whenever the cards come to stand otherwise, as in a
//   window made smaller.

/// The dialog's controls that a step's keyboard walk names ([`walk`]).
const NAME: &str = "workspace.new-diagram.name";
const NOTICE: &str = "workspace.new-diagram.notice";
const OWNER: &str = "workspace.new-diagram.schema";
const BACK: &str = "workspace.new-diagram.back";
const CONTINUE: &str = "workspace.new-diagram.continue";
const CREATE: &str = "workspace.new-diagram.create";
const CANCEL: &str = "workspace.new-diagram.cancel";

/// Draws the New diagram dialog over the window while it is open.
pub(crate) fn new_dialog(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette) {
    if shell.diagrams.new.is_none() {
        // What the name's field keeps of what was typed is the closed dialog's, not the next one's.
        ui.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(widgets::egui_id(NAME)));
        return;
    }
    follow(shell, ui.ctx());
    let window = ui.ctx().content_rect();
    let p = *p;
    let title = step_title(shell);
    let area = egui::Area::new(widgets::egui_id("workspace.new-diagram")).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        // The layer covers the window, so the mouse wheel over the dialog is the dialog's.
        ui.set_min_size(window.size());
        let paint = ui.painter().clone();
        paint.rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, widgets::egui_id("workspace.new-diagram.veil"));
        // Under a dialog over this one, such as About from the native menu, the keys are that one's.
        let own = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        new_dialog_body(shell, ui, &p, &paint, window);
        if own {
            crate::dialog_keys::one_at_a_time(ui.ctx(), shell.diagrams.new.is_some().then(|| widgets::egui_id(NAME)));
        }
    });
}

/// The title of the New diagram dialog's step: what it makes, as far as it is chosen, which is the
/// dialog's name to a screen reader too.
fn step_title(shell: &Shell) -> String {
    let Some(n) = shell.diagrams.new.as_ref().filter(|n| n.step != Step::Kind) else { return tr("New diagram") };
    let Some(kind) = kind_named(shell, n.kind) else { return tr("New diagram") };
    let ty = kind.types().iter().find(|t| n.step == Step::Details && Some(t.key) == n.ty);
    ty.map_or_else(|| kind.new_word(), |t| (t.new_word)())
}

fn new_dialog_body(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, paint: &egui::Painter, window: Rect) {
    match shell.diagrams.new.as_ref().map(|n| n.step) {
        Some(Step::Kind) => kind_step(shell, ui, p, paint, window),
        Some(Step::Type) => type_step(shell, ui, p, paint, window),
        Some(Step::Details) => details_step(shell, ui, p, paint, window),
        None => {}
    }
}

/// The dialog's frame of `size` in the middle of `window`, with its title and the step under it. The
/// title is read out as the dialog's heading and the step as the text it is, each found where it is
/// painted.
fn dialog_frame(ui: &egui::Ui, paint: &egui::Painter, p: &Palette, window: Rect, size: Vec2, title: &str, step: &str) -> Rect {
    // Where the window is less high than the dialog, the buttons at its foot stay in it.
    let centre = window.center() - vec2(0.0, ((size.y - window.height()) / 2.0).max(0.0));
    let dialog = Rect::from_center_size(centre, size);
    ux::shadow(paint, dialog, 10.0, p.shadow);
    paint.rect_filled(dialog, 10.0, p.surface);
    paint.rect_stroke(dialog, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    let width = Some((size.x - 40.0).max(0.0));
    let drawn = ux::text(paint, dialog.min + vec2(20.0, 20.0), title, types::CARD_TITLE, p.text, width);
    ui.interact(drawn, widgets::egui_id("workspace.new-diagram.title"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
    let drawn = ux::text(paint, dialog.min + vec2(20.0, 46.0), step, types::SMALL, p.text_secondary, width);
    widgets::name_text(ui.interact(drawn, widgets::egui_id("workspace.new-diagram.step"), Sense::hover()), step);
    dialog
}

/// Back at the dialog's left, as wide as its word needs beside the arrow; whether it is pressed.
fn back_button(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, dialog: Rect) -> bool {
    let label = tr("Back");
    let word = ux::galley(paint, &label, types::SMALL, p.text, None);
    let b = Rect::from_min_size(pos2(dialog.left() + 20.0, dialog.bottom() - 48.0), vec2(28.0 + word.size().x + 12.0, 28.0));
    paint.rect_filled(b, 6.0, p.field);
    ux::icon_mid(paint, pos2(b.left() + 16.0, b.center().y), &icons::CHEVRON_LEFT, p.text);
    paint.galley(pos2(b.left() + 28.0, b.center().y - word.size().y / 2.0), word, p.text.into());
    let resp = control(shell, ui, BACK, "button", b, true).accessible_name(label);
    if resp.has_focus() {
        paint.rect_stroke(b.expand(2.0), 8.0, Stroke::new(2.0, p.focus), StrokeKind::Outside);
    }
    resp.clicked()
}

/// The dialog's buttons from the right edge leftwards, each `(id, label, primary)`; the one
/// clicked.
fn buttons(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, dialog: Rect, row: &[(&str, String, bool)]) -> Option<usize> {
    let mut x = dialog.right() - 20.0;
    let mut clicked = None;
    for (i, (id, label, primary)) in row.iter().enumerate() {
        // Laid out in the ink it is drawn in: a galley keeps the colour it was laid out with.
        let ink = if *primary { p.on_accent } else { p.text };
        let g = ux::galley(paint, label, types::SMALL, ink, None);
        let b = Rect::from_min_max(pos2(x - g.size().x - 24.0, dialog.bottom() - 48.0), pos2(x, dialog.bottom() - 20.0));
        paint.rect_filled(b, 6.0, if *primary { p.accent_fill } else { p.field });
        paint.galley(b.min + vec2(12.0, (b.height() - g.size().y) / 2.0), g, ink.into());
        let resp = control(shell, ui, id, "button", b, true).accessible_name(label.as_str());
        if resp.has_focus() {
            paint.rect_stroke(b.expand(2.0), 8.0, Stroke::new(2.0, p.focus), StrokeKind::Outside);
        }
        if resp.clicked() {
            clicked = Some(i);
        }
        x = b.left() - 8.0;
    }
    clicked
}

/// Takes the keyboard round `stops`, the controls it can reach now in Tab's order, before any of them
/// is drawn: a step on for Tab, a step back for Shift+Tab, from the last to the first and back. The
/// toolkit's own walk, which would take Shift+Tab a frame later, goes nowhere then.
fn walk(ui: &egui::Ui, stops: &[egui::Id]) {
    // Under a dialog over this one the keyboard is that one's.
    if !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        return;
    }
    let Some(by) = take_step(ui, false) else { return };
    let focused = ui.memory(|m| m.focused());
    // From nowhere, a step on is the first stop and a step back the last.
    let from = stops.iter().position(|stop| Some(*stop) == focused).map_or(if by > 0 { -1 } else { 0 }, usize::cast_signed);
    let to = (from + by).rem_euclid(stops.len().cast_signed().max(1)).cast_unsigned();
    ui.memory_mut(|m| {
        m.move_focus(egui::FocusDirection::None);
        if let Some(stop) = stops.get(to) {
            m.request_focus(*stop);
        }
    });
}

/// Takes the frame's keys that step round the dialog's controls, or the rows of an open `list`, and
/// gives the step ([`step`]).
fn take_step(ui: &egui::Ui, list: bool) -> Option<isize> {
    let mut by = None;
    ui.input_mut(|i| {
        i.events.retain(|e| {
            let step = step(e, list);
            by = by.or(step);
            step.is_none()
        });
    });
    by
}

/// The step the press `e` takes: on for Tab, back for Shift+Tab, and so for the down and up arrows in an
/// open `list`; none for any other event, or with another modifier.
fn step(e: &egui::Event, list: bool) -> Option<isize> {
    use egui::Key;
    let egui::Event::Key { key, pressed: true, modifiers, .. } = e else { return None };
    match key {
        Key::Tab if !modifiers.any() => Some(1),
        Key::Tab if modifiers.shift_only() => Some(-1),
        Key::ArrowDown if list => Some(1),
        Key::ArrowUp if list => Some(-1),
        _ => None,
    }
}

/// How high the card of a kind or a type is at least: its sketch, its name and what its diagrams show.
pub(crate) const CARD: f32 = 196.0;
/// Where the sentence of what they show begins in it, and the room under the sentence at least.
pub(crate) const CARD_WORDS: f32 = 148.0;
pub(crate) const CARD_BELOW: f32 = 16.0;
/// The space between two cards.
pub(crate) const CARD_GAP: f32 = 16.0;
/// How wide a card is at least, in a window with room for it.
const CARD_ROOM: f32 = 240.0;
/// How narrow a card may get beside the others, where its name needs no more.
pub(crate) const CARD_LEAST: f32 = 160.0;
/// How wide the dialog is at most with its cards one above the other.
const STACKED: f32 = 560.0;
/// What stands over the cards, the title and the step, and under them, the buttons.
pub(crate) const CARDS_TOP: f32 = 76.0;
pub(crate) const CARDS_FOOT: f32 = 72.0;
/// Around the cards inside what they scroll in, so that a card's focus ring is not cut.
const CARD_RING: f32 = 4.0;

/// How a step's cards stand in a window (`lay_cards`): the dialog's width, a card's size, whether
/// they stand one above the other, how high they are together and how much of it shows at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Laid {
    pub width: f32,
    pub card: Vec2,
    pub stacked: bool,
    pub height: f32,
    pub shown: f32,
}

/// How `count` cards stand in a window of size `window`, the longest of their names `name` wide and
/// the longest of their sentences as high as `words` says for the width it is set in: side by side
/// while that leaves each the room for its name and no less than [`CARD_LEAST`], else one above the
/// other; the dialog 640 px wide, wider where the cards would have less than [`CARD_ROOM`] or cut a
/// name short, inside the window. The cards are all as high as the longest sentence needs, with
/// [`CARD_BELOW`] under it. What shows of them leaves the window room for the title and the buttons.
pub(crate) fn lay_cards(window: Vec2, count: usize, name: f32, words: impl Fn(f32) -> f32) -> Laid {
    let count = count.max(1) as f32;
    let gaps = CARD_GAP * (count - 1.0);
    let named = name.ceil() + 32.0;
    let room = (window.x - 32.0).max(240.0);
    let wanted = (40.0 + CARD_ROOM.max(named) * count + gaps).max(640.0).min(room);
    let beside = (wanted - 40.0 - gaps) / count;
    let stacked = count > 1.0 && beside < named.max(CARD_LEAST);
    let (width, across) = if stacked { (room.min(STACKED), room.min(STACKED) - 40.0) } else { (wanted, beside) };
    let card = vec2(across, CARD.max(CARD_WORDS + words(words_width(across)).ceil() + CARD_BELOW));
    let height = if stacked { card.y * count + gaps } else { card.y };
    let shown = height.min((window.y - 32.0 - CARDS_TOP - CARDS_FOOT).max(0.0));
    Laid { width, card, stacked, height, shown }
}

/// How wide the words of a card `card` wide are.
fn words_width(card: f32) -> f32 {
    (card - 32.0).max(0.0)
}

/// The sentence of what a card's diagrams show, laid out whole in the card's `width` for its words.
fn sentence(paint: &egui::Painter, p: &Palette, text: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    ux::galley_rows(paint, text, types::CAPTION, p.text_secondary, Some(width), usize::MAX)
}

/// A card of a step that chooses among cards: its automation id, its name, what its diagrams show,
/// and the sketch of one of them.
struct Card {
    id: String,
    word: String,
    description: String,
    sketch: Box<dyn Fn(&egui::Painter, &Palette, Rect)>,
}

/// What a step of cards was asked this frame: the card picked, by its place, and whether to go on
/// with it (a double click on it); going on with the card chosen (Continue, or Enter), back to the
/// step before, or away with nothing made (Cancel, or Escape).
#[derive(Default)]
struct Asked {
    pick: Option<usize>,
    go_on: bool,
    back: bool,
    cancel: bool,
}

/// A step of the dialog that chooses among `cards`, the `chosen` one marked, under `title` and
/// `step`: a click picks a card and the arrow keys move the pick; a double click on a card, Enter
/// or Continue goes on with it; Back, where `back` asks for it, returns to the step before; Cancel
/// or Escape closes. The cards stand as [`lay_cards`] says.
#[allow(clippy::too_many_arguments, reason = "a step is drawn from its words, its cards, the one chosen and whether it has a Back")]
fn cards_step(
    shell: &mut Shell,
    ui: &mut egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    window: Rect,
    (title, step): (&str, &str),
    cards: &[Card],
    chosen: usize,
    back: bool,
) -> Asked {
    let longest = cards.iter().map(|c| ux::galley(paint, &c.word, types::UI_STRONG, p.text, None).size().x).fold(0.0, f32::max);
    let words = |width: f32| cards.iter().map(|c| sentence(paint, p, &c.description, width).size().y).fold(0.0, f32::max);
    let laid = lay_cards(window.size(), cards.len(), longest, words);
    let mut stops: Vec<egui::Id> = cards.iter().map(|c| widgets::egui_id(&c.id)).collect();
    stops.extend(back.then_some(BACK).into_iter().chain([CONTINUE, CANCEL]).map(widgets::egui_id));
    walk(ui, &stops);
    let dialog = dialog_frame(ui, paint, p, window, vec2(laid.width, CARDS_TOP + laid.shown + CARDS_FOOT), title, step);
    let mut asked = Asked::default();
    // The card chosen is brought into view as the step opens, as the keys move the choice, and as the
    // cards come to stand otherwise.
    let here = shell.diagrams.new.as_ref().map(|n| (n.step, chosen, laid));
    let moved = shell.diagrams.new.as_mut().is_some_and(|n| std::mem::replace(&mut n.in_view, here) != here);
    let view = Rect::from_min_size(dialog.min + vec2(20.0, CARDS_TOP), vec2(laid.width - 40.0, laid.shown)).expand(CARD_RING);
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(view).layout(egui::Layout::top_down(egui::Align::Min)));
    body.set_clip_rect(view.intersect(ui.clip_rect()));
    body.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    let scroll = egui::ScrollArea::vertical().id_salt(widgets::egui_id("workspace.new-diagram.cards")).auto_shrink([false, false]);
    scroll.show_viewport(&mut body, |ui, viewport| {
        // From the view's own corner, not the scrolled area's, which is rounded to a pixel.
        let first = view.min - viewport.min.to_vec2() + Vec2::splat(CARD_RING);
        for (i, c) in cards.iter().enumerate() {
            let step = if laid.stacked { vec2(0.0, laid.card.y + CARD_GAP) } else { vec2(laid.card.x + CARD_GAP, 0.0) };
            let card = Rect::from_min_size(first + step * i as f32, laid.card);
            let resp = draw_card(shell, ui, p, c, card, i == chosen);
            if (moved && i == chosen) || resp.gained_focus() {
                ui.scroll_to_rect_animation(card, None, egui::style::ScrollAnimation::none());
            }
            if resp.clicked() || resp.double_clicked() {
                asked.pick = Some(i);
                asked.go_on |= resp.double_clicked();
                // One picked by the mouse stays under it, so that a second click is on it too.
                if let Some(n) = shell.diagrams.new.as_mut() {
                    n.in_view = Some((n.step, i, laid));
                }
            }
        }
        ui.allocate_rect(Rect::from_min_size(ui.max_rect().min, vec2(view.width(), laid.height + 2.0 * CARD_RING)), Sense::hover());
    });
    asked.back = back && back_button(shell, ui, p, paint, dialog);
    let clicked = buttons(shell, ui, p, paint, dialog, &[(CONTINUE, tr("Continue"), true), (CANCEL, tr("Cancel"), false)]);
    // The arrow keys move the choice; Enter goes on with it, unless a button has the keyboard, whose
    // own press it then is. A control of the step before, just left, has it no longer.
    let focused = ui.memory(|m| m.focused()).filter(|f| stops.contains(f));
    let on_button = focused.is_some_and(|f| [CONTINUE, CANCEL, BACK].map(widgets::egui_id).contains(&f));
    let (before, after, enter) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            !on_button && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
        )
    });
    if (before || after) && !cards.is_empty() {
        let pick = if after { (chosen + 1).min(cards.len() - 1) } else { chosen.saturating_sub(1) };
        asked.pick = Some(pick);
        // The keyboard goes where the choice goes, not where the toolkit takes it for the same key.
        if focused.is_some() {
            ui.memory_mut(|m| {
                m.move_focus(egui::FocusDirection::None);
                m.request_focus(widgets::egui_id(&cards[pick].id));
            });
        }
    }
    asked.cancel = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) || clicked == Some(1);
    asked.go_on |= clicked == Some(0) || enter;
    asked
}

/// Draws the card `c` of a step of cards at `card`, marked when it is the one `chosen`.
fn draw_card(shell: &mut Shell, ui: &egui::Ui, p: &Palette, c: &Card, card: Rect, chosen: bool) -> egui::Response {
    let paint = ui.painter();
    widgets::record_visible(ui, &mut shell.registry, &c.id, "radio", card);
    let resp = ui.interact(card, widgets::egui_id(&c.id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, &c.word));
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_description(c.description.as_str()));
    if resp.has_focus() {
        paint.rect_stroke(card.expand(3.0), 11.0, Stroke::new(2.0, p.focus), StrokeKind::Inside);
    }
    paint.rect_filled(card, 8.0, if chosen { p.accent_tint } else { p.surface });
    paint.rect_stroke(card, 8.0, Stroke::new(if chosen { 2.0 } else { 1.0 }, if chosen { p.accent } else { p.border }), StrokeKind::Inside);
    let picture = Rect::from_min_size(card.min + vec2(12.0, 12.0), vec2(card.width() - 24.0, 100.0));
    paint.rect_filled(picture, 6.0, p.page);
    (c.sketch)(&paint.with_clip_rect(picture.intersect(ui.clip_rect())), p, picture);
    let room = words_width(card.width());
    ux::text(paint, card.min + vec2(16.0, 124.0), &c.word, types::UI_STRONG, p.text, Some(room));
    paint.galley(card.min + vec2(16.0, CARD_WORDS), sentence(paint, p, &c.description, room), p.text_secondary.into());
    if chosen {
        let mark = pos2(card.right() - 21.0, card.top() + 27.0);
        paint.circle_filled(mark, 9.0, p.accent_fill);
        let ink = Stroke::new(1.8, p.on_accent);
        paint.line_segment([mark + vec2(-5.0, 0.0), mark + vec2(-1.5, 3.5)], ink);
        paint.line_segment([mark + vec2(-1.5, 3.5), mark + vec2(5.0, -3.0)], ink);
    }
    resp
}

/// Whether the kind `kind` has types, so the dialog asks for one after it.
fn typed(shell: &Shell, kind: &str) -> bool {
    kind_named(shell, kind).is_some_and(|k| !k.types().is_empty())
}

/// The first step: a card for each kind the shell knows, the chosen one marked; going on goes to
/// its types where it has them, else to its details. The step counts three steps for a kind with
/// types, two for one without.
fn kind_step(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, paint: &egui::Painter, window: Rect) {
    let kinds = shell.kinds;
    let Some(chosen) = shell.diagrams.new.as_ref().map(|n| n.kind) else { return };
    let cards: Vec<Card> = kinds
        .iter()
        .map(|&k| Card {
            id: format!("workspace.new-diagram.type.{}", k.kind()),
            word: k.word(),
            description: k.description(),
            sketch: Box::new(move |paint: &egui::Painter, p: &Palette, r: Rect| k.sketch(paint, p, r)),
        })
        .collect();
    let step =
        if typed(shell, chosen) { tr("Step 1 of 3 · Choose what the diagram shows") } else { tr("Step 1 of 2 · Choose what the diagram shows") };
    let at = kinds.iter().position(|k| k.kind() == chosen).unwrap_or(0);
    let asked = cards_step(shell, ui, p, paint, window, (&step_title(shell), &step), &cards, at, false);
    if let Some(k) = asked.pick.and_then(|i| kinds.get(i)) {
        choose_kind(shell, ui.ctx(), k.kind());
    }
    if asked.cancel {
        shell.diagrams.new = None;
    } else if asked.go_on {
        go_on_from_kind(shell);
    }
}

/// The type step, for a kind with types (AR-957): a card for each of its types, the chosen one
/// marked, under the kind's title for a new diagram; going on goes to the details, Back returns to
/// the kinds with all of it kept.
fn type_step(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, paint: &egui::Painter, window: Rect) {
    let Some(edit) = shell.diagrams.new.as_ref() else { return };
    let Some(kind) = kind_named(shell, edit.kind) else { return };
    let all = kind.types();
    let cards: Vec<Card> = all
        .iter()
        .map(|t| Card {
            id: format!("workspace.new-diagram.diagram-type.{}", t.key),
            word: (t.word)(),
            description: (t.description)(),
            sketch: Box::new(t.sketch),
        })
        .collect();
    let at = all.iter().position(|t| Some(t.key) == edit.ty).unwrap_or(0);
    let asked = cards_step(shell, ui, p, paint, window, (&step_title(shell), &tr("Step 2 of 3 · Choose the type of diagram")), &cards, at, true);
    let Some(edit) = shell.diagrams.new.as_mut() else { return };
    if let Some(t) = asked.pick.and_then(|i| all.get(i)) {
        edit.ty = Some(t.key);
    }
    if asked.back {
        edit.step = Step::Kind;
    } else if asked.cancel {
        shell.diagrams.new = None;
    } else if asked.go_on {
        edit.step = Step::Details;
        edit.opened = true;
    }
}

/// Chooses another kind on the first step, with its default type. The diagram is then of the kind's
/// first element, or, for a kind whose name follows what the diagram is of, of the one the
/// selection says, as when the dialog opens; and the dialog names it anew, unless the user typed a
/// name.
fn choose_kind(shell: &mut Shell, ctx: &egui::Context, kind: &'static str) {
    let Some(picked) = kind_named(shell, kind) else { return };
    let Some(session) = shell.session.as_ref() else { return };
    let store = session.doc();
    let Some(edit) = shell.diagrams.new.as_mut() else { return };
    if edit.kind == kind {
        return;
    }
    let selected = selected_first(session).filter(|_| picked.name_follows_owner());
    edit.owners.read(shell.notation_uis, store, session.token(), picked);
    let owner = selected.and_then(|o| picked.owner_of(store, o)).and_then(|o| store.uuid(o).ok()).or_else(|| edit.owners.first());
    edit.kind = kind;
    edit.ty = default_type(picked);
    edit.of = edit.owners.choice(owner);
    edit.give_name(ctx, || given_name(store, picked, owner.and_then(|id| store.by_uuid(id))));
}

/// Goes on from the kinds: to the kind's types where it has them, else to its details.
fn go_on_from_kind(shell: &mut Shell) {
    let types = shell.diagrams.new.as_ref().is_some_and(|n| typed(shell, n.kind));
    if let Some(edit) = shell.diagrams.new.as_mut() {
        edit.step = if types { Step::Type } else { Step::Details };
        edit.opened = true;
    }
}

/// The last step's height without a refusal; the space a refusal keeps to what is under it; and
/// what its lines keep to its band's edges, above and below together.
const PLAIN: f32 = 242.0;
const NOTICE_GAP: f32 = 12.0;
const NOTICE_PAD: f32 = 8.0;

/// The last step: the name for a new diagram of its type, or of its kind for a kind without types,
/// as the title, the name, what it is of, the refusal in plain words, or, where what it was to be of was
/// removed, what that was and that another is to be chosen; Back returns to the types, or
/// to the kinds for a kind without types, with all of it kept, Cancel (or Escape) closes with
/// nothing made, Create (or Enter in the name) makes it.
fn details_step(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, paint: &egui::Painter, window: Rect) {
    let Some(kind) = shell.diagrams.new.as_ref().and_then(|n| kind_named(shell, n.kind)) else { return };
    let open = shell.diagrams.new.as_ref().and_then(|e| e.menu);
    let refused = shell.diagrams.new.as_ref().and_then(|e| e.refusal().map(str::to_string));
    let width = 440.0_f32.min((window.width() - 32.0).max(240.0));
    // A refusal takes as many lines as it needs, and the dialog grows by them, up to the lines the
    // window has room for: past those the buttons would leave it. Cut, its tooltip says it whole.
    let room = Some((width - 60.0).max(0.0));
    let spare = window.height() - 32.0 - PLAIN - NOTICE_GAP - NOTICE_PAD;
    let notice = refused.map(|words| {
        let set = |rows| ux::galley_rows(paint, &words, types::CAPTION, p.amber, room, rows);
        let rows = (spare / set(1).size().y.max(1.0)).floor().max(1.0) as usize;
        (set(rows), words)
    });
    let notice_h = notice.as_ref().map_or(0.0, |(g, _)| (g.size().y + NOTICE_PAD).max(24.0));
    let size = vec2(width, PLAIN + if notice.is_some() { notice_h + NOTICE_GAP } else { 0.0 });
    let typed = shell.diagrams.new.as_ref().is_some_and(|n| kind.types().iter().any(|t| Some(t.key) == n.ty));
    let step = if typed { tr("Step 3 of 3 · Name it and say what it is of") } else { tr("Step 2 of 2 · Name it and say what it is of") };
    let title = step_title(shell);
    let dialog = dialog_frame(ui, paint, p, window, size, &title, &step);
    let at = |x: f32, y: f32| dialog.min + vec2(x, y);
    let inner_w = width - 40.0;
    // The elements the diagram may be of, taken out while the step is drawn.
    let Some(edit) = shell.diagrams.new.as_mut() else { return };
    let (mut owners, chosen) = (std::mem::take(&mut edit.owners), edit.of.clone());
    let asks = matches!(chosen, Of::Gone(_));
    if open == Some(Field::Owner) {
        owners.ready();
    }
    shell.panels.swap_menu(&mut owners.menu);
    // The keyboard: the name's as the step opens, before it is drawn, so that what is typed next is its
    // too; then the open list's, whose field holds it, else round the step's controls. Under a dialog
    // over this one it is that one's.
    let name_id = widgets::egui_id(NAME);
    let opened = shell.diagrams.new.as_ref().is_some_and(|n| n.opened) && ui.memory(|m| m.allows_interaction(ui.layer_id()));
    if opened {
        ui.memory_mut(|m| m.request_focus(name_id));
    }
    let list = open == Some(Field::Owner);
    if !list {
        walk(ui, &[NAME, OWNER, BACK, CREATE, CANCEL].map(widgets::egui_id));
    } else if ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        new_diagram_owner::hold_keyboard(ui, OWNER);
        let by = take_step(ui, true);
        owners.take_keys(shell, ui, OWNER, &chosen, by);
    }
    let in_name = ui.memory(|m| m.has_focus(name_id));
    if in_name {
        // The arrows are the name's, which the toolkit learns of a field only a frame after it took the
        // keyboard.
        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    // The name.
    ux::text(paint, at(20.0, 76.0), &tr("Name"), types::CAPTION, p.text_secondary, Some(inner_w));
    let field = Rect::from_min_size(at(20.0, 93.0), vec2(inner_w, 28.0));
    paint.rect_filled(field, 6.0, p.field);
    widgets::record_visible(ui, &mut shell.registry, NAME, "field", field);
    let inner = crate::panels::field_inner(ui, field);
    let Some(edit) = shell.diagrams.new.as_mut() else { return };
    let before = edit.name.clone();
    let text_edit = egui::TextEdit::singleline(&mut edit.name)
        .id(name_id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .hint_text(egui::RichText::new(tr("Diagram name")).color(p.text_muted).font(types::SMALL.font()))
        .char_limit(MAX_NAME)
        .desired_width(inner.width());
    let out = text_edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner)));
    let _ = (*out.response).clone().accessible_name(tr("Name"));
    if out.response.changed() && ui.input(|i| typed_in(&i.events, &before, &edit.name)) {
        edit.given = None;
    }
    if notice.is_some() && !asks {
        paint.rect_stroke(field, 6.0, Stroke::new(1.0, p.amber), StrokeKind::Inside);
    } else if out.response.has_focus() {
        paint.rect_stroke(field, 6.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
    }
    // What it is of, the whole width.
    let owner_field = Rect::from_min_size(at(20.0, 150.0), vec2(inner_w, 28.0));
    let pressed = new_diagram_owner::select(shell, ui, p, owner_field, OWNER, &kind.owner_word(), (&owners, &chosen), list);
    if pressed && let Some(edit) = shell.diagrams.new.as_mut() {
        edit.menu = if list { None } else { Some(Field::Owner) };
        if !list {
            owners.open(shell, ui, OWNER, &chosen);
        }
    }
    if let Some((lines, words)) = notice {
        let r = Rect::from_min_size(at(20.0, 190.0), vec2(inner_w, notice_h));
        paint.rect_filled(r, 6.0, p.amber_tint);
        if lines.elided {
            ui.interact(r, widgets::egui_id(NOTICE), Sense::hover()).on_hover_text(&words);
        }
        paint.galley(pos2(r.left() + 10.0, r.center().y - lines.size().y / 2.0), lines, p.amber.into());
        widgets::announce(ui, &mut shell.registry, NOTICE, r, &words);
    }
    // Back at the left; Cancel and Create at the right.
    let back = back_button(shell, ui, p, paint, dialog);
    let clicked = buttons(shell, ui, p, paint, dialog, &[(CREATE, tr("Create"), true), (CANCEL, tr("Cancel"), false)]);
    // The open select's menu, over the rest.
    let shown = shell.diagrams.new.as_ref().and_then(|e| e.menu);
    let asked = if shown == Some(Field::Owner) { owners.draw(shell, ui, p, owner_field, OWNER) } else { OwnerAsked::Nothing };
    shell.panels.swap_menu(&mut owners.menu);
    if let (Some(session), Some(edit)) = (shell.session.as_ref(), shell.diagrams.new.as_mut()) {
        edit.owners = owners;
        if !matches!(asked, OwnerAsked::Nothing) {
            edit.menu = None;
        }
        // A press elsewhere takes the keyboard where it goes.
        if matches!(asked, OwnerAsked::Pick(_) | OwnerAsked::Close { outside: false }) {
            ui.memory_mut(|m| m.request_focus(widgets::egui_id(OWNER)));
        }
        if let OwnerAsked::Pick(of) = asked {
            let store = session.doc();
            let owner = of.element().and_then(|id| store.by_uuid(id));
            edit.of = of;
            if kind.name_follows_owner() {
                edit.give_name(ui.ctx(), || given_name(store, kind, owner));
            }
        }
    }
    let escape = shown.is_none() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    // Enter in the name creates, and with a modifier only ends the field's input.
    let ended = in_name && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let enter = ended && crate::menu_bar::press(ui.ctx(), egui::Key::Enter, true);
    if back {
        if let Some(edit) = shell.diagrams.new.as_mut() {
            edit.step = if typed { Step::Type } else { Step::Kind };
            edit.menu = None;
            edit.refused = None;
        }
    } else if escape || clicked == Some(1) {
        shell.diagrams.new = None;
    } else {
        let asked = clicked == Some(0) || enter;
        if asked {
            create(shell, ui.ctx());
        }
        // What is to be corrected gets the keyboard: the name, or what the diagram is of where that is gone.
        if (asked || ended)
            && let Some(edit) = shell.diagrams.new.as_ref()
        {
            let to = if asked && matches!(edit.of, Of::Gone(_)) { widgets::egui_id(OWNER) } else { name_id };
            ui.memory_mut(|m| m.request_focus(to));
        }
    }
    if opened && let Some(edit) = shell.diagrams.new.as_mut() {
        // As it is drawn the name gives the keyboard up again to the click that opened the dialog, which
        // was not on it, and in the dialog's first frame ever, which the toolkit only measures. So it is
        // asked for anew in the next frame, until one ends with the keyboard in the dialog.
        edit.opened = ui.memory(|m| m.focused()).is_none();
        if edit.opened {
            ui.ctx().request_repaint();
        }
    }
}

/// Whether the user typed in the name, `before` at the frame's start and `after` now, by the frame's
/// `events`: text put in is typed, the same as was there too, and so is text taken out. A key that
/// changes nothing types nothing, though the field calls itself changed by it: Backspace at its start,
/// or a letter it has no room for. What is only being composed, as with a Japanese keyboard, is typed
/// once it is confirmed, so one called off leaves nothing typed.
fn typed_in(events: &[egui::Event], before: &str, after: &str) -> bool {
    use egui::{Event, ImeEvent};
    let put = events.iter().any(|e| matches!(e, Event::Text(t) | Event::Paste(t) | Event::Ime(ImeEvent::Commit(t)) if !t.is_empty()));
    let composing = events.iter().any(|e| matches!(e, Event::Ime(_)));
    if before == after { put && after.chars().count() < MAX_NAME } else { put || !composing }
}
