mod drawn_links;
mod includes;
mod link_objects;
mod new_element;
#[cfg(test)]
mod object_figures;
mod object_picker;
mod object_value;
mod slot_editor;
mod slot_paths;
mod structure_guide;
mod subjects;
mod uml_samples;
mod use_cases;
mod versions;

use archforge_er_ui::snapshot::er_state::er_mut;
use archforge_er_ui::snapshot::{er_indexes, er_keys, er_place, er_table};
use archforge_ui_egui::testing;
use archforge_ui_egui::theme::ThemeKind;
use archforge_ui_egui::{Folder, Services, Shell};
use archforge_uml_ui::snapshot::uml_state::{menus, uml_mut};
use archforge_uml_ui::snapshot::{
    uml_bindings, uml_classifier, uml_constraints, uml_convert, uml_inline, uml_nary, uml_objects, uml_package_nav, uml_panel, uml_profiles,
    uml_qualifiers, uml_relate, uml_stereotypes, uml_templates, uml_ui,
};

macro_rules! screens {
    ($($(#[$doc:meta])* $name:literal => $screen:ident,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Screen {
            $($(#[$doc])* $screen,)*
        }

        pub const SCREENS: &[(&str, Screen)] = &[$(($name, Screen::$screen),)*];
    };
}

screens! {
    "home" => Home,
    "home-gallery" => HomeGallery,
    "home-search" => HomeSearch,
    "home-settings" => HomeSettings,
    "home-about" => HomeAbout,
    "settings-ai-agents-empty" => SettingsAgentsEmpty,
    "settings-ai-agents-missing" => SettingsAgentsMissing,
    "settings-ai-agents-ready" => SettingsAgentsReady,
    "settings-ai-agents-refused" => SettingsAgentsRefused,
    "settings-ai-agents-device-code" => SettingsAgentsDeviceCode,
    "settings-ai-agents-no-store" => SettingsAgentsNoStore,
    "settings-ai-agents-not-available" => SettingsAgentsNotAvailable,
    "home-dolt-missing" => HomeDoltMissing,
    "home-cannot-open" => HomeCannotOpen,
    "new-project" => NewProject,
    "new-project-failed" => NewProjectFailed,
    "new-project-folder" => NewProjectFolder,
    "workspace" => Workspace,
    "workspace-schema" => WorkspaceSchema,
    "workspace-table" => WorkspaceTable,
    "workspace-skills" => WorkspaceSkills,
    "workspace-skill-tab" => WorkspaceSkillTab,
    "workspace-skill-preview" => WorkspaceSkillPreview,
    "workspace-skill-link" => WorkspaceSkillLink,
    "workspace-skill-new" => WorkspaceSkillNew,
    "workspace-key-editor" => WorkspaceKeyEditor,
    "workspace-column-editor" => WorkspaceColumnEditor,
    "workspace-index-editor" => WorkspaceIndexEditor,
    "workspace-subtypes" => WorkspaceSubtypes,
    "workspace-schema-types" => WorkspaceSchemaTypes,
    "workspace-schema-objects" => WorkspaceSchemaObjects,
    "workspace-cross-schema" => WorkspaceCrossSchema,
    "workspace-routing" => WorkspaceRouting,
    "workspace-class-diagram" => WorkspaceClassDiagram,
    "workspace-class-diagram-read" => WorkspaceClassDiagramRead,
    "workspace-new-diagram-kind" => WorkspaceNewDiagramKind,
    "workspace-new-diagram-type" => WorkspaceNewDiagramType,
    "workspace-new-diagram-details" => WorkspaceNewDiagramDetails,
    "workspace-new-diagram-use-case" => WorkspaceNewDiagramUseCase,
    "workspace-new-diagram-use-case-details" => WorkspaceNewDiagramUseCaseDetails,
    "workspace-new-diagram-context" => WorkspaceNewDiagramContext,
    "workspace-new-diagram-context-removed" => WorkspaceNewDiagramContextRemoved,
    "workspace-delete-context" => WorkspaceDeleteContext,
    "workspace-use-case-diagram" => WorkspaceUseCaseDiagram,
    "workspace-actors" => WorkspaceActors,
    "workspace-actor-properties" => WorkspaceActorProperties,
    "workspace-actor-figures" => WorkspaceActorFigures,
    "workspace-new-actor" => WorkspaceNewActor,
    "workspace-new-actor-name-taken" => WorkspaceNewActorNameTaken,
    "workspace-new-use-case" => WorkspaceNewUseCase,
    "workspace-new-use-case-owners" => WorkspaceNewUseCaseOwners,
    "workspace-system-kinds" => WorkspaceSystemKinds,
    "workspace-choose-system" => WorkspaceChooseSystem,
    "workspace-new-class" => WorkspaceNewClass,
    "workspace-new-component-name-taken" => WorkspaceNewComponentNameTaken,
    "workspace-component-properties" => WorkspaceComponentProperties,
    "workspace-use-cases" => WorkspaceUseCases,
    "workspace-use-case-new-inside" => WorkspaceUseCaseNewInside,
    "workspace-use-case-figures" => WorkspaceUseCaseFigures,
    "workspace-system-boundaries" => WorkspaceSystemBoundaries,
    "workspace-use-case-owners" => WorkspaceUseCaseOwners,
    "workspace-move-use-case" => WorkspaceMoveUseCase,
    "workspace-cannot-move-use-case" => WorkspaceCannotMoveUseCase,
    "workspace-use-case-lines" => WorkspaceUseCaseLines,
    "workspace-use-case-line-dragged" => WorkspaceUseCaseLineDragged,
    "workspace-include-lines" => WorkspaceIncludeLines,
    "workspace-include-dragged" => WorkspaceIncludeDragged,
    "workspace-include-cycle" => WorkspaceIncludeCycle,
    "workspace-include-target" => WorkspaceIncludeTarget,
    "workspace-include-properties" => WorkspaceIncludeProperties,
    "workspace-include-goal" => WorkspaceIncludeGoal,
    "workspace-choose-subject" => WorkspaceChooseSubject,
    "workspace-subject-depicted" => WorkspaceSubjectDepicted,
    "workspace-new-use-case-inside" => WorkspaceNewUseCaseInside,
    "workspace-new-use-case-subjects" => WorkspaceNewUseCaseSubjects,
    "workspace-use-case-association" => WorkspaceUseCaseAssociation,
    "workspace-use-case-actors" => WorkspaceUseCaseActors,
    "workspace-packages" => WorkspacePackages,
    "workspace-inside-package" => WorkspaceInsidePackage,
    "workspace-effective" => WorkspaceEffective,
    "workspace-effective-sources" => WorkspaceEffectiveSources,
    "workspace-effective-source-opened" => WorkspaceEffectiveSourceOpened,
    "workspace-effective-source-leave" => WorkspaceEffectiveSourceLeave,
    "workspace-effective-source-choose" => WorkspaceEffectiveSourceChoose,
    "workspace-effective-version" => WorkspaceEffectiveVersion,
    "workspace-effective-version-source" => WorkspaceEffectiveVersionSource,
    "workspace-effective-whole" => WorkspaceEffectiveWhole,
    "workspace-effective-empty" => WorkspaceEffectiveEmpty,
    "workspace-effective-refreshing" => WorkspaceEffectiveRefreshing,
    "workspace-effective-limit" => WorkspaceEffectiveLimit,
    "workspace-effective-failed" => WorkspaceEffectiveFailed,
    "workspace-effective-returned" => WorkspaceEffectiveReturned,
    "workspace-effective-narrow" => WorkspaceEffectiveNarrow,
    "workspace-effective-source-chosen" => WorkspaceEffectiveSourceChosen,
    "workspace-effective-source-chosen-integration" => WorkspaceEffectiveSourceChosenIntegration,
    "workspace-package-parent" => WorkspacePackageParent,
    "workspace-package-default" => WorkspacePackageDefault,
    "workspace-package-top" => WorkspacePackageTop,
    "workspace-package-returned" => WorkspacePackageReturned,
    "workspace-package-paths" => WorkspacePackagePaths,
    "workspace-package-overlap" => WorkspacePackageOverlap,
    "workspace-package-defaults" => WorkspacePackageDefaults,
    "workspace-package-default-fix" => WorkspacePackageDefaultFix,
    "workspace-invalid-model" => WorkspaceInvalidModel,
    "workspace-diagrams" => WorkspaceDiagrams,
    "workspace-diagram-delete-default" => WorkspaceDiagramDeleteDefault,
    "workspace-toolbar-class" => WorkspaceToolbarClass,
    "workspace-toolbar-package" => WorkspaceToolbarPackage,
    "workspace-toolbar-package-more" => WorkspaceToolbarPackageMore,
    "workspace-toolbar-object" => WorkspaceToolbarObject,
    "workspace-toolbar-object-more" => WorkspaceToolbarObjectMore,
    "workspace-chat" => WorkspaceChat,
    "workspace-chat-empty" => WorkspaceChatEmpty,
    "workspace-chat-streaming" => WorkspaceChatStreaming,
    "workspace-chat-changes" => WorkspaceChatChanges,
    "workspace-chat-stopped" => WorkspaceChatStopped,
    "workspace-chat-rate-limited" => WorkspaceChatRateLimited,
    "workspace-chat-network-lost" => WorkspaceChatNetworkLost,
    "workspace-chat-model-unavailable" => WorkspaceChatModelUnavailable,
    "workspace-chat-history" => WorkspaceChatHistory,
    "workspace-chat-delete-menu" => WorkspaceChatDeleteMenu,
    "workspace-chat-delete-confirm" => WorkspaceChatDeleteConfirm,
    "workspace-chat-deleted" => WorkspaceChatDeleted,
    "workspace-class-sizing" => WorkspaceClassSizing,
    "workspace-class-members" => WorkspaceClassMembers,
    "workspace-member-editor" => WorkspaceMemberEditor,
    "workspace-inline-member" => WorkspaceInlineMember,
    "workspace-association" => WorkspaceAssociation,
    "workspace-multiplicity-presets" => WorkspaceMultiplicityPresets,
    "workspace-multiplicity-refused" => WorkspaceMultiplicityRefused,
    "workspace-relate-kinds" => WorkspaceRelateKinds,
    "workspace-interface" => WorkspaceInterface,
    "workspace-enumeration" => WorkspaceEnumeration,
    "workspace-data-type" => WorkspaceDataType,
    "workspace-primitive-type" => WorkspacePrimitiveType,
    "workspace-literals" => WorkspaceLiterals,
    "workspace-classifier-kinds" => WorkspaceClassifierKinds,
    "workspace-realization" => WorkspaceRealization,
    "workspace-association-class" => WorkspaceAssociationClass,
    "workspace-modifiers" => WorkspaceModifiers,
    "workspace-final" => WorkspaceFinal,
    "workspace-leaf" => WorkspaceLeaf,
    "workspace-generalization-sets" => WorkspaceGeneralizationSets,
    "workspace-objects" => WorkspaceObjects,
    "workspace-object-classifiers" => WorkspaceObjectClassifiers,
    "workspace-instances" => WorkspaceInstances,
    "workspace-instances-many" => WorkspaceInstancesMany,
    "workspace-links" => WorkspaceLinks,
    "workspace-object-cards" => WorkspaceObjectCards,
    "workspace-object-cards-afar" => WorkspaceObjectCardsAfar,
    "workspace-object-cards-small" => WorkspaceObjectCardsSmall,
    "workspace-object-cards-large" => WorkspaceObjectCardsLarge,
    "workspace-object-cards-selected" => WorkspaceObjectCardsSelected,
    "workspace-object-slots" => WorkspaceObjectSlots,
    "workspace-object-slots-cut" => WorkspaceObjectSlotsCut,
    "workspace-object-slots-afar" => WorkspaceObjectSlotsAfar,
    "workspace-object-value" => WorkspaceObjectValue,
    "workspace-object-values" => WorkspaceObjectValues,
    "workspace-object-value-refused" => WorkspaceObjectValueRefused,
    "workspace-slot-editor" => WorkspaceSlotEditor,
    "workspace-slot-editor-typing" => WorkspaceSlotEditorTyping,
    "workspace-slot-editor-replace" => WorkspaceSlotEditorReplace,
    "workspace-slot-editor-narrow" => WorkspaceSlotEditorNarrow,
    "workspace-slot-editor-nested" => WorkspaceSlotEditorNested,
    "workspace-slot-editor-nested-typing" => WorkspaceSlotEditorNestedTyping,
    "workspace-object-picker" => WorkspaceObjectPicker,
    "workspace-object-picker-filtered" => WorkspaceObjectPickerFiltered,
    "workspace-object-picker-several" => WorkspaceObjectPickerSeveral,
    "workspace-object-picker-none" => WorkspaceObjectPickerNone,
    "workspace-object-picker-alike" => WorkspaceObjectPickerAlike,
    "workspace-object-picker-narrow" => WorkspaceObjectPickerNarrow,
    "workspace-link-figure" => WorkspaceLinkFigure,
    "workspace-link-adorned" => WorkspaceLinkAdorned,
    "workspace-link-nary" => WorkspaceLinkNary,
    "workspace-link-choosing" => WorkspaceLinkChoosing,
    "workspace-link-drawing" => WorkspaceLinkDrawing,
    "workspace-link-properties" => WorkspaceLinkProperties,
    "workspace-link-nary-properties" => WorkspaceLinkNaryProperties,
    "workspace-link-end" => WorkspaceLinkEnd,
    "workspace-link-object" => WorkspaceLinkObject,
    "workspace-slot-row-figure" => WorkspaceSlotRowFigure,
    "workspace-slot-path-figure" => WorkspaceSlotPathFigure,
    "workspace-slot-path" => WorkspaceSlotPath,
    "workspace-slot-path-properties" => WorkspaceSlotPathProperties,
    "workspace-slot-path-check" => WorkspaceSlotPathCheck,
    "workspace-slot-path-mixed" => WorkspaceSlotPathMixed,
    "workspace-qualifiers" => WorkspaceQualifiers,
    "workspace-qualifier-refused" => WorkspaceQualifierRefused,
    "workspace-nested-classifiers" => WorkspaceNestedClassifiers,
    "workspace-dependency" => WorkspaceDependency,
    "workspace-dependency-convert" => WorkspaceDependencyConvert,
    "workspace-dependency-convert-refused" => WorkspaceDependencyConvertRefused,
    "workspace-dependency-convert-survivor" => WorkspaceDependencyConvertSurvivor,
    "workspace-dependency-convert-survivor-public" => WorkspaceDependencyConvertSurvivorPublic,
    "workspace-dependency-convert-stale" => WorkspaceDependencyConvertStale,
    "workspace-dependency-convert-applied" => WorkspaceDependencyConvertApplied,
    "workspace-package-import" => WorkspacePackageImport,
    "workspace-package-import-convert" => WorkspacePackageImportConvert,
    "workspace-package-merge" => WorkspacePackageMerge,
    "workspace-package-merge-convert" => WorkspacePackageMergeConvert,
    "workspace-relationship-reuse" => WorkspaceRelationshipReuse,
    "workspace-dependency-supplier" => WorkspaceDependencySupplier,
    "workspace-dependency-supplier-gone" => WorkspaceDependencySupplierGone,
    "workspace-template" => WorkspaceTemplate,
    "workspace-template-kinds" => WorkspaceTemplateKinds,
    "workspace-template-in-use" => WorkspaceTemplateInUse,
    "workspace-profiles" => WorkspaceProfiles,
    "workspace-profile-refused" => WorkspaceProfileRefused,
    "workspace-template-binding" => WorkspaceTemplateBinding,
    "workspace-template-binding-new" => WorkspaceTemplateBindingNew,
    "workspace-nary-drawing" => WorkspaceNaryDrawing,
    "workspace-nary" => WorkspaceNary,
    "workspace-nary-binary" => WorkspaceNaryBinary,
    "workspace-stereotypes" => WorkspaceStereotypes,
    "workspace-stereotype-picker" => WorkspaceStereotypePicker,
    "workspace-guide-classes" => GuideClasses,
    "workspace-guide-relate-kinds" => GuideRelateKinds,
    "workspace-guide-association" => GuideAssociation,
    "workspace-guide-classifier-kinds" => GuideClassifierKinds,
    "workspace-guide-literals" => GuideLiterals,
    "workspace-guide-data-type" => GuideDataType,
    "workspace-guide-primitive-type" => GuidePrimitiveType,
    "workspace-guide-realization" => GuideRealization,
    "workspace-guide-association-class" => GuideAssociationClass,
    "workspace-guide-modifiers" => GuideModifiers,
    "workspace-guide-constraints" => GuideConstraints,
    "workspace-guide-result" => GuideResult,
    "workspace-guide-static" => GuideStatic,
    "workspace-guide-qualifier" => GuideQualifier,
    "workspace-guide-nary" => GuideNary,
    "workspace-guide-generalization-set" => GuideGeneralizationSet,
    "workspace-guide-final-leaf" => GuideFinalLeaf,
    "workspace-guide-nested" => GuideNested,
    "workspace-guide-template" => GuideTemplate,
    "workspace-guide-template-binding" => GuideTemplateBinding,
    "workspace-guide-profile" => GuideProfile,
    "workspace-guide-stereotype" => GuideStereotype,
    "workspace-guide-structure-overview" => GuideStructureOverview,
    "workspace-guide-structure-owner" => GuideStructureOwner,
    "workspace-guide-default-replacement" => GuideDefaultReplacement,
    "workspace-guide-default-missing" => GuideDefaultMissing,
    "workspace-guide-dependency-supplier" => GuideDependencySupplier,
    "workspace-guide-conversion-review" => GuideConversionReview,
    "workspace-guide-import-visibility" => GuideImportVisibility,
    "workspace-guide-merge-findings" => GuideMergeFindings,
    "workspace-guide-effective-sources" => GuideEffectiveSources,
    "workspace-guide-effective-stale" => GuideEffectiveStale,
    "workspace-close-ask" => WorkspaceCloseAsk,
    "workspace-versions" => WorkspaceVersions,
    "workspace-version-list" => WorkspaceVersionList,
    "workspace-version-details" => WorkspaceVersionDetails,
    "workspace-version-viewing" => WorkspaceVersionViewing,
    "workspace-change-element" => WorkspaceChangeElement,
    "workspace-change-diagram" => WorkspaceChangeDiagram,
    "workspace-restore-ask" => WorkspaceRestoreAsk,
    "workspace-branches" => WorkspaceBranches,
    "workspace-guide-version-change" => GuideVersionChange,
    "workspace-guide-version-viewing" => GuideVersionViewing,
    "workspace-guide-change-element" => GuideChangeElement,
    "workspace-guide-compare" => GuideCompare,
    "workspace-guide-change-diagram" => GuideChangeDiagram,
    "workspace-search" => WorkspaceSearch,
    "workspace-column-selected" => WorkspaceColumnSelected,
    "workspace-mapping-table" => WorkspaceMappingTable,
    "workspace-diagram-empty" => WorkspaceDiagramEmpty,
    "workspace-diagram" => WorkspaceDiagram,
    "workspace-toast" => WorkspaceToast,
    "workspace-generate" => WorkspaceGenerate,
    "workspace-appearance" => WorkspaceAppearance,
    "workspace-appearance-line" => WorkspaceAppearanceLine,
    "workspace-appearance-picker" => WorkspaceAppearancePicker,
    "workspace-entity-new" => WorkspaceEntityNew,
    "workspace-cardinality" => WorkspaceCardinality,
    "workspace-relationship" => WorkspaceRelationship,
}

impl Screen {
    pub fn named(name: &str) -> Option<Screen> {
        SCREENS.iter().find(|(n, _)| *n == name).map(|(_, screen)| *screen)
    }

    fn size(self) -> Option<(f32, f32)> {
        match self {
            Screen::WorkspaceEffectiveNarrow => Some((1024.0, 768.0)),
            s if slot_editor::SCREENS.contains(&s) => Some((1440.0, 1560.0)),
            _ => None,
        }
    }
}

pub fn render(width: f32, height: f32, scale: f32, theme: ThemeKind) -> Result<(u32, u32, Vec<u8>), String> {
    render_screen(width, height, scale, theme, Screen::Home)
}

pub fn render_screen(width: f32, height: f32, scale: f32, theme: ThemeKind, screen: Screen) -> Result<(u32, u32, Vec<u8>), String> {
    let mut harness = drawn(width, height, scale, theme, screen)?;
    let image = harness.render()?;
    let (w, h) = (image.width(), image.height());
    Ok((w, h, image.into_raw()))
}

fn drawn(width: f32, height: f32, scale: f32, theme: ThemeKind, screen: Screen) -> Result<egui_kittest::Harness<'static, Shell>, String> {
    let (width, height) = screen.size().unwrap_or((width, height));
    let (mut shell, hover) = prepared(theme, screen)?;
    effective_inline(&mut shell, screen)?;
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(width, height)).with_pixels_per_point(scale).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            let window = ui.ctx().content_rect();
            let mut full = ui.new_child(egui::UiBuilder::new().max_rect(window));
            full.set_clip_rect(window);
            shell.ui(&mut full);
        },
        shell,
    );
    harness.run();
    if screen == Screen::WorkspaceTemplateInUse {
        testing::cx(harness.state_mut(), uml_samples::remove_sample);
        harness.run();
    }
    if matches!(screen, Screen::WorkspaceInstances | Screen::WorkspaceInstancesMany) {
        instances_in_view(&mut harness)?;
    }
    if versions::SCREENS.contains(&screen) {
        versions::reach(&mut harness, screen)?;
    }
    if structure_guide::SCREENS.contains(&screen) {
        structure_guide::reach(&mut harness, screen)?;
    }
    if slot_editor::SCREENS.contains(&screen) {
        slot_editor::reach(&mut harness, screen)?;
    }
    if [&new_element::ACTOR_SCREENS[..], &new_element::USE_CASE_SCREENS, &new_element::SYSTEM_SCREENS].concat().contains(&screen) {
        new_element::reach(&mut harness, screen)?;
    }
    if use_cases::SCREENS.contains(&screen) {
        use_cases::reach(&mut harness, screen)?;
    }
    if includes::SCREENS.contains(&screen) {
        includes::reach(&mut harness, screen)?;
    }
    if subjects::SCREENS.contains(&screen) {
        subjects::reach(&mut harness, screen)?;
    }
    if object_picker::SCREENS.contains(&screen) {
        object_picker::reach(&mut harness, screen)?;
    }
    if object_value::SCREENS.contains(&screen) {
        object_value::reach(&mut harness, screen)?;
    }
    if drawn_links::SCREENS.contains(&screen) {
        drawn_links::reach(&mut harness, screen)?;
    }
    if link_objects::SCREENS.contains(&screen) {
        link_objects::reach(&mut harness, screen)?;
    }
    let sources = [
        Screen::WorkspaceEffectiveSources,
        Screen::WorkspaceEffectiveSourceOpened,
        Screen::WorkspaceEffectiveSourceLeave,
        Screen::WorkspaceEffectiveSourceChoose,
        Screen::WorkspaceEffectiveSourceChosen,
        Screen::WorkspaceEffectiveSourceChosenIntegration,
        Screen::WorkspaceEffectiveWhole,
        Screen::WorkspaceEffectiveRefreshing,
        Screen::WorkspaceEffectiveReturned,
        Screen::WorkspaceEffectiveNarrow,
    ];
    if screen == Screen::WorkspaceEffective || sources.contains(&screen) {
        effective_drawn(&mut harness)?;
    }
    if sources.contains(&screen) {
        effective_selected(&mut harness, "Order")?;
    }
    if matches!(screen, Screen::WorkspaceEffectiveEmpty | Screen::WorkspaceEffectiveLimit | Screen::WorkspaceEffectiveFailed) {
        effective_answered(&mut harness)?;
    }
    if matches!(screen, Screen::WorkspaceEffectiveSourceOpened | Screen::WorkspaceEffectiveSourceChoose) || CHOSEN.contains(&screen) {
        source_opened(&mut harness, "Shared")?;
    }
    if screen == Screen::WorkspaceEffectiveSourceChosen {
        source_chosen(&mut harness, "Shared details")?;
    }
    if screen == Screen::WorkspaceEffectiveSourceChosenIntegration {
        source_chosen(&mut harness, "Integration detail")?;
    }
    if screen == Screen::WorkspaceEffectiveSourceLeave {
        source_opened(&mut harness, "Sales")?;
    }
    if matches!(screen, Screen::WorkspaceEffectiveRefreshing | Screen::WorkspaceEffectiveReturned) {
        effective_held(harness.state_mut())?;
        if screen == Screen::WorkspaceEffectiveRefreshing {
            let invoice = class_in(harness.state(), "Sales", "Invoice")?;
            testing::run(harness.state_mut(), "uml.class.rename", serde_json::json!({ "class": invoice.to_string(), "name": "Bill" }))?;
            harness.run();
        } else {
            source_opened(&mut harness, "Shared")?;
            let order = class_in(harness.state(), "Shared", "Order")?;
            let p = serde_json::json!({ "class": order.to_string(), "name": "currency", "type": "String" });
            testing::run(harness.state_mut(), "uml.attribute.add", p)?;
            harness.run();
            versions::click(&mut harness, "workspace.canvas.effective.return")?;
            harness.event(egui::Event::PointerGone);
            harness.run();
        }
        effective_refreshing(&harness)?;
    }
    if matches!(screen, Screen::WorkspaceEffectiveVersion | Screen::WorkspaceEffectiveVersionSource) {
        versions::view_kept(&mut harness)?;
        sample_effective(harness.state_mut())?;
        effective_drawn(&mut harness)?;
        effective_selected(&mut harness, "Order")?;
    }
    if screen == Screen::WorkspaceEffectiveVersionSource {
        source_opened(&mut harness, "Shared")?;
    }
    let converted = [Screen::WorkspaceDependencyConvert, Screen::WorkspaceDependencyConvertRefused, Screen::WorkspacePackageMergeConvert];
    if SURVIVOR.contains(&screen) || converted.contains(&screen) || screen == Screen::WorkspacePackageImportConvert {
        let shell = harness.state_mut();
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let d = shell.session.as_ref().and_then(|s| s.view().selection.first().copied()).ok_or("nothing is selected")?;
        let mut review = uml_convert::Review::new(store.uuid(d).map_err(|e| e.to_string())?);
        (review.target, review.visibility) = if screen == Screen::WorkspacePackageImportConvert { (Some(0), None) } else { (Some(1), Some(0)) };
        review.final_visibility = (screen == Screen::WorkspaceDependencyConvertSurvivorPublic).then_some(0);
        if let Some(uml) = uml_mut(testing::notation_states(shell)) {
            uml.convert = Some(review);
        }
        harness.run();
    }
    if screen == Screen::WorkspaceDependencyConvertStale {
        let s = harness.state().session.as_ref().ok_or("no project is open")?;
        let d = s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok()).ok_or("nothing is selected")?;
        testing::run(harness.state_mut(), "uml.relationship.rename", serde_json::json!({ "relationship": d.to_string(), "name": "Price check" }))?;
        harness.run();
    }
    if screen == Screen::WorkspaceDependencyConvertApplied {
        versions::click(&mut harness, &format!("{}.apply", uml_convert::ID))?;
    }
    if let Some(id) = hover
        && let Some(w) = harness.state().widgets().iter().find(|w| w.id == id)
    {
        let at = egui::pos2((w.rect[0] + w.rect[2]) / 2.0, w.rect[1] + 12.0);
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
    }
    Ok(harness)
}

fn chat_screen(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use archforge_ui_egui::chat::{ChatEvent, ChatFailure, FailureKind, TurnEnd};
    use archforge_ui_egui::chat_fixture as fx;
    use archforge_ui_egui::chat_store::{Anchor, AnchorRole, ToolFacts, ToolStatus};
    let rig = fx::sample(shell, screen != Screen::WorkspaceChatEmpty, uml_ui::open_sample, (archforge_uml::CLASS, "Order"))?;
    let row = |shell: &mut Shell, command: &str, target: Option<(&str, &str)>, read: &[(&str, u32)], detail: Option<&str>| {
        let mut anchors: Vec<Anchor> = Vec::new();
        if let Some((metaclass, name)) = target {
            anchors.push(Anchor {
                element: archforge_mof::Uuid([7; 16]),
                role: AnchorRole::Target,
                metaclass: metaclass.into(),
                name: Some(name.into()),
            });
        }
        let mut n = 0u8;
        for (metaclass, count) in read {
            for _ in 0..*count {
                n = n.wrapping_add(1);
                anchors.push(Anchor { element: archforge_mof::Uuid([n; 16]), role: AnchorRole::Read, metaclass: (*metaclass).into(), name: None });
            }
        }
        let facts = ToolFacts {
            tool: "engine.execute".into(),
            command: Some(command.into()),
            detail: detail.map(str::to_string),
            status: ToolStatus::Done,
            changed_model: false,
            element_count: None,
            anchors,
        };
        if let Some(t) = shell.chat_panel.chat.as_mut().and_then(|c| c.turns.last_mut()) {
            t.items.push(archforge_ui_egui::chat_panel::Item::Tool(facts));
        }
    };
    let failed = |kind: FailureKind, reset: Option<u64>| ChatEvent::TurnEnded(TurnEnd::Failed(ChatFailure { kind, detail: String::new(), reset }));
    let question = "Which classes have no description yet?";
    match screen {
        Screen::WorkspaceChatStreaming => {
            fx::ask(shell, question);
            fx::emit(&rig, shell, ChatEvent::Started { model: fx::NAMED.into(), access: true });
            row(shell, "diagram.get", Some(("diagram_diagram", "Commerce")), &[("uml_class", 8)], None);
            row(shell, "uml.class.list", None, &[("uml_class", 8)], Some("descriptions"));
            fx::emit(
                &rig,
                shell,
                ChatEvent::Text { delta: "Five of the eight classes have no description yet: Customer, OrderLine, Product, Catalog and ".into() },
            );
            rig.agents.access(true);
            fx::settle(shell);
        }
        Screen::WorkspaceChatChanges => {
            archforge_ui_egui::chat_panel::set_allow_changes(shell, true);
            fx::ask(shell, "Add a one-line description to each of them.");
            fx::emit(&rig, shell, ChatEvent::Started { model: fx::NAMED.into(), access: true });
            row(shell, "uml.class.list", None, &[("uml_class", 5)], Some("descriptions"));
            for (name, text) in [
                ("Customer", "A person or company that places orders."),
                ("OrderLine", "One product and its quantity within an order."),
                ("Product", "Something the shop sells, with its price."),
                ("Catalog", "The products offered together."),
                ("PricingService", "Works out what an order costs."),
            ] {
                let id = fx::element(shell, archforge_uml::CLASS, name).ok_or("the sample has no such class")?;
                fx::call(
                    shell,
                    "engine.execute",
                    serde_json::json!({ "command": "element.describe", "params": { "element": id.to_string(), "text": text } }),
                )?;
            }
            fx::emit(
                &rig,
                shell,
                ChatEvent::Message {
                    text: "Done. Each of the five classes now has a one-line description. Undo takes all five back in one step.".into(),
                },
            );
            fx::emit(&rig, shell, ChatEvent::TurnEnded(TurnEnd::Completed));
            rig.agents.access(true);
            fx::settle(shell);
        }
        Screen::WorkspaceChatStopped => {
            fx::ask(shell, "Explain how Payment relates to Order.");
            fx::emit(&rig, shell, ChatEvent::Started { model: fx::NAMED.into(), access: true });
            row(shell, "uml.class.get", Some(("uml_class", "Payment")), &[("uml_property", 2), ("uml_association", 2)], None);
            fx::emit(
                &rig,
                shell,
                ChatEvent::Text {
                    delta: "Payment is linked to Order by the association paid by: an order has at most one payment, and each payment belongs to"
                        .into(),
                },
            );
            archforge_ui_egui::chat_panel::stop(shell);
            fx::emit(&rig, shell, ChatEvent::TurnEnded(TurnEnd::Stopped));
            rig.agents.access(true);
            fx::settle(shell);
        }
        Screen::WorkspaceChatRateLimited | Screen::WorkspaceChatModelUnavailable => {
            fx::ask(shell, question);
            fx::emit(&rig, shell, ChatEvent::Started { model: fx::NAMED.into(), access: true });
            row(shell, "diagram.get", Some(("diagram_diagram", "Commerce")), &[("uml_class", 8)], None);
            let end = if screen == Screen::WorkspaceChatRateLimited {
                failed(FailureKind::RateLimited, Some(fx::NOW + 6 * 60))
            } else {
                failed(FailureKind::ModelUnavailable, None)
            };
            fx::emit(&rig, shell, end);
        }
        Screen::WorkspaceChatNetworkLost => {
            fx::ask(shell, question);
            fx::emit(&rig, shell, failed(FailureKind::Network, None));
        }
        Screen::WorkspaceChatHistory => {
            fx::history(shell, &rig)?;
        }
        Screen::WorkspaceChatDeleteMenu | Screen::WorkspaceChatDeleteConfirm | Screen::WorkspaceChatDeleted => {
            let ids = fx::history(shell, &rig)?;
            let review = *ids.get(2).ok_or("the history has no third conversation")?;
            if screen == Screen::WorkspaceChatDeleteMenu {
                let at = egui::pos2(1452.0, 292.0);
                shell.chat_panel.row_menu = Some(archforge_ui_egui::chat_delete::RowMenu { chat: review, row: 2, at, reached: Some(1) });
            } else {
                archforge_ui_egui::chat_delete::ask(shell, review, 2);
                if screen == Screen::WorkspaceChatDeleted {
                    archforge_ui_egui::chat_delete::confirm(shell);
                    fx::settle(shell);
                    testing::chat_delete_frame(shell);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn prepared(theme: ThemeKind, screen: Screen) -> Result<(Shell, Option<String>), String> {
    archforge_ui_egui::i18n::set_language("en");
    let n = std::sync::atomic::AtomicU64::new(0);
    let ids: std::sync::Arc<dyn Fn() -> archforge_mof::Uuid + Send + Sync> = std::sync::Arc::new(move || {
        let i = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&i.to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_800_000, r)
    });
    let mut shell = Shell::new(Services { ids: Some(ids), ..Services::default() }, &archforge_notations::NOTATIONS, &crate::SCREENS);
    shell.state.theme = theme;
    if matches!(screen, Screen::HomeGallery | Screen::HomeSearch | Screen::HomeCannotOpen) {
        shell.services.projects_folder =
            Some(Folder { path: "/Users/robin/Documents/Archforge".into(), names: ["Documents", "Archforge"].map(String::from).into() });
        let now = testing::now();
        for (name, ago) in [("Billing", 9 * 86_400), ("Warehouse", 2 * 86_400), ("Customer care", 3 * 3_600), ("Commerce platform", 600)] {
            shell.state.remember(name, std::path::Path::new(&format!("/Users/robin/Documents/Archforge/{name}.archforge")), now - ago);
        }
        if screen == Screen::HomeCannotOpen {
            shell.state.home_banner_closed = true;
            shell.open_error = Some("the folder holds no Archforge project, or its files are damaged".into());
        } else {
            shell.state.recent_view = archforge_ui_egui::state::RecentView::Gallery;
        }
        shell.state.pin(std::path::Path::new("/Users/robin/Projects/Architecture"));
        shell.home_search.open = screen == Screen::HomeSearch;
    }
    if screen == Screen::HomeSettings {
        shell.state.user_name = "Ada Lovelace".into();
        archforge_ui_egui::settings::open(&mut shell);
    }
    if screen == Screen::HomeAbout {
        archforge_ui_egui::support::open(&mut shell);
    }
    sample_agents(&mut shell, screen);
    if shell.services.agents.is_none() {
        use archforge_ui_egui::ai_agents::{Look, Provider, fake};
        let look = Look { claude: fake::found(Provider::Claude), codex: fake::found(Provider::Codex), ..Look::default() };
        let mut host = fake::Fake::default();
        host.look = std::sync::Mutex::new(look);
        shell.services.agents = Some(std::sync::Arc::new(host));
    }
    if screen == Screen::HomeDoltMissing {
        shell.dolt_missing = Some("ARCHFORGE_DOLT is not set and no dolt is on the PATH".into());
    }
    if !matches!(
        screen,
        Screen::Home
            | Screen::HomeGallery
            | Screen::HomeSearch
            | Screen::HomeSettings
            | Screen::HomeAbout
            | Screen::SettingsAgentsEmpty
            | Screen::SettingsAgentsMissing
            | Screen::SettingsAgentsReady
            | Screen::SettingsAgentsRefused
            | Screen::SettingsAgentsDeviceCode
            | Screen::SettingsAgentsNoStore
            | Screen::SettingsAgentsNotAvailable
            | Screen::HomeDoltMissing
            | Screen::HomeCannotOpen
            | Screen::NewProject
            | Screen::NewProjectFailed
            | Screen::NewProjectFolder
    ) {
        shell.services.projects_folder =
            Some(Folder { path: "/Users/robin/Documents/Archforge".into(), names: ["Documents", "Archforge"].map(String::from).into() });
        let name = if versions::GUIDE.contains(&screen) { "Versions tryout" } else { "Commerce platform" };
        shell.open_project(archforge_ui_egui::Opened {
            name: name.into(),
            path: format!("/Users/robin/Documents/Archforge/{name}.archforge").into(),
            ..Default::default()
        });
    }
    if matches!(screen, Screen::NewProject | Screen::NewProjectFailed | Screen::NewProjectFolder) {
        shell.services.projects_folder =
            Some(Folder { path: "/Users/robin/Documents/Archforge".into(), names: ["Documents", "Archforge"].map(String::from).into() });
        archforge_ui_egui::new_project::open(&mut shell);
        if let Some(d) = shell.new_project.as_mut() {
            d.name = "Commerce platform".into();
            if screen == Screen::NewProjectFailed {
                testing::show_create_failure(
                    d,
                    archforge_ui_egui::CreateError::DoltMissing {
                        detail: "no dolt found (ARCHFORGE_DOLT is not set and no dolt is on the PATH)".into(),
                    },
                );
            }
            if screen == Screen::NewProjectFolder {
                d.folder = Some("/Volumes/Work/Clients/Acme".into());
            }
        }
        if screen == Screen::NewProjectFolder {
            shell.services.pick_folder = Some(std::sync::Arc::new(|_| archforge_ui_egui::Picked::at_once(None)));
        }
    }
    if screen == Screen::WorkspaceSchema {
        testing::adopt_project(&mut shell);
        archforge_ui_egui::explorer::add(&mut shell, "schema");
    }
    if matches!(
        screen,
        Screen::WorkspaceTable
            | Screen::WorkspaceSkills
            | Screen::WorkspaceSkillTab
            | Screen::WorkspaceSkillPreview
            | Screen::WorkspaceSkillLink
            | Screen::WorkspaceSkillNew
            | Screen::WorkspaceKeyEditor
            | Screen::WorkspaceColumnEditor
            | Screen::WorkspaceIndexEditor
            | Screen::WorkspaceSchemaTypes
            | Screen::WorkspaceSchemaObjects
    ) {
        testing::adopt_project(&mut shell);
        let skill_tab = matches!(screen, Screen::WorkspaceSkillTab | Screen::WorkspaceSkillPreview | Screen::WorkspaceSkillLink);
        sample_table(&mut shell, screen == Screen::WorkspaceSkills || skill_tab || screen == Screen::WorkspaceSkillNew)?;
        if skill_tab {
            sample_skill_tab(&mut shell, screen != Screen::WorkspaceSkillTab)?;
        }
        if screen == Screen::WorkspaceSkillNew {
            let customer = shell.session.as_ref().and_then(|s| s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok()));
            archforge_ui_egui::skill_tab::create(&mut shell, customer);
        }
        if screen == Screen::WorkspaceSkillLink
            && let Some(doc) = shell.canvas.skills.first_mut()
        {
            doc.link = Some("https://docs.example.com.sign-in.accounts.verify.example.org/naming/columns?section=keys".into());
        }
        if screen == Screen::WorkspaceSchemaTypes {
            sample_types(&mut shell)?;
        }
        if screen == Screen::WorkspaceSchemaObjects {
            sample_objects(&mut shell)?;
        }
        if screen == Screen::WorkspaceColumnEditor
            && let Some(session) = shell.session.as_ref()
        {
            let store = session.doc();
            let email = store
                .alive()
                .find(|o| archforge_core::name_of(store, *o) == "email")
                .and_then(|a| Some((store.uuid(a).ok()?, archforge_er::rules::entity_of(store, a)?)));
            if let Some((column, entity)) = email
                && let Ok(entity) = store.uuid(entity)
            {
                testing::cx(&mut shell, |cx| er_table::open_column(cx, entity, Some(column)));
                if let Some(c) = er_mut(testing::notation_states(&mut shell)).and_then(|er| er.column.as_mut()) {
                    c.more = true;
                }
            }
        }
        if screen == Screen::WorkspaceIndexEditor
            && let Some(session) = shell.session.as_ref()
        {
            let store = session.doc();
            let customer = store.alive().find(|o| archforge_core::name_of(store, *o) == "Customer");
            if let Some(e) = customer
                && let Ok(entity) = store.uuid(e)
                && let Some(index) = er_indexes::rows(store, e).into_iter().next()
            {
                testing::cx(&mut shell, |cx| er_indexes::open(cx, entity, Some(&index)));
                if let Some(i) = er_mut(testing::notation_states(&mut shell)).and_then(|er| er.index.as_mut()) {
                    i.more = true;
                }
            }
        }
        if screen == Screen::WorkspaceKeyEditor
            && let Some(session) = shell.session.as_ref()
        {
            let store = session.doc();
            let customer = store.alive().find(|o| archforge_core::name_of(store, *o) == "Customer");
            if let Some(e) = customer
                && let Ok(entity) = store.uuid(e)
                && let Some(unique) = er_keys::rows(store, e).into_iter().find(|k| !k.primary)
            {
                testing::cx(&mut shell, |cx| er_keys::open(cx, entity, Some(&unique)));
            }
        }
    }
    if screen == Screen::WorkspaceColumnSelected {
        testing::adopt_project(&mut shell);
        sample_column_selected(&mut shell)?;
    }
    if screen == Screen::WorkspaceClassDiagram {
        testing::adopt_project(&mut shell);
        sample_class_diagram(&mut shell)?;
    }
    if matches!(screen, Screen::WorkspaceNewDiagramUseCase | Screen::WorkspaceNewDiagramUseCaseDetails) {
        testing::adopt_project(&mut shell);
        let services = sample_use_case_diagram(&mut shell)?;
        archforge_ui_egui::diagrams::open_new(&mut shell);
        if let Some(edit) = shell.diagrams.new.as_mut() {
            edit.kind = archforge_uml::USE_CASE_DIAGRAM;
            edit.ty = None;
            edit.of = archforge_ui_egui::diagrams::Of::Element(services);
            edit.name = "Services".into();
            if screen == Screen::WorkspaceNewDiagramUseCaseDetails {
                edit.step = archforge_ui_egui::diagrams::Step::Details;
            }
        }
    }
    if screen == Screen::WorkspaceUseCaseDiagram {
        testing::adopt_project(&mut shell);
        sample_use_case_diagram(&mut shell)?;
    }
    let actors = [Screen::WorkspaceActors, Screen::WorkspaceActorProperties, Screen::WorkspaceActorFigures];
    let goals = [&use_cases::SCREENS[..], &new_element::USE_CASE_SCREENS, &new_element::SYSTEM_SCREENS].concat().contains(&screen);
    let includes = includes::SCREENS.contains(&screen);
    let subjects = subjects::SCREENS.contains(&screen);
    if actors.contains(&screen) || new_element::ACTOR_SCREENS.contains(&screen) || goals || includes || subjects {
        testing::adopt_project(&mut shell);
        let services = sample_use_case_diagram(&mut shell)?;
        let member = sample_actors(&mut shell, services)?;
        if screen == Screen::WorkspaceActorProperties {
            sample_owners(&mut shell, &member)?;
            open_list(&mut shell, menus::ACTOR_OWNER);
        }
        if screen == Screen::WorkspaceActorFigures {
            sample_actor_figures(&mut shell, services, &member)?;
        }
        if goals {
            use_cases::sample(&mut shell, services, &member, screen)?;
        }
        if includes {
            includes::sample(&mut shell, services, &member, screen)?;
        }
        if subjects {
            subjects::sample(&mut shell, services, &member)?;
        }
    }
    if matches!(screen, Screen::WorkspaceNewDiagramContext | Screen::WorkspaceDeleteContext) {
        testing::adopt_project(&mut shell);
        let services = sample_use_case_diagram(&mut shell)?;
        let (desk, row) = sample_contexts(&mut shell, services)?;
        if screen == Screen::WorkspaceDeleteContext {
            archforge_ui_egui::explorer::remove_selection(&mut shell);
        } else {
            archforge_ui_egui::diagrams::open_new(&mut shell);
            if let Some(edit) = shell.diagrams.new.as_mut() {
                use archforge_ui_egui::diagrams::{Field, Of, Step};
                (edit.kind, edit.ty, edit.of, edit.name) = (archforge_uml::USE_CASE_DIAGRAM, None, Of::Element(desk), "Desk".into());
                (edit.step, edit.menu) = (Step::Details, Some(Field::Owner));
                edit.owners.menu.reached = Some(("workspace.new-diagram.schema".into(), row));
            }
        }
    }
    if screen == Screen::WorkspaceNewDiagramContextRemoved {
        testing::adopt_project(&mut shell);
        let services = sample_use_case_diagram(&mut shell)?;
        let (desk, _) = sample_contexts(&mut shell, services)?;
        testing::open_new_diagram(&mut shell, archforge_uml::USE_CASE_DIAGRAM);
        testing::run(&mut shell, "element.remove", serde_json::json!({ "ids": [desk.to_string()] }))?;
    }
    if matches!(screen, Screen::WorkspaceNewDiagramKind | Screen::WorkspaceNewDiagramType | Screen::WorkspaceNewDiagramDetails) {
        testing::adopt_project(&mut shell);
        sample_diagram(&mut shell, true)?;
        archforge_ui_egui::diagrams::open_new(&mut shell);
        if let Some(edit) = shell.diagrams.new.as_mut() {
            edit.kind = archforge_uml::STRUCTURE_DIAGRAM;
            edit.ty = Some(archforge_uml::CLASS_DIAGRAM_TYPE);
            edit.of = archforge_ui_egui::diagrams::Of::New;
            edit.name = "Domain model".into();
            edit.step = match screen {
                Screen::WorkspaceNewDiagramType => archforge_ui_egui::diagrams::Step::Type,
                Screen::WorkspaceNewDiagramDetails => archforge_ui_egui::diagrams::Step::Details,
                _ => archforge_ui_egui::diagrams::Step::Kind,
            };
        }
    }
    if matches!(screen, Screen::WorkspacePackages | Screen::WorkspaceInsidePackage | Screen::WorkspacePackageParent | Screen::WorkspacePackageDefault)
    {
        testing::adopt_project(&mut shell);
        sample_packages(&mut shell, screen == Screen::WorkspaceInsidePackage)?;
        if screen == Screen::WorkspacePackageParent {
            shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
            open_list(&mut shell, menus::PACKAGE_PARENT);
        }
        if screen == Screen::WorkspacePackageDefault {
            sample_second_diagram(&mut shell)?;
            shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
            shell.panels.menu = Some(menus::PACKAGE_DEFAULT);
        }
    }
    let effective = [
        Screen::WorkspaceEffectiveSources,
        Screen::WorkspaceEffectiveSourceOpened,
        Screen::WorkspaceEffectiveSourceLeave,
        Screen::WorkspaceEffectiveSourceChoose,
        Screen::WorkspaceEffectiveSourceChosen,
        Screen::WorkspaceEffectiveSourceChosenIntegration,
    ];
    if screen == Screen::WorkspaceEffective || effective.contains(&screen) {
        testing::adopt_project(&mut shell);
        sample_packages(&mut shell, true)?;
        if screen != Screen::WorkspaceEffective {
            sample_merged_order(&mut shell, screen == Screen::WorkspaceEffectiveSourceOpened)?;
        }
        if screen == Screen::WorkspaceEffectiveSourceChoose || CHOSEN.contains(&screen) {
            sample_several_show(&mut shell)?;
        }
        shell.state.explorer_collapsed |= CHOSEN.contains(&screen);
        sample_effective(&mut shell)?;
    }
    let whole = [
        Screen::WorkspaceEffectiveWhole,
        Screen::WorkspaceEffectiveEmpty,
        Screen::WorkspaceEffectiveRefreshing,
        Screen::WorkspaceEffectiveLimit,
        Screen::WorkspaceEffectiveFailed,
        Screen::WorkspaceEffectiveReturned,
        Screen::WorkspaceEffectiveNarrow,
    ];
    if whole.contains(&screen) {
        testing::adopt_project(&mut shell);
        sample_whole(&mut shell, screen)?;
        shell.state.explorer_collapsed = true;
        sample_effective(&mut shell)?;
    }
    if matches!(screen, Screen::WorkspaceEffectiveVersion | Screen::WorkspaceEffectiveVersionSource) {
        testing::adopt_project(&mut shell);
        sample_packages(&mut shell, true)?;
        sample_merged_order(&mut shell, true)?;
        versions::keep_as_version(&mut shell)?;
    }
    if screen == Screen::WorkspacePackagePaths {
        testing::adopt_project(&mut shell);
        sample_packages(&mut shell, false)?;
        sample_package_paths(&mut shell)?;
    }
    if screen == Screen::WorkspacePackageOverlap {
        testing::adopt_project(&mut shell);
        sample_packages(&mut shell, false)?;
        sample_package_overlap(&mut shell)?;
    }
    if matches!(screen, Screen::WorkspacePackageDefaults | Screen::WorkspacePackageDefaultFix) {
        testing::adopt_project(&mut shell);
        sample_packages(&mut shell, false)?;
        let lost = sample_package_defaults(&mut shell)?;
        if screen == Screen::WorkspacePackageDefaultFix {
            let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
            session.execute("view.select", &serde_json::json!({ "ids": [lost] })).map_err(|e| format!("view.select: {e:?}"))?;
            shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
        }
    }
    if screen == Screen::WorkspaceInvalidModel {
        testing::adopt_project(&mut shell);
        sample_invalid_model(&mut shell)?;
    }
    if screen == Screen::WorkspacePackageTop {
        testing::adopt_project(&mut shell);
        sample_packages(&mut shell, false)?;
        shell.canvas.fit_pending = false;
        shell.canvas.zoom = testing::ZOOM_RANGE.0;
        shell.canvas.pan = egui::vec2(420.0, 380.0);
        shell.canvas.notice = Some(archforge_ui_egui::i18n::tr("This is the top package: zooming out goes no further"));
    }
    if screen == Screen::WorkspacePackageReturned {
        testing::adopt_project(&mut shell);
        sample_packages(&mut shell, true)?;
        let said = archforge_ui_egui::i18n::tr("{deleted} was deleted. Returned to {reached}.");
        shell.canvas.notice = Some(archforge_ui_egui::i18n::fmt(&said, &[("deleted", "Sales overview"), ("reached", "Sales")]));
    }
    if matches!(screen, Screen::WorkspaceDiagrams | Screen::WorkspaceDiagramDeleteDefault) {
        testing::adopt_project(&mut shell);
        sample_diagrams(&mut shell)?;
        if screen == Screen::WorkspaceDiagramDeleteDefault {
            sample_default_delete(&mut shell)?;
        }
    }
    let toolbar = match screen {
        Screen::WorkspaceToolbarClass => Some(archforge_uml::CLASS_DIAGRAM_TYPE),
        Screen::WorkspaceToolbarPackage | Screen::WorkspaceToolbarPackageMore => Some(archforge_uml::PACKAGE_DIAGRAM_TYPE),
        Screen::WorkspaceToolbarObject | Screen::WorkspaceToolbarObjectMore => Some(archforge_uml::OBJECT_DIAGRAM_TYPE),
        _ => None,
    };
    if let Some(ty) = toolbar {
        testing::adopt_project(&mut shell);
        sample_type_toolbars(&mut shell, ty)?;
        if matches!(screen, Screen::WorkspaceToolbarPackageMore | Screen::WorkspaceToolbarObjectMore) {
            shell.canvas.popover = Some(archforge_ui_egui::canvas::MORE_TOOLS);
        }
    }
    if screen == Screen::WorkspaceClassSizing {
        testing::adopt_project(&mut shell);
        sample_class_sizing(&mut shell)?;
    }
    if matches!(
        screen,
        Screen::WorkspaceChat
            | Screen::WorkspaceChatEmpty
            | Screen::WorkspaceChatStreaming
            | Screen::WorkspaceChatChanges
            | Screen::WorkspaceChatStopped
            | Screen::WorkspaceChatRateLimited
            | Screen::WorkspaceChatNetworkLost
            | Screen::WorkspaceChatModelUnavailable
            | Screen::WorkspaceChatHistory
            | Screen::WorkspaceChatDeleteMenu
            | Screen::WorkspaceChatDeleteConfirm
            | Screen::WorkspaceChatDeleted
    ) {
        chat_screen(&mut shell, screen)?;
    }
    if versions::SCREENS.contains(&screen) {
        versions::sample(&mut shell, screen)?;
    }
    if structure_guide::SCREENS.contains(&screen) {
        structure_guide::sample(&mut shell, screen)?;
    }
    if screen == Screen::WorkspaceClassDiagramRead {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
    }
    if screen == Screen::WorkspaceCloseAsk {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        if let Some(s) = shell.session.as_mut() {
            s.mark_unsaved();
        }
        shell.close_project();
    }
    let association = matches!(screen, Screen::WorkspaceAssociation | Screen::WorkspaceMultiplicityPresets | Screen::WorkspaceMultiplicityRefused);
    if association || screen == Screen::WorkspaceRelateKinds {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        if association {
            let id = {
                let store = shell.session.as_ref().ok_or("no project is open")?.doc();
                let a = store
                    .alive()
                    .find(|o| store.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION) && archforge_core::name_of(store, *o) == "paid by")
                    .ok_or("the sample has no such association")?;
                store.uuid(a).map_err(|e| e.to_string())?
            };
            testing::run(&mut shell, "view.select", serde_json::json!({ "ids": [id.to_string()] }))?;
            shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
            if screen == Screen::WorkspaceMultiplicityPresets {
                shell.panels.menu = Some(menus::END_MULTIPLICITY.at(1));
            }
            if screen == Screen::WorkspaceMultiplicityRefused {
                testing::cx(&mut shell, |cx| uml_samples::refuse_typed(cx, id, 1, "5..2"))?;
            }
        } else {
            shell.canvas.tool = archforge_ui_egui::canvas::Tool::Connect("relationship");
            if let Some(uml) = uml_mut(testing::notation_states(&mut shell)) {
                uml.relation = uml_relate::Relate::Composition;
            }
            shell.canvas.popover = Some("relationship-kinds");
        }
    }
    if matches!(screen, Screen::WorkspaceInterface | Screen::WorkspaceClassifierKinds) {
        testing::adopt_project(&mut shell);
        sample_interfaces(&mut shell)?;
        if screen == Screen::WorkspaceClassifierKinds {
            if let Some(uml) = uml_mut(testing::notation_states(&mut shell)) {
                uml.classifier = uml_classifier::Classifier::Interface;
            }
            shell.canvas.tool = archforge_ui_egui::canvas::Tool::Place(uml_classifier::TOOL);
            shell.canvas.popover = Some(uml_classifier::KINDS);
        }
    }
    if matches!(screen, Screen::WorkspaceEnumeration | Screen::WorkspaceLiterals) {
        testing::adopt_project(&mut shell);
        sample_enumerations(&mut shell)?;
        if screen == Screen::WorkspaceLiterals {
            literal_draft(&mut shell)?;
        }
    }
    if screen == Screen::WorkspaceDataType {
        testing::adopt_project(&mut shell);
        sample_data_types(&mut shell)?;
    }
    if screen == Screen::WorkspacePrimitiveType {
        testing::adopt_project(&mut shell);
        sample_primitive_types(&mut shell)?;
    }
    if screen == Screen::WorkspaceRealization {
        testing::adopt_project(&mut shell);
        sample_realizations(&mut shell)?;
        shell.canvas.tool = archforge_ui_egui::canvas::Tool::Connect("relationship");
        if let Some(uml) = uml_mut(testing::notation_states(&mut shell)) {
            uml.relation = uml_relate::Relate::Realization;
        }
    }
    if screen == Screen::WorkspaceAssociationClass {
        testing::adopt_project(&mut shell);
        sample_association_class(&mut shell)?;
        shell.canvas.tool = archforge_ui_egui::canvas::Tool::Connect("relationship");
        if let Some(uml) = uml_mut(testing::notation_states(&mut shell)) {
            uml.relation = uml_relate::Relate::AssociationClass;
        }
    }
    if screen == Screen::WorkspaceModifiers {
        testing::adopt_project(&mut shell);
        sample_modifiers(&mut shell)?;
    }
    if screen == Screen::WorkspaceFinal {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_final(&mut shell)?;
    }
    if screen == Screen::WorkspaceLeaf {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_leaf(&mut shell)?;
    }
    let mut hover: Option<String> = None;
    if screen == Screen::WorkspaceChatDeleteMenu {
        hover = Some("workspace.chat.history.2".into());
    }
    if matches!(screen, Screen::WorkspaceNaryDrawing | Screen::WorkspaceNary | Screen::WorkspaceNaryBinary) {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        hover = sample_nary(&mut shell, screen)?;
    }
    if screen == Screen::WorkspaceNestedClassifiers {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_nested(&mut shell)?;
    }
    if SURVIVOR.contains(&screen)
        || matches!(screen, Screen::WorkspaceDependency | Screen::WorkspaceDependencyConvert | Screen::WorkspaceDependencyConvertRefused)
    {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        let made = sample_dependency(&mut shell, screen == Screen::WorkspaceDependencyConvert || SURVIVOR.contains(&screen))?;
        if SURVIVOR.contains(&screen) {
            sample_survivor(&mut shell, made)?;
        }
    }
    if matches!(screen, Screen::WorkspacePackageImport | Screen::WorkspacePackageImportConvert) {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_package_import(&mut shell)?;
    }
    if matches!(screen, Screen::WorkspacePackageMerge | Screen::WorkspacePackageMergeConvert) {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_package_merge(&mut shell)?;
    }
    if screen == Screen::WorkspaceRelationshipReuse {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_reuse(&mut shell)?;
    }
    if screen == Screen::WorkspaceDependencySupplier || screen == Screen::WorkspaceDependencySupplierGone {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_supplier(&mut shell)?;
    }
    if screen == Screen::WorkspaceDependencySupplierGone {
        let source = archforge_uml_ui::snapshot::uml_state::uml(testing::notation_states_of(&shell)).and_then(|u| u.supplier.clone());
        let source = source.ok_or("no supplier is asked for")?.source.to_string();
        let session = shell.session.as_mut().ok_or("no project is open")?;
        session.execute("element.remove", &serde_json::json!({ "ids": [source] })).map_err(|e| e.to_string())?;
    }
    if screen == Screen::WorkspaceProfiles || screen == Screen::WorkspaceProfileRefused {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_profiles(&mut shell, screen == Screen::WorkspaceProfileRefused)?;
    }
    if screen == Screen::WorkspaceStereotypes || screen == Screen::WorkspaceStereotypePicker {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        let order = testing::cx(&mut shell, uml_samples::put_values)?;
        testing::run(&mut shell, "view.select", serde_json::json!({ "ids": [order.to_string()] }))?;
        shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
        shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
        if screen == Screen::WorkspaceStereotypePicker {
            shell.panels.menu = Some(menus::STEREOTYPE_PICK);
        }
    }
    if screen == Screen::WorkspaceGeneralizationSets {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_generalization_sets(&mut shell)?;
    }
    if matches!(
        screen,
        Screen::WorkspaceObjects
            | Screen::WorkspaceObjectClassifiers
            | Screen::WorkspaceInstances
            | Screen::WorkspaceInstancesMany
            | Screen::WorkspaceLinks
    ) {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_uml_objects(&mut shell, screen)?;
    }
    if matches!(
        screen,
        Screen::WorkspaceObjectCards
            | Screen::WorkspaceObjectCardsAfar
            | Screen::WorkspaceObjectCardsSmall
            | Screen::WorkspaceObjectCardsLarge
            | Screen::WorkspaceObjectCardsSelected
    ) {
        testing::adopt_project(&mut shell);
        sample_object_cards(&mut shell, screen)?;
    }
    if screen == Screen::WorkspaceObjectSlots {
        testing::adopt_project(&mut shell);
        sample_figure_9_29(&mut shell)?;
    }
    if matches!(screen, Screen::WorkspaceObjectSlotsCut | Screen::WorkspaceObjectSlotsAfar) {
        testing::adopt_project(&mut shell);
        sample_object_slots(&mut shell, screen)?;
    }
    if slot_editor::SCREENS.contains(&screen) {
        testing::adopt_project(&mut shell);
        slot_editor::sample(&mut shell, screen)?;
    }
    if object_picker::SCREENS.contains(&screen) {
        testing::adopt_project(&mut shell);
        object_picker::sample(&mut shell, screen)?;
    }
    if object_value::SCREENS.contains(&screen) {
        testing::adopt_project(&mut shell);
        object_value::sample(&mut shell, screen)?;
    }
    if drawn_links::SCREENS.contains(&screen) {
        testing::adopt_project(&mut shell);
        drawn_links::sample(&mut shell, screen)?;
    }
    if link_objects::SCREENS.contains(&screen) {
        testing::adopt_project(&mut shell);
        link_objects::sample(&mut shell, screen)?;
    }
    if slot_paths::SCREENS.contains(&screen) {
        testing::adopt_project(&mut shell);
        slot_paths::sample(&mut shell, screen)?;
    }
    if matches!(screen, Screen::WorkspaceTemplate | Screen::WorkspaceTemplateKinds | Screen::WorkspaceTemplateInUse) {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_template(&mut shell, screen)?;
    }
    if matches!(screen, Screen::WorkspaceTemplateBinding | Screen::WorkspaceTemplateBindingNew) {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_binding(&mut shell, screen)?;
    }
    if screen == Screen::WorkspaceQualifiers || screen == Screen::WorkspaceQualifierRefused {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_qualifiers(&mut shell, screen == Screen::WorkspaceQualifierRefused)?;
    }
    if let Some(step) = guide_step(screen) {
        testing::adopt_project(&mut shell);
        sample_guide(&mut shell, step)?;
    }
    if matches!(
        screen,
        Screen::GuideStatic
            | Screen::GuideQualifier
            | Screen::GuideNary
            | Screen::GuideGeneralizationSet
            | Screen::GuideFinalLeaf
            | Screen::GuideNested
            | Screen::GuideTemplate
            | Screen::GuideTemplateBinding
            | Screen::GuideProfile
            | Screen::GuideStereotype
    ) {
        testing::adopt_project(&mut shell);
        sample_guide_more(&mut shell, screen)?;
    }
    if screen == Screen::WorkspaceInlineMember {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        let class = {
            let store = shell.session.as_ref().ok_or("no project is open")?.doc();
            let c = store
                .alive()
                .find(|o| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(store, *o) == "Catalog")
                .ok_or("the sample has no such class")?;
            store.uuid(c).map_err(|e| e.to_string())?
        };
        if !testing::cx(&mut shell, |cx| uml_inline::open(cx, class, uml_panel::MemberKind::Attribute, None)) {
            return Err("the class's card cannot hold a row".into());
        }
        if let Some(inline) = uml_mut(testing::notation_states(&mut shell)).and_then(|uml| uml.inline.as_mut()) {
            inline.edit.name = "code".into();
            inline.ty = "Integer".into();
        }
        let at = shell.session.as_ref().and_then(|s| {
            let store = s.doc();
            let n = archforge_diagram::views_of(store, store.by_uuid(class)?).2.into_iter().next()?;
            Some(archforge_diagram::grid::bounds_of(store, n))
        });
        if let Some(b) = at {
            shell.canvas.fit_pending = false;
            shell.canvas.zoom = 1.25;
            shell.canvas.pan = egui::vec2(200.0 - b.x as f32 * 1.25, 160.0 - b.y as f32 * 1.25);
        }
    }
    if matches!(screen, Screen::WorkspaceClassMembers | Screen::WorkspaceMemberEditor) {
        testing::adopt_project(&mut shell);
        testing::cx(&mut shell, uml_ui::open_sample)?;
        sample_class_members(&mut shell, screen == Screen::WorkspaceMemberEditor)?;
    }
    if matches!(
        screen,
        Screen::WorkspaceDiagramEmpty
            | Screen::WorkspaceDiagram
            | Screen::WorkspaceToast
            | Screen::WorkspaceGenerate
            | Screen::WorkspaceAppearance
            | Screen::WorkspaceAppearanceLine
            | Screen::WorkspaceAppearancePicker
            | Screen::WorkspaceEntityNew
            | Screen::WorkspaceCardinality
            | Screen::WorkspaceRelationship
            | Screen::WorkspaceMappingTable
            | Screen::WorkspaceSubtypes
            | Screen::WorkspaceCrossSchema
            | Screen::WorkspaceRouting
            | Screen::WorkspaceSearch
    ) {
        testing::adopt_project(&mut shell);
        sample_diagram(
            &mut shell,
            matches!(
                screen,
                Screen::WorkspaceDiagram
                    | Screen::WorkspaceToast
                    | Screen::WorkspaceGenerate
                    | Screen::WorkspaceAppearance
                    | Screen::WorkspaceAppearanceLine
                    | Screen::WorkspaceAppearancePicker
                    | Screen::WorkspaceCardinality
                    | Screen::WorkspaceRelationship
                    | Screen::WorkspaceMappingTable
                    | Screen::WorkspaceCrossSchema
                    | Screen::WorkspaceRouting
                    | Screen::WorkspaceSearch
            ),
        )?;
        if matches!(screen, Screen::WorkspaceRouting | Screen::WorkspaceSearch) {
            sample_routing(&mut shell)?;
        }
        if screen == Screen::WorkspaceSearch {
            testing::open_home_search(&mut shell, "order");
        }
        if screen == Screen::WorkspaceGenerate {
            sample_generate(&mut shell)?;
        }
        if screen == Screen::WorkspaceToast {
            let undo_label = shell.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
            let text = archforge_ui_egui::i18n::fmt(&archforge_ui_egui::i18n::tr("{what} removed"), &[("what", "region")]);
            shell.canvas.toast = Some(archforge_ui_egui::canvas::Toast { text, until: u64::MAX, undo_label });
        }
        if screen == Screen::WorkspaceCrossSchema {
            sample_cross_schema(&mut shell)?;
        }
        if screen == Screen::WorkspaceMappingTable {
            sample_mapping_table(&mut shell)?;
        }
        if screen == Screen::WorkspaceSubtypes {
            sample_subtypes(&mut shell)?;
        }
        if matches!(screen, Screen::WorkspaceAppearance | Screen::WorkspaceAppearanceLine | Screen::WorkspaceAppearancePicker) {
            sample_appearance(&mut shell, screen)?;
        }
        if screen == Screen::WorkspaceRelationship
            && let Some(session) = shell.session.as_mut()
        {
            let store = session.doc();
            let rel = store.alive().find(|o| store.class_of(*o).ok() == Some(archforge_er::RELATIONSHIP)).and_then(|o| store.uuid(o).ok());
            if let Some(rel) = rel {
                session.execute("view.select", &serde_json::json!({ "ids": [rel.to_string()] })).map_err(|e| format!("view.select: {e:?}"))?;
            }
        }
        if screen == Screen::WorkspaceEntityNew {
            sample_new_entity(&mut shell)?;
        }
        if screen == Screen::WorkspaceCardinality {
            shell.canvas.tool = archforge_ui_egui::canvas::Tool::Connect("relationship");
            shell.canvas.popover = Some("relationship-types");
        }
    }
    Ok((shell, hover))
}

fn sample_agents(shell: &mut Shell, screen: Screen) {
    use archforge_ui_egui::ai_agents::{
        AccountError, CodexAccount, CodexSignIn, Key, LoginEvent, LoginWay, Look, Program, Provider, Store, System, fake,
    };
    if !matches!(
        screen,
        Screen::SettingsAgentsEmpty
            | Screen::SettingsAgentsMissing
            | Screen::SettingsAgentsReady
            | Screen::SettingsAgentsRefused
            | Screen::SettingsAgentsDeviceCode
            | Screen::SettingsAgentsNoStore
            | Screen::SettingsAgentsNotAvailable
    ) {
        return;
    }
    let saved = |last4: &str| Key::Saved { last4: last4.into() };
    let signed_in = CodexAccount::SignedIn { email: "you@example.com".into(), plan: Some("ChatGPT Plus".into()) };
    let mut look = Look {
        store: if cfg!(target_os = "linux") { Store::SecretService } else { Store::MacKeychain },
        claude: fake::found(Provider::Claude),
        codex: fake::found(Provider::Codex),
        claude_key: Key::Absent,
        codex_key: Key::Absent,
    };
    let mut account = CodexAccount::NotSignedIn;
    match screen {
        Screen::SettingsAgentsMissing => {
            look.claude = Program::Missing;
            look.codex_key = saved("9c1E");
            shell.state.agents.default_agent = Provider::Codex;
            shell.state.agents.codex_sign_in = CodexSignIn::ApiKey;
        }
        Screen::SettingsAgentsReady | Screen::SettingsAgentsRefused | Screen::SettingsAgentsDeviceCode => {
            look.claude_key = saved("4F2a");
            shell.state.agents.claude_model = "sonnet".into();
            account = match screen {
                Screen::SettingsAgentsReady => signed_in.clone(),
                Screen::SettingsAgentsRefused => CodexAccount::Expired { email: "you@example.com".into() },
                _ => CodexAccount::NotSignedIn,
            };
        }
        Screen::SettingsAgentsNoStore => {
            look.store = Store::Missing { why: "no Secret Service answers on the session bus".into() };
            account = signed_in.clone();
            shell.state.agents.claude_model = "sonnet".into();
        }
        _ => {}
    }
    let mut host = fake::Fake::default();
    host.system = if screen == Screen::SettingsAgentsNotAvailable { System::NotYet } else { System::Supported };
    host.look = std::sync::Mutex::new(look.clone());
    host.account = std::sync::Mutex::new(Ok(account.clone()));
    host.login = std::sync::Mutex::new(vec![LoginEvent::DeviceCode {
        code: "WXYZ-4821".into(),
        url: "https://auth.openai.com/codex/device".into(),
        minutes: 15,
    }]);
    host.test = std::sync::Mutex::new(Err(AccountError::KeyRefused { detail: "401, invalid key".into() }));
    let host = std::sync::Arc::new(host);
    shell.services.agents = Some(host.clone());
    shell.agents.set_look(look);
    shell.agents.codex = Some(Ok(account));
    if screen == Screen::SettingsAgentsRefused {
        shell.agents.refused = [Some("401, invalid key".into()), None];
    }
    if matches!(screen, Screen::SettingsAgentsMissing | Screen::SettingsAgentsReady | Screen::SettingsAgentsRefused | Screen::SettingsAgentsNoStore) {
        archforge_ui_egui::ai_agents::check_connection(shell);
    }
    if screen == Screen::SettingsAgentsDeviceCode {
        archforge_ui_egui::ai_agents::sign_in(shell, LoginWay::DeviceCode);
    }
    archforge_ui_egui::settings::open_at(shell, archforge_ui_egui::settings::Section::Agents);
}

fn sample_table(shell: &mut Shell, skills: bool) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let schema = run(session, "er.schema.add", json!({ "name": "Shop" }))?;
    let customer = run(session, "er.entity.add", json!({ "schema": schema, "name": "Customer" }))?;
    run(session, "er.attribute.add", json!({ "entity": customer, "name": "customer_id", "type": "BIGINT", "primary_key": true }))?;
    run(session, "er.attribute.add", json!({ "entity": customer, "name": "email", "type": "VARCHAR", "length": 255, "unique": true }))?;
    run(session, "er.attribute.add", json!({ "entity": customer, "name": "name", "type": "VARCHAR", "length": 120 }))?;
    let created = run(session, "er.attribute.add", json!({ "entity": customer, "name": "created_at", "type": "TIMESTAMP" }))?;
    run(session, "er.check.add", json!({ "entity": customer, "expression": "email <> ''", "name": "ck_customer_email" }))?;
    run(
        session,
        "er.index.add",
        json!({
            "entity": customer,
            "columns": [{ "expression": "lower(email)" }, { "attribute": created, "direction": "descending" }],
            "name": "ix_customer_email_created",
            "where": "email <> ''",
            "method": "btree",
        }),
    )?;
    if skills {
        run(
            session,
            "skill.add",
            json!({ "subject": schema, "name": "Table naming", "applies_to": "table", "triggers": ["naming"], "body": "Tables are singular nouns in PascalCase." }),
        )?;
        run(
            session,
            "skill.add",
            json!({ "subject": customer, "name": "Customer naming", "triggers": ["naming"], "body": "Columns end in _id for keys." }),
        )?;
    }
    run(session, "view.select", json!({ "ids": [customer] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    if skills {
        shell.state.show_panel(archforge_ui_egui::state::Panel::Skills);
    }
    Ok(())
}

fn sample_skill_tab(shell: &mut Shell, preview: bool) -> Result<(), String> {
    use serde_json::json;
    const TEXT: &str = "# Customer naming\n\nName every column of **Customer** in `snake_case`, and keep each name under 30 characters.\n\n## Keys\n\n- The primary key is `customer_id`.\n- A foreign key to another table is named `<table>_id`.\n\n## Words\n\n> Prefer plain words over abbreviations: `address`, not `addr`.\n\n1. Singular table names: `Customer`, not `Customers`.\n2. No prefixes such as `tbl_` or `t_`.\n";
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let store = session.doc();
    let skill = archforge_core::skills::skills(store)
        .into_iter()
        .find(|s| archforge_core::skills::name_of(store, *s) == "Customer naming")
        .and_then(|s| store.uuid(s).ok())
        .ok_or_else(|| "the sample has no Customer naming skill".to_string())?;
    session.execute("skill.set-body", &json!({ "skill": skill.to_string(), "body": TEXT })).map_err(|e| format!("skill.set-body: {e:?}"))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    archforge_ui_egui::canvas::open(shell, skill);
    if let Some(doc) = shell.canvas.skills.iter_mut().find(|d| d.skill == skill) {
        doc.preview = preview;
    }
    Ok(())
}

fn sample_types(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let store = session.doc();
    let by_name =
        |name: &str| store.alive().find(|o| archforge_core::name_of(store, *o) == name).and_then(|o| store.uuid(o).ok()).map(|u| u.to_string());
    let (Some(schema), Some(customer), Some(email)) = (by_name("Shop"), by_name("Customer"), by_name("email")) else {
        return Err("the sample table".into());
    };
    let domain = run(
        session,
        "er.domain.add",
        json!({ "schema": schema, "name": "email_address", "base_type": "VARCHAR", "length": 255, "not_null": true, "checks": ["position('@' in value) > 1"] }),
    )?;
    let status = run(session, "er.enum.add", json!({ "schema": schema, "name": "customer_status", "literals": ["active", "dormant", "closed"] }))?;
    run(session, "er.attribute.set-type", json!({ "attribute": email, "domain": domain }))?;
    run(session, "er.attribute.add", json!({ "entity": customer, "name": "status", "enum": status, "default": "'active'" }))?;
    run(session, "view.select", json!({ "ids": [schema] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    Ok(())
}

fn sample_mapping_table(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let store = session.doc();
    let by_name =
        |name: &str| store.alive().find(|o| archforge_core::name_of(store, *o) == name).and_then(|o| store.uuid(o).ok()).map(|u| u.to_string());
    let (Some(schema), Some(order), Some(diagram)) = (
        by_name("Shop schema"),
        by_name("Order"),
        store.alive().find(|o| store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).and_then(|d| store.uuid(d).ok()).map(|u| u.to_string()),
    ) else {
        return Err("the filled diagram".into());
    };
    let order_node = archforge_diagram::views_of(store, store.by_uuid(archforge_mof::Uuid::parse(&order).ok_or("id")?).ok_or("order")?)
        .2
        .first()
        .and_then(|n| store.uuid(*n).ok())
        .map(|u| u.to_string())
        .ok_or("Order's node")?;
    let tag = run(session, "er.entity.add", json!({ "schema": schema, "name": "Tag" }))?;
    run(session, "er.attribute.add", json!({ "entity": tag, "name": "tag_id", "type": "INT", "primary_key": true }))?;
    run(session, "er.attribute.add", json!({ "entity": tag, "name": "label", "type": "VARCHAR", "length": 40 }))?;
    let line = run(session, "er.relationship.add", json!({ "from": order, "to": tag, "from_end": "zero-or-more", "to_end": "zero-or-more" }))?;
    let t = run(session, "diagram.place", json!({ "diagram": diagram, "element": tag, "x": 920, "y": 360, "width": 240, "height": 120 }))?;
    run(session, "diagram.connect", json!({ "diagram": diagram, "element": line, "source": order_node, "target": t }))?;
    run(session, "er.relationship.resolve", json!({ "relationship": line }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    Ok(())
}

fn sample_column_selected(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let schema = run(session, "er.schema.add", json!({ "name": "dbo" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "dbo" }))?;
    let company = run(session, "er.entity.add", json!({ "schema": schema, "name": "Company" }))?;
    let id = run(session, "er.attribute.add", json!({ "entity": company, "name": "id", "type": "UUID", "primary_key": true }))?;
    run(
        session,
        "diagram.place",
        json!({ "diagram": diagram, "element": company, "x": 160, "y": 180, "width": 240, "height": er_place::content_height(1) }),
    )?;
    let d = archforge_mof::Uuid::parse(&diagram).ok_or_else(|| "the diagram's id does not parse".to_string())?;
    archforge_ui_egui::canvas::open(shell, d);
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    run(session, "view.select", json!({ "ids": [id] }))?;
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Diagrams);
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 1.0;
    shell.canvas.pan = egui::Vec2::ZERO;
    Ok(())
}

fn sample_appearance(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let store = session.doc();
    let class = |c| store.alive().find(|o| store.class_of(*o).ok() == Some(c));
    let selected = session.view().selection.first().copied().ok_or_else(|| "nothing is selected".to_string())?;
    let node = store
        .alive()
        .find(|o| {
            store.class_of(*o).ok() == Some(archforge_diagram::NODE)
                && store.get(*o, archforge_diagram::node::ELEMENT).ok().and_then(|v| v.as_ref()) == Some(selected)
        })
        .and_then(|o| store.uuid(o).ok())
        .ok_or_else(|| "the selected table has no node".to_string())?;
    let rel = class(archforge_er::RELATIONSHIP).and_then(|o| store.uuid(o).ok()).ok_or_else(|| "the sample has no relationship".to_string())?;
    let edge = class(archforge_diagram::EDGE).and_then(|o| store.uuid(o).ok()).ok_or_else(|| "the sample has no line".to_string())?;
    let run = |session: &mut archforge_notations::Session, params: serde_json::Value| {
        session.execute("diagram.style", &params).map(|_| ()).map_err(|e| format!("diagram.style: {e:?}"))
    };
    run(session, json!({ "ids": [node.to_string()], "fill": "#EBF0FE", "stroke": "#9EAFE7", "line": 1.5 }))?;
    run(session, json!({ "ids": [edge.to_string()], "line": 2 }))?;
    if screen == Screen::WorkspaceAppearanceLine {
        session.execute("view.select", &json!({ "ids": [rel.to_string()] })).map_err(|e| format!("view.select: {e:?}"))?;
    }
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Appearance);
    if screen == Screen::WorkspaceAppearancePicker {
        let c = testing::colour("#C25E0A").ok_or_else(|| "the sample colour is no colour code".to_string())?;
        shell.panels.picker = Some(archforge_ui_egui::appearance::Picker::new(archforge_ui_egui::appearance::Group::Fill, c));
    }
    Ok(())
}

fn sample_objects(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let store = session.doc();
    let by_name =
        |name: &str| store.alive().find(|o| archforge_core::name_of(store, *o) == name).and_then(|o| store.uuid(o).ok()).map(|u| u.to_string());
    let (Some(schema), Some(key)) = (by_name("Shop"), by_name("customer_id")) else {
        return Err("the sample table".into());
    };
    run(session, "er.sequence.add", json!({ "schema": schema, "name": "customer_id_seq", "start": 1000, "minimum": "1000", "owned_by": key }))?;
    run(
        session,
        "er.view.add",
        json!({ "schema": schema, "name": "recent_customers", "query": "SELECT customer_id, email\nFROM \"Customer\"\nWHERE created_at > now() - interval '30 days'" }),
    )?;
    run(session, "view.select", json!({ "ids": [schema] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    Ok(())
}

fn sample_cross_schema(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let store = session.doc();
    let by_name =
        |name: &str| store.alive().find(|o| archforge_core::name_of(store, *o) == name).and_then(|o| store.uuid(o).ok()).map(|u| u.to_string());
    let (Some(order), Some(diagram)) = (by_name("Order"), shell.canvas.active.map(|d| d.to_string())) else {
        return Err("the sample diagram".into());
    };
    let order_node = {
        let store = session.doc();
        let o = store.by_uuid(archforge_mof::Uuid::parse(&order).ok_or("the order's id")?).ok_or("the order")?;
        archforge_diagram::views_of(store, o).2.first().and_then(|n| store.uuid(*n).ok()).map(|u| u.to_string()).ok_or("the order's node")?
    };
    let crm = run(session, "er.schema.add", json!({ "name": "CRM" }))?;
    let account = run(session, "er.entity.add", json!({ "schema": crm, "name": "Account" }))?;
    run(session, "er.attribute.add", json!({ "entity": account, "name": "account_id", "type": "BIGINT", "primary_key": true }))?;
    let owns = run(
        session,
        "er.relationship.add",
        json!({ "from": account, "to": order, "from_end": "exactly-one", "to_end": "zero-or-more", "name": "owns", "create_foreign_key": true }),
    )?;
    let a = run(
        session,
        "diagram.place",
        json!({ "diagram": diagram, "element": account, "x": 560, "y": 680, "width": 240, "height": er_place::content_height(1) }),
    )?;
    let edge = run(session, "diagram.connect", json!({ "diagram": diagram, "element": owns, "source": a, "target": order_node }))?;
    run(session, "diagram.label", json!({ "edge": edge, "kind": "name", "at": "middle" }))?;
    run(session, "view.select", json!({ "ids": [order] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    shell.canvas.pan = egui::vec2(-150.0, -280.0);
    Ok(())
}

fn sample_class_members(shell: &mut Shell, editor: bool) -> Result<(), String> {
    let name = if editor { "Customer" } else { "Order" };
    let (class, op) = {
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let c = store
            .alive()
            .find(|o| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(store, *o) == name)
            .ok_or("the sample has no such class")?;
        let op = archforge_uml::members::operations(store, c).first().and_then(|o| store.uuid(*o).ok());
        (store.uuid(c).map_err(|e| e.to_string())?, op)
    };
    testing::run(shell, "view.select", serde_json::json!({ "ids": [class.to_string()] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    if editor && let Some(op) = op {
        testing::cx(shell, |cx| uml_panel::open(cx, class, uml_panel::MemberKind::Operation, Some(op)));
    }
    Ok(())
}

fn sample_final(shell: &mut Shell) -> Result<(), String> {
    let id = |shell: &Shell, name: &str| -> Result<archforge_mof::Uuid, String> {
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let c = store
            .alive()
            .find(|o| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(store, *o) == name)
            .ok_or("the sample has no such class")?;
        store.uuid(c).map_err(|e| e.to_string())
    };
    let pricing = id(shell, "PricingService")?;
    let payment = id(shell, "Payment")?;
    testing::run(shell, "uml.classifier.set", serde_json::json!({ "classifier": pricing.to_string(), "final": true }))?;
    testing::run(shell, "view.select", serde_json::json!({ "ids": [payment.to_string()] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    shell.panels.editors_for = Some(payment);
    if let Some(uml) = uml_mut(testing::notation_states(shell)) {
        uml.final_refused = Some(payment);
    }
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 1.0;
    shell.canvas.pan = egui::vec2(260.0 - 1040.0, 60.0 - 80.0);
    Ok(())
}

fn sample_nary(shell: &mut Shell, screen: Screen) -> Result<Option<String>, String> {
    let drawn = screen != Screen::WorkspaceNaryDrawing;
    let ids = testing::cx(shell, |cx| uml_nary::put_recommends(cx, drawn))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 1.0;
    shell.canvas.pan = egui::vec2(20.0, 30.0);
    let uuid = |k: &str| ids.get(k).and_then(|v| archforge_mof::Uuid::parse(v)).ok_or_else(|| format!("the sample's {k}"));
    if !drawn {
        shell.canvas.tool = archforge_ui_egui::canvas::Tool::Connect("relationship");
        if let Some(uml) = uml_mut(testing::notation_states(shell)) {
            uml.relation = uml_relate::Relate::NAry;
        }
        let diagram = uuid("diagram")?;
        let ends = vec![
            uml_nary::DraftEnd { class: uuid("Customer")?, node: uuid("customer")? },
            uml_nary::DraftEnd { class: uuid("Product")?, node: uuid("product")? },
        ];
        if let Some(uml) = uml_mut(testing::notation_states(shell)) {
            uml.nary = Some(uml_nary::Nary::Draft { diagram, ends });
        }
        return Ok(Some(format!("workspace.canvas.node.{}", uuid("catalog")?)));
    }
    let a = uuid("recommends")?;
    testing::run(shell, "view.select", serde_json::json!({ "ids": [a.to_string()] }))?;
    shell.panels.editors_for = Some(a);
    if screen == Screen::WorkspaceNary {
        testing::cx(shell, |cx| uml_nary::open(cx, a, 2));
    } else {
        if let Some(uml) = uml_mut(testing::notation_states(shell)) {
            uml.nary_remove = Some(uml_nary::RemoveAsk { association: a, end: 2, opened: true });
        }
    }
    Ok(None)
}

fn sample_nested(shell: &mut Shell) -> Result<(), String> {
    let (priority, order) = testing::cx(shell, uml_ui::put_nested_priority)?;
    testing::run(shell, "view.select", serde_json::json!({ "ids": [priority] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    let store = shell.session.as_ref().ok_or("no project is open")?.doc();
    let order = store.by_uuid(archforge_mof::Uuid::parse(&order).ok_or("Order's id")?).ok_or("Order")?;
    let node = archforge_diagram::views_of(store, order).2.into_iter().next().ok_or("Order's card")?;
    let b = archforge_diagram::grid::bounds_of(store, node);
    let z = 0.8_f32;
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = z;
    shell.canvas.pan = egui::vec2(140.0 - b.x as f32 * z, 360.0 - b.y as f32 * z);
    Ok(())
}

fn sample_dependency(shell: &mut Shell, on_package: bool) -> Result<[String; 3], String> {
    let id = |v: serde_json::Value| v["id"].as_str().map(str::to_string).ok_or_else(|| "a sample element has no id".to_string());
    let sales = id(testing::run(shell, "uml.package.add", serde_json::json!({ "name": "Sales" }))?)?;
    let shared = id(testing::run(shell, "uml.package.add", serde_json::json!({ "name": "Shared" }))?)?;
    let converter = id(testing::run(shell, "uml.class.add", serde_json::json!({ "package": shared, "name": "CurrencyConverter" }))?)?;
    let d = id(testing::run(shell, "uml.dependency.add", serde_json::json!({ "client": sales, "supplier": converter }))?)?;
    let d = match on_package {
        true => id(testing::run(shell, "uml.dependency.add", serde_json::json!({ "client": sales, "supplier": shared, "name": "Pricing lookup" }))?)?,
        false => d,
    };
    testing::run(shell, "view.select", serde_json::json!({ "ids": [d] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
    Ok([sales, shared, d])
}

const SURVIVOR: [Screen; 4] = [
    Screen::WorkspaceDependencyConvertSurvivor,
    Screen::WorkspaceDependencyConvertSurvivorPublic,
    Screen::WorkspaceDependencyConvertStale,
    Screen::WorkspaceDependencyConvertApplied,
];

fn sample_survivor(shell: &mut Shell, [sales, shared, d]: [String; 3]) -> Result<(), String> {
    let id = |v: serde_json::Value| v["id"].as_str().map(str::to_string).ok_or_else(|| "a sample element has no id".to_string());
    let at = shell.session.as_ref().ok_or("no project is open")?.token();
    let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
    let params =
        serde_json::json!({ "importing_package": sales, "imported_package": shared, "visibility": "private", "expected_revision": revision });
    let import = id(testing::run(shell, "uml.package-import.add", params)?)?;
    let root = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok()));
    let root = root.ok_or("the sample has no root package")?.to_string();
    for (owner, name, lines) in
        [(&sales, "Sales overview", vec![&d, &import]), (&shared, "Shared overview", vec![&d]), (&root, "Integration view", vec![&import])]
    {
        let diagram = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": owner, "name": name });
        let diagram = id(testing::run(shell, "diagram.add", diagram)?)?;
        let place = |e: &str, x: i32| serde_json::json!({ "diagram": diagram, "element": e, "x": x, "y": 0 });
        let from = id(testing::run(shell, "diagram.place", place(&sales, 0))?)?;
        let to = id(testing::run(shell, "diagram.place", place(&shared, 400))?)?;
        for r in lines {
            testing::run(shell, "diagram.connect", serde_json::json!({ "diagram": diagram, "source": from, "target": to, "element": r }))?;
        }
    }
    testing::run(shell, "view.select", serde_json::json!({ "ids": [d] }))?;
    Ok(())
}

fn sample_package_import(shell: &mut Shell) -> Result<(), String> {
    let id = |v: serde_json::Value| v["id"].as_str().map(str::to_string).ok_or_else(|| "a sample element has no id".to_string());
    let sales = id(testing::run(shell, "uml.package.add", serde_json::json!({ "name": "Sales" }))?)?;
    let shared = id(testing::run(shell, "uml.package.add", serde_json::json!({ "name": "Shared" }))?)?;
    for package in [&sales, &shared] {
        testing::run(shell, "uml.class.add", serde_json::json!({ "package": package, "name": "CurrencyConverter" }))?;
    }
    let at = shell.session.as_ref().ok_or("no project is open")?.token();
    let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
    let params = serde_json::json!({ "importing_package": sales, "imported_package": shared, "visibility": "public", "expected_revision": revision });
    let import = id(testing::run(shell, "uml.package-import.add", params)?)?;
    testing::run(shell, "view.select", serde_json::json!({ "ids": [import] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
    Ok(())
}

fn sample_package_merge(shell: &mut Shell) -> Result<(), String> {
    let id = |v: serde_json::Value| v["id"].as_str().map(str::to_string).ok_or_else(|| "a sample element has no id".to_string());
    let sales = id(testing::run(shell, "uml.package.add", serde_json::json!({ "name": "Sales" }))?)?;
    let shared = id(testing::run(shell, "uml.package.add", serde_json::json!({ "name": "Shared" }))?)?;
    for (package, ty) in [(&sales, "Integer"), (&shared, "")] {
        let order = id(testing::run(shell, "uml.class.add", serde_json::json!({ "package": package, "name": "Order" }))?)?;
        testing::run(shell, "uml.attribute.add", serde_json::json!({ "class": order, "name": "total", "type": ty }))?;
    }
    let at = shell.session.as_ref().ok_or("no project is open")?.token();
    let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
    let params = serde_json::json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": revision });
    let merge = id(testing::run(shell, "uml.package-merge.add", params)?)?;
    testing::run(shell, "view.select", serde_json::json!({ "ids": [merge] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
    Ok(())
}

fn sample_reuse(shell: &mut Shell) -> Result<(), String> {
    let id = |v: serde_json::Value| v["id"].as_str().map(str::to_string).ok_or_else(|| "a sample element has no id".to_string());
    let d = shell.canvas.active.ok_or("no diagram is open")?;
    let card = |shell: &Shell, name: &str| -> Result<(String, String), String> {
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let nodes = store.list(store.by_uuid(d).ok_or("the diagram")?, archforge_diagram::diagram::NODE).map_err(|e| e.to_string())?;
        let shows = |n: archforge_mof::Obj| {
            store.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref().filter(|e| archforge_core::name_of(store, *e) == name)
        };
        let (node, element) =
            nodes.iter().filter_map(|v| v.as_ref()).find_map(|n| Some((n, shows(n)?))).ok_or_else(|| format!("no card of {name}"))?;
        Ok((store.uuid(element).map_err(|e| e.to_string())?.to_string(), store.uuid(node).map_err(|e| e.to_string())?.to_string()))
    };
    let ((order, from), (customer, to)) = (card(shell, "Order")?, card(shell, "Customer")?);
    let placed =
        serde_json::json!({ "client": order, "supplier": customer, "name": "places", "diagram": d.to_string(), "source": from, "target": to });
    testing::run(shell, "uml.dependency.add", placed)?;
    let mut moved = Vec::new();
    for (other, name) in [("Product", "audits"), ("Catalog", ""), ("Payment", "")] {
        let supplier = card(shell, other)?.0;
        moved.push(id(testing::run(shell, "uml.dependency.add", serde_json::json!({ "client": order, "supplier": supplier, "name": name }))?)?);
    }
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let old = shell.session.take().ok_or("no project is open")?;
    let rows = archforge_mof::rows::snapshot(old.doc(), &tables, &junctions).map_err(|e| e.to_string())?;
    let mut n = 0u64;
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_900_000, r)
    });
    let parse = |s: &str| archforge_mof::Uuid::parse(s).ok_or_else(|| format!("{s} is no id"));
    let (customer, moved) = (parse(&customer)?, moved.iter().map(|m| parse(m)).collect::<Result<Vec<_>, _>>()?);
    let rewire = |st: &mut archforge_mof::Store| {
        let supplier = archforge_uml::dependency::SUPPLIER;
        let pairs: Vec<_> = moved.iter().filter_map(|m| Some((st.by_uuid(*m)?, st.by_uuid(customer)?))).collect();
        for (m, now) in pairs {
            for was in st.list(m, supplier).map(|v| v.to_vec()).unwrap_or_default() {
                let _ = st.remove_value(m, supplier, &was);
            }
            let _ = st.push(m, supplier, archforge_mof::Value::Ref(now));
        }
    };
    shell.session = Some(archforge_notations::NOTATIONS.session_from_rows_repaired(&rows, ids, rewire).map_err(|e| format!("{e:?}"))?);
    let diagram = shell.session.as_ref().and_then(|s| s.doc().by_uuid(d)).ok_or("the diagram")?;
    let (from, to) = (parse(&from)?, parse(&to)?);
    if let Some(uml) = uml_mut(testing::notation_states(shell)) {
        uml.relation = uml_relate::Relate::Dependency;
    }
    testing::cx(shell, |cx| uml_relate::connect(cx, diagram, from, to));
    let said = shell.canvas.notice.clone().unwrap_or_default();
    shell.canvas.reuse.as_ref().map(|_| ()).ok_or_else(|| format!("the four are not offered: {said}"))
}

fn sample_supplier(shell: &mut Shell) -> Result<(), String> {
    let d = shell.canvas.active.ok_or("no diagram is open")?;
    let (diagram, order, at) = {
        let session = shell.session.as_ref().ok_or("no project is open")?;
        let store = session.doc();
        let diagram = store.by_uuid(d).ok_or("the diagram")?;
        let nodes = store.list(diagram, archforge_diagram::diagram::NODE).map_err(|e| e.to_string())?;
        let of_order = |n: &archforge_mof::Obj| {
            store
                .get(*n, archforge_diagram::node::ELEMENT)
                .ok()
                .and_then(|e| e.as_ref())
                .is_some_and(|e| archforge_core::name_of(store, e) == "Order")
        };
        let order = nodes.iter().filter_map(|v| v.as_ref()).find(of_order).ok_or("no card of Order")?;
        let bounds = archforge_shell_api::canvas::diagram_bounds(store, session.view(), diagram).ok_or("the diagram is empty")?;
        (diagram, store.uuid(order).map_err(|e| e.to_string())?, (f64::from(bounds.right()) + 80.0, f64::from(bounds.top()) + 40.0))
    };
    if let Some(uml) = uml_mut(testing::notation_states(shell)) {
        uml.relation = uml_relate::Relate::Dependency;
    }
    let kind: &dyn archforge_shell_api::kinds::DiagramKind = &uml_ui::UmlKind;
    testing::cx(shell, |cx| kind.connect_to_new(cx, "relationship", diagram, order, at.0, at.1));
    let open = archforge_uml_ui::snapshot::uml_state::uml(testing::notation_states_of(shell)).is_some_and(|u| u.supplier.is_some());
    open.then_some(()).ok_or_else(|| format!("no supplier is asked for: {:?}", shell.canvas.notice))
}

fn sample_profiles(shell: &mut Shell, refused: bool) -> Result<(), String> {
    let (commerce, persistence, entity) = testing::cx(shell, |cx| uml_profiles::put_profiles(cx, refused))?;
    let id = |s: &str| archforge_mof::Uuid::parse(s).ok_or_else(|| "an id".to_string());
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
    if refused {
        testing::run(shell, "view.select", serde_json::json!({ "ids": [commerce] }))?;
        shell.explorer.expanded.insert(id(&commerce)?);
        let (package, profile) = (id(&commerce)?, id(&persistence)?);
        testing::cx(shell, |cx| uml_profiles::unapply_profile(cx, package, profile));
        shell.panels.editors_for = Some(id(&commerce)?);
        return Ok(());
    }
    let profile = id(&persistence)?;
    testing::cx(shell, |cx| uml_profiles::open_profile_diagram(cx, profile))?;
    testing::run(shell, "view.select", serde_json::json!({ "ids": [entity] }))?;
    shell.explorer.expanded.insert(id(&persistence)?);
    let cached = {
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let e = store.by_uuid(id(&entity)?).ok_or("Entity")?;
        let c = archforge_uml::profiles::properties(store, e).into_iter().find(|a| archforge_core::name_of(store, *a) == "cached").ok_or("cached")?;
        store.uuid(c).map_err(|e| e.to_string())?
    };
    let class = id(&entity)?;
    testing::cx(shell, |cx| uml_panel::open(cx, class, uml_panel::MemberKind::Attribute, Some(cached)));
    shell.panels.editors_for = Some(id(&entity)?);
    if let Some(s) = shell.session.as_mut() {
        s.mark_saved().map_err(|e| e.to_string())?;
    }
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 0.8;
    shell.canvas.pan = egui::vec2(60.0, 60.0);
    Ok(())
}

fn sample_generalization_sets(shell: &mut Shell) -> Result<(), String> {
    let (gens, _) = testing::cx(shell, uml_ui::put_payment_kinds)?;
    let out = testing::run(
        shell,
        "uml.generalization-set.add",
        serde_json::json!({ "generalizations": gens, "name": "method", "complete": true, "disjoint": true }),
    )?;
    let set = out["id"].as_str().ok_or("the set's id")?.to_string();
    testing::run(shell, "view.select", serde_json::json!({ "ids": [set] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    if let Some(s) = shell.session.as_mut() {
        s.mark_saved().map_err(|e| e.to_string())?;
    }
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 0.75;
    shell.canvas.pan = egui::vec2(-470.0, -230.0);
    Ok(())
}

fn sample_uml_objects(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use archforge_uml::values::Value as Said;
    use serde_json::json;
    let top = testing::active_diagram(shell).and_then(|d| shell.session.as_ref()?.doc().uuid(d).ok());
    let top = top.ok_or_else(|| "the sample needs its diagram open".to_string())?;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let snapshots = run(session, "uml.package.add", json!({ "name": "Snapshots" }))?;
    let person = run(session, "uml.class.add", json!({ "package": snapshots, "name": "Person" }))?;
    let employee = run(session, "uml.class.add", json!({ "package": snapshots, "name": "Employee" }))?;
    let name = run(session, "uml.attribute.add", json!({ "class": person, "name": "name", "type": "String" }))?;
    let age = run(session, "uml.attribute.add", json!({ "class": person, "name": "age", "type": "Integer" }))?;
    let mut objects = Vec::new();
    for (named, classifiers) in [("don", vec![&person]), ("", vec![&person]), ("jim", vec![&person, &employee]), ("", vec![])] {
        let made = run(session, "uml.object.add", json!({ "package": snapshots, "name": named, "classifiers": classifiers }))?;
        objects.push(made);
    }
    if screen == Screen::WorkspaceInstancesMany {
        let crowd = run(session, "uml.package.add", json!({ "name": "Crowd" }))?;
        for i in 0..57 {
            run(session, "uml.object.add", json!({ "package": crowd, "name": format!("p{i:02}"), "classifiers": [&person] }))?;
        }
    }
    let mut links = None;
    if screen == Screen::WorkspaceLinks {
        let dog = run(session, "uml.class.add", json!({ "package": snapshots, "name": "Dog" }))?;
        let rex = run(session, "uml.object.add", json!({ "package": snapshots, "name": "rex", "classifiers": [&dog] }))?;
        let parenthood = run(session, "uml.association.add", json!({ "from": person, "to": person, "name": "parenthood" }))?;
        for (end, role) in [(0, "father"), (1, "son")] {
            run(session, "uml.association.set-end", json!({ "association": parenthood, "end": end, "role": role }))?;
        }
        let walk = run(session, "uml.association.add-nary", json!({ "classes": [&person, &person, &dog], "name": "walk" }))?;
        let crowd = run(session, "uml.package.add", json!({ "name": "Crowd" }))?;
        let p00 = run(session, "uml.object.add", json!({ "package": crowd, "name": "p00", "classifiers": [&person] }))?;
        let p01 = run(session, "uml.object.add", json!({ "package": crowd, "name": "p01", "classifiers": [&person] }))?;
        let (don, jim) = (objects.first().ok_or("don")?.clone(), objects.get(2).ok_or("jim")?.clone());
        let selected = run(session, "uml.link.add", json!({ "association": parenthood, "ends": [&don, &jim] }))?;
        for (association, ends) in [(&parenthood, vec![&don, &don]), (&walk, vec![&don, &jim, &rex]), (&parenthood, vec![&p00, &p01])] {
            run(session, "uml.link.add", json!({ "association": association, "ends": ends }))?;
        }
        links = Some((crowd, selected));
    }
    run(session, "view.select", json!({ "ids": [] }))?;
    sample_filed(shell, |st| {
        let obj = |st: &archforge_mof::Store, id: &str| archforge_mof::Uuid::parse(id).and_then(|u| st.by_uuid(u)).ok_or("the sample's ids");
        let don = obj(st, objects.first().ok_or("don")?)?;
        for (feature, said) in [(&name, Said::String("Don".into())), (&age, Said::Integer(42))] {
            let f = obj(st, feature)?;
            let ty = st.get(f, archforge_uml::typed_element::TYPE).map_err(|e| e.to_string())?.as_ref();
            let spec = archforge_uml::values::make(st, &said, ty).map_err(|e| e.to_string())?;
            sample_slot(st, don, f, spec)?;
        }
        Ok(())
    })?;
    archforge_ui_egui::canvas::open(shell, top);
    let uuid = |id: &str| archforge_mof::Uuid::parse(id).ok_or_else(|| "the sample's ids".to_string());
    let (snapshots, don) = (uuid(&snapshots)?, uuid(objects.first().ok_or("don")?)?);
    shell.explorer.expanded.insert(snapshots);
    if links.is_none() {
        shell.explorer.expanded.insert(don);
    }
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    let selected = match (screen, links) {
        (Screen::WorkspaceObjectClassifiers, _) => objects.get(2).ok_or("jim")?.clone(),
        (Screen::WorkspaceInstances | Screen::WorkspaceInstancesMany, _) => person,
        (_, Some((crowd, link))) => {
            shell.explorer.expanded.insert(uuid(&crowd)?);
            link
        }
        _ => don.to_string(),
    };
    testing::run(shell, "view.select", json!({ "ids": [selected] }))?;
    if screen == Screen::WorkspaceObjectClassifiers {
        shell.panels.menu = Some(menus::OBJECT_CLASSIFIER);
    }
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    shell.canvas.fit_pending = true;
    Ok(())
}

fn sample_object_cards(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let mut run = |command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let snapshots = run("uml.package.add", json!({ "name": "Snapshots" }))?;
    let payroll = run("uml.package.add", json!({ "name": "Payroll" }))?;
    let person = run("uml.class.add", json!({ "package": snapshots, "name": "Person" }))?;
    let employee = run("uml.class.add", json!({ "package": snapshots, "name": "Employee" }))?;
    let party = run("uml.class.add", json!({ "package": snapshots, "name": "Party" }))?;
    run("uml.class.set", json!({ "class": party, "abstract": true }))?;
    let diagram = run("diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": snapshots, "name": "Objects" }))?;
    run("diagram.set-type", json!({ "diagram": diagram, "type": archforge_uml::OBJECT_DIAGRAM_TYPE }))?;
    type Placed<'a> = (&'a str, &'a str, &'a [&'a str], (f64, f64), Option<f64>);
    let both: &[&str] = &[&person, &employee];
    let cards: [Placed<'_>; 11] = [
        (&snapshots, "don", &[&person], (20.0, 60.0), None),
        (&snapshots, "", &[&person], (220.0, 60.0), None),
        (&snapshots, "jim", both, (380.0, 60.0), None),
        (&snapshots, "acme", &[&party], (20.0, 160.0), None),
        (&snapshots, "", &[&party], (220.0, 160.0), None),
        (&snapshots, "", &[], (380.0, 160.0), None),
        (&snapshots, "rex", &[], (520.0, 160.0), None),
        (&snapshots, "theCustomerAccountOfTheYear", both, (20.0, 260.0), Some(330.0)),
        (&snapshots, "", both, (380.0, 260.0), Some(180.0)),
        (&snapshots, "sue", both, (20.0, 360.0), Some(180.0)),
        (&payroll, "boss", &[&person], (220.0, 360.0), None),
    ];
    let mut don = None;
    for (package, name, classifiers, (x, y), width) in cards {
        let object = run("uml.object.add", json!({ "package": package, "name": name, "classifiers": classifiers }))?;
        let mut place = json!({ "diagram": diagram, "element": object, "x": x, "y": y });
        if let (Some(width), Some(place)) = (width, place.as_object_mut()) {
            place.insert("width".into(), json!(width));
        }
        run("diagram.place", place)?;
        don.get_or_insert(object);
    }
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let diagram = archforge_mof::Uuid::parse(&diagram).ok_or("the sample's ids")?;
    archforge_ui_egui::canvas::open(shell, diagram);
    let selected: Vec<String> = don.into_iter().filter(|_| screen == Screen::WorkspaceObjectCardsSelected).collect();
    testing::run(shell, "view.select", json!({ "ids": selected }))?;
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = match screen {
        Screen::WorkspaceObjectCardsAfar => 0.45,
        Screen::WorkspaceObjectCardsSmall => 0.6,
        Screen::WorkspaceObjectCardsLarge => 2.0,
        _ => 1.0,
    };
    shell.canvas.pan = egui::vec2(0.0, (1.0 - shell.canvas.zoom).max(0.0) * 100.0);
    let large = screen == Screen::WorkspaceObjectCardsLarge;
    (shell.state.explorer_collapsed, shell.state.panel_collapsed) = (large, large);
    Ok(())
}

fn sample_run(shell: &mut Shell, command: &str, params: serde_json::Value) -> Result<String, String> {
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
    Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
}

fn sample_filed(shell: &mut Shell, change: impl FnOnce(&mut archforge_mof::Store) -> Result<(), String>) -> Result<(), String> {
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let saved = archforge_mof::rows::snapshot(session.doc(), &tables, &junctions).map_err(|e| e.to_string())?;
    let mut made: u64 = 0;
    let ids = Box::new(move || {
        made += 1;
        let mut r = [0xee; 10];
        r[2..].copy_from_slice(&made.to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_800_000, r)
    });
    let mut st = archforge_notations::NOTATIONS.store(ids)?;
    archforge_mof::rows::restore(&mut st, &saved, &tables, &junctions).map_err(|e| e.to_string())?;
    change(&mut st)?;
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).map_err(|e| e.to_string())?;
    shell.close_project();
    shell.open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/Users/robin/Documents/Archforge/Commerce platform.archforge".into(),
        model: Some(std::sync::Arc::new(rows)),
        ..Default::default()
    });
    testing::adopt_project(shell);
    Ok(())
}

fn sample_slot(
    st: &mut archforge_mof::Store,
    object: archforge_mof::Obj,
    feature: archforge_mof::Obj,
    value: archforge_mof::Obj,
) -> Result<(), String> {
    use archforge_mof::Value;
    let slot = st.create(archforge_uml::SLOT).map_err(|e| e.to_string())?;
    st.set(slot, archforge_uml::slot::DEFINING_FEATURE, Value::Ref(feature)).map_err(|e| e.to_string())?;
    st.push(slot, archforge_uml::slot::VALUE, Value::Ref(value)).map_err(|e| e.to_string())?;
    st.push(object, archforge_uml::instance_specification::SLOT, Value::Ref(slot)).map_err(|e| e.to_string())?;
    Ok(())
}

fn sample_open(shell: &mut Shell, diagram: &str, zoom: f32, pan: egui::Vec2) -> Result<(), String> {
    shell.session.as_mut().ok_or("the sample needs a session")?.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    archforge_ui_egui::canvas::open(shell, archforge_mof::Uuid::parse(diagram).ok_or("the sample's ids")?);
    testing::run(shell, "view.select", serde_json::json!({ "ids": [] }))?;
    shell.canvas.fit_pending = false;
    (shell.canvas.zoom, shell.canvas.pan) = (zoom, pan);
    (shell.state.explorer_collapsed, shell.state.panel_collapsed) = (true, true);
    Ok(())
}

fn sample_figure_9_29(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let places = sample_run(shell, "uml.package.add", json!({ "name": "Places" }))?;
    let address = sample_run(shell, "uml.class.add", json!({ "package": places, "name": "Address" }))?;
    let diagram = sample_run(
        shell,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": places, "name": "Slots with values", "type": archforge_uml::OBJECT_DIAGRAM_TYPE }),
    )?;
    let object = sample_run(shell, "uml.object.add", json!({ "package": places, "name": "myAddress", "classifiers": [address] }))?;
    sample_run(shell, "diagram.place", json!({ "diagram": diagram, "element": object, "x": 60, "y": 60, "width": 310 }))?;
    for (name, ty, value) in [("streetName", "String", "S. Crown Street"), ("streetNumber", "Integer", "381")] {
        sample_run(shell, "uml.attribute.add", json!({ "class": address, "name": name, "type": ty }))?;
        sample_run(shell, "uml.slot.set", json!({ "object": object, "feature": name, "values": [value] }))?;
    }
    sample_run(shell, "uml.slot.show-type", json!({ "diagram": diagram, "object": object, "feature": "streetNumber", "show": true }))?;
    sample_open(shell, &diagram, 2.0, egui::Vec2::ZERO)
}

fn sample_object_slots(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use serde_json::json;
    let family = sample_run(shell, "uml.package.add", json!({ "name": "Family" }))?;
    let person = sample_run(shell, "uml.class.add", json!({ "package": family, "name": "Person" }))?;
    let employee = sample_run(shell, "uml.class.add", json!({ "package": family, "name": "Employee" }))?;
    sample_run(shell, "uml.generalization.add", json!({ "specific": employee, "general": person }))?;
    for (class, name, ty, several) in [
        (&person, "name", "String", false),
        (&person, "streetName", "String", false),
        (&employee, "salary", "Integer", false),
        (&employee, "scores", "Integer", true),
        (&employee, "nickname", "String", false),
    ] {
        let multiplicity = if several { "0..*" } else { "1" };
        let unique = !several;
        sample_run(shell, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty, "multiplicity": multiplicity, "unique": unique }))?;
    }
    let diagram = sample_run(
        shell,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": family, "name": "Family", "type": archforge_uml::OBJECT_DIAGRAM_TYPE }),
    )?;
    for (name, (x, y), width) in [("don", (20, 60), 260), ("jim", (320, 60), 520), ("sue", (20, 290), 260), ("ann", (320, 290), 260)] {
        let object = sample_run(shell, "uml.object.add", json!({ "package": family, "name": name, "classifiers": [employee] }))?;
        let node = sample_run(shell, "diagram.place", json!({ "diagram": diagram, "element": object, "x": x, "y": y, "width": width }))?;
        if name == "ann" {
            continue;
        }
        let street = "Crown Street South, the house behind the church";
        for (feature, values) in [
            ("name", json!([name])),
            ("streetName", json!([street])),
            ("salary", json!(["52000"])),
            ("scores", json!(["3", "5", "3"])),
            ("nickname", json!([null])),
        ] {
            sample_run(shell, "uml.slot.set", json!({ "object": object, "feature": feature, "values": values }))?;
        }
        for feature in ["streetName", "salary"] {
            sample_run(shell, "uml.slot.show-type", json!({ "diagram": diagram, "object": object, "feature": feature, "show": true }))?;
        }
        if name == "sue" {
            sample_run(shell, "diagram.resize", json!({ "node": node, "width": width, "height": 130 }))?;
        }
    }
    let zoom = if screen == Screen::WorkspaceObjectSlotsAfar { 0.45 } else { 1.0 };
    sample_open(shell, &diagram, zoom, egui::vec2(0.0, (1.0 - zoom) * 100.0))
}

fn instances_in_view(h: &mut egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    let first = {
        let session = h.state().session.as_ref().ok_or("the screen needs a session")?;
        let st = session.doc();
        let classifier = session.view().selection.first().copied().ok_or("nothing is selected")?;
        let o = archforge_uml::objects::instances_of(st, classifier).into_iter().next().ok_or("the classifier has no instance")?;
        format!("{}.{}", uml_objects::INSTANCE_ROW_ID, st.uuid(o).map_err(|e| e.to_string())?)
    };
    let body = h.state().panels.body.ok_or("Properties drew no body")?;
    let row = testing::registry(h.state()).laid_out(archforge_ui_egui::widgets::egui_id(&first)).ok_or("the first instance was not laid out")?;
    h.state_mut().panels.scroll += row.top() - body.top() - 56.0;
    h.run();
    Ok(())
}

fn sample_template(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    let in_use = screen == Screen::WorkspaceTemplateInUse;
    let (repo, [_, key]) = testing::cx(shell, |cx| uml_ui::put_repository(cx, in_use))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    testing::cx(shell, |cx| uml_templates::open(cx, repo, Some(key)));
    if screen == Screen::WorkspaceTemplateKinds {
        shell.panels.menu = Some(menus::TEMPLATE_KIND);
    }
    shell.panels.editors_for = Some(repo);
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 0.85;
    shell.canvas.pan = egui::vec2(-280.0, -420.0);
    Ok(())
}

fn sample_binding(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    let (repo, _) = testing::cx(shell, |cx| uml_ui::put_repository(cx, true))?;
    let d = shell.canvas.active.ok_or("the sample's diagram")?;
    let session = shell.session.as_mut().ok_or("the binding sample needs a session")?;
    let store = session.doc();
    let r = store.by_uuid(repo).ok_or("Repository")?;
    let b = archforge_uml::templates::bindings_to(store, r).first().copied().ok_or("the sample's binding")?;
    let bound = archforge_uml::templates::bound_element(store, b).ok_or("OrderRepository")?;
    let b_id = store.uuid(b).map_err(|e| e.to_string())?.to_string();
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    if screen == Screen::WorkspaceTemplateBinding {
        session.execute("view.select", &serde_json::json!({ "ids": [b_id] })).map_err(|e| e.to_string())?;
    } else {
        session.execute("element.remove", &serde_json::json!({ "ids": [b_id] })).map_err(|e| e.to_string())?;
        session.execute("view.select", &serde_json::json!({ "ids": [] })).map_err(|e| e.to_string())?;
        session.mark_saved().map_err(|e| e.to_string())?;
        let store = session.doc();
        let d_obj = store.by_uuid(d).ok_or("the diagram")?;
        let node_of = |c| {
            archforge_diagram::views_of(store, c)
                .2
                .into_iter()
                .find(|n| archforge_diagram::diagram_of(store, *n) == Some(d_obj))
                .and_then(|n| store.uuid(n).ok())
        };
        let (Some(from), Some(to)) = (node_of(bound), node_of(r)) else { return Err("the sample's nodes".into()) };
        testing::cx(shell, |cx| uml_bindings::open_new(cx, d_obj, (from, to), bound, r));
        testing::cx(shell, uml_bindings::apply_draft);
    }
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 0.75;
    shell.canvas.pan = egui::vec2(-20.0, -400.0);
    Ok(())
}

fn sample_qualifiers(shell: &mut Shell, refused: bool) -> Result<(), String> {
    use serde_json::json;
    let a_id = {
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let named = |o: archforge_mof::Obj, n: &str| archforge_core::name_of(store, o) == n;
        let a = store
            .alive()
            .filter(|o| store.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION))
            .find(|o| archforge_uml::figures::ends(store, *o).is_some_and(|(from, to)| named(from, "Order") && named(to, "OrderLine")))
            .ok_or("the sample has no association from Order to OrderLine")?;
        store.uuid(a).map_err(|e| e.to_string())?
    };
    let id = a_id.to_string();
    testing::run(shell, "uml.relationship.rename", json!({ "relationship": id, "name": "contains" }))?;
    testing::run(shell, "uml.association.set-end", json!({ "association": id, "end": 1, "role": "line", "multiplicity": "0..1" }))?;
    let out = testing::run(shell, "uml.qualifier.add", json!({ "association": id, "end": 0, "name": "lineNo", "type": "Integer" }))?;
    let q = archforge_mof::Uuid::parse(out["id"].as_str().ok_or("the qualifier's id")?).ok_or("the qualifier's id")?;
    testing::run(shell, "view.select", json!({ "ids": [id] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    if let Some(s) = shell.session.as_mut() {
        s.mark_saved().map_err(|e| e.to_string())?;
    }
    if refused {
        testing::cx(shell, |cx| uml_samples::refuse_sample(cx, a_id, 0, "lineNo", "String"));
    } else {
        testing::cx(shell, |cx| uml_qualifiers::open(cx, a_id, 0, Some(q)));
    }
    shell.panels.editors_for = Some(a_id);
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 0.85;
    shell.canvas.pan = egui::vec2(-330.0, -20.0);
    Ok(())
}

fn sample_leaf(shell: &mut Shell) -> Result<(), String> {
    use archforge_mof::Obj;
    use uml_panel::{MemberEdit, MemberKind, command_of, edit_of, write_in_sight};
    let store = shell.session.as_ref().ok_or("no project is open")?.doc();
    let class = |name: &str| {
        store
            .alive()
            .find(|o| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(store, *o) == name)
            .ok_or("the sample has no such class")
    };
    let member = |c: Obj, name: &str, operation: bool| {
        let all = if operation { archforge_uml::members::operations(store, c) } else { archforge_uml::members::attributes(store, c) };
        all.into_iter().find(|m| archforge_core::name_of(store, *m) == name).ok_or("the sample has no such member")
    };
    let uuid = |o: Obj| store.uuid(o).map_err(|e| e.to_string());
    let (order, pricing, payment, card) = (class("Order")?, class("PricingService")?, class("Payment")?, class("CardPayment")?);
    let (order_id, pricing_id, payment_id, card_id) = (uuid(order)?, uuid(pricing)?, uuid(payment)?, uuid(card)?);
    let total = uuid(member(order, "total", true)?)?;
    let amount = member(payment, "amount", false)?;
    let amount_id = uuid(amount)?;
    let money = archforge_uml::typed_element::TYPE;
    let money = store.get(amount, money).ok().and_then(|v| v.as_ref()).ok_or("amount has no type")?;
    let money_id = uuid(money)?;
    let total_edit = MemberEdit { is_leaf: true, ..edit_of(Some(store), order_id, MemberKind::Operation, Some(total)) };
    let card_amount = MemberEdit {
        name: "amount".into(),
        ty: money_id.to_string(),
        redefines: vec![amount_id],
        ..edit_of(Some(store), card_id, MemberKind::Attribute, None)
    };
    let amount_edit = edit_of(Some(store), payment_id, MemberKind::Attribute, Some(amount_id));
    for edit in [&total_edit, &card_amount] {
        let (cmd, params) = command_of(edit);
        testing::cx(shell, |cx| write_in_sight(cx, edit, cmd, params))?;
    }
    testing::run(shell, "uml.classifier.set", serde_json::json!({ "classifier": pricing_id.to_string(), "final": true, "leaf": true }))?;
    testing::run(shell, "view.select", serde_json::json!({ "ids": [payment_id.to_string()] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    shell.panels.editors_for = Some(payment_id);
    let refused = shell.session.as_ref().and_then(|s| uml_panel::member_leaf_refusal(s.doc(), &amount_edit, true));
    if let Some(uml) = uml_mut(testing::notation_states(shell)) {
        uml.member = Some(MemberEdit { refused, refused_at: Some("leaf"), opened: false, ..amount_edit });
    }
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 0.75;
    shell.canvas.pan = egui::vec2(20.0 - 560.0 * 0.75, 40.0 - 80.0 * 0.75);
    Ok(())
}

fn sample_class_diagram(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Commerce" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Commerce" }))?;
    let mut order = String::new();
    for (name, x, y) in [("Order", 120, 120), ("Customer", 480, 120), ("Payment", 120, 360)] {
        let class = run(session, "uml.class.add", json!({ "package": package, "name": name }))?;
        run(session, "diagram.place", json!({ "diagram": diagram, "element": class, "x": x, "y": y }))?;
        if name == "Order" {
            order = class;
        }
    }
    run(session, "view.select", json!({ "ids": [order] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (Some(package), Some(diagram)) = (archforge_mof::Uuid::parse(&package), archforge_mof::Uuid::parse(&diagram)) else {
        return Err("the sample's ids".into());
    };
    shell.explorer.expanded.insert(package);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    Ok(())
}

fn sample_use_case_diagram(shell: &mut Shell) -> Result<archforge_mof::Uuid, String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let services = run(session, "uml.package.add", json!({ "name": "Services" }))?;
    run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": services, "name": "Library services" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": services, "name": "Member services" }))?;
    run(session, "diagram.note", json!({ "diagram": diagram, "text": "What a member comes to the desk for.", "x": 120, "y": 120 }))?;
    run(session, "view.select", json!({ "ids": [diagram] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (Some(services), Some(diagram)) = (archforge_mof::Uuid::parse(&services), archforge_mof::Uuid::parse(&diagram)) else {
        return Err("the sample's ids".into());
    };
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Diagrams);
    archforge_ui_egui::canvas::open(shell, diagram);
    Ok(services)
}

fn open_list(shell: &mut Shell, menu: archforge_shell_api::notation_ui::MenuId) {
    let selected = shell.session.as_ref().and_then(|s| s.doc().uuid(*s.view().selection.first()?).ok());
    (shell.panels.editors_for, shell.panels.menu) = (selected, Some(menu));
}

fn sample_actors(shell: &mut Shell, services: archforge_mof::Uuid) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let package = services.to_string();
    let mut member = None;
    for (command, params) in [
        ("uml.package.add", json!({ "parent": package, "name": "Loans" })),
        ("uml.class.add", json!({ "package": package, "name": "Desk" })),
        ("uml.actor.add", json!({ "package": package, "name": "Member" })),
        ("uml.actor.add", json!({ "package": package, "name": "Student member" })),
    ] {
        let made = testing::run(shell, command, params)?["id"].clone();
        if command == "uml.actor.add" {
            member = member.or(Some(made));
        }
    }
    let member = member.ok_or("the actor Member")?;
    testing::run(shell, "view.select", json!({ "ids": [member] }))?;
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let root = archforge_uml::commands::root_package(session.doc()).and_then(|r| session.doc().uuid(r).ok()).ok_or("the root package")?;
    shell.explorer.expanded.extend([root, services]);
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    Ok(member)
}

fn sample_owners(shell: &mut Shell, member: &serde_json::Value) -> Result<(), String> {
    use serde_json::json;
    for number in ["1.1", "1.1.1"] {
        let area = format!("Work package {number} Customer service and collections for Europe");
        let area = testing::run(shell, "uml.package.add", json!({ "name": area }))?["id"].clone();
        testing::run(shell, "uml.package.add", json!({ "name": "Counter", "parent": area }))?;
    }
    testing::run(shell, "element.describe", json!({ "element": member, "text": "A reader with a library account." }))?;
    testing::run(shell, "view.select", json!({ "ids": [member] }))?;
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))
}

fn sample_actor_figures(shell: &mut Shell, services: archforge_mof::Uuid, member: &serde_json::Value) -> Result<(), String> {
    use serde_json::json;
    let diagram = shell.canvas.active.ok_or("the use case diagram")?.to_string();
    let long = "Interlibrary loan coordinator for the partner libraries of the region and their reading rooms";
    testing::run(shell, "uml.actor.add", json!({ "package": services.to_string(), "name": long }))?;
    let actors = testing::run(shell, "uml.actor.list", json!({ "package": services.to_string() }))?;
    let note = testing::run(shell, "diagram.get", json!({ "diagram": diagram }))?["nodes"][0]["id"].clone();
    for (n, actor) in actors["actors"].as_array().ok_or("the actors")?.iter().enumerate() {
        let node = testing::run(shell, "diagram.place", json!({ "diagram": diagram, "element": actor["id"], "x": 120 + 200 * n, "y": 300 }))?;
        if &actor["id"] == member {
            testing::run(shell, "diagram.link-note", json!({ "diagram": diagram, "note": note, "target": node["id"] }))?;
        }
    }
    testing::run(shell, "view.select", json!({ "ids": [member] }))?;
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))
}

fn sample_contexts(shell: &mut Shell, services: archforge_mof::Uuid) -> Result<(archforge_mof::Uuid, usize), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let services = services.to_string();
    let desk = run(session, "uml.class.add", json!({ "package": services, "name": "Desk" }))?;
    let drawer = run(session, "uml.nested.add", json!({ "owner": desk, "kind": "class", "name": "Drawer" }))?;
    let loan = run(session, "uml.class.add", json!({ "package": services, "name": "Loan" }))?;
    run(session, "uml.association-class.add", json!({ "name": "Booking", "from": desk, "to": loan }))?;
    run(session, "uml.interface.add", json!({ "package": services, "name": "Catalogue" }))?;
    let lending = run(session, "uml.package.add", json!({ "name": "Lending and returning", "parent": services }))?;
    let reserve = run(session, "uml.package.add", json!({ "name": "Reservations and waiting lists", "parent": lending }))?;
    run(session, "uml.class.add", json!({ "package": reserve, "name": "Reservation" }))?;
    let shop = run(session, "uml.package.add", json!({ "name": "Shop" }))?;
    run(session, "uml.class.add", json!({ "package": shop, "name": "Desk" }))?;
    for (of, name) in [(&desk, "Desk"), (&drawer, "What the drawer holds")] {
        run(session, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": of, "name": name }))?;
    }
    run(session, "view.select", json!({ "ids": [desk] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let st = session.doc();
    let desk = archforge_mof::Uuid::parse(&desk).ok_or("the sample's ids")?;
    let row = archforge_uml::contexts::all(st).into_iter().position(|o| st.uuid(o).ok() == Some(desk)).ok_or("the class is listed")?;
    Ok((desk, row))
}

fn sample_packages(shell: &mut Shell, inside: bool) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let root = run(session, "uml.model.root", json!({}))?;
    let top = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root, "name": "Commerce platform" }))?;
    let customer = run(session, "uml.class.add", json!({ "package": root, "name": "Customer" }))?;
    run(session, "diagram.place", json!({ "diagram": top, "element": customer, "x": 80, "y": 120 }))?;
    let (w, h) = archforge_uml::PACKAGE_SIZE;
    let (mut sales, mut inner) = (String::new(), String::new());
    for (name, x) in [("Sales", 420), ("Billing", 760)] {
        let p = run(session, "uml.package.add", json!({ "name": name, "parent": root }))?;
        run(session, "diagram.place", json!({ "diagram": top, "element": p, "x": x, "y": 120, "width": w, "height": h }))?;
        let own = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": p, "name": name }))?;
        if name == "Sales" {
            (sales, inner) = (p, own);
        }
    }
    let mut classes = Vec::new();
    for (name, x, attributes) in [("Order", 80, ["id", "placedAt"].as_slice()), ("OrderLine", 420, ["quantity"].as_slice())] {
        let c = run(session, "uml.class.add", json!({ "package": sales, "name": name }))?;
        for a in attributes {
            run(session, "uml.attribute.add", json!({ "class": c, "name": a }))?;
        }
        run(session, "diagram.place", json!({ "diagram": inner, "element": c, "x": x, "y": 120 }))?;
        classes.push(c);
    }
    run(session, "uml.association.add", json!({ "from": classes[0], "to": classes[1], "name": "lines" }))?;
    let payments = run(session, "uml.package.add", json!({ "name": "Payments", "parent": sales }))?;
    run(session, "diagram.place", json!({ "diagram": inner, "element": payments, "x": 760, "y": 120, "width": w, "height": h }))?;
    let own = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": payments, "name": "Payments" }))?;
    let payment = run(session, "uml.class.add", json!({ "package": payments, "name": "Payment" }))?;
    run(session, "diagram.place", json!({ "diagram": own, "element": payment, "x": 80, "y": 80 }))?;
    let _ = session.execute("diagram.connect-all", &json!({ "diagram": inner }));
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let id = |s: &str| archforge_mof::Uuid::parse(s).ok_or_else(|| "the sample's ids".to_string());
    archforge_ui_egui::canvas::open(shell, id(if inside { &inner } else { &top })?);
    if !inside {
        let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
        run(session, "view.select", json!({ "ids": [sales] }))?;
    }
    shell.canvas.fit_pending = true;
    Ok(())
}

fn sample_effective(shell: &mut Shell) -> Result<(), String> {
    use archforge_shell_api::effective::{Aside, EffectiveView, Fit, Showing, Standing};
    let tab = shell.canvas.active.ok_or_else(|| "the sample needs a diagram open".to_string())?;
    let store = shell.session.as_ref().ok_or_else(|| "the sample needs a session".to_string())?.doc();
    let d = store.by_uuid(tab).ok_or_else(|| "the sample's diagram".to_string())?;
    let package = uml_package_nav::package_of_diagram(store, d).ok_or_else(|| "the sample's diagram is a package's".to_string())?;
    let root = archforge_uml::commands::model(store).map_err(|e| format!("the model's root: {e:?}"))?;
    let path = vec![archforge_core::name_of(store, root), archforge_core::name_of(store, package)];
    let context = store.uuid(package).map_err(|e| format!("the package's id: {e:?}"))?;
    let authored = Aside { pan: shell.canvas.pan, zoom: shell.canvas.zoom, selection: Vec::new() };
    let (by, revision) =
        (&archforge_uml_ui::effective::VIEW, shell.session.as_ref().ok_or_else(|| "the sample needs a session".to_string())?.token());
    let reading = Standing::Updating { last: None };
    let changes = store.changes();
    let showing = Showing::Effective { by, context, request: None, revision, reading, held: None, authored, fit: Fit::Next, changes };
    shell.canvas.effective.insert(tab, EffectiveView { showing, published: Some((context, path)) });
    Ok(())
}

fn sample_merged_order(shell: &mut Shell, placed: bool) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let store = session.doc();
    let sales = store.alive().find(|o| store.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(store, *o) == "Sales");
    let sales = sales.and_then(|sales| store.uuid(sales).ok()).ok_or_else(|| "the sample needs Sales".to_string())?;
    let shared = run(session, "uml.package.add", json!({ "name": "Shared" }))?;
    let order = run(session, "uml.class.add", json!({ "package": shared, "name": "Order" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "currency", "type": "String" }))?;
    if placed {
        let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shared, "name": "Shared" });
        let d = run(session, "diagram.add", p)?;
        run(session, "diagram.place", json!({ "diagram": d, "element": order, "x": 120, "y": 120, "width": 220, "height": 120 }))?;
    }
    let at = session.token();
    let expected = json!({ "history": at.history, "revision": at.revision });
    run(
        session,
        "uml.package-merge.add",
        json!({ "receiving_package": sales.to_string(), "merged_package": shared, "expected_revision": expected }),
    )?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))
}

fn sample_several_show(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let store = session.doc();
    let named = |class, name: &str| {
        let o = store.alive().find(|o| store.class_of(*o).ok() == Some(class) && archforge_core::name_of(store, *o) == name);
        o.and_then(|o| store.uuid(o).ok()).map(|u| u.to_string()).ok_or_else(|| format!("the sample needs {name}"))
    };
    let shared = named(archforge_uml::PACKAGE, "Shared")?;
    let order = store.alive().find(|o| {
        let holder = store.container(*o).ok().flatten().map(|(holder, _)| holder);
        archforge_core::name_of(store, *o) == "Order" && holder.and_then(|h| store.uuid(h).ok()).is_some_and(|h| h.to_string() == shared)
    });
    let order = order.and_then(|o| store.uuid(o).ok()).ok_or("the sample needs Shared's Order")?.to_string();
    let root = archforge_uml::commands::root_package(store).and_then(|r| store.uuid(r).ok()).ok_or("the sample needs the root")?.to_string();
    let diagram = |session: &mut archforge_notations::Session, of: &str, name: &str| -> Result<String, String> {
        let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of, "name": name });
        let out = session.execute("diagram.add", &p).map_err(|e| format!("diagram.add: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    diagram(session, &shared, "Shared")?;
    for (of, name) in [(shared.as_str(), "Shared details"), (root.as_str(), "Integration detail")] {
        let d = diagram(session, of, name)?;
        let at = json!({ "diagram": d, "element": order, "x": 120, "y": 120, "width": 220, "height": 120 });
        session.execute("diagram.place", &at).map_err(|e| format!("diagram.place: {e:?}"))?;
    }
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))
}

fn sample_whole(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let diagram = |session: &mut archforge_notations::Session, of: &str, name: &str| {
        run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of, "name": name }))
    };
    let root = run(session, "uml.model.root", json!({}))?;
    let sales = run(session, "uml.package.add", json!({ "name": "Sales", "parent": root }))?;
    let sales_d = diagram(session, &sales, "Sales overview")?;
    if screen != Screen::WorkspaceEffectiveEmpty {
        let order = run(session, "uml.class.add", json!({ "package": sales, "name": "Order" }))?;
        run(session, "diagram.place", json!({ "diagram": sales_d, "element": order, "x": 120, "y": 160, "width": 200, "height": 120 }))?;
        let invoice = run(session, "uml.class.add", json!({ "package": sales, "name": "Invoice" }))?;
        let date = run(session, "uml.primitive-type.add", json!({ "package": root, "name": "Date" }))?;
        let shared = run(session, "uml.package.add", json!({ "name": "Shared", "parent": root }))?;
        let finance = run(session, "uml.package.add", json!({ "name": "Finance", "parent": root }))?;
        let theirs = run(session, "uml.class.add", json!({ "package": shared, "name": "Order" }))?;
        let money = run(session, "uml.class.add", json!({ "package": finance, "name": "Money" }))?;
        for (class, name, ty) in
            [(&theirs, "id", "Integer"), (&order, "placedAt", &date[..]), (&invoice, "number", "String"), (&money, "amount", "Real")]
        {
            run(session, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty }))?;
        }
        run(session, "uml.operation.add", json!({ "class": order, "name": "total", "returns": money }))?;
        for (class, expression) in [(&order, "total > 0"), (&theirs, "total >= 1")] {
            run(session, "uml.constraint.add", json!({ "context": class, "name": "positive", "expression": expression, "constrained": [] }))?;
        }
        let expected = |session: &archforge_notations::Session| {
            let at = session.token();
            json!({ "history": at.history, "revision": at.revision })
        };
        let merge = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": expected(session) });
        run(session, "uml.package-merge.add", merge)?;
        let import =
            json!({ "importing_package": sales, "imported_package": finance, "visibility": "public", "expected_revision": expected(session) });
        run(session, "uml.package-import.add", import)?;
        if screen == Screen::WorkspaceEffectiveReturned {
            let shared_d = diagram(session, &shared, "Shared overview")?;
            run(session, "diagram.place", json!({ "diagram": shared_d, "element": theirs, "x": 120, "y": 120, "width": 220, "height": 120 }))?;
        }
    }
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    archforge_ui_egui::canvas::open(shell, archforge_mof::Uuid::parse(&sales_d).ok_or("the sample's ids")?);
    shell.canvas.fit_pending = true;
    Ok(())
}

fn effective_selected(harness: &mut egui_kittest::Harness<'static, Shell>, name: &str) -> Result<(), String> {
    use archforge_shell_api::effective::{Drawing, Showing, Standing};
    let tab = harness.state().canvas.active.ok_or("no tab is open")?;
    let shell = harness.state_mut();
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    let showing = shell.canvas.effective.get_mut(&tab).map(|v| &mut v.showing);
    let Some(Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(scene), selected, .. }, .. }) = showing else {
        return Err("no scene is published".into());
    };
    let key = scene.cards().into_iter().find(|c| c.card.title.text() == name).map(|c| c.key).ok_or_else(|| format!("no card {name}"))?;
    *selected = Some(key);
    testing::run(shell, "view.select", serde_json::json!({ "ids": [] }))?;
    harness.run();
    Ok(())
}

fn source_opened(harness: &mut egui_kittest::Harness<'static, Shell>, package: &str) -> Result<(), String> {
    let order = class_in(harness.state(), package, "Order")?;
    versions::click(harness, &format!("workspace.canvas.effective.source.{order}.open"))?;
    for _ in 0..3 {
        harness.run();
    }
    Ok(())
}

fn class_in(shell: &Shell, package: &str, name: &str) -> Result<archforge_mof::Uuid, String> {
    let store = shell.session.as_ref().ok_or("the sample needs a session")?.doc();
    let held = |o: &archforge_mof::Obj| {
        let holder = store.container(*o).ok().flatten().map(|(holder, _)| holder);
        holder.is_some_and(|h| archforge_core::name_of(store, h) == package)
    };
    let class = |o: &archforge_mof::Obj| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(store, *o) == name;
    store.alive().find(|o| class(o) && held(o)).and_then(|o| store.uuid(o).ok()).ok_or_else(|| format!("the sample needs {package}'s {name}"))
}

const CHOSEN: [Screen; 2] = [Screen::WorkspaceEffectiveSourceChosen, Screen::WorkspaceEffectiveSourceChosenIntegration];

fn source_chosen(harness: &mut egui_kittest::Harness<'static, Shell>, diagram: &str) -> Result<(), String> {
    let store = harness.state().session.as_ref().ok_or("the sample needs a session")?.doc();
    let named = |o: &archforge_mof::Obj| store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM) && archforge_core::name_of(store, *o) == diagram;
    let d = store.alive().find(named).and_then(|o| store.uuid(o).ok()).ok_or_else(|| format!("the sample needs {diagram}"))?;
    versions::click(harness, &format!("workspace.canvas.effective.chooser.row.{d}"))?;
    harness.event(egui::Event::PointerGone);
    for _ in 0..3 {
        harness.run();
    }
    if harness.state().canvas.active == Some(d) { Ok(()) } else { Err(format!("{diagram} did not open")) }
}

fn effective_drawn(harness: &mut egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    use archforge_shell_api::effective::{Fit, Showing};
    let tab = harness.state().canvas.active.ok_or("no tab is open")?;
    for _ in 0..2000 {
        harness.run();
        let shown = harness.state().canvas.effective.get(&tab).map(|v| &v.showing);
        if matches!(shown, Some(Showing::Effective { reading, fit: Fit::Kept, .. }) if reading.scene().is_some()) {
            harness.run();
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Err("the Effective contents were not drawn".into())
}

fn effective_answered(harness: &mut egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    use archforge_shell_api::effective::{Showing, Standing};
    let tab = harness.state().canvas.active.ok_or("no tab is open")?;
    for _ in 0..2000 {
        harness.run();
        let shown = harness.state().canvas.effective.get(&tab).map(|v| &v.showing);
        if matches!(shown, Some(Showing::Effective { reading, .. }) if !matches!(reading, Standing::Updating { .. })) {
            harness.run();
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Err("the Effective contents never answered".into())
}

fn effective_inline(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use archforge_uml::limits::{LimitReached, Resource};
    use archforge_uml_ui::snapshot::effective::{Failure, Worker, resolve_frozen};
    let failure = match screen {
        Screen::WorkspaceEffectiveLimit => Some(Failure::Limit(LimitReached { resource: Resource::ResultRecords, attempted: 50_001, cap: 50_000 })),
        Screen::WorkspaceEffectiveFailed => Some(Failure::DeadlineExceeded),
        _ => None,
    };
    let inline = std::sync::Arc::new(craft_host::InlineJobs);
    let refused = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let uml = uml_mut(testing::notation_states(shell)).ok_or("the shell's notations hold no UML")?;
    uml.effective = match failure {
        Some(failure) => Worker::on(move |_, _| Err(failure.clone()), inline, refused),
        None => Worker::on(|job, cancel| resolve_frozen(&archforge_notations::NOTATIONS, job, cancel), inline, refused),
    };
    Ok(())
}

fn effective_held(shell: &mut Shell) -> Result<(), String> {
    use archforge_uml_ui::snapshot::effective::{Failure, Worker};
    let uml = uml_mut(testing::notation_states(shell)).ok_or("the shell's notations hold no UML")?;
    uml.effective = Worker::new(|_, cancel| {
        let started = std::time::Instant::now();
        while !cancel.load(std::sync::atomic::Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Err(Failure::Cancelled)
    });
    Ok(())
}

fn effective_refreshing(harness: &egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    use archforge_shell_api::effective::{Showing, Standing};
    let tab = harness.state().canvas.active.ok_or("no tab is open")?;
    match harness.state().canvas.effective.get(&tab).map(|v| &v.showing) {
        Some(Showing::Effective { reading: Standing::Updating { last: Some(_) }, .. }) => Ok(()),
        other => Err(format!("the active tab is not refreshing over its last scene: {other:?}")),
    }
}

fn sample_second_diagram(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let st = session.doc();
    let sales = session.view().selection.first().and_then(|o| st.uuid(*o).ok()).ok_or_else(|| "the sample needs Sales selected".to_string())?;
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales overview" });
    session.execute("diagram.add", &p).map_err(|e| format!("diagram.add: {e:?}"))?;
    session.execute("view.select", &json!({ "ids": [sales.to_string()] })).map_err(|e| format!("view.select: {e:?}"))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    Ok(())
}

fn sample_package_paths(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let top = testing::active_diagram(shell).and_then(|d| shell.session.as_ref()?.doc().uuid(d).ok());
    let top = top.ok_or_else(|| "the sample needs its diagram open".to_string())?.to_string();
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let (w, h) = archforge_uml::PACKAGE_SIZE;
    for (branch, name, x) in [(["Operations"].as_slice(), "Archive", 420), (["Integrations", "Customer relationships"].as_slice(), "Exports", 760)] {
        let mut owner = run(session, "uml.model.root", json!({}))?;
        for b in branch {
            owner = run(session, "uml.package.add", json!({ "name": b, "parent": owner }))?;
        }
        let p = run(session, "uml.package.add", json!({ "name": name, "parent": owner }))?;
        run(session, "diagram.place", json!({ "diagram": top, "element": p, "x": x, "y": 400, "width": w, "height": h }))?;
    }
    run(session, "view.select", json!({ "ids": [] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    shell.canvas.fit_pending = true;
    Ok(())
}

fn sample_package_overlap(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let top = testing::active_diagram(shell).and_then(|d| shell.session.as_ref()?.doc().uuid(d).ok());
    let top = top.ok_or_else(|| "the sample needs its diagram open".to_string())?.to_string();
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let root = run(session, "uml.model.root", json!({}))?;
    let archive = run(session, "uml.package.add", json!({ "name": "Archive", "parent": root }))?;
    run(session, "diagram.place", json!({ "diagram": top, "element": archive, "x": 40, "y": 80, "width": 320, "height": 280 }))?;
    let invoice = run(session, "uml.class.add", json!({ "package": root, "name": "Invoice" }))?;
    run(session, "diagram.place", json!({ "diagram": top, "element": invoice, "x": 600, "y": 60, "width": 140, "height": 100 }))?;
    run(session, "view.select", json!({ "ids": [] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    shell.canvas.fit_pending = true;
    Ok(())
}

fn sample_invalid_model(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let mut packages = Vec::new();
    for name in ["Sales", "Shared"] {
        let p = run(session, "uml.package.add", json!({ "name": name }))?;
        let order = run(session, "uml.class.add", json!({ "package": p, "name": "Order" }))?;
        run(session, "uml.attribute.add", json!({ "class": order, "name": "id", "type": "Integer" }))?;
        packages.push((p, order));
    }
    let [(sales, _), (shared, order)] = &packages[..] else { return Err("the sample's packages".into()) };
    let d = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shared, "name": "Shared details" }))?;
    run(session, "diagram.place", json!({ "diagram": d, "element": order, "x": 80, "y": 120 }))?;
    let at = session.token();
    let revision = json!({ "history": at.history, "revision": at.revision });
    run(session, "uml.package-merge.add", json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": revision }))?;
    run(session, "view.select", json!({ "ids": [] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let saved = archforge_mof::rows::snapshot(session.doc(), &tables, &junctions).map_err(|e| e.to_string())?;
    let mut st = archforge_notations::NOTATIONS.store(Box::new(|| archforge_mof::Uuid::v7(1_761_670_900_000, [0xee; 10])))?;
    archforge_mof::rows::restore(&mut st, &saved, &tables, &junctions).map_err(|e| e.to_string())?;
    let obj = |st: &archforge_mof::Store, id: &str| archforge_mof::Uuid::parse(id).and_then(|u| st.by_uuid(u)).ok_or("the sample's ids");
    let back = st.create(archforge_uml::PACKAGE_MERGE).map_err(|e| e.to_string())?;
    st.set(back, archforge_uml::package_merge::MERGED_PACKAGE, archforge_mof::Value::Ref(obj(&st, sales)?)).map_err(|e| e.to_string())?;
    st.push(obj(&st, shared)?, archforge_uml::package::PACKAGE_MERGE, archforge_mof::Value::Ref(back)).map_err(|e| e.to_string())?;
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).map_err(|e| e.to_string())?;
    let d = archforge_mof::Uuid::parse(&d).ok_or("the diagram's id")?;
    shell.close_project();
    shell.open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/Users/robin/Documents/Archforge/Commerce platform.archforge".into(),
        model: Some(std::sync::Arc::new(rows)),
        ..Default::default()
    });
    testing::adopt_project(shell);
    archforge_ui_egui::canvas::open(shell, d);
    shell.canvas.fit_pending = true;
    Ok(())
}

fn sample_package_defaults(shell: &mut Shell) -> Result<String, String> {
    use serde_json::json;
    let top = testing::active_diagram(shell).and_then(|d| shell.session.as_ref()?.doc().uuid(d).ok());
    let top = top.ok_or_else(|| "the sample needs its diagram open".to_string())?;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let (w, h) = archforge_uml::PACKAGE_SIZE;
    let mut made = Vec::new();
    for (name, x, own) in [("Fresh", 80, false), ("Lost", 420, true), ("Foreign", 760, true)] {
        let p = run(session, "uml.package.add", json!({ "name": name }))?;
        run(session, "diagram.place", json!({ "diagram": top.to_string(), "element": p, "x": x, "y": 400, "width": w, "height": h }))?;
        if own {
            let d = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": p, "name": name }))?;
            let class = run(session, "uml.class.add", json!({ "package": p, "name": "Invoice" }))?;
            run(session, "diagram.place", json!({ "diagram": d, "element": class, "x": 80, "y": 80 }))?;
        }
        made.push(p);
    }
    run(session, "view.select", json!({ "ids": [] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let saved = archforge_mof::rows::snapshot(session.doc(), &tables, &junctions).map_err(|e| e.to_string())?;
    let mut st = archforge_notations::NOTATIONS.store(Box::new(|| archforge_mof::Uuid::v7(1_761_670_800_000, [0xee; 10])))?;
    archforge_mof::rows::restore(&mut st, &saved, &tables, &junctions).map_err(|e| e.to_string())?;
    let obj = |st: &archforge_mof::Store, id: &str| archforge_mof::Uuid::parse(id).and_then(|u| st.by_uuid(u)).ok_or("the sample's ids");
    let (lost, foreign) = (obj(&st, &made[1])?, obj(&st, &made[2])?);
    let lost_diagram = archforge_diagram::views_of(&st, lost).0.first().copied().ok_or("Lost's diagram")?;
    let binding = |p| archforge_diagram::defaults::bindings_of(&st, p).first().copied().ok_or("a package's binding");
    let (lost_binding, foreign_binding) = (binding(lost)?, binding(foreign)?);
    st.destroy(lost_binding).map_err(|e| e.to_string())?;
    let named = archforge_mof::Value::Ref(lost_diagram);
    st.set(foreign_binding, archforge_diagram::default_diagram_binding::DEFAULT_DIAGRAM, named).map_err(|e| e.to_string())?;
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).map_err(|e| e.to_string())?;
    shell.close_project();
    shell.open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/Users/robin/Documents/Archforge/Commerce platform.archforge".into(),
        model: Some(std::sync::Arc::new(rows)),
        ..Default::default()
    });
    testing::adopt_project(shell);
    archforge_ui_egui::canvas::open(shell, top);
    shell.canvas.fit_pending = true;
    Ok(made[1].clone())
}

fn sample_diagrams(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let schema = run(session, "er.schema.add", json!({ "name": "Shop" }))?;
    run(session, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Shop schema" }))?;
    let sales = run(session, "uml.package.add", json!({ "name": "Sales" }))?;
    let orders = run(session, "uml.package.add", json!({ "name": "Orders", "parent": sales }))?;
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    run(session, "diagram.add", json!({ "kind": kind, "element": sales, "name": "Sales", "type": archforge_uml::PACKAGE_DIAGRAM_TYPE }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": kind, "element": orders, "name": "Orders" }))?;
    for (name, x, y) in [("Order", 120, 120), ("OrderLine", 480, 120)] {
        let class = run(session, "uml.class.add", json!({ "package": orders, "name": name }))?;
        run(session, "diagram.place", json!({ "diagram": diagram, "element": class, "x": x, "y": y }))?;
    }
    let object = archforge_uml::OBJECT_DIAGRAM_TYPE;
    run(session, "diagram.add", json!({ "kind": kind, "element": orders, "name": "Orders at checkout", "type": object }))?;
    let d = archforge_mof::Uuid::parse(&diagram).ok_or_else(|| "the diagram's id does not parse".to_string())?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    archforge_ui_egui::canvas::open(shell, d);
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Diagrams);
    Ok(())
}

fn sample_type_toolbars(shell: &mut Shell, ty: &str) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    let sales = run(session, "uml.package.add", json!({ "name": "Sales" }))?;
    let package_diagram =
        run(session, "diagram.add", json!({ "kind": kind, "element": sales, "name": "Sales", "type": archforge_uml::PACKAGE_DIAGRAM_TYPE }))?;
    let mut packages = Vec::new();
    for (name, x, y) in [("Orders", 120, 120), ("Billing", 560, 120), ("Shipping", 120, 420)] {
        let package = run(session, "uml.package.add", json!({ "name": name, "parent": sales }))?;
        let node = run(session, "diagram.place", json!({ "diagram": package_diagram, "element": package, "x": x, "y": y }))?;
        packages.push((package, node));
    }
    let [(orders, orders_node), (billing, billing_node), (shipping, shipping_node)] = &packages[..] else {
        return Err("the sample needs three packages".to_string());
    };
    let at = session.token();
    let revision = json!({ "history": at.history, "revision": at.revision });
    let import = json!({ "importing_package": orders, "imported_package": billing, "visibility": "public", "expected_revision": revision });
    let import = run(session, "uml.package-import.add", import)?;
    run(session, "diagram.connect", json!({ "diagram": package_diagram, "element": import, "source": orders_node, "target": billing_node }))?;
    let uses = json!({ "client": shipping, "supplier": orders, "diagram": package_diagram, "source": shipping_node, "target": orders_node });
    run(session, "uml.dependency.add", uses)?;
    let class_diagram =
        run(session, "diagram.add", json!({ "kind": kind, "element": orders, "name": "Orders", "type": archforge_uml::CLASS_DIAGRAM_TYPE }))?;
    let mut classes = Vec::new();
    let members: [(&str, &[&str], i32); 3] =
        [("Customer", &["name", "email"], 80), ("Order", &["number", "placedAt", "total"], 360), ("OrderLine", &["quantity"], 640)];
    for (name, attributes, x) in members {
        let class = run(session, "uml.class.add", json!({ "package": orders, "name": name }))?;
        for a in attributes {
            run(session, "uml.attribute.add", json!({ "class": class, "name": a }))?;
        }
        let node = run(session, "diagram.place", json!({ "diagram": class_diagram, "element": class, "x": x, "y": 160 }))?;
        classes.push((class, node));
    }
    for (pair, name) in classes.windows(2).zip(["places", "holds"]) {
        let [(from, source), (to, target)] = pair else { continue };
        let association = run(session, "uml.association.add", json!({ "from": from, "to": to, "name": name }))?;
        run(session, "diagram.connect", json!({ "diagram": class_diagram, "element": association, "source": source, "target": target }))?;
    }
    let object_diagram = run(
        session,
        "diagram.add",
        json!({ "kind": kind, "element": orders, "name": "Orders at checkout", "type": archforge_uml::OBJECT_DIAGRAM_TYPE }),
    )?;
    let open = match ty {
        archforge_uml::PACKAGE_DIAGRAM_TYPE => package_diagram,
        archforge_uml::OBJECT_DIAGRAM_TYPE => object_diagram,
        _ => class_diagram,
    };
    session.execute("view.select", &json!({ "ids": [] })).map_err(|e| format!("view.select: {e:?}"))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let d = archforge_mof::Uuid::parse(&open).ok_or_else(|| "the diagram's id does not parse".to_string())?;
    archforge_ui_egui::canvas::open(shell, d);
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::Diagrams);
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    Ok(())
}

fn sample_default_delete(shell: &mut Shell) -> Result<(), String> {
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let st = session.doc();
    let is_sales = |o: &archforge_mof::Obj| {
        st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM) && archforge_ui_egui::diagrams::diagram_name(st, *o) == "Sales"
    };
    let sales = st.alive().find(is_sales).ok_or_else(|| "the sample needs the diagram Sales".to_string())?;
    let element = archforge_ui_egui::diagrams::owner_of(st, sales).ok_or_else(|| "the diagram Sales needs its package".to_string())?;
    let (diagram, element) = (st.uuid(sales).map_err(|e| format!("{e:?}"))?, st.uuid(element).map_err(|e| format!("{e:?}"))?);
    let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": element.to_string(), "name": "Sales details" });
    let kept: Vec<String> = session.view().selection.iter().filter_map(|o| session.doc().uuid(*o).ok()).map(|u| u.to_string()).collect();
    session.execute("diagram.add", &p).map_err(|e| format!("diagram.add: {e:?}"))?;
    session.execute("view.select", &serde_json::json!({ "ids": kept })).map_err(|e| format!("view.select: {e:?}"))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    archforge_ui_egui::diagram_delete::open(shell, diagram);
    Ok(())
}

fn sample_class_sizing(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Billing" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Billing" }))?;
    let members: [(&str, &[&str], &[&str], f64); 4] = [
        ("ReviewInvoice", &[], &["calculateTotal"], archforge_uml::CLASS_SIZE.1),
        ("Invoice", &["number", "issuedAt", "total"], &["send", "cancel"], uml_ui::members_height(3, 2)),
        ("Order", &["id", "placedAt"], &["submit", "cancel"], 120.0),
        ("Payment", &["amount"], &["authorise"], 60.0),
    ];
    for (i, (name, attributes, operations, height)) in members.into_iter().enumerate() {
        let class = run(session, "uml.class.add", json!({ "package": package, "name": name }))?;
        for a in attributes {
            run(session, "uml.attribute.add", json!({ "class": class, "name": a }))?;
        }
        for o in operations {
            run(session, "uml.operation.add", json!({ "class": class, "name": o }))?;
        }
        let x = 80.0 + 320.0 * i as f64;
        run(
            session,
            "diagram.place",
            json!({ "diagram": diagram, "element": class, "x": x, "y": 120, "width": archforge_uml::CLASS_SIZE.0, "height": height }),
        )?;
    }
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (Some(package), Some(diagram)) = (archforge_mof::Uuid::parse(&package), archforge_mof::Uuid::parse(&diagram)) else {
        return Err("the sample's ids".into());
    };
    shell.explorer.expanded.insert(package);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    Ok(())
}

fn sample_interfaces(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Payments" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Payments" }))?;
    let payable = run(session, "uml.interface.add", json!({ "package": package, "name": "Payable" }))?;
    run(session, "uml.attribute.add", json!({ "class": payable, "name": "amount", "type": "Real" }))?;
    run(
        session,
        "uml.operation.add",
        json!({ "class": payable, "name": "pay", "parameters": [{ "name": "amount", "type": "Real" }], "returns": "Boolean" }),
    )?;
    run(session, "uml.operation.add", json!({ "class": payable, "name": "refund", "returns": "Boolean" }))?;
    let refundable = run(session, "uml.interface.add", json!({ "package": package, "name": "Refundable" }))?;
    run(
        session,
        "uml.operation.add",
        json!({ "class": refundable, "name": "refundTo", "parameters": [{ "name": "account", "type": "String" }], "returns": "Boolean" }),
    )?;
    let invoice = run(session, "uml.class.add", json!({ "package": package, "name": "Invoice" }))?;
    run(session, "uml.attribute.add", json!({ "class": invoice, "name": "number", "type": "Integer" }))?;
    run(session, "uml.attribute.add", json!({ "class": invoice, "name": "total", "type": "Real" }))?;
    run(session, "uml.generalization.add", json!({ "specific": refundable, "general": payable }))?;
    let settles = run(session, "uml.association.add", json!({ "from": invoice, "to": payable, "kind": "directed", "name": "settles" }))?;
    let (w, _) = archforge_uml::CLASS_SIZE;
    for (element, x, y, attributes, operations) in [(&invoice, 80, 140, 2, 0), (&payable, 520, 140, 1, 2), (&refundable, 520, 440, 0, 1)] {
        let height = uml_ui::members_height(attributes, operations);
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": w + 80.0, "height": height }))?;
    }
    run(session, "diagram.connect-all", json!({ "diagram": diagram }))?;
    let edge = {
        let store = session.doc();
        let line = archforge_mof::Uuid::parse(&settles).and_then(|u| store.by_uuid(u)).ok_or("the association")?;
        archforge_diagram::views_of(store, line).1.first().and_then(|e| store.uuid(*e).ok()).ok_or("the association's line")?
    };
    run(session, "diagram.label", json!({ "edge": edge.to_string(), "kind": "name", "at": "middle" }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (Some(package), Some(diagram)) = (archforge_mof::Uuid::parse(&package), archforge_mof::Uuid::parse(&diagram)) else {
        return Err("the sample's ids".into());
    };
    shell.explorer.expanded.insert(package);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    testing::run(shell, "view.select", json!({ "ids": [payable] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    Ok(())
}

fn sample_enumerations(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Orders" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Orders" }))?;
    let status = run(session, "uml.enumeration.add", json!({ "package": package, "name": "OrderStatus" }))?;
    let priority = run(session, "uml.enumeration.add", json!({ "package": package, "name": "Priority" }))?;
    let order = run(session, "uml.class.add", json!({ "package": package, "name": "Order" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "number", "type": "Integer" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "status", "type": status }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "priority", "type": priority, "multiplicity": "0..1" }))?;
    run(session, "uml.operation.add", json!({ "class": order, "name": "advance", "parameters": [{ "name": "to", "type": status }] }))?;
    let (w, _) = archforge_uml::CLASS_SIZE;
    let cards = [
        (&order, 80, 140, uml_ui::members_height(3, 1)),
        (&status, 560, 140, uml_ui::literals_height(4)),
        (&priority, 560, 400, uml_ui::literals_height(0)),
    ];
    for (element, x, y, height) in cards {
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": w + 40.0, "height": height }))?;
    }
    let (Some(package), Some(diagram), Some(status)) =
        (archforge_mof::Uuid::parse(&package), archforge_mof::Uuid::parse(&diagram), archforge_mof::Uuid::parse(&status))
    else {
        return Err("the sample's ids".into());
    };
    testing::cx(shell, |cx| uml_ui::put_literals(cx, status, &["Placed", "Paid", "Shipped", "Cancelled"]))?;
    shell.explorer.expanded.extend([package, status]);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    testing::run(shell, "view.select", json!({ "ids": [status.to_string()] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    Ok(())
}

fn sample_data_types(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Payments" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Payments" }))?;
    let money = run(session, "uml.data-type.add", json!({ "package": package, "name": "Money" }))?;
    run(session, "uml.attribute.add", json!({ "class": money, "name": "amount", "type": "Real" }))?;
    run(session, "uml.attribute.add", json!({ "class": money, "name": "currency", "type": "String" }))?;
    run(
        session,
        "uml.operation.add",
        json!({ "class": money, "name": "add", "parameters": [{ "name": "other", "type": money }], "returns": money }),
    )?;
    let price = run(session, "uml.data-type.add", json!({ "package": package, "name": "Price" }))?;
    run(session, "uml.attribute.add", json!({ "class": price, "name": "taxRate", "type": "Real" }))?;
    run(session, "uml.generalization.add", json!({ "specific": price, "general": money }))?;
    let order = run(session, "uml.class.add", json!({ "package": package, "name": "Order" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "number", "type": "Integer" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "total", "type": money }))?;
    run(session, "uml.operation.add", json!({ "class": order, "name": "refund", "parameters": [{ "name": "amount", "type": money }] }))?;
    let (w, _) = archforge_uml::CLASS_SIZE;
    let cards = [
        (&order, 80, 140, uml_ui::members_height(2, 1)),
        (&money, 560, 140, uml_ui::members_height(2, 1)),
        (&price, 560, 400, uml_ui::members_height(1, 0)),
    ];
    for (element, x, y, height) in cards {
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": w + 40.0, "height": height }))?;
    }
    run(session, "diagram.connect-all", json!({ "diagram": diagram }))?;
    run(session, "view.select", json!({ "ids": [] }))?;
    session.mark_saved().map_err(|e| e.to_string())?;
    let (Some(package), Some(diagram), Some(money)) =
        (archforge_mof::Uuid::parse(&package), archforge_mof::Uuid::parse(&diagram), archforge_mof::Uuid::parse(&money))
    else {
        return Err("the sample's ids".into());
    };
    shell.explorer.expanded.extend([package, money]);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    testing::run(shell, "view.select", json!({ "ids": [money.to_string()] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    Ok(())
}

fn sample_primitive_types(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Catalog" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Catalog" }))?;
    let sku = run(session, "uml.primitive-type.add", json!({ "package": package, "name": "Sku" }))?;
    let gtin = run(session, "uml.primitive-type.add", json!({ "package": package, "name": "Gtin" }))?;
    run(session, "uml.generalization.add", json!({ "specific": gtin, "general": sku }))?;
    let product = run(session, "uml.class.add", json!({ "package": package, "name": "Product" }))?;
    run(session, "uml.attribute.add", json!({ "class": product, "name": "sku", "type": sku }))?;
    run(session, "uml.attribute.add", json!({ "class": product, "name": "gtin", "type": gtin }))?;
    run(session, "uml.attribute.add", json!({ "class": product, "name": "price", "type": "Real" }))?;
    run(
        session,
        "uml.operation.add",
        json!({ "class": product, "name": "find", "parameters": [{ "name": "code", "type": sku }], "returns": product }),
    )?;
    let (w, _) = archforge_uml::CLASS_SIZE;
    let (_, h) = archforge_uml::PRIMITIVE_TYPE_SIZE;
    let cards = [(&product, 80, 140, uml_ui::members_height(3, 1)), (&sku, 560, 140, h), (&gtin, 560, 340, h)];
    for (element, x, y, height) in cards {
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": w + 40.0, "height": height }))?;
    }
    run(session, "diagram.connect-all", json!({ "diagram": diagram }))?;
    run(session, "element.describe", json!({ "element": sku, "text": "The shop's own product code." }))?;
    run(session, "view.select", json!({ "ids": [] }))?;
    session.mark_saved().map_err(|e| e.to_string())?;
    let (Some(package), Some(diagram), Some(sku)) =
        (archforge_mof::Uuid::parse(&package), archforge_mof::Uuid::parse(&diagram), archforge_mof::Uuid::parse(&sku))
    else {
        return Err("the sample's ids".into());
    };
    shell.explorer.expanded.insert(package);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    testing::run(shell, "view.select", json!({ "ids": [sku.to_string()] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    Ok(())
}

fn literal_draft(shell: &mut Shell) -> Result<(), String> {
    let (status, bounds) = {
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let e = store
            .alive()
            .find(|o| store.class_of(*o).ok() == Some(archforge_uml::ENUMERATION) && archforge_core::name_of(store, *o) == "OrderStatus")
            .ok_or("the sample has no OrderStatus")?;
        let n = archforge_diagram::views_of(store, e).2.into_iter().next().ok_or("OrderStatus is on no diagram")?;
        (store.uuid(e).map_err(|e| e.to_string())?, archforge_diagram::grid::bounds_of(store, n))
    };
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 1.25;
    shell.canvas.pan = egui::vec2(160.0 - bounds.x as f32 * 1.25, 120.0 - bounds.y as f32 * 1.25);
    if !testing::cx(shell, |cx| uml_inline::open(cx, status, uml_panel::MemberKind::Literal, None)) {
        return Err("OrderStatus's card cannot hold a row".into());
    }
    if let Some(inline) = uml_mut(testing::notation_states(shell)).and_then(|uml| uml.inline.as_mut()) {
        inline.edit.name = "Returned".into();
    }
    Ok(())
}

fn sample_realizations(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Payments" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Payments" }))?;
    let payable = run(session, "uml.interface.add", json!({ "package": package, "name": "Payable" }))?;
    run(
        session,
        "uml.operation.add",
        json!({ "class": payable, "name": "pay", "parameters": [{ "name": "amount", "type": "Real" }], "returns": "Boolean" }),
    )?;
    run(session, "uml.operation.add", json!({ "class": payable, "name": "refund", "returns": "Boolean" }))?;
    let order = run(session, "uml.class.add", json!({ "package": package, "name": "Order" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "id", "type": "Integer" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "placedAt", "type": "String" }))?;
    run(session, "uml.operation.add", json!({ "class": order, "name": "total", "returns": "Real" }))?;
    let invoice = run(session, "uml.class.add", json!({ "package": package, "name": "Invoice" }))?;
    run(session, "uml.attribute.add", json!({ "class": invoice, "name": "number", "type": "Integer" }))?;
    run(session, "uml.attribute.add", json!({ "class": invoice, "name": "total", "type": "Real" }))?;
    let realized = run(session, "uml.realization.add", json!({ "class": order, "interface": payable }))?;
    run(session, "uml.realization.add", json!({ "class": invoice, "interface": payable }))?;
    let (w, _) = archforge_uml::CLASS_SIZE;
    let top = uml_ui::members_height(2, 2);
    for (element, x, y, height) in [(&order, 80, 140, top), (&payable, 560, 140, top), (&invoice, 560, 460, uml_ui::members_height(2, 0))] {
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": w + 40.0, "height": height }))?;
    }
    run(session, "diagram.connect-all", json!({ "diagram": diagram }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (Some(package), Some(diagram)) = (archforge_mof::Uuid::parse(&package), archforge_mof::Uuid::parse(&diagram)) else {
        return Err("the sample's ids".into());
    };
    shell.explorer.expanded.insert(package);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    testing::run(shell, "view.select", json!({ "ids": [realized] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    Ok(())
}

fn sample_association_class(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Reviews" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Reviews" }))?;
    let customer = run(session, "uml.class.add", json!({ "package": package, "name": "Customer" }))?;
    run(session, "uml.attribute.add", json!({ "class": customer, "name": "name", "type": "String" }))?;
    let product = run(session, "uml.class.add", json!({ "package": package, "name": "Product" }))?;
    run(session, "uml.attribute.add", json!({ "class": product, "name": "sku", "type": "String" }))?;
    let review = run(session, "uml.association-class.add", json!({ "from": customer, "to": product, "name": "Review" }))?;
    run(session, "uml.attribute.add", json!({ "class": review, "name": "stars", "type": "Integer" }))?;
    run(session, "uml.attribute.add", json!({ "class": review, "name": "text", "type": "String" }))?;
    run(session, "uml.operation.add", json!({ "class": review, "name": "publish" }))?;
    run(session, "uml.association.set-end", json!({ "association": review, "end": 0, "multiplicity": "*", "navigable": false }))?;
    run(session, "uml.association.set-end", json!({ "association": review, "end": 1, "multiplicity": "*", "navigable": false }))?;
    let (w, _) = archforge_uml::CLASS_SIZE;
    let low = uml_ui::members_height(1, 0);
    for (element, x, y, height) in [(&customer, 80, 420, low), (&product, 640, 420, low), (&review, 360, 120, uml_ui::members_height(2, 1))] {
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": w, "height": height }))?;
    }
    run(session, "diagram.connect-all", json!({ "diagram": diagram }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (Some(package), Some(diagram)) = (archforge_mof::Uuid::parse(&package), archforge_mof::Uuid::parse(&diagram)) else {
        return Err("the sample's ids".into());
    };
    shell.explorer.expanded.insert(package);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    testing::run(shell, "view.select", json!({ "ids": [review] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    Ok(())
}

fn sample_modifiers(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let package = run(session, "uml.package.add", json!({ "name": "Orders" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Orders" }))?;
    let money = run(session, "uml.data-type.add", json!({ "package": package, "name": "Money" }))?;
    let status = run(session, "uml.enumeration.add", json!({ "package": package, "name": "OrderStatus" }))?;
    for l in ["Placed", "Paid", "Shipped"] {
        run(session, "uml.literal.add", json!({ "enumeration": status, "name": l }))?;
    }
    let line = run(session, "uml.class.add", json!({ "package": package, "name": "OrderLine" }))?;
    run(session, "uml.attribute.add", json!({ "class": line, "name": "quantity", "type": "Integer", "default": "1" }))?;
    let order = run(session, "uml.class.add", json!({ "package": package, "name": "Order" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "id", "type": "Integer", "read_only": true }))?;
    let total = run(session, "uml.attribute.add", json!({ "class": order, "name": "total", "type": money, "default": "0", "derived": true }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "status", "type": status, "default": "Placed" }))?;
    run(session, "uml.attribute.add", json!({ "class": order, "name": "lines", "type": line, "multiplicity": "1..*", "ordered": true }))?;
    run(session, "uml.operation.add", json!({ "class": order, "name": "create", "returns": order, "static": true }))?;
    run(session, "uml.operation.add", json!({ "class": order, "name": "place" }))?;
    let holds = run(session, "uml.association.add", json!({ "from": order, "to": line, "kind": "directed" }))?;
    run(
        session,
        "uml.association.set-end",
        json!({ "association": holds, "end": 1, "role": "items", "multiplicity": "0..*", "derived": true, "default": "none", "ordered": true }),
    )?;
    let (w, _) = archforge_uml::CLASS_SIZE;
    let order_height = uml_ui::members_height(4, 2);
    let line_height = uml_ui::members_height(1, 0);
    let line_y = (120.0 + (order_height - line_height) / 2.0).round();
    for (element, x, y, width, height) in [
        (&order, 80.0, 120.0, w + 80.0, order_height),
        (&line, 700.0, line_y, w, line_height),
        (&money, 80.0, 470.0, w, uml_ui::members_height(0, 0)),
        (&status, 420.0, 470.0, w, uml_ui::members_height(3, 0)),
    ] {
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": width, "height": height }))?;
    }
    run(session, "diagram.connect-all", json!({ "diagram": diagram }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let (Some(package), Some(diagram), Some(order), Some(total)) = (
        archforge_mof::Uuid::parse(&package),
        archforge_mof::Uuid::parse(&diagram),
        archforge_mof::Uuid::parse(&order),
        archforge_mof::Uuid::parse(&total),
    ) else {
        return Err("the sample's ids".into());
    };
    shell.explorer.expanded.insert(package);
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    testing::run(shell, "view.select", json!({ "ids": [order.to_string()] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    testing::cx(shell, |cx| uml_panel::open(cx, order, uml_panel::MemberKind::Attribute, Some(total)));
    Ok(())
}

fn guide_step(screen: Screen) -> Option<u8> {
    Some(match screen {
        Screen::GuideClasses => 1,
        Screen::GuideRelateKinds => 2,
        Screen::GuideAssociation => 3,
        Screen::GuideClassifierKinds => 4,
        Screen::GuideLiterals => 5,
        Screen::GuideDataType => 6,
        Screen::GuidePrimitiveType => 7,
        Screen::GuideRealization => 8,
        Screen::GuideAssociationClass => 9,
        Screen::GuideModifiers => 10,
        Screen::GuideConstraints => 11,
        Screen::GuideResult => 12,
        _ => return None,
    })
}

fn sample_guide(shell: &mut Shell, step: u8) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let root = run(session, "uml.model.root", json!({}))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root, "name": "Commerce" }))?;
    let customer = run(session, "uml.class.add", json!({ "package": root, "name": "Customer" }))?;
    run(session, "uml.attribute.add", json!({ "class": customer, "name": "name", "type": "String" }))?;
    let order = run(session, "uml.class.add", json!({ "package": root, "name": "Order" }))?;
    let mut selected = None;
    let mut cards: Vec<(String, f64, f64, f64, f64)> = Vec::new();
    let (w, _) = archforge_uml::CLASS_SIZE;
    let mut order_rows = (0, 0);
    let mut customer_rows = 1;
    let mut status = String::new();
    let mut status_literals = 0;
    let mut places = String::new();
    let mut about = vec![customer.clone()];
    if step >= 2 {
        run(session, "uml.attribute.add", json!({ "class": order, "name": "number", "type": "Integer", "read_only": step >= 10 }))?;
        run(session, "uml.operation.add", json!({ "class": order, "name": "pay", "returns": "Boolean" }))?;
        order_rows = (1, 1);
    }
    if step >= 3 {
        places = run(session, "uml.association.add", json!({ "from": customer, "to": order, "name": "places" }))?;
        run(session, "uml.association.set-end", json!({ "association": places, "end": 0, "multiplicity": "1" }))?;
        run(
            session,
            "uml.association.set-end",
            json!({ "association": places, "end": 1, "role": "orders", "multiplicity": "*", "navigable": true }),
        )?;
        if step == 3 {
            selected = Some(places.clone());
        }
    }
    if step >= 5 {
        status = run(session, "uml.enumeration.add", json!({ "package": root, "name": "OrderStatus" }))?;
        let literals: &[&str] = if step == 5 { &["Placed", "Paid", "Shipped"] } else { &["Placed", "Paid", "Shipped", "Cancelled"] };
        for l in literals {
            run(session, "uml.literal.add", json!({ "enumeration": status, "name": l }))?;
        }
        status_literals = literals.len();
    }
    if step >= 6 {
        let default = if step >= 10 { json!("Placed") } else { serde_json::Value::Null };
        let mut params = json!({ "class": order, "name": "status", "type": status });
        if !default.is_null()
            && let Some(p) = params.as_object_mut()
        {
            p.insert("default".into(), default);
        }
        run(session, "uml.attribute.add", params)?;
        let money = run(session, "uml.data-type.add", json!({ "package": root, "name": "Money" }))?;
        run(session, "uml.attribute.add", json!({ "class": money, "name": "amount", "type": "Real" }))?;
        run(session, "uml.attribute.add", json!({ "class": money, "name": "currency", "type": "String" }))?;
        run(session, "uml.attribute.add", json!({ "class": order, "name": "total", "type": money }))?;
        order_rows = (3, 1);
        cards.push((money.clone(), 720.0, 500.0, w, uml_ui::members_height(2, 0)));
        if step == 6 {
            selected = Some(money.clone());
            about = vec![money.clone()];
        }
    }
    if step >= 7 {
        let email = run(session, "uml.primitive-type.add", json!({ "package": root, "name": "Email" }))?;
        run(session, "uml.attribute.add", json!({ "class": customer, "name": "email", "type": email }))?;
        customer_rows = 2;
        cards.push((email.clone(), 0.0, 500.0, w, archforge_uml::PRIMITIVE_TYPE_SIZE.1));
        if step == 7 {
            selected = Some(email.clone());
            about = vec![customer.clone(), email];
        }
    }
    if step >= 8 {
        let payable = run(session, "uml.interface.add", json!({ "package": root, "name": "Payable" }))?;
        run(session, "uml.operation.add", json!({ "class": payable, "name": "pay", "returns": "Boolean" }))?;
        let realized = run(session, "uml.realization.add", json!({ "class": order, "interface": payable }))?;
        cards.push((payable.clone(), 510.0, -20.0, w, uml_ui::members_height(0, 1)));
        if step == 8 {
            selected = Some(realized);
            about = vec![payable];
        }
    }
    if step >= 9 {
        let product = run(session, "uml.class.add", json!({ "package": root, "name": "Product" }))?;
        run(session, "uml.attribute.add", json!({ "class": product, "name": "name", "type": "String" }))?;
        let line = run(session, "uml.association-class.add", json!({ "from": order, "to": product, "name": "OrderLine" }))?;
        run(session, "uml.attribute.add", json!({ "class": line, "name": "quantity", "type": "Integer" }))?;
        for end in [0, 1] {
            run(session, "uml.association.set-end", json!({ "association": line, "end": end, "multiplicity": "*" }))?;
        }
        let (order_height, product_height) = (uml_ui::members_height(3, 1), uml_ui::members_height(1, 0));
        cards.push((product.clone(), 1040.0, (220.0 + (order_height - product_height) / 2.0).round(), w, product_height));
        cards.push((line.clone(), 790.0, -20.0, w, uml_ui::members_height(1, 0)));
        if step == 9 {
            selected = Some(line.clone());
            about = vec![product, line];
        }
    }
    if step >= 5 {
        let slots = if step == 5 { status_literals + 1 } else { status_literals };
        cards.push((status.clone(), 420.0, 500.0, w, uml_ui::literals_height(slots)));
        if step == 5 {
            selected = Some(status.clone());
            about = vec![status.clone()];
        }
    }
    let order_height = uml_ui::members_height(order_rows.0.max(1), order_rows.1);
    let customer_height = uml_ui::members_height(customer_rows, 0);
    cards.push((customer.clone(), 0.0, (220.0 + (order_height - customer_height) / 2.0).round(), w, customer_height));
    cards.push((order.clone(), 480.0, 220.0, w + 60.0, order_height));
    for (element, x, y, width, height) in &cards {
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": width, "height": height }))?;
    }
    run(session, "diagram.connect-all", json!({ "diagram": diagram }))?;
    if let Some(p) = archforge_mof::Uuid::parse(&places) {
        let store = session.doc();
        let edge = store.by_uuid(p).and_then(|l| archforge_diagram::views_of(store, l).1.first().copied()).and_then(|e| store.uuid(e).ok());
        if let Some(edge) = edge {
            run(session, "diagram.label", json!({ "edge": edge.to_string(), "kind": "name", "at": "middle" }))?;
        }
    }
    let mut paid = String::new();
    if step >= 11 {
        let positive =
            run(session, "uml.constraint.add", json!({ "context": order, "name": "positiveNumber", "expression": "number > 0", "language": "OCL" }))?;
        run(session, "uml.constraint.show", json!({ "diagram": diagram, "constraint": positive, "as": "braces" }))?;
        paid = run(
            session,
            "uml.constraint.add",
            json!({
                "context": order,
                "name": "paidInFull",
                "expression": "status = OrderStatus::Paid\n  implies total.amount > 0",
                "language": "OCL",
                "constrained": [order, status],
            }),
        )?;
        run(session, "uml.constraint.show", json!({ "diagram": diagram, "constraint": paid, "as": "note", "x": 1000, "y": 480 }))?;
    }
    if matches!(step, 1 | 10 | 11) {
        selected = Some(order.clone());
    }
    if step == 10 {
        about.clear();
    }
    if step == 11 {
        about = vec![status.clone(), paid.clone()];
    }
    run(session, "view.select", json!({ "ids": [] }))?;
    let id = |s: &str| archforge_mof::Uuid::parse(s).ok_or_else(|| "the sample's ids".to_string());
    let (root, diagram, order) = (id(&root)?, id(&diagram)?, id(&order)?);
    let mut view = vec![order];
    for e in &about {
        view.push(id(e)?);
    }
    shell.explorer.expanded.insert(root);
    archforge_ui_egui::canvas::open(shell, diagram);
    testing::run(shell, "view.select", json!({ "ids": selected.into_iter().collect::<Vec<_>>() }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    let zoom = match step {
        1..=4 | 7 => 0.8,
        5 => 0.9,
        6 | 8 | 9 | 11 => 0.8,
        _ => 1.1,
    };
    match step {
        1 => {
            if !testing::cx(shell, |cx| uml_inline::open(cx, order, uml_panel::MemberKind::Attribute, None)) {
                return Err("Order's card cannot hold a row".into());
            }
            if let Some(inline) = uml_mut(testing::notation_states(shell)).and_then(|uml| uml.inline.as_mut()) {
                inline.edit.name = "number".into();
                inline.ty = "Integer".into();
            }
        }
        2 => {
            shell.canvas.tool = archforge_ui_egui::canvas::Tool::Connect("relationship");
            if let Some(uml) = uml_mut(testing::notation_states(shell)) {
                uml.relation = uml_relate::Relate::Association;
            }
            shell.canvas.popover = Some("relationship-kinds");
        }
        4 => {
            shell.canvas.tool = archforge_ui_egui::canvas::Tool::Place(uml_classifier::TOOL);
            if let Some(uml) = uml_mut(testing::notation_states(shell)) {
                uml.classifier = uml_classifier::Classifier::Class;
            }
            shell.canvas.popover = Some(uml_classifier::KINDS);
            shell.canvas.menu_focus = Some(2);
        }
        5 => {
            let status = id(&status)?;
            if !testing::cx(shell, |cx| uml_inline::open(cx, status, uml_panel::MemberKind::Literal, None)) {
                return Err("OrderStatus's card cannot hold a row".into());
            }
            if let Some(inline) = uml_mut(testing::notation_states(shell)).and_then(|uml| uml.inline.as_mut()) {
                inline.edit.name = "Cancelled".into();
            }
        }
        10 => {
            let status_attribute = {
                let store = shell.session.as_ref().ok_or("no project is open")?.doc();
                let o = store.by_uuid(order).ok_or("Order is gone")?;
                archforge_uml::members::attributes(store, o)
                    .into_iter()
                    .find(|a| archforge_core::name_of(store, *a) == "status")
                    .and_then(|a| store.uuid(a).ok())
                    .ok_or("Order has no status")?
            };
            testing::cx(shell, |cx| uml_panel::open(cx, order, uml_panel::MemberKind::Attribute, Some(status_attribute)));
        }
        11 => {
            let paid = id(&paid)?;
            testing::cx(shell, |cx| uml_constraints::open(cx, order, Some(paid)));
        }
        12 => shell.state.panel_collapsed = true,
        _ => {}
    }
    if step == 12 {
        shell.canvas.fit_pending = true;
    } else {
        guide_view(shell, &view, zoom)?;
    }
    Ok(())
}

fn sample_guide_more(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use archforge_mof::Uuid;
    use serde_json::{Value, json};
    sample_guide(shell, 12)?;
    shell.state.panel_collapsed = false;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    let run = |shell: &mut Shell, command: &str, params: Value| testing::run(shell, command, params).map_err(|e| format!("{command}: {e}"));
    let id = |v: &Value| v.get("id").and_then(Value::as_str).and_then(Uuid::parse).ok_or_else(|| "a command gave no id".to_string());
    let find = |shell: &Shell, class: Option<archforge_mof::ClassId>, name: &str| -> Result<Uuid, String> {
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let o = store
            .alive()
            .filter(|o| store.class_of(*o).is_ok_and(|c| class.map_or(archforge_uml::is_classifier(c), |k| k == c)))
            .find(|o| archforge_core::name_of(store, *o) == name)
            .ok_or_else(|| format!("the guide has no {name}"))?;
        store.uuid(o).map_err(|e| e.to_string())
    };
    let node = |shell: &Shell, element: Uuid| -> Result<Uuid, String> {
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let d = shell.canvas.active.and_then(|d| store.by_uuid(d)).ok_or("no diagram is open")?;
        let o = store.by_uuid(element).ok_or("an element of the guide is gone")?;
        let n = archforge_diagram::views_of(store, o)
            .2
            .into_iter()
            .find(|n| archforge_diagram::diagram_of(store, *n) == Some(d))
            .ok_or("an element of the guide is not on the open diagram")?;
        store.uuid(n).map_err(|e| e.to_string())
    };
    let root = id(&run(shell, "uml.model.root", json!({}))?)?;
    let (order, customer) = (find(shell, None, "Order")?, find(shell, None, "Customer")?);
    let w = archforge_uml::CLASS_SIZE.0;
    let new_diagram = |shell: &mut Shell, name: &str| -> Result<Uuid, String> {
        let d = id(&run(shell, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": name }))?)?;
        archforge_ui_egui::canvas::open(shell, d);
        Ok(d)
    };
    let place = |shell: &mut Shell, d: Uuid, element: Uuid, x: f64, y: f64, width: f64, height: f64| {
        run(
            shell,
            "diagram.place",
            json!({ "diagram": d.to_string(), "element": element.to_string(), "x": x, "y": y, "width": width, "height": height }),
        )
        .and_then(|v| id(&v))
    };
    let select = |shell: &mut Shell, ids: &[Uuid]| run(shell, "view.select", json!({ "ids": ids.iter().map(Uuid::to_string).collect::<Vec<_>>() }));
    let braces_under_order = |shell: &mut Shell| -> Result<(), String> {
        let n = node(shell, order)?;
        let (d, rule) = (shell.canvas.active.ok_or("no diagram is open")?, find(shell, Some(archforge_uml::CONSTRAINT), "positiveNumber")?);
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let at = archforge_diagram::grid::bounds_of(store, store.by_uuid(n).ok_or("Order's card")?);
        run(
            shell,
            "uml.constraint.show",
            json!({ "diagram": d.to_string(), "constraint": rule.to_string(), "as": "braces", "x": at.x, "y": at.y + at.height + 4.0 }),
        )?;
        Ok(())
    };
    let grow_order = |shell: &mut Shell, rows: (usize, usize)| -> Result<(), String> {
        let n = node(shell, order)?;
        let height = uml_ui::members_height(rows.0, rows.1);
        run(shell, "diagram.resize", json!({ "node": n.to_string(), "width": w + 60.0, "height": height }))?;
        braces_under_order(shell)
    };
    match screen {
        Screen::GuideStatic => {
            let op = id(&run(
                shell,
                "uml.operation.add",
                json!({ "class": order.to_string(), "name": "nextNumber", "returns": "Integer", "static": true }),
            )?)?;
            grow_order(shell, (3, 2))?;
            select(shell, &[order])?;
            testing::cx(shell, |cx| uml_panel::open(cx, order, uml_panel::MemberKind::Operation, Some(op)));
            guide_view(shell, &[order], 1.0)?;
        }
        Screen::GuideQualifier => {
            let places = find(shell, Some(archforge_uml::ASSOCIATION), "places")?;
            let q =
                id(&run(shell, "uml.qualifier.add", json!({ "association": places.to_string(), "end": 0, "name": "number", "type": "Integer" }))?)?;
            run(shell, "uml.association.set-end", json!({ "association": places.to_string(), "end": 1, "multiplicity": "0..1" }))?;
            let n = node(shell, customer)?;
            run(shell, "diagram.move", json!({ "nodes": [n.to_string()], "dx": -100.0, "dy": 0.0 }))?;
            select(shell, &[places])?;
            testing::cx(shell, |cx| uml_qualifiers::open(cx, places, 0, Some(q)));
            guide_view(shell, &[customer, order], 0.75)?;
        }
        Screen::GuideNary => {
            let catalog = id(&run(shell, "uml.class.add", json!({ "package": root.to_string(), "name": "Catalog" }))?)?;
            sample_nary(shell, Screen::WorkspaceNary)?;
            let product = find(shell, None, "Product")?;
            guide_view(shell, &[customer, product, catalog], 0.85)?;
        }
        Screen::GuideGeneralizationSet | Screen::GuideFinalLeaf => {
            let d = new_diagram(shell, "Payments")?;
            let money = find(shell, None, "Money")?;
            let payment = id(&run(shell, "uml.class.add", json!({ "package": root.to_string(), "name": "Payment" }))?)?;
            let amount = id(&run(shell, "uml.attribute.add", json!({ "class": payment.to_string(), "name": "amount", "type": money.to_string() }))?)?;
            place(shell, d, payment, 280.0, 0.0, w, uml_ui::members_height(1, 0))?;
            let mut generalizations = Vec::new();
            let mut card = None;
            let mut cards = vec![payment];
            for (name, x) in [("CardPayment", 0.0), ("BankTransfer", 280.0), ("WalletPayment", 560.0)] {
                let c = id(&run(shell, "uml.class.add", json!({ "package": root.to_string(), "name": name }))?)?;
                place(shell, d, c, x, 340.0, w, uml_ui::members_height(0, 0))?;
                cards.push(c);
                let g = run(shell, "uml.generalization.add", json!({ "specific": c.to_string(), "general": payment.to_string() }))?;
                generalizations.push(id(&g)?.to_string());
                card.get_or_insert(c);
            }
            run(shell, "diagram.connect-all", json!({ "diagram": d.to_string() }))?;
            let set = id(&run(
                shell,
                "uml.generalization-set.add",
                json!({ "generalizations": generalizations, "name": "method", "complete": true, "disjoint": true }),
            )?)?;
            if screen == Screen::GuideGeneralizationSet {
                select(shell, &[set])?;
            } else {
                let card = card.ok_or("the guide has no CardPayment")?;
                run(shell, "uml.classifier.set", json!({ "classifier": card.to_string(), "final": true }))?;
                run(shell, "uml.attribute.set", json!({ "attribute": amount.to_string(), "leaf": true }))?;
                select(shell, &[payment])?;
                testing::cx(shell, |cx| uml_panel::open(cx, payment, uml_panel::MemberKind::Attribute, Some(amount)));
            }
            guide_view(shell, &cards, 0.85)?;
        }
        Screen::GuideNested => {
            let status = find(shell, None, "OrderStatus")?;
            run(shell, "uml.classifier.set-owner", json!({ "classifier": status.to_string(), "owner": order.to_string() }))?;
            select(shell, &[status])?;
            shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
            shell.explorer.expanded.insert(order);
            guide_view(shell, &[status, order], 0.9)?;
        }
        Screen::GuideTemplate | Screen::GuideTemplateBinding => {
            let d = new_diagram(shell, "Storage")?;
            let repo = id(&run(shell, "uml.class.add", json!({ "package": root.to_string(), "name": "Repository" }))?)?;
            let t = run(shell, "uml.template-parameter.add", json!({ "classifier": repo.to_string(), "name": "T" }))?;
            let key = run(
                shell,
                "uml.template-parameter.add",
                json!({ "classifier": repo.to_string(), "name": "Key", "kind": "data-type", "default": "Integer" }),
            )?;
            let element = |v: &Value| v.get("element").and_then(Value::as_str).unwrap_or_default().to_string();
            let (te, ke) = (element(&t), element(&key));
            run(shell, "uml.attribute.add", json!({ "class": repo.to_string(), "name": "items", "type": te, "multiplicity": "*" }))?;
            run(
                shell,
                "uml.operation.add",
                json!({ "class": repo.to_string(), "name": "find", "parameters": [{ "name": "key", "type": ke }], "returns": te }),
            )?;
            let repo_node = place(shell, d, repo, 380.0, 40.0, 300.0, uml_ui::members_height(1, 1))?;
            if screen == Screen::GuideTemplate {
                select(shell, &[repo])?;
                let key = id(&key)?;
                testing::cx(shell, |cx| uml_templates::open(cx, repo, Some(key)));
                guide_view(shell, &[repo], 1.0)?;
            } else {
                let bound = id(&run(shell, "uml.class.add", json!({ "package": root.to_string(), "name": "OrderRepository" }))?)?;
                let bound_node = place(shell, d, bound, 410.0, 340.0, w, uml_ui::members_height(0, 0))?;
                let binding = id(&run(
                    shell,
                    "uml.template-binding.add",
                    json!({ "bound": bound.to_string(), "template": repo.to_string(), "arguments": { "T": order.to_string() } }),
                )?)?;
                let edge = id(&run(
                    shell,
                    "diagram.connect",
                    json!({ "diagram": d.to_string(), "element": binding.to_string(), "source": bound_node.to_string(), "target": repo_node.to_string() }),
                )?)?;
                run(shell, "diagram.label", json!({ "edge": edge.to_string(), "kind": "name", "at": "middle" }))?;
                select(shell, &[binding])?;
                guide_view(shell, &[repo, bound], 0.9)?;
            }
        }
        Screen::GuideProfile | Screen::GuideStereotype => {
            let profile = id(&run(shell, "uml.profile.add", json!({ "name": "Persistence" }))?)?;
            let entity = id(&run(shell, "uml.stereotype.add", json!({ "profile": profile.to_string(), "name": "Entity", "extends": ["Class"] }))?)?;
            run(shell, "uml.attribute.add", json!({ "class": entity.to_string(), "name": "table", "type": "String" }))?;
            shell.state.show_explorer(archforge_ui_egui::state::Explorer::Models);
            if screen == Screen::GuideProfile {
                testing::cx(shell, |cx| uml_profiles::open_profile_diagram(cx, profile))?;
                select(shell, &[entity])?;
                shell.explorer.expanded.insert(profile);
                shell.canvas.fit_pending = false;
                shell.canvas.zoom = 1.0;
                shell.canvas.pan = egui::vec2(80.0, 80.0);
            } else {
                run(shell, "uml.profile.apply", json!({ "package": root.to_string(), "profile": profile.to_string() }))?;
                run(shell, "uml.stereotype.apply", json!({ "element": order.to_string(), "stereotype": entity.to_string() }))?;
                run(
                    shell,
                    "uml.stereotype.set-value",
                    json!({ "element": order.to_string(), "stereotype": entity.to_string(), "property": "table", "values": ["orders"] }),
                )?;
                let d = shell.canvas.active.ok_or("no diagram is open")?;
                testing::cx(shell, |cx| uml_stereotypes::show_values(cx, d, true))?;
                braces_under_order(shell)?;
                select(shell, &[order])?;
                guide_view(shell, &[order], 1.0)?;
            }
        }
        _ => return Err("not a screen of the guide's further sections".into()),
    }
    Ok(())
}

fn guide_view(shell: &mut Shell, elements: &[archforge_mof::Uuid], zoom: f32) -> Result<(), String> {
    let store = shell.session.as_ref().ok_or("no project is open")?.doc();
    let mut bounds: Option<egui::Rect> = None;
    for e in elements {
        let o = store.by_uuid(*e).ok_or("an element of the guide is gone")?;
        let cards = archforge_diagram::views_of(store, o).2;
        let open = shell.canvas.active.and_then(|d| store.by_uuid(d));
        let on_open = cards.iter().copied().find(|n| open.is_some() && archforge_diagram::diagram_of(store, *n) == open);
        let n = on_open.or_else(|| cards.first().copied()).ok_or("an element of the guide is on no diagram")?;
        let b = archforge_diagram::grid::bounds_of(store, n);
        let r = egui::Rect::from_min_size(egui::pos2(b.x as f32, b.y as f32), egui::vec2(b.width as f32, b.height as f32));
        bounds = Some(bounds.map_or(r, |all| all.union(r)));
    }
    let b = bounds.ok_or("the guide's view has no cards")?;
    let middle = egui::vec2(350.0, 330.0);
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = zoom;
    shell.canvas.pan = middle - b.center().to_vec2() * zoom;
    Ok(())
}

fn sample_routing(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let store = session.doc();
    let by_name =
        |name: &str| store.alive().find(|o| archforge_core::name_of(store, *o) == name).and_then(|o| store.uuid(o).ok()).map(|u| u.to_string());
    let (Some(customer), Some(schema), Some(diagram)) = (by_name("Customer"), by_name("Shop schema"), shell.canvas.active.map(|d| d.to_string()))
    else {
        return Err("the sample diagram".into());
    };
    let customer_node = {
        let store = session.doc();
        let c = store.by_uuid(archforge_mof::Uuid::parse(&customer).ok_or("the customer's id")?).ok_or("the customer")?;
        archforge_diagram::views_of(store, c).2.first().and_then(|n| store.uuid(*n).ok()).map(|u| u.to_string()).ok_or("the customer's node")?
    };
    for (name, rel, x, y) in [("Invoice", "bills", 920, 120), ("Product", "favours", 920, 380)] {
        let table = run(session, "er.entity.add", json!({ "schema": schema, "name": name }))?;
        run(
            session,
            "er.attribute.add",
            json!({ "entity": table, "name": format!("{}_id", name.to_lowercase()), "type": "BIGINT", "primary_key": true }),
        )?;
        let r = run(session, "er.relationship.add", json!({ "from": customer, "to": table, "name": rel, "create_foreign_key": true }))?;
        let n = run(
            session,
            "diagram.place",
            json!({ "diagram": diagram, "element": table, "x": x, "y": y, "width": 240, "height": er_place::content_height(2) }),
        )?;
        run(session, "diagram.connect", json!({ "diagram": diagram, "element": r, "source": customer_node, "target": n }))?;
    }
    run(session, "view.select", json!({ "ids": [] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    shell.canvas.zoom = 0.75;
    shell.canvas.pan = egui::vec2(-40.0, 40.0);
    Ok(())
}

fn sample_generate(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let store = session.doc();
    let schema = store
        .alive()
        .find(|o| store.class_of(*o).ok() == Some(archforge_er::SCHEMA))
        .and_then(|s| store.uuid(s).ok())
        .ok_or("the sample has no schema")?
        .to_string();
    for params in [
        json!({ "name": "DDL conventions", "body": "Plain CREATE TABLE statements.", "triggers": ["export"] }),
        json!({ "subject": schema, "name": "DDL conventions", "body": "PostgreSQL; a named constraint per key.", "triggers": ["export"], "dialect": "PostgreSQL" }),
        json!({ "subject": schema, "name": "Audit columns", "body": "Every table gets created_at.", "triggers": ["export"] }),
    ] {
        session.execute("skill.add", &params).map_err(|e| format!("skill.add: {e:?}"))?;
    }
    session.execute("view.select", &json!({ "ids": [schema] })).map_err(|e| format!("view.select: {e:?}"))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    shell.open_generate();
    Ok(())
}

fn sample_diagram(shell: &mut Shell, filled: bool) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let schema = run(session, "er.schema.add", json!({ "name": "Shop schema" }))?;
    let diagram = run(session, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Shop schema" }))?;
    let mut select = diagram.clone();
    if filled {
        let customer = run(session, "er.entity.add", json!({ "schema": schema, "name": "Customer" }))?;
        run(session, "er.attribute.add", json!({ "entity": customer, "name": "customer_id", "type": "BIGINT", "primary_key": true }))?;
        run(session, "er.attribute.add", json!({ "entity": customer, "name": "region", "type": "TEXT", "primary_key": true }))?;
        run(session, "er.attribute.add", json!({ "entity": customer, "name": "email", "type": "VARCHAR", "length": 255, "unique": true }))?;
        run(session, "er.attribute.add", json!({ "entity": customer, "name": "name", "type": "VARCHAR", "length": 120 }))?;
        let order = run(session, "er.entity.add", json!({ "schema": schema, "name": "Order" }))?;
        run(session, "er.attribute.add", json!({ "entity": order, "name": "order_id", "type": "BIGINT", "primary_key": true }))?;
        run(session, "er.attribute.add", json!({ "entity": order, "name": "placed_at", "type": "TIMESTAMP" }))?;
        let places = run(
            session,
            "er.relationship.add",
            json!({ "from": customer, "to": order, "from_end": "exactly-one", "to_end": "zero-or-more", "name": "places", "create_foreign_key": true }),
        )?;
        let c = run(session, "diagram.place", json!({ "diagram": diagram, "element": customer, "x": 200, "y": 360, "width": 240, "height": 166 }))?;
        let o = run(session, "diagram.place", json!({ "diagram": diagram, "element": order, "x": 560, "y": 360, "width": 240, "height": 166 }))?;
        let edge = run(session, "diagram.connect", json!({ "diagram": diagram, "element": places, "source": c, "target": o }))?;
        run(session, "diagram.label", json!({ "edge": edge, "kind": "name", "at": "middle" }))?;
        select = customer;
    }
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    let id = archforge_mof::Uuid::parse(&diagram).ok_or_else(|| "the diagram's id does not parse".to_string())?;
    archforge_ui_egui::canvas::open(shell, id);
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    run(session, "view.select", json!({ "ids": [select] }))?;
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 1.0;
    shell.canvas.pan = egui::Vec2::ZERO;
    Ok(())
}

fn sample_subtypes(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let store = session.doc();
    let diagram = shell.canvas.active.and_then(|id| store.by_uuid(id)).ok_or_else(|| "the sample has no open diagram".to_string())?;
    let schema = archforge_ui_egui::diagrams::owner_of(store, diagram).ok_or_else(|| "the sample diagram has no schema".to_string())?;
    let (schema, diagram) = (store.uuid(schema).map_err(|e| e.to_string())?.to_string(), store.uuid(diagram).map_err(|e| e.to_string())?.to_string());
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let party = run(session, "er.entity.add", json!({ "schema": schema, "name": "Party" }))?;
    run(session, "er.attribute.add", json!({ "entity": party, "name": "party_id", "type": "BIGINT", "primary_key": true }))?;
    let kind = run(session, "er.attribute.add", json!({ "entity": party, "name": "party_type", "type": "TEXT" }))?;
    let person = run(session, "er.entity.add", json!({ "schema": schema, "name": "Person" }))?;
    let company = run(session, "er.entity.add", json!({ "schema": schema, "name": "Company" }))?;
    let g1 = run(session, "er.generalization.add", json!({ "supertype": party, "subtype": person }))?;
    let g2 = run(session, "er.generalization.add", json!({ "supertype": party, "subtype": company }))?;
    run(session, "er.attribute.add", json!({ "entity": person, "name": "birth_date", "type": "DATE" }))?;
    run(session, "er.attribute.add", json!({ "entity": company, "name": "vat_no", "type": "TEXT" }))?;
    run(
        session,
        "er.entity.set-subtyping",
        json!({ "entity": party, "complete": true, "disjoint": true, "discriminator": kind, "mapping": "table-per-type" }),
    )?;
    let n_party = run(session, "diagram.place", json!({ "diagram": diagram, "element": party, "x": 420, "y": 200, "width": 240, "height": 126 }))?;
    let n_person = run(session, "diagram.place", json!({ "diagram": diagram, "element": person, "x": 200, "y": 460, "width": 240, "height": 126 }))?;
    let n_company =
        run(session, "diagram.place", json!({ "diagram": diagram, "element": company, "x": 640, "y": 460, "width": 240, "height": 126 }))?;
    run(session, "diagram.connect", json!({ "diagram": diagram, "element": g1, "source": n_person, "target": n_party }))?;
    run(session, "diagram.connect", json!({ "diagram": diagram, "element": g2, "source": n_company, "target": n_party }))?;
    run(session, "view.select", json!({ "ids": [party] }))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    Ok(())
}

fn sample_new_entity(shell: &mut Shell) -> Result<(), String> {
    use serde_json::json;
    let session = shell.session.as_mut().ok_or_else(|| "the sample needs a session".to_string())?;
    let store = session.doc();
    let diagram = shell.canvas.active.and_then(|id| store.by_uuid(id)).ok_or_else(|| "the sample has no open diagram".to_string())?;
    let schema = archforge_ui_egui::diagrams::owner_of(store, diagram).ok_or_else(|| "the sample diagram has no schema".to_string())?;
    let (schema_id, diagram_id) = (store.uuid(schema).map_err(|e| e.to_string())?, store.uuid(diagram).map_err(|e| e.to_string())?);
    let out = session
        .batch("Add table", |b| {
            let e = b.execute("er.entity.add", &json!({ "schema": schema_id.to_string(), "name": "Entity" }))?;
            let entity = e.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
            b.execute(
                "diagram.place",
                &json!({ "diagram": diagram_id.to_string(), "element": entity, "x": 200, "y": 360, "width": er_place::ENTITY_WIDTH, "height": er_place::ENTITY_EMPTY_HEIGHT }),
            )?;
            Ok(())
        })
        .map_err(|e| format!("Add table: {e:?}"))?;
    let id_at = |i: usize| out.value.get(i).and_then(|v| v.get("id")).and_then(|v| v.as_str()).and_then(archforge_mof::Uuid::parse);
    let (Some(entity), Some(node)) = (id_at(0), id_at(1)) else { return Err("the sample's table has no id".to_string()) };
    session.execute("view.select", &json!({ "ids": [entity.to_string()] })).map_err(|e| format!("view.select: {e:?}"))?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    shell.canvas.tool = archforge_ui_egui::canvas::Tool::Place("entity");
    shell.canvas.rename = Some(archforge_ui_egui::editing::NodeRename::new(node, entity, "Entity".to_string()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUIDE: [Screen; 22] = [
        Screen::GuideClasses,
        Screen::GuideRelateKinds,
        Screen::GuideAssociation,
        Screen::GuideClassifierKinds,
        Screen::GuideLiterals,
        Screen::GuideDataType,
        Screen::GuidePrimitiveType,
        Screen::GuideRealization,
        Screen::GuideAssociationClass,
        Screen::GuideModifiers,
        Screen::GuideConstraints,
        Screen::GuideResult,
        Screen::GuideStatic,
        Screen::GuideQualifier,
        Screen::GuideNary,
        Screen::GuideGeneralizationSet,
        Screen::GuideFinalLeaf,
        Screen::GuideNested,
        Screen::GuideTemplate,
        Screen::GuideTemplateBinding,
        Screen::GuideProfile,
        Screen::GuideStereotype,
    ];

    #[test]
    fn every_guide_screen_builds_and_draws_in_both_appearances() {
        for screen in GUIDE {
            for theme in [ThemeKind::Light, ThemeKind::Dark] {
                let h = drawn(1440.0, 900.0, 1.0, theme, screen).unwrap_or_else(|e| panic!("{screen:?} in {theme:?}: {e}"));
                let shell = h.state();
                assert!(shell.session.is_some() && shell.canvas.active.is_some(), "{screen:?} in {theme:?} opens a diagram");
                assert_eq!(shell.canvas.notice, None, "{screen:?} in {theme:?} draws without a refusal");
            }
        }
    }

    #[test]
    fn every_screen_records_the_automation_ids_listed() {
        let mut listed: std::collections::BTreeMap<&str, Vec<(&str, &str)>> = std::collections::BTreeMap::new();
        for line in include_str!("offscreen/automation-ids.tsv").lines().filter(|l| !l.starts_with('#')) {
            let cells: Vec<&str> = line.split('\t').collect();
            let [screen, kind, id] = cells[..] else { panic!("a row is a screen, a kind and an id: {line:?}") };
            listed.entry(screen).or_default().push((kind, id));
        }
        let names: std::collections::BTreeSet<&str> = SCREENS.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.len(), SCREENS.len(), "every screen has a name of its own");
        assert_eq!(listed.keys().copied().collect::<std::collections::BTreeSet<_>>(), names, "the fixture lists every screen by its name");
        for (name, screen) in SCREENS.iter().copied() {
            assert_eq!(Screen::named(name), Some(screen), "{name} names {screen:?} alone");
            let want = &listed[name];
            for theme in [ThemeKind::Light, ThemeKind::Dark] {
                let h = drawn(1440.0, 900.0, 1.0, theme, screen).unwrap_or_else(|e| panic!("{name} in {theme:?}: {e}"));
                let recorded: Vec<(&str, &str)> = h.state().widgets().iter().map(|w| (w.kind, w.id.as_str())).collect();
                if recorded != *want {
                    let rows: Vec<String> = recorded.iter().map(|(kind, id)| format!("{name}\t{kind}\t{id}")).collect();
                    panic!("{name} in {theme:?} records other automation ids than the fixture lists; it records:\n{}", rows.join("\n"));
                }
                let unnamed = testing::unnamed(&h);
                assert!(unnamed.is_empty(), "{name} in {theme:?}: a screen reader finds these controls with no name: {unnamed:?}");
                for (_, id) in recorded {
                    assert_eq!(
                        archforge_ui_egui::widgets::egui_id(id),
                        egui::Id::unique(("automation", id)),
                        "{name} in {theme:?}: the toolkit id of {id}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_context_screen_marks_the_class_it_is_of() {
        use egui_kittest::kittest::{NodeT as _, Queryable as _};
        for theme in [ThemeKind::Light, ThemeKind::Dark] {
            let h = drawn(1440.0, 900.0, 1.0, theme, Screen::WorkspaceNewDiagramContext).unwrap();
            let field = h.get_by_label_contains("Context: Desk · Class");
            let marked = field.accesskit_node().active_descendant().and_then(|row| row.label());
            assert_eq!(marked.as_deref(), Some("Commerce platform › Services › Desk · Class"), "{theme:?}");
        }
    }

    #[test]
    fn the_context_removed_screen_asks_for_another() {
        for theme in [ThemeKind::Light, ThemeKind::Dark] {
            let h = drawn(1440.0, 900.0, 1.0, theme, Screen::WorkspaceNewDiagramContextRemoved).unwrap();
            let said = |id: &str| testing::said(&h, id).map(|said| said.0);
            assert_eq!(said("workspace.new-diagram.schema").as_deref(), Some("Context: Choose a context"), "{theme:?}");
            let gone = "Commerce platform › Services › Desk · Class was removed. Choose another context.";
            assert_eq!(said("workspace.new-diagram.notice").as_deref(), Some(gone), "{theme:?}");
        }
    }

    #[test]
    fn every_uml_screen_keeps_the_minimap_and_zoom_open_at_1440_by_900() {
        let mut checked = 0;
        let mut closed = Vec::new();
        for (name, screen) in SCREENS.iter().copied() {
            let h = drawn(1440.0, 900.0, 1.0, ThemeKind::Light, screen).unwrap_or_else(|e| panic!("{name}: {e}"));
            let shell = h.state();
            let kinds = testing::kinds(shell);
            let shows_uml = shell
                .session
                .as_ref()
                .zip(shell.canvas.active)
                .and_then(|(s, d)| archforge_shell_api::kinds::kind_of(kinds, s.doc(), s.doc().by_uuid(d)?))
                .is_some_and(|k| [archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM].contains(&k.kind()));
            let drawn = |id: &str| shell.widgets().iter().any(|w| w.id == id);
            if !shows_uml || !drawn("workspace.canvas") || !shell.canvas.minimap_open || shell.canvas.inspecting_effective() {
                continue;
            }
            checked += 1;
            closed.extend(
                ["workspace.minimap.fit", "workspace.zoom.in", "workspace.zoom.out"]
                    .into_iter()
                    .filter(|id| !drawn(id))
                    .map(|id| format!("{name}: {id}")),
            );
        }
        assert!(checked > 0, "a screen shows a UML diagram");
        assert!(closed.is_empty(), "screens without the minimap or its zoom: {closed:#?}");
    }

    #[test]
    fn every_result_drawn_has_an_automation_id_listed() {
        use archforge_shell_api::effective::{Drawing, Showing, Standing};
        const RESULT: &str = "workspace.canvas.effective.result.";
        let mut drew = 0;
        for (name, screen) in SCREENS.iter().copied().filter(|(name, _)| name.starts_with("workspace-effective")) {
            let h = drawn(1440.0, 900.0, 1.0, ThemeKind::Light, screen).unwrap_or_else(|e| panic!("{name}: {e}"));
            let shell = h.state();
            let showing = shell.canvas.active.and_then(|tab| shell.canvas.effective.get(&tab)).map(|v| &v.showing);
            let Some(Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(scene), .. }, .. }) = showing else { continue };
            drew += 1;
            let listed: std::collections::BTreeSet<&str> = include_str!("offscreen/automation-ids.tsv")
                .lines()
                .filter_map(|l| l.strip_prefix(name)?.strip_prefix('\t')?.split('\t').nth(1))
                .filter(|id| id.starts_with(RESULT))
                .collect();
            let recorded: Vec<&str> = shell.widgets().iter().map(|w| w.id.as_str()).filter(|id| id.starts_with(RESULT)).collect();
            assert_eq!(recorded.len(), scene.cards().len() + scene.lines().len(), "{name}: each card and line recorded, {recorded:?}");
            assert_eq!(recorded.iter().copied().collect::<std::collections::BTreeSet<_>>(), listed, "{name}: each listed, each its own");
            assert_eq!(listed.len(), recorded.len(), "{name}: no id recorded twice");
        }
        assert!(drew > 0, "a screen draws a result");
    }
}
