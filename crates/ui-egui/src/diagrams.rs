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
const MAX_ROWS: usize = 2000;
const MAX_DEPTH: u8 = 32;
const MAX_NAME: usize = archforge_diagram::rules::MAX_NAME;
const FOOTER_LINE: f32 = 128.0;
const FOOTER_TITLE: f32 = 105.0;
const FOOTER_TEXT: f32 = 80.0;
const ROWS_OVER_REFUSAL: f32 = 3.0;
const MENU_WIDTH: f32 = 232.0;
const MENU_ROW: f32 = 30.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub collapsed: BTreeSet<Uuid>,
    pub folded: BTreeSet<&'static str>,
    pub filter: String,
    pub new: Option<NewDiagram>,
    pub notice: Option<String>,
    pub scroll: crate::explorer::TreeScroll,
    pub menu: Option<RowMenu>,
    pub delete: Option<crate::diagram_delete::DeleteDefault>,
    pub(crate) context: crate::diagram_context::Kept,
}

impl State {
    pub fn dialog_open(&self) -> bool {
        self.new.is_some() || self.delete.is_some()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowMenu {
    pub diagram: Uuid,
    pub at: egui::Pos2,
    pub reached: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewDiagram {
    pub step: Step,
    pub name: String,
    pub given: Option<Given>,
    pub kind: &'static str,
    pub ty: Option<&'static str>,
    pub of: Of,
    pub menu: Option<Field>,
    pub owners: Owners,
    pub refused: Option<Refused>,
    pub opened: bool,
    pub in_view: Option<(Step, usize, Laid)>,
}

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

#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub kind: &'static str,
    pub ty: Option<&'static str>,
    pub name: String,
    pub of: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub why: String,
    pub wanted: Wanted,
    said: SaidOf,
}

type SaidOf = (Option<Revision>, &'static str);

impl NewDiagram {
    fn wanted(&self) -> Wanted {
        Wanted { kind: self.kind, ty: self.ty, name: self.name.trim().to_string(), of: new_diagram_owner::known_by(&self.of) }
    }

    fn refused_now(&self) -> Option<&Refused> {
        self.refused.as_ref().filter(|refused| refused.wanted == self.wanted())
    }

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

    pub fn refusal(&self) -> Option<&str> {
        match &self.of {
            Of::Gone(gone) => Some(&gone.why),
            _ => self.refused_now().map(|refused| refused.why.as_str()),
        }
    }

    fn name_typed(&self) -> bool {
        !self.name.trim().is_empty() && self.given.as_ref().is_none_or(|given| given.put != self.name)
    }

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

fn selected_in(range: CCursorRange, before: &str, after: &str) -> CCursorRange {
    let [was, is] = [before, after].map(|name| CCursor::end_of_str(name).index);
    let at = |end: CCursor| CCursor::new(if end.index < was { end.index.min(is) } else { is });
    CCursorRange::two(at(range.secondary), at(range.primary))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Kind,
    Type,
    Details,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Owner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Group(&'static str),
    Folder(&'static str),
    Diagram,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: Uuid,
    pub obj: Obj,
    pub depth: u8,
    pub kind: Kind,
    pub label: String,
    pub expandable: bool,
    pub expanded: bool,
    pub count: usize,
}

pub fn diagram_name(store: &Store, d: Obj) -> String {
    store.get(d, diagram::NAME).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

pub fn subject_name(store: &Store, o: Obj) -> String {
    if store.class_of(o).ok() != Some(archforge_diagram::DIAGRAM) {
        return archforge_core::name_of(store, o);
    }
    crate::notation_ui::diagram_called(&diagram_name(store, o))
}

fn members(store: &Store, owner: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(owner, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|o| store.is_alive(*o)).collect()
}

const GROUP_ID: Uuid = Uuid([0; 16]);

fn kind_word(store: &Store, d: Obj) -> String {
    store.get(d, diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

const MAX_VISITS: usize = 200_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Tree {
    pub rows: Vec<Row>,
    pub cut: bool,
}

struct Group {
    kind: &'static str,
    label: String,
    filtered: bool,
}

impl Group {
    fn shows(&self, kind: &str, named: impl FnOnce() -> bool) -> bool {
        kind == self.kind && (!self.filtered || named())
    }
}

struct Tally {
    folders: HashMap<(Obj, usize), usize>,
    left: usize,
    cut: bool,
    typed: Typed,
}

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

pub(crate) fn rows(store: &Store, state: &State, kinds: &[&dyn crate::kinds::DiagramKind]) -> Tree {
    rows_within(store, state, kinds, MAX_VISITS)
}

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

pub fn trail(store: &Store, project: &str, of: Obj) -> String {
    let mut names = path_names(store, of);
    if !project.is_empty() && names.first().is_some_and(|n| n == project) {
        names.remove(0);
    }
    let head = (!project.is_empty()).then(|| project.to_string());
    head.into_iter().chain(names).collect::<Vec<_>>().join(" / ")
}

fn run(shell: &mut Shell, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    crate::panels::run(shell, id, params)
}

fn kind_named(shell: &Shell, kind: &str) -> Option<&'static dyn crate::kinds::DiagramKind> {
    shell.kinds.iter().copied().find(|k| k.kind() == kind)
}

fn selected_first(session: &archforge_notations::Session) -> Option<Obj> {
    let store = session.doc();
    session.view().selection.first().copied().filter(|o| store.is_alive(*o)).map(|o| archforge_shell_api::editing::stands_for(store, o))
}

pub fn open_new(shell: &mut Shell) {
    open_new_of(shell, None);
}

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

fn default_type(kind: &dyn crate::kinds::DiagramKind) -> Option<&'static str> {
    kind.types().first().map(|t| t.key)
}

fn given_name(store: &Store, kind: &dyn crate::kinds::DiagramKind, owner: Option<Obj>) -> String {
    let name = match owner {
        Some(o) => Some(archforge_core::name_of(store, o)).filter(|n| !n.trim().is_empty()),
        None => kind.new_owner_name(store),
    };
    name.unwrap_or_else(|| free_name(store))
}

#[cfg(test)]
thread_local! {
    pub(crate) static FREE_NAMES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn free_name(store: &Store) -> String {
    #[cfg(test)]
    FREE_NAMES.set(FREE_NAMES.get() + 1);
    let taken = store.alive().filter(|o| store.class_of(*o).ok() == Some(DIAGRAM)).map(|d| diagram_name(store, d));
    crate::explorer::fresh_name(&tr("Diagram"), taken, false).unwrap_or_default()
}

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
            if made.is_err() && fresh_owner {
                let _ = run(shell, "element.remove", json!({ "ids": [owner] }));
            }
            made
        })
    };
    match made {
        Ok(v) => {
            shell.diagrams.new = None;
            crate::editing::close_menus(shell);
            if let Some(id) = v.get("id").and_then(|i| i.as_str()).and_then(Uuid::parse) {
                crate::canvas::open(shell, id);
            }
        }
        Err(why) => refuse(shell, why),
    }
}

fn refuse(shell: &mut Shell, why: String) {
    let said = said_of(shell.session.as_ref());
    if let Some(new) = shell.diagrams.new.as_mut() {
        new.refused = Some(Refused { why, wanted: new.wanted(), said });
    }
}

fn said_of(session: Option<&archforge_notations::Session>) -> SaidOf {
    (session.map(archforge_notations::Session::token), crate::i18n::language())
}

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

fn follow(shell: &mut Shell, ctx: &egui::Context) {
    let Some(kind) = shell.diagrams.new.as_ref().and_then(|new| kind_named(shell, new.kind)) else { return };
    if let (Some(session), Some(new)) = (shell.session.as_ref(), shell.diagrams.new.as_mut()) {
        new.follow(ctx, shell.notation_uis, session, kind);
    }
}

pub fn retain_valid(state: &mut State, store: &Store) {
    state.collapsed.retain(|id| store.by_uuid(*id).is_some());
    if state.delete.as_ref().is_some_and(|d| !store.by_uuid(d.diagram).is_some_and(|o| store.is_alive(o))) {
        already_deleted(state);
    }
}

pub(crate) fn already_deleted(state: &mut State) {
    if let Some(open) = state.delete.take() {
        state.notice = Some(crate::i18n::fmt(&tr("{name} was already deleted."), &[("name", open.shown_name())]));
    }
}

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
    let tree = crate::explorer::refusal_at_foot(ui, p, &mut shell.registry, "workspace.diagrams.notice", notice.as_deref(), tree, ROW);
    if rows.iter().all(|row| row.count == 0) {
        let empty = if Typed::trimmed(&shell.diagrams.filter).is_empty() { tr("No diagrams yet") } else { tr("Nothing matches the filter") };
        let y = FIRST_ROW + rows.len() as f32 * ROW;
        ux::text(&paint, at(36.0, y), &empty, types::SMALL, p.text_muted, Some((r.width() - 52.0).max(0.0)));
    }
    let follow = active.and_then(|a| rows.iter().position(|row| row.id == a).zip(Some(a)));
    let tail = if cut { 40.0 } else { 12.0 };
    let wheel = !shell.diagrams.dialog_open();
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
    if shell.diagrams.notice != notice {
        ui.ctx().request_repaint();
    }
}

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

pub(crate) fn add_id(kind: &str) -> String {
    format!("workspace.diagrams.group.{kind}.add")
}

pub(crate) fn row_id(row: &Row) -> String {
    match row.kind {
        Kind::Group(kind) => format!("workspace.diagrams.group.{kind}"),
        Kind::Folder(kind) => format!("workspace.diagrams.group.{kind}.folder.{}", row.id),
        Kind::Diagram => format!("workspace.diagrams.row.{}", row.id),
    }
}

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

pub(crate) fn kept_because(uis: &[&'static dyn NotationUi], store: &Store, d: Obj) -> Option<String> {
    if crate::diagram_delete::owner_of_default(store, d).is_some() {
        return None;
    }
    let refused = archforge_diagram::defaults::diagram_removal_problem(store, d, "diagram", |_| false)?;
    Some(refused.reason.as_ref().and_then(|r| crate::panels::said(uis, r)).unwrap_or(refused.message))
}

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

pub(crate) fn deleted(shell: &mut Shell, name: &str) {
    let text = crate::i18n::fmt(&tr("{name} deleted"), &[("name", name)]);
    let undo_label = shell.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
    shell.canvas.toast = Some(crate::canvas::Toast { text, until: shell.frames.saturating_add(300), undo_label });
}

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

const NAME: &str = "workspace.new-diagram.name";
const NOTICE: &str = "workspace.new-diagram.notice";
const OWNER: &str = "workspace.new-diagram.schema";
const BACK: &str = "workspace.new-diagram.back";
const CONTINUE: &str = "workspace.new-diagram.continue";
const CREATE: &str = "workspace.new-diagram.create";
const CANCEL: &str = "workspace.new-diagram.cancel";

pub(crate) fn new_dialog(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette) {
    if shell.diagrams.new.is_none() {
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
        ui.set_min_size(window.size());
        let paint = ui.painter().clone();
        paint.rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, widgets::egui_id("workspace.new-diagram.veil"));
        let own = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        new_dialog_body(shell, ui, &p, &paint, window);
        if own {
            crate::dialog_keys::one_at_a_time(ui.ctx(), shell.diagrams.new.is_some().then(|| widgets::egui_id(NAME)));
        }
    });
}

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

fn dialog_frame(ui: &egui::Ui, paint: &egui::Painter, p: &Palette, window: Rect, size: Vec2, title: &str, step: &str) -> Rect {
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

fn buttons(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, dialog: Rect, row: &[(&str, String, bool)]) -> Option<usize> {
    let mut x = dialog.right() - 20.0;
    let mut clicked = None;
    for (i, (id, label, primary)) in row.iter().enumerate() {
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

fn walk(ui: &egui::Ui, stops: &[egui::Id]) {
    if !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        return;
    }
    let Some(by) = take_step(ui, false) else { return };
    let focused = ui.memory(|m| m.focused());
    let from = stops.iter().position(|stop| Some(*stop) == focused).map_or(if by > 0 { -1 } else { 0 }, usize::cast_signed);
    let to = (from + by).rem_euclid(stops.len().cast_signed().max(1)).cast_unsigned();
    ui.memory_mut(|m| {
        m.move_focus(egui::FocusDirection::None);
        if let Some(stop) = stops.get(to) {
            m.request_focus(*stop);
        }
    });
}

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

pub(crate) const CARD: f32 = 196.0;
pub(crate) const CARD_WORDS: f32 = 148.0;
pub(crate) const CARD_BELOW: f32 = 16.0;
pub(crate) const CARD_GAP: f32 = 16.0;
const CARD_ROOM: f32 = 240.0;
pub(crate) const CARD_LEAST: f32 = 160.0;
const STACKED: f32 = 560.0;
pub(crate) const CARDS_TOP: f32 = 76.0;
pub(crate) const CARDS_FOOT: f32 = 72.0;
const CARD_RING: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Laid {
    pub width: f32,
    pub card: Vec2,
    pub stacked: bool,
    pub height: f32,
    pub shown: f32,
}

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

fn words_width(card: f32) -> f32 {
    (card - 32.0).max(0.0)
}

fn sentence(paint: &egui::Painter, p: &Palette, text: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    ux::galley_rows(paint, text, types::CAPTION, p.text_secondary, Some(width), usize::MAX)
}

struct Card {
    id: String,
    word: String,
    description: String,
    sketch: Box<dyn Fn(&egui::Painter, &Palette, Rect)>,
}

#[derive(Default)]
struct Asked {
    pick: Option<usize>,
    go_on: bool,
    back: bool,
    cancel: bool,
}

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
    let here = shell.diagrams.new.as_ref().map(|n| (n.step, chosen, laid));
    let moved = shell.diagrams.new.as_mut().is_some_and(|n| std::mem::replace(&mut n.in_view, here) != here);
    let view = Rect::from_min_size(dialog.min + vec2(20.0, CARDS_TOP), vec2(laid.width - 40.0, laid.shown)).expand(CARD_RING);
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(view).layout(egui::Layout::top_down(egui::Align::Min)));
    body.set_clip_rect(view.intersect(ui.clip_rect()));
    body.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    let scroll = egui::ScrollArea::vertical().id_salt(widgets::egui_id("workspace.new-diagram.cards")).auto_shrink([false, false]);
    scroll.show_viewport(&mut body, |ui, viewport| {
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
                if let Some(n) = shell.diagrams.new.as_mut() {
                    n.in_view = Some((n.step, i, laid));
                }
            }
        }
        ui.allocate_rect(Rect::from_min_size(ui.max_rect().min, vec2(view.width(), laid.height + 2.0 * CARD_RING)), Sense::hover());
    });
    asked.back = back && back_button(shell, ui, p, paint, dialog);
    let clicked = buttons(shell, ui, p, paint, dialog, &[(CONTINUE, tr("Continue"), true), (CANCEL, tr("Cancel"), false)]);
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

fn typed(shell: &Shell, kind: &str) -> bool {
    kind_named(shell, kind).is_some_and(|k| !k.types().is_empty())
}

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

fn go_on_from_kind(shell: &mut Shell) {
    let types = shell.diagrams.new.as_ref().is_some_and(|n| typed(shell, n.kind));
    if let Some(edit) = shell.diagrams.new.as_mut() {
        edit.step = if types { Step::Type } else { Step::Details };
        edit.opened = true;
    }
}

const PLAIN: f32 = 242.0;
const NOTICE_GAP: f32 = 12.0;
const NOTICE_PAD: f32 = 8.0;

fn details_step(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, paint: &egui::Painter, window: Rect) {
    let Some(kind) = shell.diagrams.new.as_ref().and_then(|n| kind_named(shell, n.kind)) else { return };
    let open = shell.diagrams.new.as_ref().and_then(|e| e.menu);
    let refused = shell.diagrams.new.as_ref().and_then(|e| e.refusal().map(str::to_string));
    let width = 440.0_f32.min((window.width() - 32.0).max(240.0));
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
    let Some(edit) = shell.diagrams.new.as_mut() else { return };
    let (mut owners, chosen) = (std::mem::take(&mut edit.owners), edit.of.clone());
    let asks = matches!(chosen, Of::Gone(_));
    if open == Some(Field::Owner) {
        owners.ready();
    }
    shell.panels.swap_menu(&mut owners.menu);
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
        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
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
    let back = back_button(shell, ui, p, paint, dialog);
    let clicked = buttons(shell, ui, p, paint, dialog, &[(CREATE, tr("Create"), true), (CANCEL, tr("Cancel"), false)]);
    let shown = shell.diagrams.new.as_ref().and_then(|e| e.menu);
    let asked = if shown == Some(Field::Owner) { owners.draw(shell, ui, p, owner_field, OWNER) } else { OwnerAsked::Nothing };
    shell.panels.swap_menu(&mut owners.menu);
    if let (Some(session), Some(edit)) = (shell.session.as_ref(), shell.diagrams.new.as_mut()) {
        edit.owners = owners;
        if !matches!(asked, OwnerAsked::Nothing) {
            edit.menu = None;
        }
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
        if (asked || ended)
            && let Some(edit) = shell.diagrams.new.as_ref()
        {
            let to = if asked && matches!(edit.of, Of::Gone(_)) { widgets::egui_id(OWNER) } else { name_id };
            ui.memory_mut(|m| m.request_focus(to));
        }
    }
    if opened && let Some(edit) = shell.diagrams.new.as_mut() {
        edit.opened = ui.memory(|m| m.focused()).is_none();
        if edit.opened {
            ui.ctx().request_repaint();
        }
    }
}

fn typed_in(events: &[egui::Event], before: &str, after: &str) -> bool {
    use egui::{Event, ImeEvent};
    let put = events.iter().any(|e| matches!(e, Event::Text(t) | Event::Paste(t) | Event::Ime(ImeEvent::Commit(t)) if !t.is_empty()));
    let composing = events.iter().any(|e| matches!(e, Event::Ime(_)));
    if before == after { put && after.chars().count() < MAX_NAME } else { put || !composing }
}
