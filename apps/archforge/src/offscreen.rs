//! Offscreen rendering of the window, behind the app's `snapshot` feature (and in its tests): a
//! fresh shell with the screens parts the app registers, in the headless harness, drawn once
//! settled and rendered to RGBA.

mod drawn_links;
mod link_objects;
#[cfg(test)]
mod object_figures;
mod object_picker;
mod object_value;
mod slot_editor;
mod slot_paths;
mod structure_guide;
mod uml_samples;
mod versions;

use archforge_ui_egui::testing;
use archforge_ui_egui::theme::ThemeKind;
use archforge_ui_egui::{Folder, Services, Shell};
// ER's screens' modules, as their crate's `snapshot` lists them for the tool.
use archforge_er_ui::snapshot::er_state::er_mut;
use archforge_er_ui::snapshot::{er_indexes, er_keys, er_place, er_table};
// UML's screens' modules, as their crate's `snapshot` lists them for the tool.
use archforge_uml_ui::snapshot::uml_state::{menus, uml_mut};
use archforge_uml_ui::snapshot::{
    uml_bindings, uml_classifier, uml_constraints, uml_convert, uml_inline, uml_nary, uml_objects, uml_package_nav, uml_panel, uml_profiles,
    uml_qualifiers, uml_relate, uml_stereotypes, uml_templates, uml_ui,
};

/// Declares [`Screen`] and [`SCREENS`] from one list, so every screen has its name and its place
/// in the list.
macro_rules! screens {
    ($($(#[$doc:meta])* $name:literal => $screen:ident,)*) => {
        /// What a render shows.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Screen {
            $($(#[$doc])* $screen,)*
        }

        /// Every screen with the name the snapshot example's `--screen`, `cargo xtask screens` and
        /// the user manual's pictures take it by, in order.
        pub const SCREENS: &[(&str, Screen)] = &[$(($name, Screen::$screen),)*];
    };
}

// One row per screen, `"<name>" => <Screen>,`, under its doc comment: `cargo xtask screens` reads
// the names here and refuses a row in any other shape.
screens! {
    "home" => Home,
    /// Home with a pinned folder and four recent projects, shown as a gallery.
    "home-gallery" => HomeGallery,
    /// The same with its search open, nothing typed yet.
    "home-search" => HomeSearch,
    /// Home with the Settings dialog open, a name entered.
    "home-settings" => HomeSettings,
    /// Home with About Archforge open, its support destinations not set up yet.
    "home-about" => HomeAbout,
    /// Settings → AI Agents with both programs found and nothing set up yet (A2).
    "settings-ai-agents-empty" => SettingsAgentsEmpty,
    /// The same with Claude's program missing, its install steps shown, and Codex on an API key
    /// (A3), checked.
    "settings-ai-agents-missing" => SettingsAgentsMissing,
    /// The same ready: Claude's key saved, Codex signed in with ChatGPT, Chat allowed the model,
    /// checked (A4).
    "settings-ai-agents-ready" => SettingsAgentsReady,
    /// The same with Claude's key refused by its provider and Codex's sign-in expired, checked
    /// (A5).
    "settings-ai-agents-refused" => SettingsAgentsRefused,
    /// The same with Codex signing in with a device code (A6).
    "settings-ai-agents-device-code" => SettingsAgentsDeviceCode,
    /// The same on a system without a secure store: no key can be saved, Codex's ChatGPT sign-in
    /// still works (A7).
    "settings-ai-agents-no-store" => SettingsAgentsNoStore,
    /// The same on a system agents do not run on yet (A8).
    "settings-ai-agents-not-available" => SettingsAgentsNotAvailable,
    /// Home when no Dolt Archforge can use is found: the notice with Install Dolt and Look again.
    "home-dolt-missing" => HomeDoltMissing,
    /// Home after a recent project could not be opened: why, on the card at the window's foot.
    "home-cannot-open" => HomeCannotOpen,
    /// The New project dialog over Home, a name typed and the usual folder.
    "new-project" => NewProject,
    /// The same after a creation failed for want of Dolt.
    "new-project-failed" => NewProjectFailed,
    /// The same with a folder chosen with Change… in place of the usual one.
    "new-project-folder" => NewProjectFolder,
    /// The workspace of a project just created.
    "workspace" => Workspace,
    /// The same after `+` added the first schema, its name open for typing.
    "workspace-schema" => WorkspaceSchema,
    /// A table with columns selected, its Properties shown.
    "workspace-table" => WorkspaceTable,
    /// The same table with the Skills tab open on it, a skill on the schema inherited.
    "workspace-skills" => WorkspaceSkills,
    /// The table's naming skill open in its tab, its Markdown in Write.
    "workspace-skill-tab" => WorkspaceSkillTab,
    /// The same skill in Preview.
    "workspace-skill-preview" => WorkspaceSkillPreview,
    /// The same Preview with a link clicked, its confirmation open.
    "workspace-skill-link" => WorkspaceSkillLink,
    /// A skill just made with the Skills panel's +: its tab, the template, the name selected.
    "workspace-skill-new" => WorkspaceSkillNew,
    /// The same table with the key editor open on its unique constraint.
    "workspace-key-editor" => WorkspaceKeyEditor,
    /// The same table with the column editor open on its email column, More open.
    "workspace-column-editor" => WorkspaceColumnEditor,
    /// The same table with the index editor open on its index, More open.
    "workspace-index-editor" => WorkspaceIndexEditor,
    /// An empty diagram with Party and its subtypes Person and Company drawn, Party selected
    /// (slice S6).
    "workspace-subtypes" => WorkspaceSubtypes,
    /// The table's schema selected, with a domain and an enum type in its Types section and in
    /// the Models tree.
    "workspace-schema-types" => WorkspaceSchemaTypes,
    /// The table's schema selected, with a sequence owned by its key and a view in its Sequences
    /// and Views sections and in the Models tree (slice S7).
    "workspace-schema-objects" => WorkspaceSchemaObjects,
    /// The diagram of two tables with a table of the CRM schema placed beside them, dimmed and
    /// dashed, its relationship to Order drawn (slice S7).
    "workspace-cross-schema" => WorkspaceCrossSchema,
    /// The diagram of two tables with Invoice and Product placed so that their lines from Customer
    /// would cross Order: right-angled lines go around it.
    "workspace-routing" => WorkspaceRouting,
    /// A class diagram of a package with three classes, the package open in the tree
    ///.
    "workspace-class-diagram" => WorkspaceClassDiagram,
    /// The sample class model to read: members, every line kind and end.
    "workspace-class-diagram-read" => WorkspaceClassDiagramRead,
    /// New diagram's first step: a card for each kind, UML structure diagram chosen.
    "workspace-new-diagram-kind" => WorkspaceNewDiagramKind,
    /// New diagram's second step for a UML structure diagram: a card for each of its types, Class
    /// diagram chosen (AR-957).
    "workspace-new-diagram-type" => WorkspaceNewDiagramType,
    /// New diagram's last step for a class diagram: its name and the root package.
    "workspace-new-diagram-details" => WorkspaceNewDiagramDetails,
    /// New diagram's first step with the UML use case diagram chosen, the last of the cards.
    "workspace-new-diagram-use-case" => WorkspaceNewDiagramUseCase,
    /// New diagram's second and last step for a UML use case diagram: its Context, the package
    /// Services, and its name, suggested from it.
    "workspace-new-diagram-use-case-details" => WorkspaceNewDiagramUseCaseDetails,
    /// The same with the list of its Context open at the class Desk of Services, chosen (AR-992): each
    /// element's icon, path and kind, another Desk in Shop, a path folded from its front, and a new
    /// package last.
    "workspace-new-diagram-context" => WorkspaceNewDiagramContext,
    /// The same once an agent has removed that class (AR-993): the name is kept, the Context is empty and
    /// asks for one, and the message says by its row which of the two named Desk is gone.
    "workspace-new-diagram-context-removed" => WorkspaceNewDiagramContextRemoved,
    /// Delete pressed on the class Desk of Services, which has a use case diagram of its own and one of
    /// the class nested in it: the question names both (AR-992).
    "workspace-delete-context" => WorkspaceDeleteContext,
    /// A UML use case diagram of the package Services open with a note on it, in its own group of
    /// the Diagrams explorer beside a class diagram's.
    "workspace-use-case-diagram" => WorkspaceUseCaseDiagram,
    /// The same with Services open in Models: the package Loans it holds, then its actors Member and
    /// Student member, then its class Desk; Member selected, its Properties open (AR-1071).
    "workspace-actors" => WorkspaceActors,
    /// The same with Member described and its Owner's list open: two packages Counter told apart by
    /// their paths, which are longer than Properties is wide (AR-1072).
    "workspace-actor-properties" => WorkspaceActorProperties,
    /// The same use case diagram with actors on it (AR-1073): Member, selected and linked to the note,
    /// Student member, and one whose name takes more lines than there are, cut with an ellipsis.
    "workspace-actor-figures" => WorkspaceActorFigures,
    /// A class diagram of the root package with two packages on it, Sales selected with its Open.
    "workspace-packages" => WorkspacePackages,
    /// Inside Sales: its classes, a package of its own, and the path bar back to the root.
    "workspace-inside-package" => WorkspaceInsidePackage,
    /// The same showing Sales's Effective contents (399-A): the band with Sales's path and the scope
    /// sentence, the toggle pressed, and the toolbar's tools that would change the model off.
    "workspace-effective" => WorkspaceEffective,
    /// The same with Sales merging Shared, whose Order has currency, and Order's result selected:
    /// Properties lists its sources, Sales's own Order and Shared's merged one, each with what it
    /// gives the result (399-D, FigCraft E2).
    "workspace-effective-sources" => WorkspaceEffectiveSources,
    /// The same with Shared's Order on Shared's own diagram, after Open editable source on it:
    /// Shared's diagram in a tab of its own, Order selected, Return to Effective contents named for
    /// Sales and the sentence that Sales's tab still shows them (399-H, FigCraft E7).
    "workspace-effective-source-opened" => WorkspaceEffectiveSourceOpened,
    /// The sources screen after Open editable source on Sales's own Order, which only Sales's
    /// diagram shows: Order selected in Models and Properties, and Leave Effective contents offered
    /// under the band (399-H, Decision 23).
    "workspace-effective-source-leave" => WorkspaceEffectiveSourceLeave,
    /// The sources screen with Shared's Order on Shared details, Shared's, and on Integration
    /// detail, the root's, neither open nor Shared's default, after Open editable source on it: the
    /// chooser among the two at the canvas's right, under the band (399-I, FigCraft E12).
    "workspace-effective-source-choose" => WorkspaceEffectiveSourceChoose,
    /// The sources screen on the model saved as a version, the version shown (399-J, FigCraft E10):
    /// the band names it by its date and says it is read only and that its sources stay in it, and
    /// each source of Order offers Open read-only source.
    "workspace-effective-version" => WorkspaceEffectiveVersion,
    /// The same after Open read-only source on Shared's Order (FigCraft E11): the version's Shared
    /// diagram in a tab of its own, Order selected, and the sentence under the path naming the
    /// version, read only, and that Sales remains open in Effective contents.
    "workspace-effective-version-source" => WorkspaceEffectiveVersionSource,
    /// FigCraft E2 (399-M): Sales's own diagram, Sales overview, showing its Effective contents,
    /// Models folded: Order merged from Shared's, Invoice placed nowhere and Money imported from
    /// Finance, the band not fully verified with one unresolved check, the two Orders' constraints
    /// one opaque check, and Order's result selected, Properties listing its two sources.
    "workspace-effective-whole" => WorkspaceEffectiveWhole,
    /// FigCraft E3 (399-M): an empty Sales's own diagram showing No effective contents.
    "workspace-effective-empty" => WorkspaceEffectiveEmpty,
    /// FigCraft E4 (399-M): the E2 screen after Invoice is renamed, UML's worker held, so the tab
    /// stays refreshing over its last scene, dimmed.
    "workspace-effective-refreshing" => WorkspaceEffectiveRefreshing,
    /// FigCraft E5 (399-M): the E2 model past the result's records limit: Effective contents
    /// unavailable, the limit named, no Try again.
    "workspace-effective-limit" => WorkspaceEffectiveLimit,
    /// FigCraft E6 (399-M): the E2 model whose calculation ran past its deadline: Could not update
    /// effective contents, with Try again.
    "workspace-effective-failed" => WorkspaceEffectiveFailed,
    /// FigCraft E8 (399-M): from the E2 screen, Shared's Order opened on Shared overview, an
    /// attribute added to it, then Return to Effective contents, UML's worker held: Sales's tab
    /// active and refreshing, Shared overview still open.
    "workspace-effective-returned" => WorkspaceEffectiveReturned,
    /// FigCraft E9 (399-M): the E2 screen in a window of 1024 × 768, whatever size is asked for.
    "workspace-effective-narrow" => WorkspaceEffectiveNarrow,
    /// FigCraft E13 (399-M): the chooser's screen after Shared details is picked: Shared details
    /// in a tab of its own, Order selected, Return to Effective contents offered.
    "workspace-effective-source-chosen" => WorkspaceEffectiveSourceChosen,
    /// FigCraft E13b (399-M): the chooser's screen after Integration detail is picked: Integration
    /// detail, the model root's, in a tab of its own, Order selected, Return to Effective contents
    /// offered.
    "workspace-effective-source-chosen-integration" => WorkspaceEffectiveSourceChosenIntegration,
    /// The root's diagram with Sales selected and Properties' Parent package menu open (AR-102).
    "workspace-package-parent" => WorkspacePackageParent,
    /// The root's diagram with Sales selected and Properties' Default diagram menu open on its two
    /// diagrams, Sales and Sales overview (AR-584).
    "workspace-package-default" => WorkspacePackageDefault,
    /// The root's diagram zoomed out to 10 %, its notice saying no package is above (AR-110).
    "workspace-package-top" => WorkspacePackageTop,
    /// Inside Sales after a zoom out passed over a deleted diagram, Sales overview, the way in: the
    /// notice says which was deleted and where the return went (AR-670).
    "workspace-package-returned" => WorkspacePackageReturned,
    /// The root's diagram with packages of other branches beside Sales and Billing, each with its
    /// owning path under its card, a long one folded at its front (AR-565).
    "workspace-package-paths" => WorkspacePackagePaths,
    /// The root's diagram with a package's card placed over Customer, which is drawn in front of
    /// the card (AR-570) and lies wholly inside its preview, so the package shows by its name alone;
    /// Invoice lies partly over Sales's preview, which stays (AR-571).
    "workspace-package-overlap" => WorkspacePackageOverlap,
    /// The root's diagram with three more packages under Sales and Billing, whose previews say
    /// why they show no thumbnail (AR-583): Fresh has no diagram yet, Lost has one but no default,
    /// and Foreign's default is another package's diagram.
    "workspace-package-defaults" => WorkspacePackageDefaults,
    /// The same with Lost selected (396-K): its card and Foreign's badged, and Properties' Default
    /// diagram offering Choose… and New diagram under it, the problem listed under Problems.
    "workspace-package-default-fix" => WorkspacePackageDefaultFix,
    /// A project whose stored merges close a cycle, Sales merging Shared and Shared merging Sales
    /// back, opened on Shared details: the invalid-model banner with the cycle's two merges
    /// (AR-632).
    "workspace-invalid-model" => WorkspaceInvalidModel,
    /// The Diagrams explorer with its groups: a package diagram of Sales, a class diagram and an
    /// object diagram of its nested package Orders, each saying its type (AR-957), the class
    /// diagram open, its type in Properties; and an ER diagram.
    "workspace-diagrams" => WorkspaceDiagrams,
    /// The same with Sales details added beside Sales, Sales's default, and Delete pressed on
    /// Sales: the default-deletion dialog, its replacement not chosen yet (AR-646).
    "workspace-diagram-delete-default" => WorkspaceDiagramDeleteDefault,
    /// Each type's toolbar (AR-961), with the Diagrams explorer and Properties saying the type of
    /// the diagram open: the class diagram Orders with its classes and their association, the
    /// classifier tool, Package and Relationship on its toolbar.
    "workspace-toolbar-class" => WorkspaceToolbarClass,
    /// The package diagram Sales with its packages, an import and a dependency between them:
    /// Package and Relationship on its toolbar, then More tools.
    "workspace-toolbar-package" => WorkspaceToolbarPackage,
    /// The same with More tools open: the classifier tool's kinds and Object, which the package
    /// diagram's toolbar leaves out.
    "workspace-toolbar-package-more" => WorkspaceToolbarPackageMore,
    /// The object diagram Orders at checkout, empty: Object and the classifier tool on its toolbar,
    /// then More tools.
    "workspace-toolbar-object" => WorkspaceToolbarObject,
    /// The same with More tools open: Package and the Relationship tool's kinds, which the object
    /// diagram's toolbar leaves out.
    "workspace-toolbar-object-more" => WorkspaceToolbarObjectMore,
    /// The sample class model with Chat ready (B2): the intro, the context chips, the composer
    /// with Claude's badge, Allow changes off.
    "workspace-chat" => WorkspaceChat,
    /// The same with no agent set up (B1): Configure agent.
    "workspace-chat-empty" => WorkspaceChatEmpty,
    /// A reply streaming after two reads, Stop in the composer (B3).
    "workspace-chat-streaming" => WorkspaceChatStreaming,
    /// A turn that read and changed five classes, its changes one undo step with Undo this turn's
    /// changes (B4).
    "workspace-chat-changes" => WorkspaceChatChanges,
    /// A reply stopped part way, kept (B5).
    "workspace-chat-stopped" => WorkspaceChatStopped,
    /// A turn the provider's rate limit stopped, with the time it can send again (B6a).
    "workspace-chat-rate-limited" => WorkspaceChatRateLimited,
    /// A turn whose connection was lost, its question back in the composer (B6b).
    "workspace-chat-network-lost" => WorkspaceChatNetworkLost,
    /// A turn whose model is not available, Open Settings (B6c).
    "workspace-chat-model-unavailable" => WorkspaceChatModelUnavailable,
    /// The project's conversations, the open one marked (B7).
    "workspace-chat-history" => WorkspaceChatHistory,
    /// The history with the pointer on Review the checkout package: its bin, and its menu open with
    /// Delete conversation reached (B7a).
    "workspace-chat-delete-menu" => WorkspaceChatDeleteMenu,
    /// The confirmation of deleting Review the checkout package (B7b).
    "workspace-chat-delete-confirm" => WorkspaceChatDeleteConfirm,
    /// Review the checkout package deleted: the history without it, and the toast with Undo (B7c).
    "workspace-chat-deleted" => WorkspaceChatDeleted,
    /// A class diagram of three cards: a new class with its first operation at the default size, one
    /// grown to show its members, and two made short by hand saying the rows they hide.
    "workspace-class-sizing" => WorkspaceClassSizing,
    /// The sample class model with Order selected: its Properties, Abstract and its members
    ///.
    "workspace-class-members" => WorkspaceClassMembers,
    /// The same with Customer's operation rename open in its editor, its parameter on a row.
    "workspace-member-editor" => WorkspaceMemberEditor,
    /// The sample class model with Catalog selected and a new attribute typed on its card.
    "workspace-inline-member" => WorkspaceInlineMember,
    /// The sample class model with the association "paid by" selected: its line's end handles and
    /// its Properties with both ends.
    "workspace-association" => WorkspaceAssociation,
    /// The same with its Payment end's multiplicity presets open, the current one ticked.
    "workspace-multiplicity-presets" => WorkspaceMultiplicityPresets,
    /// The same with `5..2` typed into the Payment end's multiplicity and refused under it.
    "workspace-multiplicity-refused" => WorkspaceMultiplicityRefused,
    /// The sample class model with the Relationship tool active and its kinds' menu open.
    "workspace-relate-kinds" => WorkspaceRelateKinds,
    /// A package of interfaces: Payable with its members, selected in Properties, Refundable
    /// specializing it, and Invoice associated with it.
    "workspace-interface" => WorkspaceInterface,
    /// A package of enumerations: OrderStatus with its four literals, selected in Properties and
    /// open in Models, Priority with none, and the class Order whose attributes they type.
    "workspace-enumeration" => WorkspaceEnumeration,
    /// A package of values: the data type Money with its attributes and operation, selected in
    /// Properties and open in Models, Price specializing it, and the class Order whose attribute
    /// and operation it types.
    "workspace-data-type" => WorkspaceDataType,
    /// A package of codes: the primitive types Sku and Gtin, Gtin specializing Sku, and the class
    /// Product whose attributes and operation they type; Sku selected in Properties, the package
    /// open in Models.
    "workspace-primitive-type" => WorkspacePrimitiveType,
    /// The same at a working zoom with a literal's draft row open at the end of OrderStatus's
    /// card, "Returned" typed, Properties listing the literals with their pencils.
    "workspace-literals" => WorkspaceLiterals,
    /// The class diagram of `workspace-interface` with the classifier tool's menu open: its kinds,
    /// Interface the current one, then Object under a hairline (AR-945).
    "workspace-classifier-kinds" => WorkspaceClassifierKinds,
    /// Two classes, Order and Invoice, each realizing the interface Payable: Order's realization
    /// selected with its class and interface in Properties, and the Relationship tool showing
    /// Interface realization.
    "workspace-realization" => WorkspaceRealization,
    /// Two classes, Customer and Product, joined by the association class Review, its card with
    /// two attributes above its line's middle and tied to it: Review selected, its ends, attributes
    /// and operations in Properties, and the Relationship tool showing Association class.
    "workspace-association-class" => WorkspaceAssociationClass,
    /// The class Order with its attributes' modifiers on its card (`{readOnly}`, a derived total
    /// with its default, a status defaulting to a literal, ordered lines) and its association to
    /// OrderLine whose end says `/items 0..* = none {ordered}`; Order selected with the attribute
    /// editor open on total, its modifiers in Properties (AR-126).
    "workspace-modifiers" => WorkspaceModifiers,
    /// The sample class model with PricingService final, `{final}` after its name on its card, and
    /// Payment selected after No subclasses was refused on it: Properties names its subclass
    /// CardPayment and offers to select the generalization (AR-137).
    "workspace-final" => WorkspaceFinal,
    /// The sample class model with Order's total() leaf (`+ total() : Money {leaf}`) and
    /// PricingService final and leaf (`{final, leaf}` after its name), CardPayment's amount
    /// redefining Payment's; Payment selected with its attribute editor open on amount, No
    /// redefinition (leaf) refused there, naming CardPayment::amount (AR-138).
    "workspace-leaf" => WorkspaceLeaf,
    /// The sample class model with BankTransfer and WalletPayment beside CardPayment, the three
    /// generalizations to Payment grouped in the set method {complete, disjoint}, its dashed line
    /// across them and its label beside it; the set selected, its Properties open (AR-129).
    "workspace-generalization-sets" => WorkspaceGeneralizationSets,
    /// The sample class model with the package Snapshots open in Models: the classes Person and
    /// Employee, then the objects don : Person, open onto its slots name = "Don" and age = 42,
    /// : Person, jim : Person, Employee and the anonymous, unclassified `:`; don selected, its
    /// Properties open (AR-969).
    "workspace-objects" => WorkspaceObjects,
    /// The same with jim selected and its Classifiers `+` open on the model's classifiers it does
    /// not have (AR-969).
    "workspace-object-classifiers" => WorkspaceObjectClassifiers,
    /// The same with Person selected, its Properties scrolled to their end, Instances · 3: don :
    /// Person, : Person and jim : Person, Employee (AR-970).
    "workspace-instances" => WorkspaceInstances,
    /// The same with 57 more of Person's objects in the package Crowd, Instances · 60, their
    /// title near the top of Properties and the rows going on below it, each of Crowd's with
    /// Crowd after its header (AR-970).
    "workspace-instances-many" => WorkspaceInstancesMany,
    /// The same with the class Dog and the object rex : Dog in Snapshots, and its links after its
    /// objects, each by its ends: don —father/son— jim, don —father/son— don and walk(don, jim,
    /// rex); the package Crowd open below it on p00 : Person, p01 : Person and p00 —father/son—
    /// p01; don —father/son— jim selected, its Properties open (AR-968).
    "workspace-links" => WorkspaceLinks,
    /// Objects as cards on Snapshots's object diagram at 100 %, each by its underlined title, Party
    /// abstract and so slanted: don : Person, : Person, jim : Person, Employee, acme : Party, :
    /// Party, the anonymous and unclassified :, rex with no classifier, a card narrowed until its
    /// name is cut, one until its classifiers are, : Person, Employee on a card of the same width,
    /// and boss : Person of the package Payroll, dimmed (AR-942).
    "workspace-object-cards" => WorkspaceObjectCards,
    /// The same at 45 %, where a card shows its title alone, at 60 %, and at 200 % with Models and
    /// Properties folded.
    "workspace-object-cards-afar" => WorkspaceObjectCardsAfar,
    "workspace-object-cards-small" => WorkspaceObjectCardsSmall,
    "workspace-object-cards-large" => WorkspaceObjectCardsLarge,
    /// The same at 100 % with don selected.
    "workspace-object-cards-selected" => WorkspaceObjectCardsSelected,
    /// Figure 9.29 of UML 2.5.1 rebuilt on Places's object diagram at 200 %, Models and Properties
    /// folded: myAddress : Address with streetName = "S. Crown Street" and, its type shown,
    /// streetNumber : Integer = 381 (AR-953).
    "workspace-object-slots" => WorkspaceObjectSlots,
    /// Objects with values on Family's object diagram at 100 %, Models and Properties folded: don : Employee with the inherited
    /// ^name and ^streetName : String, whose long value is cut at the card's edge, salary :
    /// Integer, scores of three values and nickname null; the same values whole on the wider card of
    /// jim; sue's card made short, the rows it cannot show counted; and ann, with no value and so no
    /// row (AR-953).
    "workspace-object-slots-cut" => WorkspaceObjectSlotsCut,
    /// The same at 45 %, where a card shows its title alone.
    "workspace-object-slots-afar" => WorkspaceObjectSlotsAfar,
    /// Figure 9.28 of UML 2.5.1 rebuilt on Places's object diagram at 200 %, Models and Properties
    /// folded: streetName : String = "S. Crown Street", its value after its title, small and in
    /// the secondary ink, on a card placed to fit both (AR-926).
    "workspace-object-value" => WorkspaceObjectValue,
    /// Objects with a value of each kind at 100 %: the figure's, deliveryStreetName : String with the
    /// same value on a narrower card, its name cut before its value, streetNumber : Integer = 381, delivered : Boolean = true, an
    /// anonymous : Colour = red and total, of no classifier, = price * quantity (AR-926).
    "workspace-object-values" => WorkspaceObjectValues,
    /// The same with streetNumber selected and `three hundred` typed for its Value, refused under
    /// the field, which keeps it (AR-926).
    "workspace-object-value-refused" => WorkspaceObjectValueRefused,
    /// rex : Dog selected on Kennel's object diagram, its Properties listing a line for each
    /// attribute Dog has or inherits: name, status and tags with values, tags two of them, nickname
    /// null, age and ^alive left out, risk with a read-only Expression, and chip, left over for an
    /// attribute Dog does not have (AR-954).
    "workspace-slot-editor" => WorkspaceSlotEditor,
    /// The same with `old` refused for age, kept in its field with the reason, and a third tag being
    /// typed, with what its field does with quotes under it (AR-954).
    "workspace-slot-editor-typing" => WorkspaceSlotEditorTyping,
    /// The same with Replace… pressed on risk, a value typed in its field and not yet written
    /// (AR-954).
    "workspace-slot-editor-replace" => WorkspaceSlotEditorReplace,
    /// The same in the narrowest Properties, with two attributes of long names, one with a long value
    /// (AR-954).
    "workspace-slot-editor-narrow" => WorkspaceSlotEditorNarrow,
    /// The same with rex's home, an Address, set field by field (AR-949): its card writes `home = (street
    /// = "Crown Street 14", city = "Springfield")`, and its Properties list the line of home with a line
    /// for each field of its data value under it, stood in.
    "workspace-slot-editor-nested" => WorkspaceSlotEditorNested,
    /// The same with the street of rex's home being typed in its field (AR-949).
    "workspace-slot-editor-nested-typing" => WorkspaceSlotEditorNestedTyping,
    /// rex : Dog selected on Family's object diagram, the list of its owner open: not shown, then jim,
    /// ticked, ann, sue, one without a name by its header and tom (AR-963).
    "workspace-object-picker" => WorkspaceObjectPicker,
    /// The same with `emp` typed, which leaves ann and sue, the first reached (AR-963).
    "workspace-object-picker-filtered" => WorkspaceObjectPickerFiltered,
    /// The same object, the list of one more walker open, without the two it has (AR-963).
    "workspace-object-picker-several" => WorkspaceObjectPickerSeveral,
    /// The same object, the list of its vet open and saying that Vet has no object yet (AR-963).
    "workspace-object-picker-none" => WorkspaceObjectPickerNone,
    /// The list of its owner with two objects named jim, told apart by their packages, and two
    /// without a name in one package, counted (AR-963).
    "workspace-object-picker-alike" => WorkspaceObjectPickerAlike,
    /// The same in the narrowest Properties (AR-963).
    "workspace-object-picker-narrow" => WorkspaceObjectPickerNarrow,
    /// Figure 9.30 of UML 2.5.1 rebuilt from the toolbar on Links's object diagram at 200 %, Models
    /// and Properties folded: Don : Person and Josh : Person, the link between them with father and
    /// son at its ends and no name (AR-965).
    "workspace-link-figure" => WorkspaceLinkFigure,
    /// A link with one end adorned, from : Window to medium : Area at 200 %: an arrow and outline at
    /// the Area, and so : frames underlined at the middle of its line (AR-965).
    "workspace-link-adorned" => WorkspaceLinkAdorned,
    /// A link of three at 140 %: its diamond with a leg to y2025 : Year, bears : Team and ana :
    /// Player, each with its end's name (AR-965).
    "workspace-link-nary" => WorkspaceLinkNary,
    /// The Link tool dragged from Don to Josh where three associations fit: the menu at Josh, a row
    /// for each with the object it puts at each end (AR-965).
    "workspace-link-choosing" => WorkspaceLinkChoosing,
    /// The link of three being clicked: y2025 and bears picked, the pointer on ana, the hint bar
    /// saying what comes next (AR-965).
    "workspace-link-drawing" => WorkspaceLinkDrawing,
    /// The link of frames from : Window to medium : Area as its drawing leaves it, selected, its
    /// Properties open: the association, then the object at each end (AR-966).
    "workspace-link-properties" => WorkspaceLinkProperties,
    /// The same of the link of three, an end a row (AR-966).
    "workspace-link-nary-properties" => WorkspaceLinkNaryProperties,
    /// The link of parenthood from Don to Josh, the list of its son open: the Persons, Josh ticked, and
    /// Amy, an Employee, but not Rex, a Dog (AR-966).
    "workspace-link-end" => WorkspaceLinkEnd,
    /// The association class Job between Person and Company with its card, and under it the Link
    /// tool dragged from don : Person to acme : Company: the link object's line, its card above it,
    /// Link object in its eyebrow, : Job its header and salary = 52000 its row, tied to the line
    /// as Job's card is to Job's (AR-946).
    "workspace-link-object" => WorkspaceLinkObject,
    /// Figure 9.31 of UML 2.5.1 rebuilt on Shapes's object diagram at 200 %, Models and Properties
    /// folded: : Window with size = medium on its card, and medium : Area beside it (AR-960).
    "workspace-slot-row-figure" => WorkspaceSlotRowFigure,
    /// Figure 9.32 of UML 2.5.1, the same two objects with the size drawn as a path: no row on the
    /// card, and a solid line with an open arrow and size at medium (AR-960).
    "workspace-slot-path-figure" => WorkspaceSlotPathFigure,
    /// : Window whose size is drawn as a path to medium : Area, a solid line with an open arrow and
    /// size at medium, the card listing no row for it, beside the link of frames between the same two
    /// objects, which writes : frames for the path (AR-951).
    "workspace-slot-path" => WorkspaceSlotPath,
    /// The same, the path selected, its Properties saying Slot size of : Window: the object holding
    /// the slot, the object its value names and the check that draws it as a path (AR-951).
    "workspace-slot-path-properties" => WorkspaceSlotPathProperties,
    /// The same, : Window selected, its slot editor ticking Show as path on this diagram (AR-951).
    "workspace-slot-path-check" => WorkspaceSlotPathCheck,
    /// The same, : Window's panes holding medium, drawn as a path, and small, taken off the diagram
    /// that shows it: : Window selected, its slot editor's check for panes with a dash (AR-951).
    "workspace-slot-path-mixed" => WorkspaceSlotPathMixed,
    /// The sample class model with Order's composition to OrderLine named contains, its OrderLine
    /// end line at 0..1 and its Order end qualified by lineNo : Integer, the qualifier box drawn
    /// against Order; the association selected with the qualifier editor open on lineNo (AR-127).
    "workspace-qualifiers" => WorkspaceQualifiers,
    /// The same, a second qualifier lineNo : String applied on the Order end and refused in place:
    /// the name ringed and the reason in a tinted box, nothing written (AR-127).
    "workspace-qualifier-refused" => WorkspaceQualifierRefused,
    /// The sample class model with the enumeration Priority nested in Order: Models lists it under
    /// Order, `nested` after its name; on the diagram its card is tied to Order's by the line ending
    /// in ⊕ at Order; it is selected, Properties showing its Owner, Order (AR-132, D2).
    "workspace-nested-classifiers" => WorkspaceNestedClassifiers,
    /// The sample class model with the packages Sales and Shared beside it, the class
    /// CurrencyConverter in Shared, and Sales's dependency on it selected: Properties names its
    /// client and supplier by kind and owning path (AR-702, R1).
    "workspace-dependency" => WorkspaceDependency,
    /// The same with Sales's dependency on Shared, Pricing lookup, under review to become a public
    /// package import: what it does and the name it removes, Apply on beside the words that nothing
    /// has changed yet (402-N1, R5; 402-N3).
    "workspace-dependency-convert" => WorkspaceDependencyConvert,
    /// The same review of Sales's dependency on Shared's CurrencyConverter: a package import joins
    /// two packages, refused in words, Apply off (402-N1, R5 refusal).
    "workspace-dependency-convert-refused" => WorkspaceDependencyConvertRefused,
    /// The review of Pricing lookup to become a public import, with Sales's private import of
    /// Shared reused in its place: its values, Private kept, and the three diagrams that show
    /// either line (402-N2, R8 Private).
    "workspace-dependency-convert-survivor" => WorkspaceDependencyConvertSurvivor,
    /// The same with Public chosen as the import's final visibility, listed as a change to it
    /// (402-N2, R8 Public).
    "workspace-dependency-convert-survivor-public" => WorkspaceDependencyConvertSurvivorPublic,
    /// The review of Pricing lookup reusing the import after an agent renamed it: at once no longer
    /// what was reviewed, said in place of the body with Refresh conversion review, Apply off
    /// (402-N3, R9).
    "workspace-dependency-convert-stale" => WorkspaceDependencyConvertStale,
    /// The same review applied: closed, the import reused selected in Properties, and the toast
    /// naming the change with Undo (402-N3, R10).
    "workspace-dependency-convert-applied" => WorkspaceDependencyConvertApplied,
    /// The sample class model with the packages Sales and Shared beside it, each holding a class
    /// CurrencyConverter, and Sales's public import of Shared selected: Properties names its
    /// importing and imported package by kind and owning path, its Visibility, Public, and the
    /// finding that names it, Shared's CurrencyConverter hidden by Sales's own (400-14).
    "workspace-package-import" => WorkspacePackageImport,
    /// The same import under review to become a dependency from its Properties' Change kind: no
    /// Visibility to choose, what the import stops doing, its availability and its passing on, and
    /// its Visibility removed (402-N5).
    "workspace-package-import-convert" => WorkspacePackageImportConvert,
    /// The sample class model with the packages Sales and Shared beside it, each holding a class
    /// Order with an attribute total, typed Integer in Sales and untyped in Shared, and Sales's merge
    /// of Shared selected: Properties names its receiving and merged package by kind and owning
    /// path, its validation, not fully verified with its two findings counted, and the findings,
    /// the totals' types and the merge rule that needs them (401-20).
    "workspace-package-merge" => WorkspacePackageMerge,
    /// The same merge under review to become a public package import from its Properties' Change
    /// kind: its Visibility chosen, what the import does and what the merge stops doing, no member
    /// deleted (402-N5).
    "workspace-package-merge-convert" => WorkspacePackageMergeConvert,
    /// The sample class model with four dependencies from Order to Customer, as a project of an
    /// earlier version may hold: places, whose line the diagram shows, audits and two without a
    /// name. Drawn again, the canvas lists each to choose one (402-J2).
    "workspace-relationship-reuse" => WorkspaceRelationshipReuse,
    /// The sample class model with a dependency from Order let go on empty canvas right of the
    /// diagram: the canvas asks Create supplier, In Commerce platform, Class or Package, with
    /// nothing written yet (402-I1).
    "workspace-dependency-supplier" => WorkspaceDependencySupplier,
    /// The same chooser once Order is removed while it is open: Class and Package are off, and it
    /// says the source element is no longer available and nothing was created (402-I2).
    "workspace-dependency-supplier-gone" => WorkspaceDependencySupplierGone,
    /// The sample class model with Repository a template of T : Class and Key : DataType =
    /// Integer, its signature box over its card's top-right corner; Repository selected with the
    /// template parameter editor open on Key (AR-130, C1).
    "workspace-template" => WorkspaceTemplate,
    /// The same, the editor's Kind menu open: the supported kinds, Data type ticked, then Value and
    /// Operation disabled, saying not yet (AR-130, C4).
    "workspace-template-kinds" => WorkspaceTemplateKinds,
    /// The same, OrderRepository binding Key to Integer, and Key's removal refused under the rows
    /// with Show the binding (AR-130, C5).
    "workspace-template-in-use" => WorkspaceTemplateInUse,
    /// The sample class model with the profile Persistence beside Commerce, which applies it: its
    /// diagram open with the «stereotype» cards Entity, Id and Reference under the «metaclass» cards
    /// Class, Property and Association, joined by extensions; Models open on Persistence; Entity
    /// selected, its Properties showing Extends and its properties, the editor open on cached
    /// (AR-134, F1).
    "workspace-profiles" => WorkspaceProfiles,
    /// The sample with Persistence applied to Commerce and used there: Commerce selected, Unapply
    /// refused under its Applied profiles, the five uses counted (AR-134, F6).
    "workspace-profile-refused" => WorkspaceProfileRefused,
    /// OrderRepository binds Repository, T to Order and Key to Integer: its dashed line labelled
    /// `«bind» <T -> Order, Key -> Integer>` selected, Properties showing the binding and its
    /// substitutions (AR-131, C2).
    "workspace-template-binding" => WorkspaceTemplateBinding,
    /// A binding being drawn from OrderRepository to Repository: its draft in Properties, Key on its
    /// default, Apply pressed with T still without an argument and the refusal said (AR-131, C3).
    "workspace-template-binding-new" => WorkspaceTemplateBindingNew,
    /// The sample class model's diagram Recommendations, Customer and Product side by side and
    /// Catalog under them, the Relationship tool drawing an n-ary association: Customer and Product
    /// picked, the preview diamond between them, the pointer on Catalog, the gesture hint counting
    /// two ends and Properties showing the draft (AR-128, A3).
    "workspace-nary-drawing" => WorkspaceNaryDrawing,
    /// The same diagram with the n-ary association recommends drawn, selected, its diamond and legs
    /// in the accent, Properties showing its ends with the editor open on its Catalog end (AR-128,
    /// A4).
    "workspace-nary" => WorkspaceNary,
    /// The same, the bin of the Catalog end pressed: Properties asks to keep three ends or make it
    /// binary, Keep 3 ends focused (AR-128, A5).
    "workspace-nary-binary" => WorkspaceNaryBinary,
    /// The sample with Persistence applied and used: Commerce's diagram showing the stereotype
    /// values, Order selected, its Stereotypes section with «Entity», table set to orders and cached
    /// at its default, the cards reading «Entity», `«Id» + id : Integer` and «Reference» on places
    /// (AR-135, F3).
    "workspace-stereotypes" => WorkspaceStereotypes,
    /// The same, the Stereotypes picker open on Order: Entity applied and ticked, Auditable to
    /// apply, then Id, Reference and Tracked disabled with why (AR-135, F4).
    "workspace-stereotype-picker" => WorkspaceStereotypePicker,
    /// The user manual's class-model guide, first step: the root package's diagram Commerce with
    /// Customer (its name typed) and Order, a draft row open on Order's card with `number :
    /// Integer` typed.
    "workspace-guide-classes" => GuideClasses,
    /// The guide with Order's number and pay() typed, the Relationship tool active and its kinds'
    /// menu open, Association ticked.
    "workspace-guide-relate-kinds" => GuideRelateKinds,
    /// The guide with the association places drawn from Customer to Order, its ends set, selected
    /// with both ends in Properties.
    "workspace-guide-association" => GuideAssociation,
    /// The guide after the association, the classifier tool's kinds menu open: Class ticked, the
    /// keys on Enumeration.
    "workspace-guide-classifier-kinds" => GuideClassifierKinds,
    /// The guide with the enumeration OrderStatus beside Order: three literals, a draft row at its
    /// end with "Cancelled" typed, its literals in Properties.
    "workspace-guide-literals" => GuideLiterals,
    /// The guide with the data type Money, which types Order's total, selected; Order's status
    /// typed by OrderStatus.
    "workspace-guide-data-type" => GuideDataType,
    /// The guide with the primitive type Email, which types Customer's email, selected.
    "workspace-guide-primitive-type" => GuidePrimitiveType,
    /// The guide with the interface Payable and Order's realization of it, the realization
    /// selected.
    "workspace-guide-realization" => GuideRealization,
    /// The guide with the class Product and the association class OrderLine between Order and
    /// Product, OrderLine selected.
    "workspace-guide-association-class" => GuideAssociationClass,
    /// The guide with Order's number read only and its status defaulting to Placed, Order
    /// selected and the attribute editor open on status.
    "workspace-guide-modifiers" => GuideModifiers,
    /// The guide with Order's two constraints (AR-133): positiveNumber in braces under its card and
    /// paidInFull as a constraint note linked to Order and OrderStatus, Order selected and the
    /// constraint editor open on paidInFull.
    "workspace-guide-constraints" => GuideConstraints,
    /// The guide's finished model: the whole diagram, nothing selected, Properties folded away.
    "workspace-guide-result" => GuideResult,
    /// The user manual's further sections (AR-141), on the guide's finished model: Order's static
    /// operation nextNumber() underlined on its card, Order selected and the operation editor open
    /// on it, Static ticked.
    "workspace-guide-static" => GuideStatic,
    /// The guide's association places qualified at Customer's end by number : Integer, Order's end
    /// at 0..1 per qualifier value; places selected with the qualifier editor open on number.
    "workspace-guide-qualifier" => GuideQualifier,
    /// The guide's diagram Recommendations: the n-ary association recommends joining Customer,
    /// Product and Catalog by a diamond, selected, the editor open on its Catalog end.
    "workspace-guide-nary" => GuideNary,
    /// The guide's diagram Payments: CardPayment, BankTransfer and WalletPayment specialising
    /// Payment, grouped in the generalization set method {complete, disjoint}, the set selected.
    "workspace-guide-generalization-set" => GuideGeneralizationSet,
    /// The same with CardPayment final and Payment's amount leaf: Payment selected and the
    /// attribute editor open on amount, No redefinition (leaf) ticked.
    "workspace-guide-final-leaf" => GuideFinalLeaf,
    /// The guide's enumeration OrderStatus moved inside Order: its card tied to Order's by the line
    /// ending in ⊕, OrderStatus selected with its Owner, Models listing it under Order.
    "workspace-guide-nested" => GuideNested,
    /// The guide's diagram Storage: Repository a template of T : Class and Key : DataType = Integer
    /// with items : T [*] and find(key : Key) : T, selected, the parameter editor open on Key.
    "workspace-guide-template" => GuideTemplate,
    /// The same with OrderRepository binding Repository, T to Order and Key on its default: the
    /// binding selected, its substitutions in Properties.
    "workspace-guide-template-binding" => GuideTemplateBinding,
    /// The guide's profile Persistence with the stereotype Entity, extending Class, with the
    /// property table : String: the profile's diagram open, Entity selected, Models open on
    /// Persistence.
    "workspace-guide-profile" => GuideProfile,
    /// The guide's root package applying Persistence and Order carrying «Entity» with table set to
    /// orders: Commerce showing the stereotype values, Order selected, its Stereotypes section open.
    "workspace-guide-stereotype" => GuideStereotype,
    /// The user manual's UML structure walkthrough (409-B), the shop Commerce platform as its first
    /// section leaves it: the root's diagram, a mixed overview of the packages Sales, Shared and
    /// Operations in a row, each card's Diagram preview and its owning path under it, and Order,
    /// Customer and the package Payments from their branches under them; Models open on the three
    /// packages, Properties folded away.
    "workspace-guide-structure-overview" => GuideStructureOverview,
    /// The same overview just before Customer moves to Shared (409-B): its card let go wholly inside
    /// Shared's preview, which gives way to Shared's name, Customer still Sales's, selected, its
    /// Owner menu open in Properties.
    "workspace-guide-structure-owner" => GuideStructureOwner,
    /// Inside Payments, gone into from the overview through Sales overview, which was chosen as
    /// Sales's default (409-C): Delete diagram on Sales overview has opened the default-deletion
    /// dialog over Diagrams, Sales chosen to take its place and the dialog saying what will happen.
    "workspace-guide-default-replacement" => GuideDefaultReplacement,
    /// The same once Sales overview was deleted with Sales as its replacement and Payments was
    /// zoomed out past 10 % (409-C): the overview again, the notice under the path bar saying that
    /// Sales overview, the way in, was deleted and naming Commerce platform; Sales's card shows
    /// Sales again.
    "workspace-guide-default-missing" => GuideDefaultMissing,
    /// The overview with Order's dependency Pricing lookup on the package Shared, drawn with the
    /// Relationship tool and selected, Properties naming its client and supplier by kind and path
    /// (409-D); a dependency from Payments let go on empty canvas under it has opened the chooser,
    /// Create supplier, In Commerce platform, Class or Package.
    "workspace-guide-dependency-supplier" => GuideDependencySupplier,
    /// Pricing lookup moved by its end from Order onto Sales, so Sales depends on Shared, under
    /// review to become a public package import from its Properties' Change kind (409-D): what the
    /// import does, its name removed, and the overview's line kept with its layout, its label
    /// removed.
    "workspace-guide-conversion-review" => GuideConversionReview,
    /// The overview with Pricing lookup turned into Sales's public import of Shared and
    /// CurrencyConverter made private (409-E): the import selected, its line labelled «import»,
    /// Models open on Shared's classifiers, and the import's Visibility menu open in Properties on
    /// Public and Private, the arrow keys on Private.
    "workspace-guide-import-visibility" => GuideImportVisibility,
    /// The same with the import made private, a package access, and Operations's merge of Shared
    /// drawn with the Relationship tool and selected (409-E): Operations's own Customer has an
    /// address and a name with no type, so Properties' Validation says the merge is not fully
    /// verified and lists its two findings.
    "workspace-guide-merge-findings" => GuideMergeFindings,
    /// Operations's own diagram showing its Effective contents once its merge of Shared is drawn
    /// (409-F): phone added with no type to Shared's Customer, opened from the merged Customer's
    /// source, then Return to Effective contents, the result published again, Models folded; the
    /// merged Customer selected, its card reading name : Type unresolved and phone with no type,
    /// the band not fully verified with name's unresolved type, and Properties listing its two
    /// sources, Local and Merged, each with what it gives.
    "workspace-guide-effective-sources" => GuideEffectiveSources,
    /// The same moment just after Return to Effective contents, UML's worker held (409-F): the tab
    /// refreshing over its last scene, dimmed, before phone, the band's findings pending, Models
    /// open on phone under Shared's Customer and Properties saying to select a result.
    "workspace-guide-effective-stale" => GuideEffectiveStale,
    /// The sample class model edited, unsaved, and its close asking Save, Don't save or Cancel
    ///.
    "workspace-close-ask" => WorkspaceCloseAsk,
    /// Versions over the chapter's example, two versions saved and email renamed contact and
    /// Customer moved since: Working changes, History, and the chip saying unsaved changes.
    "workspace-versions" => WorkspaceVersions,
    /// The same with the version chip's list open.
    "workspace-version-list" => WorkspaceVersionList,
    /// The same with the details of Added email in the centre.
    "workspace-version-details" => WorkspaceVersionDetails,
    /// The same viewing Added Customer: the banner, the tinted chip and Back to current work.
    "workspace-version-viewing" => WorkspaceVersionViewing,
    /// email renamed contact alone, the attribute's two sides open from Working changes.
    "workspace-change-element" => WorkspaceChangeElement,
    /// Customer moved alone, the diagram's two sides open from Working changes.
    "workspace-change-diagram" => WorkspaceChangeDiagram,
    /// The same as Versions with the question Restore this version? asked of Added Customer.
    "workspace-restore-ask" => WorkspaceRestoreAsk,
    /// The same on the branch Contact details, where the rename is saved: Branches open with
    /// main, History with the divider above the versions shared with main.
    "workspace-branches" => WorkspaceBranches,
    /// The wiki's versions tutorial in the project Versions tryout: Added Customer saved alone, email
    /// added since, its two sides open from Working changes.
    "workspace-guide-version-change" => GuideVersionChange,
    /// The same viewing Added Customer: the banner, the tinted chip and Back to current work.
    "workspace-guide-version-viewing" => GuideVersionViewing,
    /// The wiki's Before and After page: Added email saved too, email renamed contact since, the
    /// attribute's two sides open from Working changes.
    "workspace-guide-change-element" => GuideChangeElement,
    /// The same with the rename saved as Renamed email: the Compare page with Added Customer as
    /// Before and Added email as After.
    "workspace-guide-compare" => GuideCompare,
    /// The same with Customer's box moved since Renamed email, the diagram's two sides open from
    /// Working changes.
    "workspace-guide-change-diagram" => GuideChangeDiagram,
    /// The routing sample with the top bar's search open on "order".
    "workspace-search" => WorkspaceSearch,
    /// The Diagrams explorer with the diagram "dbo" open, its one table Company placed and its key
    /// column selected: the owner's screen of 2026-10-31.
    "workspace-column-selected" => WorkspaceColumnSelected,
    /// The diagram of two tables with a mapping table between Order and Tag selected: its
    /// Properties offer to collapse it, Order's key column shows its link mark.
    "workspace-mapping-table" => WorkspaceMappingTable,
    /// A first diagram of a schema, just created and open, empty.
    "workspace-diagram-empty" => WorkspaceDiagramEmpty,
    /// A diagram of two tables and their relationship, the first table selected.
    "workspace-diagram" => WorkspaceDiagram,
    /// The same with a removal's toast and its Undo, clear of the minimap.
    "workspace-toast" => WorkspaceToast,
    /// The filled diagram with its schema selected, export skills on the project and the schema,
    /// and File → Generate… open over it.
    "workspace-generate" => WorkspaceGenerate,
    /// The same with the Appearance panel open on the first table, its fill and border its own.
    "workspace-appearance" => WorkspaceAppearance,
    /// The same with the relationship selected and its own width.
    "workspace-appearance-line" => WorkspaceAppearanceLine,
    /// The first table's Appearance with the picker open on its fill.
    "workspace-appearance-picker" => WorkspaceAppearancePicker,
    /// An empty diagram with its first entity just placed, its name open for typing.
    "workspace-entity-new" => WorkspaceEntityNew,
    /// The diagram of two tables with the Relationship tool active and the cardinality popover open.
    "workspace-cardinality" => WorkspaceCardinality,
    /// The same diagram with the relationship selected, its Properties shown.
    "workspace-relationship" => WorkspaceRelationship,
}

impl Screen {
    /// The screen `name` names in [`SCREENS`], if any.
    pub fn named(name: &str) -> Option<Screen> {
        SCREENS.iter().find(|(n, _)| *n == name).map(|(_, screen)| *screen)
    }

    /// The window size, in logical pixels, the screen is drawn at whatever size is asked for: E9's
    /// narrow window, and one tall enough for every line of an object's Slots. None for every other
    /// screen, drawn at the size asked for.
    fn size(self) -> Option<(f32, f32)> {
        match self {
            Screen::WorkspaceEffectiveNarrow => Some((1024.0, 768.0)),
            s if slot_editor::SCREENS.contains(&s) => Some((1440.0, 1560.0)),
            _ => None,
        }
    }
}

/// Renders Home at `width` by `height` logical pixels, `scale` pixels a point, in `theme`:
/// `(width, height, rgba)` in pixels.
pub fn render(width: f32, height: f32, scale: f32, theme: ThemeKind) -> Result<(u32, u32, Vec<u8>), String> {
    render_screen(width, height, scale, theme, Screen::Home)
}

/// [`render`] of a given screen, at a size of its own if it has one (E9's narrow window).
pub fn render_screen(width: f32, height: f32, scale: f32, theme: ThemeKind, screen: Screen) -> Result<(u32, u32, Vec<u8>), String> {
    let mut harness = drawn(width, height, scale, theme, screen)?;
    let image = harness.render()?;
    let (w, h) = (image.width(), image.height());
    Ok((w, h, image.into_raw()))
}

/// The window of `screen` built and drawn, with no picture taken: every model change and view the
/// screen makes has run, so a screen that cannot be built fails here, before any rendering. A
/// screen with a size of its own ([`Screen::size`]) is drawn at it instead of `width` by `height`.
fn drawn(width: f32, height: f32, scale: f32, theme: ThemeKind, screen: Screen) -> Result<egui_kittest::Harness<'static, Shell>, String> {
    let (width, height) = screen.size().unwrap_or((width, height));
    let (mut shell, hover) = prepared(theme, screen)?;
    effective_inline(&mut shell, screen)?;
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(width, height)).with_pixels_per_point(scale).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            // The harness frames its ui with an 8 px margin; the shell draws on the whole window,
            // as it does in the application.
            let window = ui.ctx().content_rect();
            let mut full = ui.new_child(egui::UiBuilder::new().max_rect(window));
            full.set_clip_rect(window);
            shell.ui(&mut full);
        },
        shell,
    );
    harness.run();
    // The editor's bin pressed once the panel has brought the editor into view, as a person
    // presses it: the refusal and Show the binding take its place, in view (AR-130).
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
    // A change the held worker never answers, so the tab stays refreshing over its last scene: on
    // Sales's own tab (E4), or on Shared's, then Return to Effective contents (E8).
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
            // The pointer leaves the window, so no control shows it hovered.
            harness.event(egui::Event::PointerGone);
            harness.run();
        }
        effective_refreshing(&harness)?;
    }
    // The version shown opens on Sales's authored diagram, which then shows its Effective contents.
    if matches!(screen, Screen::WorkspaceEffectiveVersion | Screen::WorkspaceEffectiveVersionSource) {
        versions::view_kept(&mut harness)?;
        sample_effective(harness.state_mut())?;
        effective_drawn(&mut harness)?;
        effective_selected(&mut harness, "Order")?;
    }
    if screen == Screen::WorkspaceEffectiveVersionSource {
        source_opened(&mut harness, "Shared")?;
    }
    // The review opened once Properties shows the relationship, as Change kind opens it, the kind
    // and visibility chosen as the user chooses them (402-N1, 402-N5), and a final visibility
    // (402-N2): an import becomes a dependency, the others a public import.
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
    // An agent's rename, which the open review shows at once as needing updating, or Apply pressed
    // as the user presses it (402-N3).
    if screen == Screen::WorkspaceDependencyConvertStale {
        let s = harness.state().session.as_ref().ok_or("no project is open")?;
        let d = s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok()).ok_or("nothing is selected")?;
        testing::run(harness.state_mut(), "uml.relationship.rename", serde_json::json!({ "relationship": d.to_string(), "name": "Price check" }))?;
        harness.run();
    }
    if screen == Screen::WorkspaceDependencyConvertApplied {
        versions::click(&mut harness, &format!("{}.apply", uml_convert::ID))?;
    }
    // The pointer over a control the screen names, as the design draws it there.
    if let Some(id) = hover
        && let Some(w) = harness.state().widgets().iter().find(|w| w.id == id)
    {
        let at = egui::pos2((w.rect[0] + w.rect[2]) / 2.0, w.rect[1] + 12.0);
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
    }
    Ok(harness)
}

/// Builds a Chat state of page 07 through the panel's own steps, over the fake host and the
/// conversations kept in memory.
fn chat_screen(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    use archforge_ui_egui::chat::{ChatEvent, ChatFailure, FailureKind, TurnEnd};
    use archforge_ui_egui::chat_fixture as fx;
    use archforge_ui_egui::chat_store::{Anchor, AnchorRole, ToolFacts, ToolStatus};
    let rig = fx::sample(shell, screen != Screen::WorkspaceChatEmpty, uml_ui::open_sample, (archforge_uml::CLASS, "Order"))?;
    // A tool row as the channel words it, for the states whose reads are drawn as the design has
    // them; the changes of B4 go through the channel itself.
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
                // Opened at the pointer near the window's right edge, so it opens to its left.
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

/// The shell of `screen` in `theme`, its project, model and view as the screen shows them, and the
/// control the pointer rests on, if any.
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
            // The banner closed, so the recent projects are in the window.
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
    // Every screen has the agents host the app has: the programs found, nothing set up, so the
    // status bar shows Chat's agent access as the app does.
    if shell.services.agents.is_none() {
        use archforge_ui_egui::ai_agents::{Look, Provider, fake};
        let look = Look { claude: fake::found(Provider::Claude), codex: fake::found(Provider::Codex), ..Look::default() };
        // Built from the default with its public fields set, since its others are the shell's own.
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
        // The wiki's versions pages make a project of their own, as their reader does.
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
        // Change… as a host with a folder picker shows it.
        if screen == Screen::NewProjectFolder {
            shell.services.pick_folder = Some(std::sync::Arc::new(|_| archforge_ui_egui::Picked::at_once(None)));
        }
    }
    if screen == Screen::WorkspaceSchema {
        // The session first, as the first frame would make it, then the schema the + adds.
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
    if matches!(screen, Screen::WorkspaceActors | Screen::WorkspaceActorProperties | Screen::WorkspaceActorFigures) {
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
                // The dialog's own list, whose marked row the panels do not have.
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
        // Models folded, as FigCraft's E13 and E13b have it.
        shell.state.explorer_collapsed |= CHOSEN.contains(&screen);
        sample_effective(&mut shell)?;
    }
    // FigCraft's E2 to E9 on the E2 fixture, Models folded as the frames have it (399-M).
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
        // The Relationship tool armed after the line was selected, as a click on it leaves the
        // selection: the toolbar shows Interface realization active beside its Properties.
        shell.canvas.tool = archforge_ui_egui::canvas::Tool::Connect("relationship");
        if let Some(uml) = uml_mut(testing::notation_states(&mut shell)) {
            uml.relation = uml_relate::Relate::Realization;
        }
    }
    if screen == Screen::WorkspaceAssociationClass {
        testing::adopt_project(&mut shell);
        sample_association_class(&mut shell)?;
        // The Relationship tool armed after the element was selected, as the realization's screen.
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
        // Catalog at a working zoom near the canvas's top left.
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

/// Settings → AI Agents over Home, in the state `screen` shows, from the fake agents host: what
/// its look finds, Codex's account, and what Check connection or a sign-in says.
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
    // Built from the default with its public fields set, since its others are the shell's own.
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
    // What the look at start found, as its answer leaves it.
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

/// A schema "Shop" with a table "Customer" of three columns, the table selected; with `skills`,
/// a naming skill on the schema and one on the table, the Skills tab open. The first refused
/// step is the error, so a sample never renders half-built.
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

/// Writes the table's naming skill out in Markdown and opens it in its tab, in Preview when
/// `preview`.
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

/// Adds a domain and an enum type to the sample table's schema, puts email on the domain and a
/// status column on the enum type, and selects the schema.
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

/// Adds Tag to the filled diagram, a many-to-many line from Order to it, and resolves the line into
/// the mapping table Order_Tag, which stays selected.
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

/// A schema "dbo" with its diagram open in the Diagrams explorer, Company on it, its key column
/// selected.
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

/// Gives the first table of the open diagram its own fill and border, and the relationship its own
/// width, then opens Appearance on the table, on the relationship, or on the table with the picker.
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

/// A sequence owned by the sample table's key and a view of its schema; the schema selected.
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

/// A CRM schema whose Account each Order of the shop belongs to, placed on the shop's diagram.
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
    // The three tables framed on the canvas.
    shell.canvas.pan = egui::vec2(-150.0, -280.0);
    Ok(())
}

/// Selects a class of the sample class model and shows its Properties: Order, or Customer with its
/// operation open in the editor.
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

/// In the sample class model, PricingService made final and Payment selected with No subclasses
/// refused on it, as a click on it leaves Properties (AR-137).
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
    // At full size, PricingService over Payment and CardPayment, so its `{final}` reads.
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 1.0;
    shell.canvas.pan = egui::vec2(260.0 - 1040.0, 60.0 - 80.0);
    Ok(())
}

/// The n-ary association's screens (AR-128): the sample's Recommendations diagram at 100 %, the
/// draft of Customer and Product on it, or recommends drawn and selected with the Catalog end's
/// editor or the question its removal asks. Gives the control the pointer rests on.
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

/// In the sample class model, Priority nested in Order, placed under it with the ⊕ line, selected
/// with its Properties open and its row in Models in sight (AR-132, D2).
fn sample_nested(shell: &mut Shell) -> Result<(), String> {
    let (priority, order) = testing::cx(shell, uml_ui::put_nested_priority)?;
    testing::run(shell, "view.select", serde_json::json!({ "ids": [priority] }))?;
    shell.state.show_panel(archforge_ui_egui::state::Panel::Properties);
    // At 80 %, Priority's card over Order's, the ⊕ line between them in sight.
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

/// Sales's dependency on Shared's CurrencyConverter beside the sample, selected, Properties open
/// (AR-702, R1); with `on_package`, Sales's dependency on Shared, Pricing lookup, selected instead
/// (402-N1). Gives Sales, Shared and the dependency selected.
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

/// The screens of a conversion that reuses an existing import (402-N2), stale or applied (402-N3).
const SURVIVOR: [Screen; 4] = [
    Screen::WorkspaceDependencyConvertSurvivor,
    Screen::WorkspaceDependencyConvertSurvivorPublic,
    Screen::WorkspaceDependencyConvertStale,
    Screen::WorkspaceDependencyConvertApplied,
];

/// Beside [`sample_dependency`]'s Sales, Shared and Pricing lookup, Sales's private import of
/// Shared and the three diagrams R7 names: Sales overview in Sales showing both lines, Shared
/// overview in Shared only the dependency's, Integration view in the root only the import's
/// (402-N2). The dependency stays selected.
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

/// Sales's public import of Shared beside the sample, each holding a class CurrencyConverter, so
/// Sales's own hides Shared's: the import selected, Properties open (400-14).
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

/// Sales's merge of Shared beside the sample, each holding a class Order with an attribute total,
/// typed Integer in Sales's and untyped in Shared's, so the merge is not fully verified: the merge
/// selected, Properties open (401-20).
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

/// Four dependencies from Order to Customer in the sample, `places` drawn on the diagram, `audits`
/// and two without a name each first made to another class, then moved onto Customer as the model
/// is read again, as a project of an earlier version may hold them; the Relationship tool then
/// draws one more from Order to Customer, and the canvas lists the four to choose one (402-J2).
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
    // Ids made from here on, none here, at a later time than the shell's.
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

/// A dependency from Order in the sample let go on empty canvas right of the diagram, which asks
/// what its new supplier is, Class or Package, writing nothing (402-I1).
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

/// The profile Persistence of F1 in the sample: its diagram open with Entity selected and the
/// editor on cached; or, `refused`, Commerce selected with Unapply refused for its uses (F6).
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

/// In the sample class model, BankTransfer and WalletPayment beside CardPayment, the three
/// generalizations to Payment grouped in the set method {complete, disjoint}, the set selected with
/// its Properties open, Payment and its three kinds in sight (AR-129).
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

/// In the sample class model, the package Snapshots with the classes Person (name : String, age :
/// Integer) and Employee, and the objects don : Person, : Person, jim : Person, Employee and `:`;
/// don's slots name = "Don" and age = 42 set in the store, and the project opened again from that
/// model. Snapshots and don are open in Models; don is selected, or
/// for `WorkspaceObjectClassifiers` jim with its Classifiers `+` open (AR-969), or Person for
/// `WorkspaceInstances`, and for `WorkspaceInstancesMany` too, with the package Crowd holding p00
/// : Person to p56 : Person (AR-970). For `WorkspaceLinks`, Snapshots holds the class Dog and the
/// object rex : Dog too, the association parenthood from Person, role father, to Person, role
/// son, the 3-ary association walk among Person, Person and Dog, and the links don —father/son—
/// jim, selected, don —father/son— don and walk(don, jim, rex); the package Crowd, open, holds p00
/// : Person, p01 : Person and the link p00 —father/son— p01; don stays folded (AR-968).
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
    // The links (AR-968), and the package Crowd that holds one, opened below.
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
    // don stays folded among the links, so Crowd's link shows below them.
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

/// The package Snapshots with the classes Person and Employee, the abstract Party and the objects
/// `WorkspaceObjectCards` lists, each placed on its object diagram, which is open at the screen's
/// zoom; don selected for `WorkspaceObjectCardsSelected`.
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
    // Each object's package, name and classifiers, where its card is, and its width where it is not
    // the title's own.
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
    // The first row stays clear of the path bar when it draws nearer the top.
    shell.canvas.pan = egui::vec2(0.0, (1.0 - shell.canvas.zoom).max(0.0) * 100.0);
    let large = screen == Screen::WorkspaceObjectCardsLarge;
    (shell.state.explorer_collapsed, shell.state.panel_collapsed) = (large, large);
    Ok(())
}

/// Runs `command` in the sample's project and gives the id it answers with.
fn sample_run(shell: &mut Shell, command: &str, params: serde_json::Value) -> Result<String, String> {
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
    Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
}

/// The sample's project opened again from its model with `change` made to it, as a file may have what
/// no command makes.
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

/// Gives `object` a slot of `feature` holding `value`, for [`sample_filed`].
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

/// The sample saved, its `diagram` open at `zoom` with nothing selected, Models and Properties folded.
fn sample_open(shell: &mut Shell, diagram: &str, zoom: f32, pan: egui::Vec2) -> Result<(), String> {
    shell.session.as_mut().ok_or("the sample needs a session")?.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))?;
    archforge_ui_egui::canvas::open(shell, archforge_mof::Uuid::parse(diagram).ok_or("the sample's ids")?);
    testing::run(shell, "view.select", serde_json::json!({ "ids": [] }))?;
    shell.canvas.fit_pending = false;
    (shell.canvas.zoom, shell.canvas.pan) = (zoom, pan);
    (shell.state.explorer_collapsed, shell.state.panel_collapsed) = (true, true);
    Ok(())
}

/// The package Places with the class Address, its streetName : String and streetNumber : Integer,
/// and the object myAddress with a value of each, on the object diagram `WorkspaceObjectSlots`
/// shows: UML 2.5.1's Figure 9.29.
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

/// The package Family with Employee, a Person, and the objects `WorkspaceObjectSlotsCut` lists, each
/// placed on its object diagram before its values are set, so its card grew to hold them.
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

/// Properties scrolled so the selected classifier's Instances begin near the body's top, their
/// title and first rows in view, or as far as the body goes (AR-970).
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
    // The section's title sits 44 points above its first row.
    h.state_mut().panels.scroll += row.top() - body.top() - 56.0;
    h.run();
    Ok(())
}

/// In the sample class model, Repository made a template of T and Key, selected, with the editor
/// open on Key; its Kind menu open for `WorkspaceTemplateKinds`; for `WorkspaceTemplateInUse`
/// OrderRepository binding it, Key's removal refused once the editor is drawn ([`drawn`]) (AR-130).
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

/// In the sample class model, Repository a template bound by OrderRepository (AR-131): the binding
/// selected for `WorkspaceTemplateBinding`; for `WorkspaceTemplateBindingNew` the binding removed
/// again and a new one's draft opened from OrderRepository's card to Repository's, Apply pressed
/// with T still to pick.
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

/// In the sample class model, Order's composition to OrderLine named contains, its OrderLine end
/// `line` at 0..1, its Order end qualified by lineNo : Integer, selected with the qualifier editor
/// open on lineNo; or, `refused`, a second lineNo applied there and refused (AR-127).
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

/// In the sample class model, Order's total() and PricingService made leaf, PricingService final
/// too, CardPayment given an amount that redefines Payment's, and Payment selected with its
/// attribute editor open on amount after No redefinition was refused there, as a click on it
/// leaves the editor (AR-138).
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
    // Order, PricingService, Payment and CardPayment in sight, so `{leaf}` reads on Order's total()
    // and `{final, leaf}` after PricingService's name.
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 0.75;
    shell.canvas.pan = egui::vec2(20.0 - 560.0 * 0.75, 40.0 - 80.0 * 0.75);
    Ok(())
}

/// A package, Commerce, with Order, Customer and Payment on its class diagram; Order selected.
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
    // The model's root package, which holds it, open too.
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    Ok(())
}

/// The package Services with its class diagram, Library services, and its use case diagram, Member
/// services, open with a note on it, the Diagrams explorer showing. Gives Services.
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

/// Opens the list `menu` of the element selected in Properties, which would end it as one of the element
/// shown before.
fn open_list(shell: &mut Shell, menu: archforge_shell_api::notation_ui::MenuId) {
    let selected = shell.session.as_ref().and_then(|s| s.doc().uuid(*s.view().selection.first()?).ok());
    (shell.panels.editors_for, shell.panels.menu) = (selected, Some(menu));
}

/// In the package `services` the package Loans, the class Desk and the actors Member, selected, and
/// Student member, with Services open in Models. Gives Member.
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

/// The actor `member` described and selected, and two packages Counter, each in a work package whose name
/// begins as the other's does.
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

/// The use case diagram open shows the actors of the package `services`, `member` selected and linked to
/// the diagram's note, and one more with a name too long for its three lines.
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

/// What a use case diagram may be of, beside the package `services`: in it the classes Desk, with Drawer
/// nested in it, and Loan, the association class Booking between the two, the interface Catalogue and
/// packages one in another; in Shop another class Desk. Desk and Drawer have a use case diagram each.
/// Gives Desk, selected, and its row in New diagram's Context.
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

/// The root package's class diagram with Customer and two packages, Sales and Billing, each with
/// its own diagram; Sales holds Order, OrderLine and a package Payments. Sales is selected, or,
/// `inside`, its diagram is open.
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
        // Each package's own diagram, named like it and its default (AR-581).
        let own = run(session, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": p, "name": name }))?;
        if name == "Sales" {
            (sales, inner) = (p, own);
        }
    }
    // Sales's own diagram, which its card shows as a thumbnail (AR-113): two classes with their
    // attributes, the association between them, and its own package Payments with a class.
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

/// The diagram open, a package's own, showing the package's Effective contents as its toggle enters
/// them (399-A), with the path the band shows already published, as the package's result reads it.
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

/// Sales, its own diagram open, merging Shared, a package under the root whose Order has currency:
/// Sales's Order and Shared's are one result (399-D). With `placed`, Shared has its own diagram,
/// its default, with its Order on it (399-H).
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

/// Shared's Order on two diagrams, neither Shared's default (399-I, FigCraft E12): Shared's own
/// diagram, its default, without it, then Shared details, Shared's, and Integration detail, the
/// root's, each with it.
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

/// FigCraft's E2 fixture, as the effective tests' `whole_package` builds it, its own diagram Sales
/// overview open: Sales holds Order, with placedAt : Date and total() : Money, placed on Sales
/// overview, and Invoice, with number : String, placed nowhere; Sales merges Shared, whose Order
/// has id : Integer, and imports Finance, which holds Money with amount : Real; Date is the root's
/// own primitive type. Each Order holds a constraint `positive` with its own expression, one check
/// UML cannot evaluate (399-E2). For E3, Sales and Sales overview alone; for E8, Shared's Order
/// also on Shared's own diagram, Shared overview.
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

/// Selects the result of the open tab's scene whose card is named `name`, as a click on the card
/// would (399-C2), and draws the frame that shows it in Properties (399-D).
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

/// Presses Open editable source on the Order of the package named `package`, a source of the result
/// selected (399-H), and draws the frames that show where it went.
fn source_opened(harness: &mut egui_kittest::Harness<'static, Shell>, package: &str) -> Result<(), String> {
    let order = class_in(harness.state(), package, "Order")?;
    versions::click(harness, &format!("workspace.canvas.effective.source.{order}.open"))?;
    for _ in 0..3 {
        harness.run();
    }
    Ok(())
}

/// The class named `name` in the package named `package`.
fn class_in(shell: &Shell, package: &str, name: &str) -> Result<archforge_mof::Uuid, String> {
    let store = shell.session.as_ref().ok_or("the sample needs a session")?.doc();
    let held = |o: &archforge_mof::Obj| {
        let holder = store.container(*o).ok().flatten().map(|(holder, _)| holder);
        holder.is_some_and(|h| archforge_core::name_of(store, h) == package)
    };
    let class = |o: &archforge_mof::Obj| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(store, *o) == name;
    store.alive().find(|o| class(o) && held(o)).and_then(|o| store.uuid(o).ok()).ok_or_else(|| format!("the sample needs {package}'s {name}"))
}

/// The chooser's screens after a row is picked (FigCraft E13 and E13b).
const CHOSEN: [Screen; 2] = [Screen::WorkspaceEffectiveSourceChosen, Screen::WorkspaceEffectiveSourceChosenIntegration];

/// Picks the chooser's row of the diagram named `diagram` (399-I), and draws the frames that show
/// where it went: that diagram, active.
fn source_chosen(harness: &mut egui_kittest::Harness<'static, Shell>, diagram: &str) -> Result<(), String> {
    let store = harness.state().session.as_ref().ok_or("the sample needs a session")?.doc();
    let named = |o: &archforge_mof::Obj| store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM) && archforge_core::name_of(store, *o) == diagram;
    let d = store.alive().find(named).and_then(|o| store.uuid(o).ok()).ok_or_else(|| format!("the sample needs {diagram}"))?;
    versions::click(harness, &format!("workspace.canvas.effective.chooser.row.{d}"))?;
    // The pointer leaves the window, so no control shows it hovered.
    harness.event(egui::Event::PointerGone);
    for _ in 0..3 {
        harness.run();
    }
    if harness.state().canvas.active == Some(d) { Ok(()) } else { Err(format!("{diagram} did not open")) }
}

/// Draws frames until the open tab shows the scene of its Effective contents, fitted into view, as
/// UML's worker answers (399-C1); fails after ten seconds.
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

/// Draws frames until the open tab's Effective contents no longer read as updating, as UML's
/// worker answers: empty, failed, or a scene; fails after ten seconds.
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

/// UML's effective worker for `screen`, its jobs run on the thread that asks before the request
/// returns (craft-host's `InlineJobs`): UML's resolver, or for the Limit and Failed screens the
/// result-records limit reached and the deadline passed. The worker the app makes runs each job on
/// a thread of its own, whose answer wakes the window whenever that thread finishes: here, at any
/// step of the `Harness::run` going then, the one after a press that asks (the toggle, Return to
/// Effective contents) among them, which then needs more steps than the harness allows. Answered on
/// the frame that asked, a result is published on the next, however loaded the machine is.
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

/// UML's worker from here on holding every request until it is cancelled, so a tab asking stays
/// updating (FigCraft E4, E8). It waits on the cancel flag in short sleeps, never spinning, and
/// gives up after a minute. Its jobs keep a thread of their own, unlike [`effective_inline`]'s: one
/// waits for a cancel only a later frame gives, and a job cancelled never wakes the window.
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

/// Whether the active tab shows its Effective contents updating over the last scene drawn, as a
/// change makes it; an error naming how it stands otherwise.
fn effective_refreshing(harness: &egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    use archforge_shell_api::effective::{Showing, Standing};
    let tab = harness.state().canvas.active.ok_or("no tab is open")?;
    match harness.state().canvas.effective.get(&tab).map(|v| &v.showing) {
        Some(Showing::Effective { reading: Standing::Updating { last: Some(_) }, .. }) => Ok(()),
        other => Err(format!("the active tab is not refreshing over its last scene: {other:?}")),
    }
}

/// A second UML structure diagram of Sales, the package selected, named Sales overview: Sales's own
/// diagram stays its default (AR-584).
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

/// Two packages of other branches placed on the open diagram, the root's, under Sales and Billing
/// (AR-565): Archive in Operations, and one in a long branch, whose path folds at its front.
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

/// A package Archive placed on the open diagram after Customer, its card over Customer's (AR-570),
/// whose preview Customer lies wholly inside; and a class Invoice partly over Sales's preview
/// (AR-571).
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

/// Sales and Shared, each holding Order with the attribute id : Integer, and Shared's diagram Shared
/// details showing its Order; Sales merges Shared, and Shared merges Sales back, stored as a project
/// from an earlier version or edited by hand may hold it, which no edit makes (AR-632). The project
/// is opened again from that model, as a project so stored opens, on Shared details.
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

/// Three packages placed on the open diagram, the root's, under Sales and Billing (AR-583): Fresh
/// with no diagram yet; Lost with a diagram of its own but, as no command leaves it, no binding
/// naming its default; and Foreign, whose binding names Lost's diagram. The project is opened again
/// from that model, as a project saved so opens. Gives Lost's id.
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
    // Saved, so it closes without asking.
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

/// A schema and two packages, Orders inside Sales, each with its diagram; the Orders diagram open
/// in the Diagrams explorer, which groups them by kind.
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

/// A diagram of each type of a UML structure diagram (AR-961): the package diagram Sales showing
/// its packages Orders, Billing and Shipping, Orders importing Billing and Shipping depending on
/// Orders; the class diagram Orders showing Customer, Order and OrderLine, Order with its
/// attributes, joined by associations; and the object diagram Orders at checkout, empty. Opens the
/// one of type `ty`, nothing selected, with the Diagrams explorer and Properties, which show its
/// type.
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

/// Over the Diagrams explorer's sample, a second diagram of Sales, Sales details, and the
/// default-deletion dialog opened on Sales, Sales's default, as Delete on its row opens it.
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

/// A package, Billing, on its class diagram: ReviewInvoice new with its first operation, Invoice
/// as tall as its members, Order made shorter by hand than its members need, Payment shorter than
/// its header and a row.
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
    // The model's root package, which holds it, open too.
    if let Some(root) = shell.session.as_ref().and_then(|s| archforge_uml::commands::root_package(s.doc()).and_then(|r| s.doc().uuid(r).ok())) {
        shell.explorer.expanded.insert(root);
    }
    archforge_ui_egui::canvas::open(shell, diagram);
    Ok(())
}

/// A package Payments on its own class diagram: the interface Payable with an attribute and two
/// operations, Refundable specializing it, and the class Invoice with a directed association
/// "settles" to it; Payable selected, its Properties shown.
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

/// A package Orders on its own class diagram: the enumeration OrderStatus with the literals Placed,
/// Paid, Shipped and Cancelled, the enumeration Priority with none yet, and the class Order whose
/// attributes they type; OrderStatus selected, open in Models, its Properties shown.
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

/// A package Payments on its own class diagram: the data type Money with the attributes amount and
/// currency and the operation add, Price specializing it with a tax rate, and the class Order whose
/// total and refund it types; Money selected, open in Models, its Properties shown.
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

/// A package Catalog on its own class diagram: the primitive types Sku and Gtin, Gtin specializing
/// Sku, and the class Product whose sku, gtin and price they and a built-in type type, and whose
/// operation find takes a Sku; Sku described, selected, the package open in Models, its Properties
/// shown.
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
    // Sku's description, kept as a comment it owns (AR-186), shows under its name in Properties.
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

/// OrderStatus's card at a working zoom near the canvas's top left, with a literal's draft row
/// open at its end and "Returned" typed in it.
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

/// A package Payments on its diagram: the interface Payable with two operations, realized by the
/// classes Order, beside it, and Invoice, below it; Order's realization selected, Properties
/// shown.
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
    // Order and Payable side by side, the same height, so Order's line runs straight; Invoice under
    // Payable, its line straight up.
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

/// A package Reviews: the classes Customer and Product side by side, the association class Review
/// between them with its attributes stars and text and its operation publish, its card above its
/// line's middle; Review selected, its Properties shown and the package open in Models.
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

/// A package Orders: the class Order with `id : Integer {readOnly}`, a derived `total : Money = 0`,
/// `status : OrderStatus = Placed` and `lines : OrderLine [1..*] {ordered}`, and the operations
/// `create() : Order`, static and so underlined (AR-136), and `place()`; the data type Money,
/// the enumeration OrderStatus and the class OrderLine, Order associated with it, its end at
/// OrderLine `/items 0..* = none {ordered}`. Order selected, the attribute editor open on total in
/// Properties, the package open in Models (AR-126).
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
    // A static operation, underlined on the card (AR-136).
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
    // OrderLine's middle level with Order's, so the line between them runs straight.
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

/// How far the user manual's class-model guide has come in `screen`, from 1 (the first classes)
/// to 12 (the finished model); none for a screen that is not the guide's.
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

/// The user manual's class-model guide as it stands after `step` (see [`guide_step`]): one
/// diagram, Commerce, of the root package, built up as the chapter builds it, with the screen's
/// selection, open menu or draft row, and the view on the cards the step is about. Nothing is
/// saved yet, so the status bar shows unsaved changes, as the reader's own window does.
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
    // What each step selects, and every card with its place, width and height.
    let mut selected = None;
    let mut cards: Vec<(String, f64, f64, f64, f64)> = Vec::new();
    let (w, _) = archforge_uml::CLASS_SIZE;
    let mut order_rows = (0, 0);
    let mut customer_rows = 1;
    let mut status = String::new();
    let mut status_literals = 0;
    let mut places = String::new();
    // The cards the step is about, besides Order.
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
        // Product's middle level with Order's, so the line between them runs straight.
        let (order_height, product_height) = (uml_ui::members_height(3, 1), uml_ui::members_height(1, 0));
        cards.push((product.clone(), 1040.0, (220.0 + (order_height - product_height) / 2.0).round(), w, product_height));
        cards.push((line.clone(), 790.0, -20.0, w, uml_ui::members_height(1, 0)));
        if step == 9 {
            selected = Some(line.clone());
            about = vec![product, line];
        }
    }
    if step >= 5 {
        // The draft row of step 5 needs a slot below the literals there are.
        let slots = if step == 5 { status_literals + 1 } else { status_literals };
        cards.push((status.clone(), 420.0, 500.0, w, uml_ui::literals_height(slots)));
        if step == 5 {
            selected = Some(status.clone());
            about = vec![status.clone()];
        }
    }
    // Step 1's draft row needs a slot on Order's card.
    let order_height = uml_ui::members_height(order_rows.0.max(1), order_rows.1);
    // Customer's middle level with Order's, so the association between them runs straight.
    let customer_height = uml_ui::members_height(customer_rows, 0);
    cards.push((customer.clone(), 0.0, (220.0 + (order_height - customer_height) / 2.0).round(), w, customer_height));
    cards.push((order.clone(), 480.0, 220.0, w + 60.0, order_height));
    for (element, x, y, width, height) in &cards {
        run(session, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": width, "height": height }))?;
    }
    run(session, "diagram.connect-all", json!({ "diagram": diagram }))?;
    // The association's name at its line's middle, where drawing it puts it.
    if let Some(p) = archforge_mof::Uuid::parse(&places) {
        let store = session.doc();
        let edge = store.by_uuid(p).and_then(|l| archforge_diagram::views_of(store, l).1.first().copied()).and_then(|e| store.uuid(e).ok());
        if let Some(edge) = edge {
            run(session, "diagram.label", json!({ "edge": edge.to_string(), "kind": "name", "at": "middle" }))?;
        }
    }
    // Order's rules (AR-133): a short one in braces under its card, a long one naming OrderStatus
    // too as a note linked to both.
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
    // Left unsaved, as the reader's project is while they work: the status bar says so.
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
    // The view: Order and the cards the step is about, at a zoom that reads; the finished model
    // whole.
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

/// The user manual's further class-model sections (AR-141): the guide's finished model (step 12)
/// with Properties open again, the screen's feature added as its section adds it, its selection or
/// editor, and the view on what the section is about.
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
    // An element's card on the open diagram.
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
    // A class diagram of the root package, opened.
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
    // Order's rule's braces under its card again, where showing them put them, once the card has
    // grown.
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
    // Order's card made taller for `rows` (attributes, operations).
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
            // Customer a little further left, so the box leaves room for the line's labels.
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

/// Zooms the open diagram to `zoom` with the cards of `elements` centred in the part of the canvas
/// a 1440 by 900 window leaves free beside Models and Properties, above the toolbar and the
/// minimap.
fn guide_view(shell: &mut Shell, elements: &[archforge_mof::Uuid], zoom: f32) -> Result<(), String> {
    let store = shell.session.as_ref().ok_or("no project is open")?.doc();
    let mut bounds: Option<egui::Rect> = None;
    for e in elements {
        let o = store.by_uuid(*e).ok_or("an element of the guide is gone")?;
        // Its card on the open diagram, or its first.
        let cards = archforge_diagram::views_of(store, o).2;
        let open = shell.canvas.active.and_then(|d| store.by_uuid(d));
        let on_open = cards.iter().copied().find(|n| open.is_some() && archforge_diagram::diagram_of(store, *n) == open);
        let n = on_open.or_else(|| cards.first().copied()).ok_or("an element of the guide is on no diagram")?;
        let b = archforge_diagram::grid::bounds_of(store, n);
        let r = egui::Rect::from_min_size(egui::pos2(b.x as f32, b.y as f32), egui::vec2(b.width as f32, b.height as f32));
        bounds = Some(bounds.map_or(r, |all| all.union(r)));
    }
    let b = bounds.ok_or("the guide's view has no cards")?;
    // The free canvas's middle: 700 points wide, its top clear of the path bar, its foot of the
    // toolbar.
    let middle = egui::vec2(350.0, 330.0);
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = zoom;
    shell.canvas.pan = middle - b.center().to_vec2() * zoom;
    Ok(())
}

/// Invoice above right and Product right of Order, each related to Customer, so the straight or
/// plain right-angled way runs through Order; the diagram's lines go around the tables.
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

/// A schema "Shop schema" with its diagram open: empty, as the journey's first diagram; or with
/// Customer and Order placed, the relationship `places` between them and Customer selected, as
/// the design's ER frame.
/// Export skills on the project and on the sample's schema, the schema selected, and File →
/// Generate… open for it.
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
    // The canvas fits the diagram on its first frame; the sample wants the design's 100 %.
    shell.canvas.fit_pending = false;
    shell.canvas.zoom = 1.0;
    shell.canvas.pan = egui::Vec2::ZERO;
    Ok(())
}

/// Party with its subtypes Person and Company on the empty sample diagram, drawn as the design's
/// "Subtypes" card, Party selected.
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

/// The first entity of the empty sample diagram, placed by the Entity tool with its name open for
/// typing, as the design's "First entity named in place".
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

    /// The user manual's guide screens, the walkthrough's twelve and Going further's ten.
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

    /// Every guide screen the release attaches, in both appearances, builds its model and view
    /// and draws its window without a refusal, so a command or a lookup that fails shows here
    /// rather than when the release renders the gallery. The picture itself needs a GPU and is
    /// not taken.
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

    /// Every screen records, in both appearances, the automation ids `offscreen/automation-ids.tsv`
    /// lists under its name, with the same kinds and in the same order, and each id's toolkit id is
    /// the id salted with "automation": moving the registry, or a screen's code, keeps every id
    /// agents and tests find controls by. The list holds every screen of [`SCREENS`] by its name, and
    /// nothing else. Every control a screen reader finds has a name, whether it is recorded or not
    /// ([`testing::unnamed`], AR-899).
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

    /// The picture of New diagram's Context shows its list open at the class it is of: that row is the one
    /// marked, as the control over it says.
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

    /// The picture of the Context removed asks for another and says which class is gone.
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

    /// Every screen whose canvas shows a UML structure diagram at 1440 × 900, whatever its type and
    /// the panels beside it, keeps the minimap and its zoom open beside the toolbar, unless the
    /// screen folded the minimap or shows Effective contents, which show neither (AR-961).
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
                .is_some_and(|k| k.kind() == archforge_uml::STRUCTURE_DIAGRAM);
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
        assert!(checked > 0, "a screen shows a UML structure diagram");
        assert!(closed.is_empty(), "screens without the minimap or its zoom: {closed:#?}");
    }

    /// Each Effective contents screen that draws a result records every card and line of its scene
    /// as a control of its own, each by an id the fixture lists under that screen, so agents and
    /// tests reach a result by its id, not only by what a screen reader says of it.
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
