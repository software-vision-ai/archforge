use archforge_mof::{Obj, Store, Uuid};
use egui::Pos2;

use archforge_shell_api::notation_ui::{Editor, FieldEdit, MenuId, NotationState, NotationStates, OpenEditor, Over};

pub(crate) const MEMBER: Editor = Editor { notation: archforge_uml::INDEX, card: "member" };
pub(crate) const CONSTRAINT: Editor = Editor { notation: archforge_uml::INDEX, card: "constraint" };
pub(crate) const QUALIFIER: Editor = Editor { notation: archforge_uml::INDEX, card: "qualifier" };
pub(crate) const TEMPLATE: Editor = Editor { notation: archforge_uml::INDEX, card: "template" };
pub(crate) const PROFILE: Editor = Editor { notation: archforge_uml::INDEX, card: "profile" };
pub(crate) const NARY_END: Editor = Editor { notation: archforge_uml::INDEX, card: "nary-end" };
pub(crate) const NARY_REMOVE: Editor = Editor { notation: archforge_uml::INDEX, card: "nary-remove" };
pub(crate) const SLOT: Editor = Editor { notation: archforge_uml::INDEX, card: "slot" };
pub(crate) const OBJECT_VALUE: Editor = Editor { notation: archforge_uml::INDEX, card: "object-value" };
pub(crate) const STEREOTYPE_VALUE: Editor = Editor { notation: archforge_uml::INDEX, card: "stereotype-value" };
pub(crate) const ENDS: Editor = Editor { notation: archforge_uml::INDEX, card: "ends" };
pub(crate) const BINDING: Editor = Editor { notation: archforge_uml::INDEX, card: "binding" };
pub(crate) const PARTICIPATION: Editor = Editor { notation: archforge_uml::INDEX, card: "participation" };

pub mod menus {
    use archforge_shell_api::notation_ui::MenuId;

    const fn uml(key: &'static str) -> MenuId {
        MenuId::of(archforge_uml::INDEX, key)
    }

    pub const MEMBER_VISIBILITY: MenuId = uml("member-visibility");
    pub const MEMBER_TYPE: MenuId = uml("member-type");
    pub const PARAM_TYPE: MenuId = uml("param-type");
    pub const MEMBER_DEFAULT: MenuId = uml("member-default");
    pub const MEMBER_SUBSETS: MenuId = uml("member-subsets");
    pub const MEMBER_REDEFINES: MenuId = uml("member-redefines");
    pub const INLINE_TYPE: MenuId = uml("inline-type");
    pub const END_AGGREGATION: MenuId = uml("end-aggregation");
    pub const END_MULTIPLICITY: MenuId = uml("end-multiplicity");
    pub const END_DEFAULT: MenuId = uml("end-default");
    pub const END_SUBSETS: MenuId = uml("end-subsets");
    pub const END_REDEFINES: MenuId = uml("end-redefines");
    pub const QUALIFIER_TYPE: MenuId = uml("qualifier-type");
    pub const TEMPLATE_KIND: MenuId = uml("template-kind");
    pub const TEMPLATE_CONSTRAINT: MenuId = uml("template-constraint");
    pub const TEMPLATE_DEFAULT: MenuId = uml("template-default");
    pub const BINDING_BOUND: MenuId = uml("binding-bound");
    pub const BINDING_TEMPLATE: MenuId = uml("binding-template");
    pub const BINDING_ARGUMENT: MenuId = uml("binding-argument");
    pub const NARY_END_TYPE: MenuId = uml("nary-end-type");
    pub const NARY_END_MULTIPLICITY: MenuId = uml("nary-end-multiplicity");
    pub const CLASS_OWNER: MenuId = uml("class-owner");
    pub const NESTED_KIND: MenuId = uml("nested-kind");
    pub const ACTOR_OWNER: MenuId = uml("actor-owner");
    pub const COMPONENT_OWNER: MenuId = uml("component-owner");
    pub const NEW_ELEMENT_OWNER: MenuId = uml("new-element-owner");
    pub const USE_CASE_OWNER: MenuId = uml("use-case-owner");
    pub const MOVE_USE_CASE_OWNER: MenuId = uml("move-use-case-owner");
    pub const ASSOCIATION_ACTOR: MenuId = uml("association-actor");
    pub const ASSOCIATION_USE_CASE: MenuId = uml("association-use-case");
    pub const PACKAGE_PARENT: MenuId = uml("package-parent");
    pub const OBJECT_PACKAGE: MenuId = uml("object-package");
    pub const OBJECT_CLASSIFIER: MenuId = uml("object-classifier");
    pub const SLOT_VALUE: MenuId = uml("slot-value");
    pub const SLOT_OBJECT: MenuId = uml("slot-object");
    pub fn is_of_slot(menu: MenuId) -> bool {
        [SLOT_VALUE, SLOT_OBJECT].iter().any(|kind| menu.index_in(*kind).is_some())
    }
    pub const LINK_END: MenuId = uml("link-end");
    pub const LINK_ASSOCIATION: MenuId = uml("link-association");
    pub const PACKAGE_DEFAULT: MenuId = uml("package-default");
    pub const IMPORT_VISIBILITY: MenuId = uml("import-visibility");
    pub const PACKAGED_VISIBILITY: MenuId = uml("packaged-visibility");
    pub const CONVERT_KIND: MenuId = uml("convert-kind");
    pub const CONVERT_VISIBILITY: MenuId = uml("convert-visibility");
    pub const CONVERT_SURVIVOR: MenuId = uml("convert-survivor");
    pub const CONVERT_FINAL_VISIBILITY: MenuId = uml("convert-final-visibility");
    pub const CONVERT: [MenuId; 4] = [CONVERT_KIND, CONVERT_VISIBILITY, CONVERT_SURVIVOR, CONVERT_FINAL_VISIBILITY];
    pub const SET_MEMBER: MenuId = uml("set-member");
    pub const SET_JOIN: MenuId = uml("set-join");
    pub const CONSTRAINT_LANGUAGE: MenuId = uml("constraint-language");
    pub const CONSTRAINT_ELEMENT: MenuId = uml("constraint-element");
    pub const STEREOTYPE_PROFILE: MenuId = uml("stereotype-profile");
    pub const STEREOTYPE_EXTENDS: MenuId = uml("stereotype-extends");
    pub const EXTENSION_METACLASS: MenuId = uml("extension-metaclass");
    pub const APPLIED_PROFILE: MenuId = uml("applied-profile");
    pub const STEREOTYPE_PICK: MenuId = uml("stereotype-pick");
    pub const STEREOTYPE_VALUE: MenuId = uml("stereotype-value");
}

#[derive(Debug, Default)]
pub struct UmlState {
    pub type_choices: Option<crate::uml_panel::TypeChoices>,
    pub targets: Vec<crate::uml_panel::TargetChoices>,
    pub final_refused: Option<Uuid>,
    pub leaf_refused: Option<Uuid>,
    pub default_refused: Option<(Uuid, String)>,
    pub import_refused: Option<String>,
    pub merge_read: Option<crate::uml_merges::MergeRead>,
    pub visibility_refused: Option<String>,
    pub set_name_focus: Option<Uuid>,
    pub set_refused: Option<(Uuid, String)>,
    pub profile_edit: Option<crate::uml_profiles::ProfileEdit>,
    pub profile_refused: Option<crate::uml_profiles::ProfileRefusal>,
    pub stereotypes: crate::uml_stereotypes::Stereotypes,
    pub slots: Vec<crate::uml_slots::SlotEdit>,
    pub object_value: Option<crate::uml_objects::ValueTyped>,
    pub picker: crate::uml_object_pick::Picker,
    pub link_end: Option<crate::uml_links::Opened>,
    pub member: Option<crate::uml_panel::MemberEdit>,
    pub constraint: Option<crate::uml_constraints::ConstraintEdit>,
    pub ends: Option<crate::uml_relate::EndsEdit>,
    pub qualifier: Option<crate::uml_qualifiers::QualifierEdit>,
    pub template: Option<crate::uml_templates::TemplateEdit>,
    pub template_in_use: Option<crate::uml_templates::InUse>,
    pub binding: Option<crate::uml_bindings::BindingDraft>,
    pub nary_end: Option<crate::uml_nary::EndEdit>,
    pub nary_remove: Option<crate::uml_nary::RemoveAsk>,
    pub participation: Option<crate::uml_participation::Pick>,
    pub participants: Option<crate::uml_participation::Offered>,
    pub associations: Option<crate::uml_participation::Listed>,
    pub inline: Option<crate::uml_inline::InlineMember>,
    pub line_menu: Option<Pos2>,
    pub nary: Option<crate::uml_nary::Nary>,
    pub nary_menu: Option<(Pos2, Uuid)>,
    pub link: Option<crate::uml_link_draw::Linking>,
    pub supplier: Option<crate::uml_supplier::Pending>,
    pub convert: Option<crate::uml_convert::Review>,
    pub new_element: Option<crate::uml_new_element::NewElement>,
    pub choosing: Option<crate::uml_choose::Choosing>,
    pub move_use_case: Option<crate::uml_move_use_case::MoveUseCase>,
    pub include_cycle: Option<crate::uml_include_cycle::IncludeCycle>,
    pub inclusion: std::cell::RefCell<Option<crate::uml_use_case_lines::Asked>>,
    pub keyboard_back: Option<egui::Id>,
    pub goal_owners: Option<crate::uml_use_cases::Owners>,
    pub relation: crate::uml_relate::Relate,
    pub use_case_relation: crate::uml_relate::Relate,
    pub system: crate::uml_system::System,
    pub classifier: crate::uml_classifier::Classifier,
    pub nav: crate::uml_package_nav::Nav,
    pub effective: crate::effective::worker::Worker,
}

pub fn uml(states: &NotationStates) -> Option<&UmlState> {
    states.own()
}

pub fn uml_mut(states: &mut NotationStates) -> Option<&mut UmlState> {
    states.own_mut()
}

impl NotationState for UmlState {
    fn retain_valid(&mut self, store: &Store, canvas: &archforge_shell_api::canvas::State) {
        crate::uml_panel::retain_valid(&mut self.member, store);
        crate::uml_constraints::retain_valid(&mut self.constraint, store);
        crate::uml_qualifiers::retain_valid(&mut self.qualifier, store);
        crate::uml_templates::retain_valid(&mut self.template, &mut self.template_in_use, store);
        crate::uml_profiles::retain_valid(&mut self.profile_edit, store);
        if self.profile_refused.as_ref().is_some_and(|r| store.by_uuid(r.owner).is_none()) {
            self.profile_refused = None;
        }
        crate::uml_bindings::retain_valid(&mut self.binding, store);
        crate::uml_nary::retain_valid(self, store);
        crate::uml_participation::retain_valid(&mut self.participation, store);
        crate::uml_stereotypes::retain_valid(&mut self.stereotypes, store);
        if self.object_value.as_ref().is_some_and(|v| store.by_uuid(v.object).is_none()) {
            self.object_value = None;
        }
        if self.ends.as_ref().is_some_and(|e| store.by_uuid(e.association).is_none()) {
            self.ends = None;
        }
        crate::uml_nary::retain(self, canvas, store);
        crate::uml_link_draw::retain(self, canvas, store);
        if self.supplier.as_ref().is_some_and(|s| canvas.active != Some(s.diagram)) {
            self.supplier = None;
        }
        crate::uml_inline::retain_valid(&mut self.inline, store);
        self.nav.keep_open(&canvas.tabs);
    }

    fn editing(&self) -> bool {
        self.open_editors().iter().any(|(_, open)| open.is_some()) || !self.field_edits().is_empty() || self.inline.is_some() || self.drawing()
    }

    fn drawing(&self) -> bool {
        self.nary.is_some() || self.link.is_some()
    }

    fn unkept(&self, store: &Store) -> bool {
        self.slots.iter().any(|e| crate::uml_slots::unkept(store, e))
            || self.object_value.as_ref().is_some_and(|v| crate::uml_objects::value_unkept(store, v))
            || self.stereotypes.value.as_ref().is_some_and(|v| crate::uml_stereotypes::unkept(store, v))
            || self.ends.as_ref().is_some_and(|e| crate::uml_relate::unkept(store, e))
    }

    fn open_editors(&self) -> Vec<(Editor, OpenEditor)> {
        vec![
            (MEMBER, self.member.as_ref().map(|e| ((e.target, e.kind as usize), e.refused.clone()))),
            (CONSTRAINT, self.constraint.as_ref().map(|e| ((e.target, 0), e.refused.clone()))),
            (QUALIFIER, self.qualifier.as_ref().map(|e| ((e.target, e.end), e.refused.clone()))),
            (TEMPLATE, self.template.as_ref().map(|e| ((e.target, 0), e.refused.clone()))),
            (PROFILE, self.profile_edit.as_ref().map(|e| ((e.target.as_deref().and_then(Uuid::parse), 0), None))),
            (PARTICIPATION, self.participation.as_ref().and_then(|pick| pick.open())),
            (NARY_END, self.nary_end.as_ref().map(|e| ((Some(e.association), e.end), e.refused.as_ref().map(|(_, why)| why.clone())))),
        ]
    }

    fn field_edits(&self) -> Vec<FieldEdit> {
        let new_binding = self.binding.as_ref().filter(|d| d.binding.is_none());
        [
            (NARY_REMOVE, self.nary_remove.is_some(), None),
            (SLOT, !self.slots.is_empty(), None),
            (OBJECT_VALUE, self.object_value.is_some(), None),
            (STEREOTYPE_VALUE, self.stereotypes.value.is_some(), None),
            (ENDS, self.ends.as_ref().is_some_and(|e| e.unwritten().is_some()), None),
            (BINDING, self.binding.is_some(), new_binding.map(|d| Over { diagram: d.diagram, selected: d.opened_over })),
        ]
        .into_iter()
        .filter_map(|(field, open, over)| open.then_some(FieldEdit { field, over }))
        .collect()
    }

    fn close_editors(&mut self, menu: &mut Option<MenuId>) {
        if self.member.as_ref().is_some_and(|e| !e.opened) {
            self.member = None;
        }
        self.final_refused = None;
        self.leaf_refused = None;
        self.default_refused = None;
        self.import_refused = None;
        self.visibility_refused = None;
        self.set_refused = None;
        self.profile_refused = None;
        self.stereotypes = crate::uml_stereotypes::Stereotypes::default();
        if self.profile_edit.as_ref().is_some_and(|e| !e.opened) {
            self.profile_edit = None;
        }
        if self.constraint.as_ref().is_some_and(|e| !e.opened) {
            self.constraint = None;
        }
        if self.qualifier.as_ref().is_some_and(|e| !e.opened) {
            self.qualifier = None;
        }
        if self.template.as_ref().is_some_and(|e| !e.opened) {
            self.template = None;
        }
        self.template_in_use = None;
        if menu.is_some_and(|m| {
            let placed = [
                menus::BINDING_BOUND,
                menus::BINDING_TEMPLATE,
                menus::BINDING_ARGUMENT,
                menus::LINK_END,
                menus::ACTOR_OWNER,
                menus::COMPONENT_OWNER,
                menus::USE_CASE_OWNER,
                menus::ASSOCIATION_ACTOR,
                menus::ASSOCIATION_USE_CASE,
                menus::OBJECT_PACKAGE,
                menus::PACKAGE_PARENT,
                menus::CLASS_OWNER,
            ];
            menus::is_of_slot(m) || placed.iter().any(|kind| m.index_in(*kind).is_some())
        }) {
            *menu = None;
        }
        if self.nary_end.as_ref().is_some_and(|e| !e.opened) {
            self.nary_end = None;
        }
        self.nary_remove = None;
        self.participation = None;
        if self.convert.take().is_some() && menu.is_some_and(|m| menus::CONVERT.contains(&m)) {
            *menu = None;
        }
    }

    fn holding_keys(&self) -> usize {
        [
            self.inline.is_some(),
            self.line_menu.is_some(),
            self.nary_menu.is_some(),
            matches!(self.link, Some(crate::uml_link_draw::Linking::Choosing { .. })),
            self.supplier.is_some(),
            self.convert.is_some(),
            self.new_element.is_some(),
            self.choosing.is_some(),
            self.move_use_case.is_some(),
            self.include_cycle.is_some(),
        ]
        .into_iter()
        .filter(|open| *open)
        .count()
    }

    fn dialog_open(&self) -> bool {
        self.convert.is_some()
            || self.new_element.is_some()
            || self.choosing.is_some()
            || self.move_use_case.is_some()
            || self.include_cycle.is_some()
    }

    fn menu_takes_keys(&self, menu: MenuId) -> bool {
        [
            menus::STEREOTYPE_PICK,
            menus::ACTOR_OWNER,
            menus::COMPONENT_OWNER,
            menus::USE_CASE_OWNER,
            menus::ASSOCIATION_ACTOR,
            menus::ASSOCIATION_USE_CASE,
            menus::OBJECT_PACKAGE,
        ]
        .contains(&menu)
            || [menus::SLOT_OBJECT, menus::LINK_END].iter().any(|kind| menu.index_in(*kind).is_some())
    }

    fn set_aside(&mut self) {
        self.nary = None;
        self.nary_menu = None;
        self.link = None;
        self.move_use_case = None;
        self.include_cycle = None;
        if let Some(form) = &mut self.new_element {
            form.set_aside();
        }
        if let Some(open) = &mut self.choosing {
            open.set_aside();
        }
        self.effective.park();
    }

    fn history_replaced(&mut self) {
        self.nav.forget();
        self.effective.clear();
        let was = std::mem::take(self);
        let picker = if was.new_element.is_some() { was.picker } else { Default::default() };
        *self = UmlState {
            picker,
            new_element: was.new_element,
            choosing: was.choosing,
            relation: was.relation,
            use_case_relation: was.use_case_relation,
            classifier: was.classifier,
            system: was.system,
            nav: was.nav,
            effective: was.effective,
            inline: was.inline,
            line_menu: was.line_menu,
            nary: was.nary,
            nary_menu: was.nary_menu,
            link: was.link,
            supplier: was.supplier,
            ..UmlState::default()
        };
    }

    fn hand_over(&mut self, next: &mut dyn NotationState) {
        if let Some(next) = <dyn std::any::Any>::downcast_mut::<UmlState>(next) {
            next.effective = std::mem::take(&mut self.effective);
        }
    }

    fn tab_closed(&mut self, diagram: Uuid) {
        self.nav.closed(diagram);
    }

    fn canvas_pressed(&mut self) {
        (self.line_menu, self.nary_menu) = (None, None);
    }

    fn card_draft(&self, store: &Store) -> Option<(Obj, usize, Option<usize>)> {
        crate::uml_inline::draft(self.inline.as_ref()?, store)
    }
}
