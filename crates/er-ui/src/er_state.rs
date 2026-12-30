use archforge_mof::{Store, Uuid};

use archforge_shell_api::notation_ui::{Editor, FieldEdit, MenuId, OpenEditor, Over};
use archforge_shell_api::notation_ui::{NotationState, NotationStates};

pub(crate) const COLUMN: Editor = Editor { notation: archforge_er::INDEX, card: "column" };
pub(crate) const KEY: Editor = Editor { notation: archforge_er::INDEX, card: "key" };
pub(crate) const CHECK: Editor = Editor { notation: archforge_er::INDEX, card: "check" };
pub(crate) const INDEX: Editor = Editor { notation: archforge_er::INDEX, card: "index" };
pub(crate) const TYPE: Editor = Editor { notation: archforge_er::INDEX, card: "type" };
pub(crate) const OBJECT: Editor = Editor { notation: archforge_er::INDEX, card: "object" };
pub(crate) const ROLE: Editor = Editor { notation: archforge_er::INDEX, card: "role" };

pub mod menus {
    use archforge_shell_api::notation_ui::MenuId;

    const fn er(key: &'static str) -> MenuId {
        MenuId::of(archforge_er::INDEX, key)
    }

    pub const KIND: MenuId = er("kind");
    pub const POINTS: MenuId = er("points");
    pub const PAIR: MenuId = er("pair");
    pub const ON_DELETE: MenuId = er("on-delete");
    pub const ON_UPDATE: MenuId = er("on-update");
    pub const DEFERRABLE: MenuId = er("deferrable");
    pub const MATCH: MenuId = er("match");
    pub const KEY_COLUMN: MenuId = er("key-column");
    pub const GENERATION: MenuId = er("generation");
    pub const INDEX_COLUMN: MenuId = er("index-column");
    pub const INDEX_NULLS: MenuId = er("index-nulls");
    pub const TYPE_KIND: MenuId = er("type-kind");
    pub const COLUMN_TYPE: MenuId = er("column-type");
    pub const SUBTYPE_ADD: MenuId = er("subtype-add");
    pub const DISCRIMINATOR: MenuId = er("discriminator");
    pub const MAPPING: MenuId = er("mapping");
    pub const OWNED_BY: MenuId = er("owned-by");
}

#[derive(Debug, Default)]
pub struct ErState {
    pub column: Option<crate::er_table::ColumnEdit>,
    pub key: Option<crate::er_keys::KeyEdit>,
    pub check: Option<crate::er_checks::CheckEdit>,
    pub index: Option<crate::er_indexes::IndexEdit>,
    pub type_edit: Option<crate::er_types::TypeEdit>,
    pub object_edit: Option<crate::er_objects::ObjectEdit>,
    pub role: Option<crate::er_relation::RoleEdit>,
    pub more_open: bool,
    pub no_key_card: Option<Uuid>,
    pub relationship: crate::er_connect::RelKind,
    pub mapping: Option<crate::er_connect::MappingOffer>,
}

pub fn er(states: &NotationStates) -> Option<&ErState> {
    states.own()
}

pub fn er_mut(states: &mut NotationStates) -> Option<&mut ErState> {
    states.own_mut()
}

fn gone(store: &Store, id: Uuid) -> bool {
    store.by_uuid(id).is_none()
}

impl NotationState for ErState {
    fn retain_valid(&mut self, store: &Store, canvas: &archforge_shell_api::canvas::State) {
        let _ = canvas;
        let item_gone = |owner: Uuid, target: Option<Uuid>| gone(store, owner) || target.is_some_and(|t| gone(store, t));
        if self.column.as_ref().is_some_and(|c| item_gone(c.entity, c.target)) {
            self.column = None;
        }
        if self.role.as_ref().is_some_and(|e| gone(store, e.target)) {
            self.role = None;
        }
        if self.no_key_card.is_some_and(|id| gone(store, id)) {
            self.no_key_card = None;
        }
        if self.key.as_ref().is_some_and(|k| item_gone(k.entity, k.target)) {
            self.key = None;
        }
        if self.check.as_ref().is_some_and(|c| item_gone(c.entity, c.target)) {
            self.check = None;
        }
        if self.index.as_ref().is_some_and(|i| item_gone(i.entity, i.target)) {
            self.index = None;
        }
        if self.type_edit.as_ref().is_some_and(|t| item_gone(t.schema, t.target)) {
            self.type_edit = None;
        }
        if self.object_edit.as_ref().is_some_and(|o| item_gone(o.schema, o.target)) {
            self.object_edit = None;
        }
        if self.mapping.as_ref().is_some_and(|m| store.by_uuid(m.relationship).is_none_or(|o| !store.is_alive(o))) {
            self.mapping = None;
        }
    }

    fn editing(&self) -> bool {
        self.open_editors().iter().any(|(_, open)| open.is_some()) || self.role.is_some()
    }

    fn history_replaced(&mut self) {
        let was = std::mem::take(self);
        *self = ErState { relationship: was.relationship, more_open: was.more_open, mapping: was.mapping, ..ErState::default() };
    }

    fn open_editors(&self) -> Vec<(Editor, OpenEditor)> {
        vec![
            (COLUMN, self.column.as_ref().map(|e| ((e.target, 0), e.refused.clone()))),
            (KEY, self.key.as_ref().map(|e| ((e.target, usize::from(e.primary)), e.refused.clone()))),
            (CHECK, self.check.as_ref().map(|e| ((e.target, 0), e.refused.clone()))),
            (INDEX, self.index.as_ref().map(|e| ((e.target, 0), e.refused.clone()))),
            (TYPE, self.type_edit.as_ref().map(|e| ((e.target, e.kind as usize), e.refused.clone()))),
            (OBJECT, self.object_edit.as_ref().map(|e| ((e.target, e.kind as usize), e.refused.clone()))),
        ]
    }

    fn field_edits(&self) -> Vec<FieldEdit> {
        let alone = self.open_editors().iter().all(|(_, open)| open.is_none());
        let over = |target| alone.then_some(Over { diagram: None, selected: Some(target) });
        self.role.iter().map(|e| FieldEdit { field: ROLE, over: over(e.target) }).collect()
    }

    fn close_editors(&mut self, menu: &mut Option<MenuId>) {
        let _ = menu;
        if self.column.as_ref().is_some_and(|e| !e.opened) {
            self.column = None;
        }
        if self.key.as_ref().is_some_and(|e| !e.opened) {
            self.key = None;
        }
        if self.check.as_ref().is_some_and(|e| !e.opened) {
            self.check = None;
        }
        if self.index.as_ref().is_some_and(|e| !e.opened) {
            self.index = None;
        }
        if self.type_edit.as_ref().is_some_and(|e| !e.opened) {
            self.type_edit = None;
        }
        if self.object_edit.as_ref().is_some_and(|e| !e.opened) {
            self.object_edit = None;
        }
    }

    fn canvas_escape(&mut self) -> bool {
        self.mapping.take().is_some()
    }
}
