# archforge-uml

**Purpose.** The UML 2.5.1 metamodel as a metamodel of the MOF core: 242 metaclasses (193
concrete), 622 class-owned properties (73 derived, without a field), 13 enumerations and the five
primitive types, generated from OMG's `UML.xmi` by `cargo xtask generate uml`. Only `lib.rs` is
written by hand.

**Layer.** 7, the notations' layer above the MOF core (4), the shared core (5) and the diagrams (6),
whose project view it joins as `UmlNotation` (use case diagrams of a package, a class or another of the kinds `contexts::KINDS` lists (AR-992), of the kind
`uml.use-case` (`USE_CASE_DIAGRAM`, AR-991), which show actors, each a stick figure (`Tone::Stick`) of `actor_size` whose outline is the figure and its name (AR-1073), and use cases, each an ellipse (`Tone::Ellipse`) of `USE_CASE_SIZE` that is its own outline, whatever owns it (AR-973), and associations whose ends are all of these two (`participations::is_drawn_between_both`, AR-977), and includes, a dashed line with an open arrow and «include» (AR-978), and classes and components, each a system boundary (`Tone::Boundary`, AR-974, see *System boundaries*), and nothing else yet (`USE_CASE_FIGURES`), have no types, are never a package's
default diagram and keep their own name when what they are of is renamed; structure diagrams of a package, of the kind
`uml.structure` (`STRUCTURE_DIAGRAM`; the earlier `uml.class` is no kind any more and refused, AR-551), each a class, package or
object diagram by its type (`STRUCTURE_TYPES`, class the default, kept in core tags by the diagrams' `types`, AR-956), an object diagram arranged as a graph and the others in layers (`layout`, AR-959), classes as plain cards
with their attributes and operations; skills on packages, classes, attributes and operations,
aiming at every class, attribute, operation or association below) and whose commands it adds to (`commands`: `uml.package.{add,
rename, list}`, `uml.class.{add, rename, list}`; `actors::{specs, actors}`: `uml.actor.{add, rename, move, list}` (AR-1071, AR-1072), an actor in a package, moved with its id and its description, no
type and no classifier of an object, a constraint or a nesting, and at an end of no relationship but an association with a use case (see *Participations*), so none of `CLASSIFIERS`; a name told apart from its siblings', whatever the
case; `components::{specs, components}`: `uml.component.{add, rename, move, list}` (AR-974), see *Components*; `use_cases::{specs, all, owned, classifier_owner, subjects, offered, can_be_subject, is_owning_classifier, owner_problem, problem_text, candidates,
possible_owners, OwnerProblem, stranding, owner_removal, OwnerRemoval, owner_kept_by_others, owners_called_as, subject_problem, subject_candidates, SubjectProblem}`: `uml.use-case.{add, rename, move, list, owners}` and `uml.use-case.subject.{add, remove}` (AR-973), see *Use cases*;
`boundaries::{Boundaries, Boundary, Appearance, drawn_inside}` (AR-975), see *Inside a system*;
`participations::{of, between, joining, takes_part, is_drawn_between_both, join_problem, move_problem, subject_problem, associated_goals, Participation, Problem}` (AR-977), see *Participations*; `inclusions::{specs, problem, ends, included, including, Choice, InclusionRule, Kept, Problem, Way}`: `uml.include.add` (AR-978), see *Inclusions*; removing a package or a class goes through `element.remove`, with its views); pure, builds for
the portable target.

**Binding rules.** The metamodel is data read at build time and compiled in; nothing
at runtime redefines it. The XMI is read from the folder `ARCHFORGE_SPECS_DIR` names, outside the
repository, until the owner decides where the files may live; the generated code is committed, so the
repository builds without them, and the gate's `generated` step fails when the committed code is not
what the XMI gives (it says when it skipped because the folder is not there). The spec's comments
are not emitted (`--docs`, off until that decision). The content hash of the XMI is `CONTENT_HASH`.
A refusal a screen can meet has its reason typed for that screen to say in the language chosen; one that
only a command given by hand meets is made as such (`commands::refuse_unseen`), in English alone;
`tests/refusals.rs` fails on one that is neither (AR-1052).

**What the generated code is.** `meta.rs`: `metamodel()` built with the core's `Builder`, the
class and data type constants (`CLASS`, `AGGREGATION_KIND`) and one module per declaring class with
its property constants (`class::OWNED_ATTRIBUTE`, `named_element::NAME`). `classes.rs`: one struct
per concrete metaclass with every inherited stored property as a field (`ClassObj`, with
`Reflect`, typed reads such as `name()`, and typed writes through the store such as
`ClassObj::set_name(store, obj, ..)` and `ClassObj::push_owned_attribute(..)`), and one Rust enum
per enumeration (`VisibilityKind::from_index`, `literal`). `slabs.rs`: `UmlSlabs`. `schema.rs`:
`TABLES` and `JUNCTIONS`, the storage schema as data for the project crate. `report.txt`: what was
read, dropped and skipped, and the 51 derived properties that need a hand-written getter.

**Where the generator departs from the file.** Association-owned ends (328) give no stored
opposite: 180 properties have one, the rest none. Subsets or redefinitions of association-owned
ends (34) are dropped. The one default on a derived property is dropped. Operations (205) and OCL
constraints (449) are counted, not read. Where a class redefines an inherited property (Class
redefines `isAbstract`), the redefining property is the class's: `class::IS_ABSTRACT`, not
`classifier::IS_ABSTRACT`.

**Public API.** `metamodel()`, `universe()`, the constants, the structs and enums, `UmlSlabs`,
`TABLES`, `JUNCTIONS`, `INDEX`, `URI`, `VERSION`, `CONTENT_HASH`; with the feature `testing` alone,
`testing::{unchecked, cards_reached, objects_visited, cards_sized, measured, outlined}` (see *Testing feature*); `UmlNotation`, `ALONE`,
`STRUCTURE_DIAGRAM`, `USE_CASE_DIAGRAM`, `STRUCTURE_TYPES` with `CLASS_DIAGRAM_TYPE`, `PACKAGE_DIAGRAM_TYPE` and `OBJECT_DIAGRAM_TYPE` (a structure diagram's types as their keys, the default first, AR-956), `CLASS_SIZE`, `PRIMITIVE_TYPE_SIZE`, `ACTOR_SIZE`, `OBJECT_MIN_WIDTH`, `OBJECT_SPARE`, `CLASSIFIERS` and `is_classifier`, `specs` (UML's own commands, the one list `registry` and the composed notations take), `registry`, `commands::{specs, packages, classes,
interfaces, enumerations, data_types, primitive_types, literals, classifiers, package_of, remove_elements, removal_refusal, is_a_relationship, packaged_visibility, MAX_NAME}` (`uml.package.set` (AR-607): a package made public or private within its owner, UML's `PackageableElement::visibility`, the one the import resolver reads, a visibility left out kept, only on the `expected_revision` read; `uml.enumeration.{add,
rename, move, list}`: an enumeration in a package, its name shared with the classes and interfaces
there, removed with its literals through `element.remove`; `uml.data-type.{add, rename, move,
list}` (AR-123): a DataType in a package, the DataType metaclass alone, never an enumeration or a
primitive type, its name shared with the package's other classifiers, its attributes and operations
kept in DataType's own lists by the member commands, removed with them through `element.remove`; `uml.primitive-type.{add,
rename, move, list}` (AR-124): a PrimitiveType of the model's own in a package, with no members, its
name shared with the package's other classifiers and, in a package named Types, never a built-in
type's; a built-in type is never renamed or moved; the list says which are built-in), `members::{specs, is_built_in, is_type, attributes, operations, parameters,
parse_multiplicity, MultiplicityError, literal_owner, literal_clash, MAX_LITERALS, BUILT_IN, TYPES, MAX_PARAMETERS, MAX_BOUND,
NO_ENUMERATIONS, NO_CLASS}` (`uml.class.{set, get}`, `uml.attribute.{add, set, move}`, `uml.operation.{add, set, move}`,
`uml.literal.{add, rename, move}`: an enumeration's literals at a place asked for or the end, their
names told apart within their enumeration whatever the case, at most `MAX_LITERALS` (256, as ER's
enum types) in one, a place past the end refused, removed
through `element.remove`; `uml.type.list`; a type is an
element's id or a built-in type's name, Integer, String, Boolean, Real or UnlimitedNatural, made in
the package Types the first time it is used and never twice, a built-in name always meaning the one
in Types; a multiplicity is typed, `0`, `1`, `0..1`, `*`, `1..*`,
`2..5`, and one that does not read is a `MultiplicityError` naming why, its `fault` typed as `Reason::MultiplicityUnread` for an interface to say; members are removed through `element.remove`), `figures::{card, line, ends, text_slots, slot_text, attribute_text, member_text,
operation_text, multiplicity, visibility, is_static, is_abstract, member_ends, navigable, grow_cards, grow_node, object_size, actor_size, fitted_size, link_title, link_object_reach, MAX_CARD_ROWS}` and
its value formatter `figures::{visibility_mark, bounds, multiplicity_text, modifier_text, stereotypes, stereotype_keywords, row_text,
kind_keywords, Bounds, PropertyValues, OperationValues, MAX_PARAMETERS}` (AR-669: a member's row, an end's role and text, a
multiplicity and a classifier's stereotype keywords written from plain values, which the cards fill from the model and effective
rendering can fill from elsewhere, so both write the same text; `applications::keywords` and `modifiers::suffix` write through it) (UML's `Notation::depth`
says a package's card is drawn and hit under the diagram's other figures, AR-570, and a system boundary under its lines too, AR-974; `grow_cards`
grows a classifier's nodes to their card's height, never shrinking one and keeping its width, an object's keeping its width too, and
leaves a link object's to the one rule its size follows, which every undoable UML command and a UML element's removal apply once they
ran (`refit::fitting`, AR-946), which every command that adds
or edits a member does in its own step, never by the rows a link object's lines give back (`rows_given_back`), which only the
canvas draws, so that a card is back at its own height once its lines are mended; `grow_node` grows one node so, a plain card only, which `uml.stereotype.set-value`
and `uml.stereotype.show-values` do for the nodes on diagrams that show values (AR-241), while `uml.slot.set` grows an object's on every diagram (AR-953); a class's card with its
members' visibility, type and multiplicity, abstract names slanted, static members underlined; an interface's and a data
type's the same under `«interface»` and `«dataType»`; a primitive type's `«primitive»` over its
name and no compartment; an object's, an InstanceSpecification that is an object and never a link or
a stereotype's application, its title `don : Person` under Object, its slots in one compartment, in the object's order, none when it holds no slot: a row
`name = "Don"`, `^age = 42` for a feature no classifier of the object owns, `age : Integer = 42` where its diagram shows the
type, from the card's inset, its `value_at` saying where the value starts, so a narrow card shortens both and hides neither (AR-953), its new node
a quarter wider than the title by `object_size`, worked out without a font (AR-942), and as tall as its own rows (`own_card`), but a link
object's at its `fitted_size`, the one size its card is placed, connected, disconnected, unplaced beside and grown to: as wide as its
title or its widest own row, whichever is more, and as tall as its own rows, the end rows its lines there give back left to the canvas,
UML's `Notation::fitted_size` (AR-946); an enumeration's with
`«enumeration»` and one compartment of its literals; at most `MAX_CARD_ROWS` rows a card, the rest
counted in its `hidden`; an association's line with its
name, roles, multiplicities, an arrow at every end it navigates to and a diamond at the whole of
an aggregation or a composition; a generalization's triangle; a dependency dashed with an open
arrow; an interface realization dashed in the muted ink to a hollow triangle at its interface; an
association class's line an association's and its card a class's under `Association class`; a link's line its
association's with its ends' names in place of every multiplicity, modifier and qualifier, and its own name underlined in
the line's `title` while exactly one end drawn is adorned, by a mark or a name, an n-ary link's a diamond whose title
follows the legs its diagram shows, AR-965; a link object's line its link's with no `title`, which `link_title` gives and
`line_on` writes where its card is not drawn, and its card an object's under `Link object`, its ends' slots no rows while
its line is drawn there, an end of another shape than one slot naming one object (`links::EndShape`), as a file may give, keeping its rows, and one whose object no line
there shows at that end, as a merge may leave it, keeping its row, as does every end while a line of it there has no card of its diagram at either side (`archforge_diagram::drawable`), `link_object_reach` the height its card reaches once its class's attributes have values, `rows_given_back` the height of the end rows its card lists that its line there would say but does not, which the canvas draws the card the taller by, `own_card` the card its node is sized for, those rows left out, AR-946),
`constraints::{specs, constraints_of, context_of, constrained, expression, language, braces, is_context, is_constrainable,
in_model, expression_problem, suggested_form, form_for, shown_on, form_of, note_links, linked_nodes, show, dropped_by, Dropped, Form, BRACES, NOTE,
MAX_CONSTRAINED, NO_CONSTRAINTS}` (AR-133: `uml.constraint.{add, set, move, show, list}`; a Constraint owned by a classifier of the model's own
or a package, naming the elements it constrains in order and stating its rule as an OpaqueExpression of one body and at most one
language, kept exactly as typed and never evaluated; the only refusals an empty expression and an element outside the model,
each with its reason typed for an interface to say, as is every parameter of these commands refused (AR-447, AR-476);
shown per diagram as a node of the kind `uml.constraint.braces`, nested in its element's node, or `uml.constraint.note`, linked
to its elements' nodes by dashed links `note_links` works out from the model, which UML's diagram kind draws; removed through `element.remove`, and a constraint left naming nothing by a removal goes
with it in the same step), `generalization_sets::{specs, is_set, is_generalization, members, sets_of, general, specific,
general_of, sets_for, flags, braces, label, shared_general, Grouping, generalization_name, reconnect_problem, emptied_by,
label_node, place, set_json, LABEL, MAX_MEMBERS, NO_SETS}` (AR-129: `uml.generalization-set.{add, set, place, list}`; a
GeneralizationSet in its general classifier's package, grouping generalizations that all specialize that classifier, each
named once and at most 256, complete or not (isCovering) and disjoint or not (isDisjoint); a generalization may be in several
sets; a member is never reconnected (`uml.relationship.reconnect` refuses it, naming its sets); removed through
`element.remove`, which keeps its generalizations, and a set left with no member by a removal, or by `uml.generalization-set.set`,
goes in the same step; where a diagram shows its label, once moved, a node of the kind `uml.generalization-set.label` nested in
the general classifier's node; the set line itself is the canvas's, worked out from the model), `contexts::{KINDS, kinds_said, takes,
is_context, problem, all, systems, is_system, nearest, is_use_case_diagram}` (AR-992: what a UML use case diagram may be of, in one place that
`diagram.add` and New diagram's Context both read: a package, a model, a class, an association class, an interface, a
component, a use case, an activity, an interaction or a state machine by its exact metaclass (`KINDS`, and `kinds_said` in
words, which the agents' instructions and the manual say too), wherever the model
holds it, but neither the hidden UML library's elements nor what a template parameter owns; `problem` why another element is
none, in words, `all` each in the order of the Models tree, `systems` those of them that a use case diagram may show as a
system boundary and `is_system` whether an element is one (AR-974), `nearest` the one an element is in, itself first, and
`is_use_case_diagram` whether an element is a use case diagram, for the delete dialog to name those that go),
`order::in_models` (AR-973: what an element holds itself in the order Models shows it, the one place that says that order, which
the Models tree and `contexts::all` both read: packages, profiles, actors, use cases, classifiers and components each with the generalization
sets of its specializations after it, literals, attributes, operations, the other generalization sets, objects and links, those of
one place as the model stores them; what Models has no row for, as a state machine, stands with the
classifiers. A list by package, as `objects::instances_of`, is no such list: it gives a package's own before those of the
packages in it), `nesting::{specs, nested,
nested_within, held, held_within, classifier_owner, owner_of, owners, home_package, owner_chain, qualified_name, names_under, classifier_clash,
owner_problem, problem_text, candidates, can_own, can_nest, is_nested, OwnerProblem, OWNERS, NESTABLE, KINDS, NO_OWNERS}` (AR-132:
`uml.nested.add`, `uml.classifier.set-owner`, `uml.nested.list`, `uml.classifier.owners`; a class, an interface, an
enumeration or a data type in a class's, an interface's or an association class's `nestedClassifier`, its home package its
owner's; an owner changed keeping the id, members, relationships and type references; a cycle, an owner of a kind that owns
none, a primitive type or an association class put in a classifier, and a name another classifier of the owner has, whatever
the case, refused with the reason; an attribute or an operation of the owner may share it (AR-208); removing an owner removes what
it nests, their relationships and views, in the same step; `UmlNotation::nested_in` names the owner the canvas ties a nested
card to with a line ending in ⊕, worked out from the model; a card of a nested classifier whose owner the diagram does not show
reads `Order::Priority`), `profiles::{specs, library, in_library, is_metaclass, metaclass, metaclass_kind, metaclass_problem, library_problem, library_refusal, profiles, all_profiles, package_of, stereotypes, profile_of, extensions, extended, properties, extension_ends, metaclasses_of, is_base, applied, applying, home_of, in_scope, available, extends_kind, metaclass_name, element_of, applications_of, stereotype_uses, profile_uses, unapply_uses, leans_on, reaches, moving_uses, removal_uses, extension_uses, values_set, named, uses_named, uses_text, stranding, removal_problem, removal_problem_with, Extension, Application, Uses, UML_URI, METACLASSES, NOT_EXTENDABLE, BASE, APPLICATION_LINK, MAX_STEREOTYPES}` (AR-134: `uml.profile.{add, rename, apply, unapply, diagram, list, uses}`, `uml.stereotype.{add, set, get}`, `uml.package.profiles`, `uml.metaclass.list`; a Profile in a package beside its packages, a profile's name a package's kind; its Stereotypes, each extending metaclasses as UML has it, an Extension in the profile whose ends are the stereotype's `base_<Metaclass>` attribute typed by the metaclass and an ExtensionEnd typed by the stereotype, and owning properties through the attribute commands, typed by a primitive type, an enumeration or a data type, the names starting `base_` kept; the metaclasses Classes of the hidden UML library, an unnamed UML Model at the project's top level known by `UML_URI`, each made once on first use and never changed, shown in no list or type, a command given one refused with `Reason::UmlOwn` for an interface to say; no `Profile::metaclassReference` is stored, since it subsets the composite `elementImport` and a project's rows would list each import twice, which the reader refuses: the extensions name the metaclasses; a ProfileApplication per package that applies a profile, its stereotypes then available inside the package at any depth; a stereotype application an InstanceSpecification classified by the stereotype with Slots for its values and a core Link to its element, found by `applications_of`, and every unapply, removal, dropped extension, stereotype move, element or package move and removal of a property with values set that would strand one refused, the uses named, an element with no name by its kind (AR-807), and typed as `Reason::InUse` for an interface to say, as are a profile applied twice or unapplied where it is not applied, a profile full, a metaclass stereotypes cannot extend yet, unknown, named twice or one too many, an extension end removed and a property removed whose values are set (AR-445), a list of metaclasses that holds something other than names and a stereotype in no profile (AR-449); a profile's diagram a UML structure diagram of the profile, its stereotypes' cards `«stereotype»`, its metaclasses' `«metaclass»`, an extension's line ending in a filled triangle at the metaclass), `applications::{specs, stereotype_of, is_application, sits_as_application, all_stereotypes, applied_to, application, keywords, element_problem, offer, choices, apply_problem, apply, slot_of, values, is_set, value_texts, shown, read_values, set_values, value_rows, reshape_refusal, literal_refusal, values_shown, accepted, bounds_text, Offer, ValueProblem, MAX_APPLIED, MAX_VALUES, VALUES_TAG}` (AR-135: `uml.stereotype.{apply, unapply, set-value, show-values, list-applied, applicable}`; an application's instance at the project's top level beside the hidden library, so moving or handing up its element never moves it; a stereotype applied to an element of a metaclass it extends, or one specializing it, whose profile a package around the element applies, each once; values typed as text and read by the property's type as a default is, held to its multiplicity and uniqueness, kept in a Slot only when set, so a default is never a value; a property whose values are set kept from a new type, bounds they break or uniqueness one set twice breaks, and a literal a value names kept, each of these refusals and every value refused typed for an interface to say (AR-458), as is every parameter of these commands refused (AR-473); cards writing the stereotypes in place of the kind's word, a keyword kind keeping its keyword, members' rows and lines before their text; a UML structure diagram's choice to list the values, kept by the one core tag `VALUES_TAG` listing such diagrams), `objects::{specs, is_object, objects, instances_of, classifiers_of, title, header, specification, value_words, slots, object_of, slot_text, slot_names, row_name, removal_refusal, named_refusal, slots_losing_values, retype_refusal, MAX_CLASSIFIERS, NO_OBJECTS}` (AR-962: `uml.object.{add, rename, move, set, list}`; an object added to a package, named or anonymous with an empty name, its name told apart, whatever the case, from its package's other objects alone, so it may share a class's, and an anonymous one never clashing; its classifiers, in order, any of the model's classes, abstract ones among them, interfaces, data types, enumerations, primitive types, the built-in ones among them, and association classes, none twice and at most `MAX_CLASSIFIERS`, given as ids or the `{id, name}` items `uml.object.list` gives back; a stereotype, an association, whose instance is a link (AR-964), and any other element refused typed as `Reason::ClassifiesNoObject`, a template parameter's classifier as `Reason::ParameterElement` and a UML metaclass as `Reason::UmlOwn`; moved keeping its id, name, classifiers and slots; reclassified by `uml.object.set`, a slot of a feature only the classifiers it had have, owned or inherited, going with them when empty and refusing the change while set, typed as `Reason::ObjectsSet`, and the change refused too while an object's slot names it as an instance of a type it would no longer be, typed as `Reason::SlotNames` (AR-955); removed by `element.remove` with its slots, an attribute or a classifier named in the same removal going with the objects that set it or that it classifies, and a stereotype application's instance never removed on its own; an object that goes taking along every value that names it, in whatever holds it, and each slot that leaves without a value, `slots_losing_values` giving for a delete dialog the slots that lose one as some objects go together and stay otherwise, `slot_names` naming each, `don.owner` (AR-955); AR-915: an object an InstanceSpecification a package holds that no association classifies, never an enumeration's literal, a stereotype application or a link of an association, a link object being both (AR-946); AR-948: a classifier an object that stays is classified by, a property an object's slot holds a value of, and a literal a value in such a slot names, whatever classifies the object, kept by `element.remove`, an object's empty slot going with its property in the same step, each refusal naming the objects while at most two are told apart and saying what to do first, clear the value (AR-952), or change it in the file where no command reaches it, as a literal's or that of an instance no package holds, typed as `Reason::ObjectsClassified`, `Reason::ObjectsSet` or `Reason::ObjectsName`; such a property retyped, narrowed or made unique by any edit, what its values then have wrong a finding of `object_findings` (AR-939); a literal's slots, which a file may give it, kept as an object's are, the literal named as a literal, after the objects, and never counted as an object or an application; an association's end or a qualifier such a slot holds a value of kept as an attribute is, by `uml.association.remove-end`, an empty slot going with the end, and an end kept by `uml.association.reconnect-end` and `uml.relationship.reconnect` from another classifier; a unique property's values told apart by what they are, an instance by itself, never by their text; AR-969: an object's header, its name then its classifiers, `don : Person`, `: Person` anonymous, `:` anonymous and unclassified, its name alone unclassified, which its row in Models and its card say, both from its one `title`, and a slot's text, its feature, ` = ` and its values as a card writes them, `name = "Don"`; AR-970: a classifier's instances, the objects that name it among their classifiers, never a specializing classifier's, a stereotype application or a literal, by package in Models' order then in each package's order, found from the classifier's referrers, and `uml.object.instances` giving them with their header and package, a classifier refused as a classifier list refuses one; AR-926: an object's value, UML's own `InstanceSpecification::specification`, set by `uml.object.set`'s `specification` as text read by `values` in the form of its first classifier that reads it, in their order, and typed by that one, so it conforms by construction, a String's text without quotes, a literal by its name, an expression's text for another classifier and for an object of none, an empty text clearing it and one left out keeping it, a value of none of them refused typed as `Reason::SpecificationUnfit`, too long or past a whole number's limit as `Reason::Values`, and a reclassification that leaves a kept value of none of the new classifiers, by `instance_of`, read again in theirs or refused alike, one undo step with the classifiers; `uml.object.list` gives it as typed, `specification` reads it and `value_words` gives it as the card writes it, after `=` in the card's header, a new card's width fitting both; a literal it names taken along when the literal goes, as a default is), `links::{specs, is_link, is_link_object, association_of, links, all_links, links_of, link_ends, row_text, add_link, reconnect, NO_LINKS}` (AR-964: `uml.link.{add, reconnect, list}`; a link an InstanceSpecification a package holds that an association or an association class classifies, the latter's a link object that is an object too (AR-946), anonymous, held by the package given or by the package of the object at its first end, with one slot per end in the association's order, each naming its object by one InstanceValue typed by the end's type, and no qualifier value (D6); the object at an end an instance of the end's type: of the type, of a classifier specializing it at any depth or substituting for it (UML 2.5.1 §9.9.22, as a file may have it) or, for an interface, of a class realizing it (AR-955), one object at several ends a link to itself; refused, changing nothing, typed: another element than an association or an association class as `Reason::NotA` with kind `association`, another number of objects than ends as `Reason::EndCount`, an element that is no object at an end, a link among them, as `Reason::NotAnObject`, an object of another classifier as `Reason::EndMisfit`, an end given twice as `Reason::NamedTwice` and at no place as `Reason::NoPlace`, both with kind `end`; an end moved onto another object by `uml.link.reconnect`; listed by package, every package's in Models' order, or by object, each with its association and ends as `{id, name}`; removed by `element.remove` with its slots and values, and taken along, before it, by an object removed that it has at an end; an association a link stays classified by kept, typed as `Reason::ObjectsClassified` with `Instance::Link`, and an end a link has an object at kept by `uml.association.remove-end`, `uml.association.reconnect-end` and `uml.relationship.reconnect`, typed as `Reason::ObjectsSet` with `Instance::Link`, each saying to remove the links first; an end's bounds and uniqueness never asked of a link's slot, which names one object whatever they are; multiplicity and duplicate links unchecked, left to findings; AR-968: a link's text, its row in Models and its title wherever it is named, its ends' objects by name, or header when anonymous, or `?` where none is, a binary link's ends' roles between them, `don —father/son— jim`, `don —/son— jim` with one role, its association's name with none, `don —parenthood— jim`, a dash alone with no name either, `don — jim`, and a link of three ends or more its association's name with its objects, `walk(don, jim, rex)`), `matches::{existing_matches, candidate_json, Kind}`, `relations::{specs, relationships_of, generalization_problem, GeneralizationProblem, is_final, specializations, final_problem, is_leaf, redefiners, redefiner_name, leaf_problem, association_end_problem, association_class_end_problem, realization_problem, RealizationProblem}`
(`uml.classifier.set` (AR-137): a classifier of any kind made public or private as a package is with `uml.package.set` (AR-607), on the `expected_revision` read, never a built-in type; made final, UML's isFinalSpecialization, only while nothing specializes it and never a built-in type, after which no generalization is drawn to it or has its general end moved onto it; and made leaf (AR-138), UML's isLeaf, only while nothing redefines it, `{leaf}` after its name, as a property is with the attribute commands and `uml.association.set-end` and an operation with the operation commands, after which no property redefines a leaf one (`modifiers::TargetProblem::Leaf`, `modifiers::redefines_leaf`); an enumeration specializes only an enumeration, a data type only a data type and a primitive type
only a primitive type, each specialized only by its own kind, a built-in type specializing nothing,
and none of them joins an association; `uml.dependency.add` (AR-696): a client depends on a
supplier, each a package or a classifier of the model in any mix, never the UML library or a
metaclass; a package client owns the dependency, a classifier client's home package does
otherwise; any other end refused typed as `Reason::WrongEnd`, a template parameter's classifier
among them with the kind `template parameter`, an element depending on itself as
`DependsOnItself`, and a cycle of dependencies allowed; two ends, no dependency on itself and
both ends in one model are Archforge's rules, not UML's; a dependency of just that client and
supplier already, matched by `matches::existing_matches` (`Kind`, `candidate_json`; AR-699) by
exact metaclass and the ends' identities in order, never by name, is reused rather than repeated, as
Archforge's rule, not UML's: one is selected (`outcome` `selected`), nothing changed and no undo
step, its name and description kept, several give `choiceRequired` with a null `id`, nothing
changed, until `existing` names one, a choice that no longer joins the two refused as
`Reason::StaleChoice` naming those that do, and none adds one (`created`); every result has `id`,
`outcome` and `candidates`, every match only while a choice is needed and otherwise the one
selected or none; with a `diagram` and its `source` and `target` nodes (AR-700), a new dependency
gets its line there with its name in the same undo step, a match the diagram shows is `selected`
with nothing changed, one it does not show gets its line and nothing else (`appearanceAdded`),
every candidate then says whether the diagram showed it (`shown`), and nodes that do not show the
client and the supplier are refused as `diagram.connect` refuses them, with nothing changed; the
reuse step and its placement are `matches::reuse`, for any `Kind`, through
`archforge_diagram::commands::{placement, check_line, draw_line}`; `element.remove` (AR-698) takes a
dependency whose client or supplier is a package that goes, named or taken along by a package with
no parent, along in the same step, with its stereotype applications and its lines, never moving
that end onto another element, while a nested package hands up the dependencies it holds whose
ends both stay, the uses on what goes, the relationships of the classifiers that go among it
(AR-806), counting for no package's profile applications (`commands::at_packages_going`,
`commands::going_along`, `profiles::removal_problem_with`); `commands::incident_to_packages(store, packages, kinds)` finds the relationships
of the given kinds that refer to a package, for imports (AR-592) and merges (AR-611) to go the same way; a dependency's new
client takes it to the package that owns its dependencies in the same step, as a classifier client
moved or nested elsewhere (`uml.*.move`, `uml.classifier.set-owner`) takes the dependencies it is the only client of; a
dependency's end moves onto a package or a classifier of the model, and `uml.relationship.reconnect` is open
while a package of the model exists; a reconnect checks both ends it leaves, a wrong end that stays said under
`relationship`; a reconnect of a
dependency with several clients or suppliers, or onto an end outside the model, refused; a dependency's
reconnect needs `expected_revision` (`StaleRevision` without it or for another revision), every other
relationship's checks it only when given, and one whose moved end makes it join the single client
and supplier another dependency of just those two ends joins is refused as
`Reason::ConnectionExists`, naming that one, never merged, while one dropped back on the end it has,
its revision and kept ends checked, changes nothing in the model and is selected (AR-697); and
`uml.relationship.rename` is open while a classifier or a package exists; `uml.package-import.add` (AR-589,
`package_relationships::{specs, IMPORT_VISIBILITIES}`): a package imports another package of the model, publicly
(`«import»`) or privately (`«access»`), the visibility required and none other, only on the `expected_revision` read
(`StaleRevision` otherwise); the PackageImport is held by the importing package (`Namespace::packageImport`), selected,
one undo step, and answered with its id, both packages and its visibility; an import of the two packages in that order already,
matched as a dependency is (`matches::Kind::PackageImport`, each candidate's `detail` its `visibility`; AR-602) whatever
its visibility, is reused rather than repeated, as Archforge's rule, not UML's, its visibility never overwritten: one is
selected (`selected`), several give `choiceRequired` until `existing` names one, a stale choice refused as
`Reason::StaleChoice`, each with nothing changed and no undo step, and none adds one (`created`), every result with `id`,
`outcome` and `candidates` as `uml.dependency.add`'s and, for an import selected or added, its packages and visibility;
with a `diagram` and its `source` and `target` nodes, through `matches::reuse` as a dependency's (AR-602), a new import gets
its line there in the same undo step, a match the diagram shows is `selected` with nothing changed, one it does not show
gets its line and nothing else (`appearanceAdded`), its visibility kept, every candidate then has `shown`, and nodes that
do not show the two packages are refused as `diagram.connect` refuses them, with nothing changed; any other end refused as a dependency's is
(`relations::model_end`: `Reason::WrongEnd`, `UmlOwn`, outside the model), a package importing itself as
`Reason::Itself`; imports, and merges, are kept out of `RELATIONSHIPS`, in `PACKAGE_RELATIONSHIPS`, so the classifier relationships'
commands take none; `element.remove` (AR-592) removes an import alone, both its packages and their members staying, and a
package that goes, named or taken along by a package with no parent, takes its own imports and the imports of it along in
the same step, never retargeting one (`commands::at_packages_going`), while a package a nested package hands up keeps its
imports; every import that went counts among the `relationships`; `uml.package-import.set` (AR-590,
`package_relationships::{visibility_of, relationships_of}`) changes an import in place, keeping its id: its visibility and
either end, each left out kept, only on the `expected_revision` read, a new importing package holding it in the old one's
place and, only when an end moves, its line kept on a diagram that shows both its packages, following them, and taken
off one that does not; a move onto the two packages another import joins the same way
is refused as `Reason::ConnectionExists`, whose `relationship` names the kind (`"dependency"`, `"package import"`, `"package access"` for a private import) and
whose `existing` names that one, an import by its packages as its line runs; an import with an end that stays and is no package of the
model refused whatever the change, the visibility alone or nothing included, and a stored visibility no import's
refused while it is kept; `uml.relationship.list` takes a `package` instead of a `class`, its
imports either way and its dependencies, an import described as `package_import` with its packages and visibility;
`uml.package-merge.add` (AR-610, `package_relationships::{MERGE_CYCLE, MERGE_ANCESTOR, MERGE_DESCENDANT}`): a package merges another package of the model, only on the `expected_revision` read; the
PackageMerge is held by the receiving package (`Package::packageMerge`), selected, one undo step; its ends are checked as an
import's (`relations::model_end`), a package merging itself refused as `Reason::Itself`, and the merge rules about the two
packages alone refuse it as `Reason::MergeViolation`, under `merged_package`, naming the rule and the packages by their paths:
`merge.general.C1`, a cycle of merges it would close, the shortest found breadth first over the merges each package holds,
back to the receiving package; `C2`, the merged package holding the receiving one, and `C3`, the other way round, however
deep, the refusal bounded (`MERGE_PATH_BYTES` a path, cut at its start and read from the package upward only that far,
`bounded_path_up`; `MERGE_ROUTE_BYTES` the route, which keeps its first
packages and the receiving package last and counts those left out as `omitted`); then every other merge rule is checked with
the merge stored (AR-627, `merge::check` on a budget of its own, as the model stores it): none of these rules refuses an
edit (owner, 2026-12-03), so a broken one, the merge's own or another merge's of the receiving package, is stored and
answered; only a check that reaches the depth or work cap is refused, as `Reason::ResourceLimit`
(`limits::Resource::word`, the value attempted and the cap), rolled back with no undo step; its answer gives its id, both
packages, `status` (`effective::Status::word`: `noViolations`, `notFullyVerified` or `violations`), `total` and `findings`, the first `MERGE_PAGE` (100) in `findings::order`, each as
`Finding::json` without `inspected`, the revision the call makes being named by no token yet; a merge of the two packages in that order already, matched as an import is (`matches::Kind::PackageMerge`, each
candidate's `detail` its `status`; AR-611), is reused rather than repeated once every check a new one meets has passed, with
`existing`, `selected`, `choiceRequired`, `created` and `Reason::StaleChoice` as for an import, a merge selected or added
answered as above besides, and every answer whose findings pass the first page adds `next_cursor` (AR-628); with a `diagram` and its `source` and `target` nodes, through `matches::reuse` as an import's (AR-870), a new merge gets its line there in the same undo step, a match the diagram shows is `selected` with nothing changed, one it does not show gets its line and nothing else (`appearanceAdded`), every candidate then has `shown`, nodes that do not show the two packages are refused as `diagram.connect` refuses them, with nothing changed, and the validation answered is the same as without a diagram; a merge is among the `PACKAGE_RELATIONSHIPS` and drawn as an import is (AR-612, `figures::{ends, line}`), from
the receiving package to the merged one, dashed to an open arrow labelled «merge», its keyword before its stereotypes and
never translated, with no name; `uml.package-merge.set` (AR-611) changes a merge in place, keeping its id: either package,
each left out kept, only on the `expected_revision` read, a new receiving package holding it in the old one's place, its
lines following its ends as an import's do; the resulting ends are checked as a new merge's, the merge itself left out of
the cycle it is checked for, so a stored merge that breaks C1–C3 is refused, under the parameter of the end that moved or
`relationship`, until a change mends it; a loaded merge's end that stays and is no package of the model is refused under
`relationship`, as an import's is; a move onto the two packages another merge joins the same way is refused as
`Reason::ConnectionExists` with `relationship` `"package merge"`; every other merge rule is checked with the change made, a
change of nothing too, answered as for `.add`, only a check past its limits refused; it answers as `.add` does for a merge added, without
`outcome` and `candidates`; `package_relationships::merge_status` gives a stored merge's validation status, `violations` when
it breaks C1–C3, else its receiving package's merge rules checked over the model as it is now (401-16), through
`package_relationships::Checks` and the view's kept checks, never stored; `notFullyVerified` for one that names no merged
package; `package_relationships::invalid_stored` (AR-631) gives what makes a model an invalid stored model as it opens: every
stored merge that breaks C1–C3, the cycles found in one walk of the merges (their strongly connected components) and which
package holds which in one walk of the packages and their owners, each owner read once, and each named as
`merge_status` reads it, the first hundred in the order of the merges' ids with how many in all, never one that breaks only a rule
about what its packages hold; it is built on `package_relationships::broken_stored` (AR-632), the same check giving the first `kept` of those merges each with its violation, so the invalid-model banner reaches each merge; `revalidation::commit_check` (401-16), the commit check of `registry` and of the product's commands, checks every
change against the merges it affects (those whose packages hold, at any depth, what it changed or placed or a UML element
that refers to what it changed, then every merge reaching their receiving packages through merges): it refuses, about no
parameter, with nothing kept and no undo step, only a merge the change left breaking C1–C3 that the change broke
(`package_relationships::merge_containment` for a package placed under another) and an affected receiving package whose
rules can no longer be checked within their limits, as `Reason::ResourceLimit`; before that it refuses a change that gives two associated
use cases a subject in common (see *Participations*) and one that closes a new circle of includes (see *Inclusions*); a model with no merges does no merge work,
and every other merge rule broken is answered in the status and findings; `uml.package-merge.findings` (AR-628), a query,
lists a page of the merge `relationship`'s findings, checked as `.add` checks them, from the start or from a `cursor`
(`pages::Cursor`, opaque hexadecimal of the session's history, the store's `changes`, the merge's id, the offset and a check),
`page_size` 1 to 100 (`pages::PAGE_MAX`), answering `status`, `total`, `offset`, `page_size`, `findings` and `next_cursor`
while findings follow, the merge rules checked once for all the pages of one model (`archforge_diagram::KeptResult` in the view,
for one history and change count, one per receiving package, the last 8); a cursor read before any change of the store, or in
another session, is refused as `Reason::ExpiredResult` before the merge is looked up, one that is no cursor, of another
merge or past the findings refused under `cursor` (`pages::{current_cursor, offset_in, findings_page}`, which
`uml.object.findings` pages by too); `.add`, `.set`
and `uml.relationship.convert.apply` give the cursor of the page after their first (`package_relationships::merge_validation_of`); `uml.relationship.list` given a `package` lists its merges
either way too, each described as `package_merge` with `receiving`, `merged` and that `status`; `element.remove` removes a
merge alone, both its packages staying, and a package that goes takes the merges it holds and the merges of it along,
never retargeting one, while a package handed up keeps its merges, each counted among the `relationships`;
`uml.relationship.convert.preview` (AR-708, `convert`): a query, nothing changed, previewing an ordinary dependency, a package
import or a package merge converted to one of the other two (`target_kind`, `convert::TARGET_KINDS`), direction kept, the end
drawn from owning the result; the same kind refused as `Reason::SameKind`, a classifier end for an import or a merge as
`Reason::WrongEnd` of the new kind, an import's visibility left out as `Reason::VisibilityNeeded` and one given for another
kind refused, a merge checked by `package_relationships::merge_problem` and then by every merge rule over its receiving
package's merges, the conversion tried in the store and taken back (`convert::tried`, AR-871), answered as
`uml.package-merge.add` answers (`package_relationships::{validated, merge_validation}`), a new merge named by the nil id; it answers the `ends` with their old and new roles, the `final` fields, the
fields `removed` with their values, the `losses` by code and fixed sentence, the `validation`, and a `token` of the
history, the revision, the preview's own number and `convert::digest` of the rest, which applying it recomputes; and its `appearances` (AR-709,
`convert::appearance`, which also takes the survivor 402-K3 chooses, and `convert::appearances_json`): per diagram with its
owning path, the original's line kept with its route, style and the labels the new kind has, a label of a slot only the old
kind has removed with its offset and text and one neither kind has refused as `Reason::InvalidLabelSlot`, a survivor's line
beside it removed with its note links moved (a note linked to both keeping one link), a diagram of the survivor alone left
as it is, a relationship shown twice in a diagram refused as `Reason::DuplicateAppearanceIntegrity`, and the lines before
and after; and the model's references to it (AR-710, `convert::references`, which takes the survivor too, and
`convert::references_json`): its `comments`, each kept by its identity, after a survivor's own; every other reference
(a comment's annotation, a constraint's constrained element) redirected where its field takes the new kind and refused as
`Reason::UnsupportedReferenceMapping` where it does not; its stereotype `applications` kept where the stereotype extends a
metaclass the new kind is, refused as `Reason::InapplicableStereotype` otherwise and as `Reason::ConflictingStereotype`
where the survivor carries it with other values; and the survivor (AR-711): the `candidates`, `matches::existing_matches`
of the new kind between the same ends in the same order, the one chosen under `survivor` (refused as `Reason::StaleChoice`
under `survivor` when it is none of them) or else the only one, several refused as `Reason::SurvivorNeeded`; its `existing`
values, the `requested` ones a new one would take, the `final` ones starting from its own with an import's
`final_visibility` listed under `changes`, and the survivor passed to the lines, the references and a merge's validation;
`uml.relationship.convert.apply` (AR-712, `convert::apply`): the preview recomputed from the same parameters and its `token`
checked first, one of another history or whose digest is not the recomputed one's refused as `Reason::ReviewRequired`;
the new relationship made with a fresh id through `relations::new_dependency`, `package_relationships::new_import` or
`new_merge` (which `.add` makes its own with too), the original's comments, references, stereotype applications and lines
moved onto it, and the original removed through `commands::remove_elements` (`convert::convert`, which the preview tries
too), in one undo step, the new one selected and `mapping` giving the old id and the new, with its `validation` checked as
stored (AR-871); a preview that reuses a survivor (AR-714) writes its final values to the survivor and
moves the same onto it, joining what it holds already, the original's line taking the survivor's beside it, and maps the old id
to the survivor's;
the token applied once (AR-713): each preview's number given and kept with its digest, and each token applied kept
with the old and new ids, in the view's `archforge_diagram::PreviewTokens`, the last 64 of each, never saved; before
anything is recomputed, a token of another history refused as `Reason::ReviewRequired`, a retry, its number and digest both,
as `Reason::PreviewSpent` with those ids, a number not given for its digest, older than the last 64 previews or at or below the highest forgotten
as applied as `Reason::PreviewUnverifiable`, and a token without a preview's history, number or digest as
`Reason::PreviewTokenMissing`;
`uml.realization.add`: a class
realizes an interface, owned by the class, its client and supplier kept in step with its
implementing classifier and contract; reconnected through `uml.relationship.reconnect` and removed
through `element.remove`; `uml.association-class.add` (AR-125): one AssociationClass between two
classes, owning both its ends as an association does, its ends set with `uml.association.set-end`,
its members with the member commands, renamed and moved with `uml.association-class.rename` and
`.move` among its package's classifiers, refused at anything but a class; nothing specializes it),
`templates::{specs, signature, parameters, is_template, is_parameter, template_of, element_of,
parameter_of, is_parameter_element, parameter_element_problem, parameter_element_why, type_scope_problem, kind_of,
constraint_of, default_of, parameter_name, parameter_text, signature_rows, name_clash,
substitutions, binding_of, bound_element, actual_of, users, bindings_to, fits,
parameter_json, parameters_json, can_be_template, Kind, TEMPLATES, MAX_PARAMETERS, NO_PARAMETERS}` (AR-130:
`uml.template-parameter.{add, set, move, list}`; a class, an interface or a data type made a
template by its first ClassifierTemplateParameter, its RedefinableTemplateSignature made with the
first and removed with the last; each parameter owning a classifier of its kind (class, interface,
data type, enumeration or primitive type; value and operation refused as not supported yet, never
converted), named as the parameter, constrained to at most one classifier of its kind, with a
default of its kind that fits the constraint (UML's `isCompatibleWith`), `allowSubstitutable`
false; names told apart across the signature by the shared rule of `names`; its identity, and
what it types, kept across rename, reorder and a change of kind; that classifier types only its
template's own members (`members` refuses it elsewhere) and is never listed, placed or edited as
one of the model's; a parameter a binding's substitution names (`formal`) removed only with that binding, not
changed to a kind or constraint the binding's argument would not fit, nor a template's last
parameter removed while a binding that stays names its signature, nor a generalization or a classifier
removed when a surviving parameter's default or a binding's argument would then no longer specialize
its constraint (`constraint_problem`, which gives the refusal and its reason typed), nor a parameter without a default added to a bound template or a default cleared
that a binding relies on, all checked before anything is written
(`removals_problem`, `last_parameter_problem`); removed through `element.remove`; the card's `template` rows drawn as the signature box),
`bindings::{specs, is_binding, bindings_of, template_of, substitutions, substitution_for, argument, missing,
substitution_text, label, argument_uses, can_bind, binds, problem, Problem, arg_of, arg_fits, Arg,
argument_removal_problem, needs_argument_problem, binding_json, NO_TEMPLATES, NO_BINDINGS}` (AR-131: `uml.template-binding.{add, set, list}`; UML's
TemplateBinding owned by its bound element, a class, an interface or a data type of the template's kind, naming the
template's signature, with a TemplateParameterSubstitution per argument given; a parameter left out uses its default,
one without a default needs an argument, each argument of its parameter's kind and its constraint or one that
specializes it, never a template parameter's classifier; never the template itself, a second binding of one template, or a
cycle of bindings; one of `RELATIONSHIPS`, drawn dashed with an open arrow at the template and labelled `«bind» <T -> Order>`
in its `name` slot, its ends moved by `uml.relationship.reconnect`; a classifier a binding uses as an argument not removed
while the binding stays (`argument_removal_problem`, which gives the refusal and its reason typed); gone with its bound element or its template), `commands::going_with` (the relationships that go with classifiers, an association class's own
among them, the bindings they own, and the bindings to a template), `names::{kind, clash, classifiers, CLASSIFIER}` (AR-208: which elements may share a
name in one owner, as UML has it: two of one kind never, whatever the case; every classifier is one kind, a component one of them (AR-974) and `classifiers` all of an owner's that share those names, a package, a
property, an operation, a parameter, a literal, a generalization set, an actor and a use case each one of their own, relationships and constraints
labels that never clash; the check a project gets as it opens and every command that names, adds or moves an element ask this
one rule, and packages removed together are held to it where what they hand up ends up, against each other too, AR-1000), `claims::CLAIMS` (what a UML model may hold once beside those names, as a merge of two branches keeps it,
`archforge_mof::claims`: a template parameter's name in its template, an object's slot for a feature, one relationship of a
kind between the same two, a stereotype on an element), `claims::RESTS` (a primitive type
called like a built-in one rests on its package, and an extension on its stereotype), `lists::{LISTS, SHARED, LEAVES, INSIDE}` (what two branches may do to each of
UML's lists, `archforge_mof::places`: both add elements, features, literals and slots; a signature, a binding's arguments, an
association's ends, their three lists as one, and a slot's values are one branch's, a data value counting as inside the value that names it),
`qualifiers::{specs, qualifiers, qualified_end, is_qualifier, association_of, name_clash,
qualifier_text, qualifiers_json, MAX_QUALIFIERS}` (AR-127: `uml.qualifier.{add, set, move}`; UML's
`Property::qualifier`, an ordered list of properties an association's or an association class's end
owns, each with a name, a type and a multiplicity; the qualified end's box drawn at its class
(`figures::line` gives its rows in the end's `qualifiers`); a name told apart from its end's other
qualifiers whatever the case, at most 32 an end; never an attribute or a role; kept through renaming
and reconnecting; removed through `element.remove`), `nary::{specs, ends, is_nary, association_of_end, end_type,
leg_ends, default_role, diamonds, node_in, follow_legs, role_problem, MIN_ENDS, MAX_ENDS, DIAMOND_SIZE}` (AR-128:
`uml.association.{add-nary, add-end, remove-end, reconnect-end}`, the last checking an `expected_revision` given; an Association with three to 32 member ends, one
element drawn as a diamond, a node of the association in the diagram's existing node rows, with a leg per end, an edge of
the end's Property from the diamond to its class's card (`figures::line` draws it); a class at several ends when their
roles differ; its ends never aggregations; removing one of three refused unless made binary, which puts a named line in
the diamond's place; `figures::member_ends` gives a binary association's two ends only), `modifiers::{read, apply, set_type, default_text, braces, suffix, Shape,
subsets_candidates, redefines_candidates, redefines_leaf, subsets_problem, redefines_problem}` (AR-126: a
property's default value read by its type, derived, read only, ordered, unique, and the properties
it subsets and redefines, set by `uml.attribute.add`/`set` and `uml.association.set-end`, checked
against UML's rules before anything changes, every default and target refused typed for an interface to say (AR-466, AR-475); the card's and the line's notation, `figures::end_role`
and `figures::end_text`), `values::{ValueForm, Value, ValueError, form_of, parse, text, text_within, show, show_within, make, stored, reread, read_only, ReadOnly, MAX_TEXT}`
(AR-935: a value typed as text, read by its type's form, an Integer's, a Real's, a Boolean's, an UnlimitedNatural's, a
String's, an enumeration's literal or an opaque expression's text, kept as the value specification of its kind and read
back as typed and as a card writes it; a property's default and a stereotype's value read, kept and written alike; a
String's inner double quote typed and written `\"`, every other backslash kept as it is, AR-937; each value specification
typed by its feature's type, a default kept across a type change or an end reconnected following it, and an InstanceValue
read back as `Value::Literal` only when it refers to an enumeration's literal, any other instance as `Value::Instance`,
AR-943; an Integer's or an UnlimitedNatural's whole number past a signed 64-bit number refused as
`ValueError::PastLimit`, naming the limit, AR-944; null a value of its own, `Value::Null`, a LiteralNull no text reads as,
written `null`, and a default a file holds as one kept by every edit that types no text for it; a value no text typed in its
place keeps whole, an expression, an opaque expression in several bodies or a language, a time or duration value, an
interval or, but in an object's slot that takes objects, one naming an object, told by `read_only` with its metaclass and what it says, AR-952),
`slots::{specs, slottable_features, object_type, candidates, listed, Listed, read_values, read_back, read_back_within, converts, set_slot, Item, ReadBack}` (AR-952: `uml.slot.{set, clear, list, show-type, show-path}`; an object's values for
the features of its classifiers; `slottable_features` gives those an object of some classifiers may have a slot for, UML's
`Classifier::allSlottableFeatures`: each classifier's own attributes and ends it owns, an association class's ends, then
what it inherits at any depth, the nearest first, private attributes included and an association class's private ends
left out, without any that another of the same classifier's features redefines, wherever the redefinition sits;
`uml.slot.set` gives an object one feature's values, the feature by its id, or by the name `uml.slot.list` gives it, exactly
and else whatever the case, a link object's end by its `end_name` as an attribute by its name, a feature the object's
classifiers have ranked above one a slot is left over for, which answers only where none of theirs does, a name two features
of one rank answer to at once refused with `SharedName`, naming each, one function giving the list's names and the lookup's (AR-946), each value a
text read by the feature's type as a stereotype's is, as many as its upper bound takes and each once while it is unique,
fewer than its lower bound taken, as an object says what is known of it, or null alone, `[null]`, an explicit null no text
says; a feature typed by a class, an interface or an association class of the model takes objects, as `object_type` says
(AR-955): those `candidates` gives, which Properties lists to pick from (AR-963), the instances of the type by the rule a
link's end has, by package as `objects::instances_of` gives them, each by its id
or by the name it alone has among them, whatever the case, kept as an InstanceValue, so it says the object's name of the day,
one object given twice being one value however it is given; it gives the object's id, the slot's and the values as the list does; the slot is edited in place, it and each value whose
metaclass fits keeping their ids, so a comparison shows the value changed alone, and the values it has already are no
change; refused typed: a feature none of its classifiers has, or one another replaces by redefining it, as
`Reason::SlotRefused` with `SlotRule::NotItsFeature`, a name several have with `SharedName`, two slots for one feature, as a
file or a merge may give, with `HasSeveral`, but at a link object's end, by `uml.link.reconnect` too and even onto the object
there already, with `EndShape(EndMend::Clear)`, its slots taken away by `uml.slot.clear` first (`uml.link.reconnect` refuses
a plain link's end of several slots with `EndShape(EndMend::Redraw)`, the link removed and added again, as no command clears
it), and values that do not fit as `Reason::Values`, no value at all as
`ValueMisfit::Missing`, null beside another as `NullAmongValues` and, for a feature that takes objects, a name or an id
nothing has as `NoObject`, a name several have as `SeveralObjects`, another element as `NotAnObject` and an object of
another classifier as `NoInstance`; `uml.slot.clear` takes every slot of a feature away, one
its classifiers no longer have among them, refused with `HasNone` when there is none; `uml.slot.list` gives every feature an
object may have a value for, in order, with its id, name, owner, type, multiplicity, whether it is inherited, how many slots
the object has for it and its values, null without a slot and each value as `read_back` gives it, its text, `{id, name, value}`
for an object, its header for its name when it has none and `value` the value's own id (AR-951),
or `{kind, text}` for a read-only one, then each feature a
slot is left over for, marked not slottable, and, given a `diagram` that shows the object, whether that diagram is set to show each
one's type, `type_shown`; `listed` gives an interface the same rows, whose values `read_back_within` reads no further than
asked (AR-954); `uml.slot.show-type` has a UML structure diagram show the type of one feature of an object it
shows, or not, refused as `Reason::NotOnDiagram` where it does not show the object and with `SlotRule::HasNoneToShow`
without a slot (AR-953); `uml.slot.show-path` has a UML structure diagram draw one feature's values that name objects it
shows as paths, or list them on the card again, every value or the one `value` gives, the others' paths kept as they are,
answering the edges in `paths`, refused as `Reason::NotOnDiagram` where it does not show the object, with
`SlotRule::LineEnd` for an end of a link object, with `NotItsValue` for a `value` the object does not have for the feature
and, to draw, with `NoPath` when no value asked for names an object it shows and no edge a merge left is there to see to,
and `uml.slot.list` with a `diagram` gives each feature's
`paths` there (AR-951); only an object's slots, never a link's, a stereotype application's or a
literal's; AR-949: a feature a data type with attributes types takes a data value as an `Item::Fields`,
`{"fields": {…}}` with an optional `id`, each field by its name or its id with its values, read into a
`values::Value::Data`, a key that names no field or one twice refused as `ValueMisfit::NoField` with the
fields there are, a misfit inside said by its path, `address.zip`, as `ValueProblem::InField`; `uml.slot.list`
gives it as `{id, fields}`, `ReadBack::Data` by its id, 16 data values deep at most and one deeper as `{id}` alone, so a
circle of them that a file holds ends, and `{"id": …}` alone, an `Item::Held`, gives again
one the slot holds as it is, its fields unread, by the data value's id, the named object's or the value's own, which
tells two values that say the same apart (AR-951), an id the slot does not hold refused as `ValueMisfit::NotHeld`; a data value's id is an `object` the slot commands take, a refusal then naming it from its
holder, `ann.address.street`),
`data_values::{DataValue, data_type, is_data_value, named_by, holder_of, root, held_at, path, outermost_slot}` (AR-949: a
data value kept as UML 2.5.1 keeps one (§9.8.3, §9.9.10), form A2 of the plan: an InstanceSpecification the
Model holds, classified by the data type alone, with a slot per field set, in the type's attribute order,
named by exactly one InstanceValue in its holder's slot; `data_type` gives the data type, never a primitive
type or an enumeration, that types a feature, so a primitive type of the model's own keeps taking text;
written in place where a data value of the same type stands, it and the slots and values of its fields
keeping their ids, and given by its id one a slot holds moves to its new place; a value given anew is a
copy, never shared; every value taken away by a command goes through one helper that takes along each
data value it names at any depth, so none is left behind and no InstanceValue names one that is gone, and
the paths diagrams draw of it (AR-951),
and `element.remove` takes along those of what it removes; a field or a data type a data value sets kept
by `element.remove`, the refusal naming the holder's path, `ann.address.street is set`; `root` and
`path` give the object that holds it and the path to it, which refusals, `object_findings` and the
version comparison say; two data values the same value by their type and fields, so a unique feature
holds one once),
`slot_types::{TAG_MARK, is_key, is_tag, shown_among, by_diagram}` (AR-953: the slots whose type a diagram shows, its layout and never
a property of the slot, kept in a marked core tag per diagram and slot (`archforge_diagram::marked`), named
`archforge.slot-types.<diagram id>.<slot id>`, so two branches' choices for two slots are both kept once merged, and a release without it opens the project and draws the rows without types; a slot
leaves its tags as it, its object, its feature or the last object it names is removed, and undo brings it back; a tag whose diagram is gone is
read by nothing; an object taken off a diagram keeps its types for when it is placed there again),
`slot_paths::{ends, feature, slot_of, joins, is_drawn, any_drawn, all_drawn, paths, stale_paths, role, can_show, any_undrawn, path_text}`
(AR-951, UML 2.5.1 Figure 9.32: a slot's value that names an object, drawn as a path, a diagram edge whose element is the
InstanceValue, from the node of the object holding the slot to the node of the object named, the layout of that diagram
alone and no property of the model; a slot is drawn as a path where its values have such edges, and `uml.slot.show-path`
alone draws them, as `connects` leaves the value out, so `diagram.connect` and `diagram.connect-all` never do;
`diagram.disconnect` takes one away and keeps the value; a value removed takes its edges along; a slot set again moves each
value's paths with that value alone: a value kept, the one given by its own id or else the first that says the same, keeps
the paths it had and no other, a value naming another object keeps its edges, their ids, labels and style, moved onto that
object's card where the diagram shows it and gone where it does not, and a value added after another is drawn where the
value before it is drawn; an edge of a value is its path only while it runs from a card of the slot's object to one of the
object the value names, and one a merge left at another card (`stale_paths`) hides no row, joins nothing and is
neither drawn nor hit, the card drawn past its node for its row, until the next `uml.slot.set` or `uml.slot.show-path` on
the slot runs it between those cards again or takes it away; either leaves one edge of a value on a diagram, the one drawn
already where there is one, with the notes linked to the others linked to it; a card that only ever grows has room for a row
a path said once the path goes, whichever command takes it (`refit`); `role` what an edge is to the cards there,
`archforge_diagram::LineRole`; `ends` a value's two objects, `feature` the attribute written at the target
end, `slot_of` the slot a value drawn as a path belongs to, `joins` whether a path joins two objects on a diagram,
`is_drawn` whether a diagram draws a value as one, `any_drawn` and `all_drawn` whether it draws one or every value of a
slot so, `paths` a slot's edges there, `can_show` whether showing a value there draws, mends or takes away anything,
`any_undrawn` whether a slot has such a value not drawn there, and `path_text` what a comparison lists a path as, its
attribute and its own value, `panes = small`),
`links::{specs, is_link, association_of, links, links_of, all_links, link_ends, end_slots, end_word, end_name, association_text, candidates, row_text,
add_link, reconnect, is_nary, leg_of, Leg, line_ends, offers, Offer, is_link_object, is_end_of, end_held, EndHeld, end_object, EndShape, slots_of_end,
stale_lines, StaleLine, NO_LINKS}` (AR-964: `uml.link.{add, reconnect, list}`; an InstanceSpecification a package
holds and an association or an association class classifies, with a slot per member end naming the object there; `uml.link.add` answers with the
link's id and its `slots` in the ends' order, and `uml.link.list` gives each end's `slot`; AR-965: a diagram draws a binary
link as an edge of the link, and one of three ends or more (`is_nary`) as a node of the link, a diamond, with an edge of each
slot (`leg_of`), a leg by what its slot is alone, whatever it holds, so that a leg whose slot a merge emptied, gave a second value or
doubled is still its link's, selected, drawn and moved by its handle as one, while `diagram.connect` and `diagram.connect-all` draw a new
one by `line_ends` only for a slot naming one object; a reconnected link's line or leg
follows on every diagram, as an association's does, an end that named no object, as `uml.slot.clear` leaves it, set as a direct set from
the object whose card its line is drawn at, its line moved onto the new object's card or taken where the diagram shows none; a link object's card follows its own rows by the one rule
(`figures::fitted_size`) once the command ran: the crate's `cmd!` runs every undoable UML command through `refit::fitting`, and a
UML element's removal sizes the cards it leaves alike, so whatever a command changes that the card lists, a name, a role, a type shown, a value or
a line, the card follows, at a cost that follows the change, never the model: the ops the command recorded (`Store::recorded`) name what it
touched, each is mapped to the link objects whose cards read it, an owner renamed or moved to the cards of the features it holds, an
op on what names a diagram, as the tag listing the diagrams that show stereotypes' values, to the link objects' cards on that diagram, an
object whose name or classifiers changed, its own or theirs, to the cards of each link object whose value names it, a classifier to its
instances through every classifier specializing it, however many, a stereotype application's value, a data value's field among them, to
the card of the element it is applied to, and an end or an end's
type touched to every link of its association, whose ends' names number each other, `Person 1`; and those
cards alone are sized, by what their rows asked in the state before the command (`Store::as_before`) and ask now, an object's card the
command made a link object's from the size an object's card asked (`figures::object_size`), and a link object the
command left an object alone, its association class taken from its classifiers, losing its lines in the same step, its cards grown to
their rows as an object's (`figures::grow_node`); an object's card, which only ever grows, grows alike as an edge of one of its
values goes or moves, whichever command takes it, where its rows then ask for more (AR-951);
one whose rows ask what they did keeps its size, one made larger by hand keeps its room, one the command
sized itself, as drawing a line does, is sized once, and one drawn without its line grows for the end it lists even while another end's shape keeps every line as it was, and an object the end does not take refused under the input that gave it,
`reconnect`'s `(key, given)`: `uml.link.reconnect`'s `object`, `uml.slot.set`'s `values`; `uml.link.reconnect` checks an `expected_revision` given; `offers` gives each association whose ends some objects fit, the objects
in its ends' order, as given when that fits, its `text` how a list of several says it, `father/son` with `father = don, son = jim`,
association classes of two ends among them, by package in Models' order; AR-946: an association class's link a link object, one element that
`is_link` and `objects::is_object` both read, its slots of its class's attributes set and cleared by `uml.slot.set` and
`uml.slot.clear`, which move its line on every diagram when they set an end and keep it as it is, its bends and the notes linked to it,
when they clear one, `link.end.line` at that end until it is set again, which sets it as a direct set from the object whose card the line is
drawn at does, onto the new object's card or away where the diagram shows none; `is_end_of` whether a feature is an
end of a link's association; `end_name` an end as a link object's rows, its slots, `uml.slot.list`, `uml.slot.set`'s `feature` and every
refusal name it: its `end_word`, numbered from 1 among the association's ends whose words read alike, `Person 1`, `Person 2`; its
attributes' bounds and uniqueness asked of its values as of an object's, never of its ends' slots; `end_held` the one read of a
link's end, one slot of one InstanceValue naming an object (`objects::is_object`, never a plain link a file names), or the
`EndShape` it has instead, which `link_ends`, `line_ends`, a link object's card rows and the
findings all read through, and `uml.link.reconnect` and `uml.slot.set` refuse as `SlotRule::EndShape`, with its `EndMend`, at an end of several slots
and write whole at any other; `archforge_diagram::drawable` the two cards a line joins where both its sides are at a card of its own diagram, the one
test of what a line shows at its ends; `stale_lines` a link's lines that end at another card than its end names, each end paired with its
side before an end of another shape is skipped, or at any card, a note's too, where an end is not given yet, or at no card of the line's
diagram whatever the end holds, each with that `card`, or an n-ary link's leg that starts at another card than its own diamond, which
`reconnect` onto that object moves back at that end alone, the leg onto its own diamond, a line it cannot mend there kept as it is; a binary
link's line `reconnect` moves onto another object follows at its other side too onto a card of the object there, nested or not, and keeps
that side where its diagram shows none of it; while a
binary link drawn on a diagram has another end of another shape, `reconnect` writes the end and leaves every drawing of the link as it is,
its bends and the notes linked to it, the line `link.end.line` until that end is set too, which moves it onto both ends' cards; AR-966: `association_text` the association's name or, without
one, its ends as `father/son`, each by its `end_word`, its role or else its type's name, empty when no end has either, and `candidates` the objects `reconnect`
takes at an end, by package as `objects::instances_of` gives them),
`RELATIONSHIPS`, `is_relationship` and `is_association`, and the card's `WORDS` and `PLURALS` for the catalogues. Where an association's two
ends pair a derived end with a stored one, the generator gives neither an opposite: a derived end
keeps no field to keep in step.

**Refusals of a removal** (AR-530). `commands::remove_elements`, the selection's removal
(`element.remove`), refuses an association's end, an element of a kind UML does not remove yet and
a classifier template parameter that is no template's as `Reason::ElementNotRemovable`, naming the
element by its name, or its id when it has none; the English, "{id} cannot be removed yet", is
unchanged. It refuses too what would strand an instance that stays (AR-940): a classifier that
classifies one, as `Reason::ObjectsClassified`, and a generalization through which alone one
inherits a feature its slot holds a value of, as `Reason::ObjectsSet`, an empty such slot going in
the same step. Each names its objects by name or header and its links by their text.

**What a removal reports** (AR-675). `commands::remove_elements` gives an
`archforge_diagram::Removed`: the objects that went, the elements and diagrams a nested package
handed up that are still in the model at the end, the bindings that went, and every relationship
that went, of any kind UML's `Relationship` generalizes (`commands::is_a_relationship`), so the
dependencies at a package that goes count there too (AR-698), as do the imports at it (AR-592) and the
merges at it (AR-611). What a removal will do is not worked out beside it: the delete dialog has the
removal run and taken back (`Session::trial`, AR-992).

**What the canvas asks of a figure** (AR-784), UML answers as a `Notation` from its own
modules: `selects_as` an n-ary association's end as its association (`nary::association_of_end`)
and an n-ary link's slot as its link (`links::leg_of`),
`drawn_selected_with` a qualifier's association, its line and an association class's card
(`qualifiers::association_of`, AR-803), `card_rows_given_back` the rows a line would say but for a
merge: a link object's ends its line does not say and an object's values whose paths were left at
another card, a row a path says never among them (`figures::rows_given_back`, AR-946, AR-951),
`own_card` the card without those rows, told by which lines there say and never by a height
(`figures::own_card`), `line_handles` none for
an n-ary leg, an association class's line beside its card and a slot's path (AR-951), `line_on` a
binary link's line with its underlined name while a slot's path joins its objects on that diagram, the
second name rule, and a link object's by both rules where that diagram does not show its card
(`figures::line_on`, AR-951), `card_on` an object's card without looking for paths on a diagram with
none, `line_role` a slot's path as a row of its object's card, hidden while a merge left it at
another card (`slot_paths::role`, AR-951), `drawn_as_card` no binary
association or link, `depth` a package behind the other cards and a system boundary on the ground, where a larger one lies behind a smaller one, and `is_label` a generalization set
(`generalization_sets::is_set`).

**A package's default diagram** (AR-575). `defaults::resolve` reads a package's one
`DefaultDiagramBinding` (the diagram crate's) and gives `DefaultDiagram::Bound` with the structure
diagram it names, `NoDiagramYet` for a package with no structure diagram, `DoesNotApply` for a
profile or anything else that is no package, or a `BindingProblem`: `Missing` (structure diagrams
but no binding), `Duplicate`, `DeadTarget`, `WrongKind` (no structure diagram) or `WrongOwner`
(another element's diagram, or a binding of something that is no package). It never falls back to
the first diagram found and changes nothing. `defaults::eligible` gives the diagrams a package may
take as its default, its own live structure diagrams in id order, which Properties' Default
diagram offers (AR-584); `defaults::has_eligible` says whether there is one, stopping at the first. `defaults::problems` lists every problem in a store as
a `Diagnosis`, ordered by the owner's id and then the binding's. UML's `open_problems` reports them
in that order as a project opens, as the diagram crate's `OpenProblem` every notation reports in
(AR-782): the element it concerns, a code (`default_diagram_missing`, `_duplicate`, `_dead_target`,
`_wrong_kind`, `_wrong_owner`), the bindings and the diagram it names, and its English words.
`defaults::findings` gives each as a violation of its code's rule in UML's one findings source
(`findings::CONTRIBUTORS`, 396-K), about the package first, each with its display path;
`defaults::fault_of_rule` gives back a finding's fault, which the interface says in its words.
`import_findings::findings` (400-10a2) is the source's second contributor: a stored import of
nothing, held outside the model or, a package import, with an end that is no package of the model
(`ns.import.endpoint`), a package importing itself (`ns.import.self`), an import neither public nor
private (`ns.import.visibility`) and a package's protected or package element (`pkg.visibility`),
each a violation; and, as diagnostics, each candidate `imports::members` excludes, about the
namespace, the candidate, what keeps it out and its imports (`ns.members-distinguishable`,
`ns.shadowing`), unresolved for a namespace the request's work budget does not reach; and, as
unresolved, each candidate no stable answer of an import cycle settles (`ns.unresolved`, from
`Members::unresolved`), about the namespace, the candidate, the cycles' packages and its imports.
`merge_findings::findings` (401-20) is the third: every merge rule's findings over each receiving
package's merges, checked as the merge commands check them, and, for a receiving package whose
check cannot finish (past its limits, or over a model it cannot read), one unresolved
`merge.general.C5` about its merges instead.
`object_findings::findings` (AR-939) is the fourth: what objects and links have provably wrong
against the class model, each a violation about the object or the link first, then its slot, the
feature, the value and what the value names. `object.slot.type` is a value that is none of its
feature's type, `object.slot.upper` more values than its upper bound, `object.slot.unique` one
value twice though it is unique, `object.slot.feature` a slot of a feature no classifier of the
object has, `object.slot.repeated` several slots of one feature, `link.end.type` an object that is
no instance of its end's type, and `link.end.upper` objects that links join to more objects at an end
than its upper bound allows, each counted once where the end is unique and once for each link where it
is not (UML 2.5.1 §11.5.3.1), about those objects, the end and the links. `link.end.shape` is a link's
end with several slots, or one that does not hold one value naming an object (`links::end_held`, the
one read of a link's end), about the link and the end, an end without a slot not given yet and no
finding; `link.end.line` a line of a link that ends at the card of
another object than its end holds (`links::stale_lines`), or, at an end not given yet, at any card,
or at no card of its diagram whatever its end holds (`archforge_diagram::drawable`), or an n-ary link's leg that
starts at another card than its own diamond, about the link, the end, the line, the card at the side
that is elsewhere, or the line itself where it has no card there, what that side should show, which carries the side
(the link itself at a leg's start, the end itself where it names no object yet, else the object
held), and the one that card shows where it shows one, a note showing none (AR-946). A link object is read as a
link at its ends, counted with its association class's other links, and as an object at its attributes,
and said by its ends while it has no name (AR-946). `object.value.type` is an object's own value
(AR-926) that is of none of its classifiers, as a file may hold it, about the object, the value and
what that names; a literal's value and a link's are not asked. The three type rules are unresolved
where the model cannot tell, the value's where it cannot for one classifier and the others misfit: a
value of a data type or of a primitive type of the model's own, an expression, an instance without a
classifier, a type that is a template
parameter or a metaclass; `object.slot.unique` is where only expressions repeat, and
`object.slot.upper` is where a slot of a bounded feature holds an expression and its other values keep
the bound. A missing slot, a link's end's among them, fewer values or links than the lower bound, an instance of a specializing, substituting or realizing class, a literal the type inherits, a number the type has
however it was typed and a value repeated in a feature that is not unique are never findings, so a
partial example has nothing wrong.
A finding's paths name a nested classifier and a member by every classifier and package around it
(`defaults::path_of`, AR-939), as `Shop::Order::Line::price`.
`uml.object.findings` (AR-939), a query, lists those eight rules' findings, of the whole model or,
given a `package`, of what it holds at any depth, read from the same source, a page at a time as a
merge's.
Every finding
carries the revision it was read at (`Inspected`), which the source hands each contributor.
`uml.package.list` and `uml.relationship.list` give each item the findings that name it, read
through `findings::shared`, the thread's one `Source`, which the interface's `findings_at` reads
too: it collects once for a revision while the store's `changes` count stays the same, so a batch,
whose commands share its revision, never reads findings kept from before its own change.
Namespaces are resolved by path, then UUID, so which ones a work budget leaves unresolved does not
depend on the store's order.
UML's `open_step` brings a model from before the root package up to date as a project opens
(owner, 2026-11-04): while it holds packages and no root package, `uml.model.root`, which puts its
top-level packages into the root named after the project as one step that can be undone.
A package's first UML structure diagram is bound as its default as it is made (AR-579): UML's
`binds_default` holds for a package's, never a profile's, so `diagram.add` makes the binding with
the diagram in one undo step; a second diagram, and one of a package that has UML structure diagrams but no
binding (its default `Missing`), bind nothing.
The query `uml.package.diagram` (AR-582, `defaults::entry`) gives `{id}`, the diagram a package
opens to, read through `resolve`, the same target the interface's entry reaches. It never makes a
diagram: a package with no structure diagram yet is refused as `Reason::NoDiagramYet` (by name or
id), an unsound binding as `default.get` refuses it.
The query `uml.package.default.get` (AR-576) answers it for a `package` (a package or a profile):
`{package, state, binding, diagram}`, `state` `bound` with the binding's and the diagram's ids,
`no_diagram_yet` or `does_not_apply` with both null. A `BindingProblem` is refused about `package`
as `Reason::InvalidBinding` with its `BindingFault`, the English naming the package's, bindings' and
diagram's ids and the choice that mends it, or, with no structure diagram of its own to choose
(`own` false), that one is made first (AR-1015). Given an `expected_revision`, it answers only on that
revision of its session, refused as `StaleRevision` on another; it changes nothing and records no
undo step.
The command `uml.package.default.set` (AR-580) chooses it: `package`, `diagram` and the required
`expected_revision`, refused as `StaleRevision` when it is left out or another. The diagram is one of
the package's own live UML structure diagrams, each refusal typed: no package or no diagram given
(`IdEmpty`), an id of no element (`NoElement`), something that is no package or no UML structure diagram, an
ER diagram among them (`NotA`), and another element's diagram (`NotOwnDiagram`, `own` false where the package has none of its own
to choose, AR-1015). The package's one
binding is made as a member of the core's Model, or keeps its id and names the diagram; with
several (`Duplicate`), the first by id is kept and names it and the others are removed, each with
the links that have it as an end (AR-733), as the one explicit choice that mends them, which
`default.get`'s refusal points to. Choosing the diagram the package's one binding already names changes nothing and records no undo step; anything else,
a duplicate mended included, is one undo step. It answers
`{package, binding, diagram, removed, links_removed}`, `removed` the ids of the bindings it removed
and `links_removed` those of the links that went with them, in the order of their ids. A read-only
session, as a version viewed, refuses it before it runs.
Removing a package takes its binding along, with no replacement (AR-577): a nested one hands its
diagrams up and its parent's binding stays; a top-level one takes the bindings of what it holds too.
A nested package that hands up a structure diagram is refused before anything moves while the
package that takes it (its parent, or, when the parent goes too, the first package above the
highest of its ancestors that go, even past one a removed package hands up, which keeps its
contents; owner decision 2026-11-18) has no structure diagram yet or an unsound binding, typed as `Reason::ParentDefaultUnsound`
with that package's name or id, its `BindingFault`, none for no diagram yet, and whether it has a
structure diagram of its own to choose, without which one is to be made first (AR-673, AR-755,
`defaults::handoff_problem`); one that hands up none goes whatever its parent's default, and so
does one inside a package with no parent removed with it, which takes that package along.
A package a profile holds directly, which no command makes but a project's rows may hold, has
the profile as its parent on the way up, and a profile never takes the diagrams itself
(AR-745, `commands::receiver`): when the profile goes, or the package inside it does, nothing
below it is judged, since either takes everything below along. A profile that stays changes
nothing else: the receiver is still the parent, or the first package above all the ones that go,
the walk only going on through the profile to find those, so a package below the profile can be
the receiver, and is judged.
An element that would take along a diagram the binding of an element that stays names (unsoundly,
`WrongOwner`; a nested package hands its diagrams up instead), and `diagram.remove` of a diagram a
binding names, are refused before anything changes, typed as `Reason::DefaultDiagramOf` (AR-578);
`diagram.remove` of a package's own default goes with a `replacement_diagram`, another of the
package's UML structure diagrams, or a `create_replacement`, a new empty UML structure diagram of the package
(AR-641), which its binding names from then on, in one undo step (AR-640).
An element that stays is one outside every element selected and what each holds, and outside the
relationships that go with the classifiers that go (an association class with what it holds); the bindings of
all that goes go before any diagram, so the order of selection does not matter.

**Packages from anywhere in the model** (AR-562). `UmlNotation::may_show` lets a structure
diagram of a package show any package of the model: one of another branch, the root, the diagram's
own package or an owner of it, but none outside the model. Placing one makes an appearance and
never changes its owner. A profile's diagram still shows its stereotypes and their metaclasses
alone. `uml.package.list` gives each package's `path`, the names of its owners from the root down,
as its card's `owner_path` (AR-564). `uml.package.move` changes a package's owner alone (Decision
26, AR-567): every appearance stays where it is under its id, with its notes' links, the default
bindings stay as they were, and none is added to the new owner's diagram.

**Use cases** (AR-973). A use case is a UML `UseCase` that one element owns: a package in its `packagedElement`, or a
classifier of the model in its `ownedUseCase`, which its kind alone decides (`use_cases::is_owning_classifier`: every class
that conforms to Classifier but a stereotype and an association that is no class). What another tool put into a component's own
`packagedElement` is owned by it like one in its `ownedUseCase` (AR-974): one function, `lists_of`, says which lists of an owner hold
use cases, and one added or moved in goes to the first. Never a built-in type, an element of the UML library or a template parameter's. `owner_problem` is the one
answer to whether an element may own it, a stereotype inside it that would lose its profile (`stranding`) among what stands against
one, `problem_text` says why not and `candidates` lists every element that could own one use case, those inside it
with why not, which `uml.use-case.owners` leaves out; the commands that add, move and list owners all read them. `possible_owners`
are those that may own a new one, which the form New use case offers, and `owners_called_as`
gives the owners of one name, among which a row for one is told apart. `owner_removal`
says what deleting an owner would do to a use case it has: the owner is never deleted (the root, Types), takes it along, moves it
up, or stays while the package above has a use case of its name. `owner_kept_by_others` says whether anything else would have that
removal refused, asked of the removal's own checks (`commands::removal_refusal`), which change nothing. A read gives an owner and a subject with its kind in words, `component`
or `state_machine`, by its metaclass where Archforge has no word of its own for it. A move changes the owner alone, and is refused for itself, for an
owner inside it, for a name another use case of the owner has, and where a stereotype inside it would lose its profile. Its subjects are
UML's `subject`, each a class or a component, kept apart from the owner: neither ever changes the other; `offered` is the same link read from
the other side, UML's `Classifier::useCase`, by name and then by id. `subject_problem` is the one answer to why an element cannot be a
subject of a use case, for the command that adds one and for an interface alike, and `subject_candidates` gives it for every class and
component of the model (AR-975). It is no member
of `CLASSIFIERS`, so it types nothing and joins no object, template, constraint or skill, and no relationship between classes, and the
`uml.nested.*` and `uml.classifier.*` commands do not take it. What walks what a classifier holds reads
`nesting::{held, held_within}`, its use cases and its nested classifiers, where `nested` and `nested_within` are the nested
classifiers alone; `nesting::owners` gives all owners of an element from the root down, whichever way each holds the next.
Removing a classifier removes the use cases inside it at any depth with the includes and extends at them; removing a
package hands them up. A use case diagram shows one as an ellipse, `card` giving its name in `Tone::Ellipse` and `outline` the curve, and every
other kind refuses it; a figure is a node like any other, so a move to another owner leaves it as it is.

**Components** (AR-974). A component is a UML `Component` in a package, a system or a part of one: a name, a description, the use cases it
owns and those it offers, and the use case diagrams of it. UML makes a component a class, Archforge does not: it is none of `CLASSIFIERS`,
so it types nothing, holds no members and no nested classifiers, and joins no object, template, constraint, stereotype or
skill, each refused as a component, and no relationship that Archforge makes; an association with an actor or a use case that a
file has is kept (see *Participations*). It shares the names of a package's classifiers, so the classifier commands that add, rename and move
serve it too, and the names Types keeps for the built-in types are kept from it. Only a use case diagram shows one, as a system boundary. Removing it removes what it
owns and its diagrams; a use case it offers loses the link alone; removing a package hands its components up.

**System boundaries** (AR-974). A use case diagram shows a class or a component as the boundary of a system: a rectangle with «class» or
«component», its name and nothing else of it. `figures::is_boundary(store, element, diagram)` is the one answer to whether an element
stands on a diagram so, and whoever reads a node of a class goes by it or by what follows from it: `card_on` gives a card in
`Tone::Boundary` with the keyword as its eyebrow and no rows, so nothing that fits a card to its rows touches one (`figures::grow_node`
and `fitted_size` take plain cards alone); `new_size` gives `BOUNDARY_SIZE`; `depth` lays it on the ground, under every other figure and
every line; and `nested_in` ties it to no owner's node. It is a `Class` or a `Component` by its exact metaclass that the model holds
(`contexts::held`), one nested in a class included, and never an association class, a stereotype or what a template or the library
holds. Its place, size and look are its node's, so the card of the same class on a structure diagram is another node that neither ever
changes. Placing one changes no owner and no subject, and no line of the class is drawn on a use case diagram.

**Inside a system** (AR-975). A use case is drawn in one system at most: that of the uppermost boundary of the diagram that holds the
middle of its figure, its edge included, so of two boundaries one in the other the inner one. The place on the canvas alone decides,
never the node a figure is nested in. `Boundaries::drawn` reads the boundaries of a diagram once, by their drawn bounds, and `around`
answers for any rectangle, one that the model does not have yet too, so it is cheap enough for every frame of a drag. `settled` gives
the place of a figure moved as little as it takes to lie wholly inside the boundary around it, as far as that one has room. Where the
middle would leave that boundary so, it moves the figure sideways alone or up or down alone, the longer way first, and where that
fails too, not at all. `drawn_inside` lists the diagrams that draw a use case inside one system, those of one name and one path numbered.

A system stays a subject as long as a diagram draws the use case inside it: `uml.use-case.subject.remove` refuses it then with
`Reason::SubjectDepicted`, and lets it pass when the figure was moved out or taken off earlier in the same batch. Nothing refuses the other
way round, a use case placed or moved by a command into a system that is no subject of it: an agent adds the subject in its batch.

**Participations** (AR-977). An actor takes part in a use case through a plain UML `Association` of the two, which
`uml.association.add` makes from either one: it goes into the home package of the element it was made from, and its first end is
always the actor's, so that every reader gives the two in one order. `participations::of` reads one whichever end a file has first.
One function answers each question before an edit, for the commands and for an interface alike, as a `Problem` that gives its
English sentence (`why`) and its typed reason (`reason`): `join_problem` whether two elements may be associated, `move_problem`
whether an end may go onto an element, `ends_problem` whether an association may have two ends that it is given together,
`subject_problem` whether a subject would be one that two associated use cases have in common. None of them speaks about two
elements of which neither is an actor or a use case: those keep the rules of an association between classes.

UML lets an actor be associated with use cases, components and classes alone (18.2.1.4), and an actor and a use case join only
associations of two ends. It lets a use case be associated with any other classifier, but never with a use case of the same subject
(18.2.5.6). Archforge makes only associations of an actor and a use case, one for each pair, without a direction or an aggregation;
what it refuses says whether UML forbids it (`ParticipationRule::ActorPartner`, `TwoEnds`) or Archforge does not make it
(`OnlyActorWithGoal`, `Plain`). The associations that a file has beyond that stay, are read, renamed, described and deleted as any other, and
an end of one moves onto an element of its own kind, a class and a component being one kind (`KeepsKind`).

A use case diagram draws an association when each of its ends is an actor or a use case, so also one of two use cases that a file
has: a plain solid line with no mark at either end, whatever the file says of navigability or aggregation. It draws no other
relationship, and the lines of a new one run straight (`UmlNotation::routing`), where a structure diagram's are right-angled.
`UmlNotation::line_problem` is the rule of the ends, which `diagram.connect` refuses by, naming the end
(`ParticipationRule::DrawnBetweenBoth`), and by which `diagram.connect-all` leaves one out.
`participations::joining` gives the associations of two elements, any kind of them, which the Relationship tool draws again in place
of a second one.

`uml.relationship.reconnect` moves both ends of an association in one edit when it gets `other` beside `class`. The check looks at
the pair that results alone: Member and Reserve a book become Librarian and Lend a book though Librarian takes part in Reserve a
book already, where the two moves one after the other would be refused halfway. A refusal is about the parameter of the end that
does not fit, and about `class` when each end alone would.

Two associated use cases never get a subject in common. `uml.use-case.subject.add`, `uml.association.add` and
`uml.relationship.reconnect` refuse it about their own parameter, and `revalidation::commit_check` reads each finished change, a
batch as a whole, so that no other way of writing a subject or an end passes. It looks only at the associations whose ends or whose
use cases' subjects the change touched, and refuses only what was not so before, so a file that breaks the rule opens, takes every
edit beside it and can be repaired. A merge of two branches is not an edit: it keeps what both branches wrote, also where
that gives two associated use cases a common subject, which is then such a file.

**Inclusions** (AR-978). A use case takes in the behaviour of another through a UML `Include`, which `uml.include.add` makes
without a name: the including use case owns it in its `include`, and its `addition` is the included one. Any two use cases
of the model fit, whoever owns them, and a new name, owner or subject changes none of their includes.

One pair has one include in each direction, and no use case includes itself, directly or through others. The latter is UML's
rule `cannot_include_self` (18.2.5.6), the former Archforge's own. One function answers for every caller, the commands and an
interface alike: `inclusions::problem`, whether one use case may include another with one include left out, the one that an edit
moves. Its `Problem` gives an English sentence (`why`) and a typed reason (`reason`): `Itself`, `Again` with the include there is,
or `Circle` with the shortest way back. `Way` keeps the first two and the last of more than four use cases on it and counts the
rest. `Choice::of` holds one end and answers the same for every use case at the other end after one walk of the includes, so a
list of targets costs no more than one of them. Only includes count, and the walk sees each use case once, so it ends on a circle
too.

`uml.relationship.reconnect` moves either end of an include, or both with `other`, as it moves an association's. The include goes
to the use case that includes and keeps its id, its description and its lines. `INCLUDE` is not among `RELATIONSHIPS`, the
relationships between classifiers that a constraint or a structure diagram takes. Only a use case diagram draws one
(`UmlNotation::connects`), from the including use case to the included one.

`revalidation::commit_check` reads each finished change, a batch as a whole, and refuses one that closes a circle with an
include that it wrote. It leaves every other include alone. So a file with a circle, or with one pair twice, opens, takes every
edit beside them and is repaired by moving or removing an include. A merge of two branches is not an edit: it keeps what both
wrote, also where each wrote one half of a circle or both wrote the same pair, which is then such a file. `INCLUDE` is among
`LEAVES`, as an include holds no use case: branches that each move another include to another use case merge.

**Effective results** (AR-642, Decision 13). `effective` holds a receiving package's effective
contents as dedicated read-only records, never model objects: `EffectiveResult` with its `Header`
(the `ResultContext`, `Completeness`, `Status` and the package's display path, each a `Path` of
names, outermost first, joined by `::` as agents read it, 399-L), element and member
`Record`s (each with the display path of its owner and, for a typed element, its type `ty`), `Relationship`s whose ends are `End`s (a record's key, or an element outside the result), `Origins`
(local, imported, merged; not exclusive) and the `Provenance` graph: each `Contribution` of a
`SourceRef` (authored UUID, originating package, `Inspected` revision, the import or merge it enters
by, display path) and the `RouteEdge`s between packages, never an enumeration of paths. Every display
path is a value worked out from the same snapshot, never an identity. `LocalKey` is the one
structural key of a result: role, metatype (`metatype()`), parent key and the sorted, unique UUIDs of its authored
sources, compared, ordered and hashed as the whole tuple; merge results (AR-615) reuse it. Written, it is one
word, its parent's and a dot first, then its role and its sources joined by `+` (`element.<id>+<id>`), the canvas's
automation id of its card or line; the metatype is left out, as a source is one element of one metaclass (AR-889).
`ResultKey` adds the `ResultContext` (project, the working revision by history and revision or a
version by commit, receiving package). `keys::RESOLVER_VERSION` is raised with every change to what
the resolver gives for the same model (5 since records' types and results' status, AR-653); the screens' result cache keys on it (398-J). Neither converts to a `Uuid` or an `Obj`, so no key reaches a
command that edits the model. `counterpart` finds the one result of a newer result with an old key,
none when there is none or more than one. `EffectiveResult::accounted_bytes` counts every record,
string and collection for the caps and the cache, and each key allocation once by its address,
however many record keys, ends, contribution results, resolved types and parents share it, an
unresolved type's alternatives, the display paths they read by, and each finding's inspected
commit. `findings` holds the imports' findings and those of the merges whose results the result
holds. `unresolved_paths` holds, by UUID, where each element an unresolved type names reads, a
source by the display path of the classifier that owns it and a type by its own, read from the
same snapshot (399-E2), and `EffectiveResult::alternatives(record)` gives an unresolved record's
alternatives by them, each source's owner, the receiving one first, with its type's path, or none
for no type; none for a record typed once or untyped. `EffectiveResult::given(record, source)` gives
what one of its sources alone gives it, its type's path or none, as Properties says it under that
source (399-E2).
`effective::pages` (AR-657) pages a result's `members`, `findings` and the `sources` of one result,
1 to 100 at a time (`pages::PAGE_MAX`), in the shape of a merge's findings pages: `offset`, `size`,
`total`, `complete`, the entries and the `next` cursor. Members come by owning path as agents read
it, its names joined by `::` (`Path`'s order, 399-L), then their sources' UUIDs; findings by owning path, then their subjects. A `ResultCursor` binds the result's
`ResultContext` (a shown version's commit included), the request id, the list, for sources the
result they are of, and the offset, sealed in the same hexadecimal and check as `pages::Cursor`
(`pages::seal`/`open`, each kind of cursor in a domain of its own); one that does not read, of
another context or request, or past the list is `Refusal::ExpiredResult` (`Reason::ExpiredResult`),
one of another list `OtherList`, a size outside 1 to 100 `PageSize`. Sources list each route by
which a source enters: the merges and imports from the receiving package to the source's package,
no package twice. Routes are counted where no cycle is reached, so a page costs the graph's edges
and its own routes, never the routes before it; through a cycle they are walked. Every edge spends
from the request's `Budget`, and a list the budget or the depth cap cut short is answered with what
was found, `complete` false, and a cursor where it stopped.
`effective::render(store, result, budget, said)` (AR-672) makes a result's shared `Card`s and `Line`s through
the card formatter, so identical authored and effective values give identical rows: a record's names
and type its own, what it does not hold read from its first contribution's source. Its `RenderMap`
names each card's, row's and line's `ResultKey`, every `SourceRef` of it and its `Origins` (`render::Shown`), by place. A metatype
with no card, and a relationship the package owns with an end outside, is a generic read-only card
(its metatype, name and path) with an `unsupportedRendering` diagnostic; an unresolved type reads
`render::TYPE_UNRESOLVED` in the shell's words (`said`), an absent one shows none. It reads the store only through
the request's `effective::Reader`, a unit per source read, and the figure helpers read that source
through `read::Metered`, the metered side of `reads::Reads` (the store is the other, for authored
cards): each element a reference, a list entry, a referrer or a container reaches is paid for before
it is read, so no helper reads or copies what it has not paid for; an operation's parameters
each paid for before any is read (`Reader::held`, `figures::OperationValues::with`, which keeps each
name to `figures::clip`, no more than its row shows), and builds only
through `effective::built::Built`, which spends a unit per card, row, line, map entry and finding and
one per whole KiB of it, and counts its bytes as `Scene::accounted_bytes` does. A string a card or a
line shows whole (an eyebrow's or a keyword's stereotype names, a name, a path, a role, a source's
path) enters it only through `Built::text`, checked against the canvas bytes and paid for from its
parts' lengths before it is copied; a row reads its default, its braces and its stereotypes only as
far as it shows them (`modifiers::default_within`, `modifiers::braces_within`,
`figures::clipped_stereotypes`). `effective::scene` refuses a view past 5,000 cards, 10,000 lines or
64 MiB (`canvasBytes`, checked as it grows), or one the request's work or time runs out drawing
(`Budget::until`, `deadline`), as `Scene::CanvasLimit { resource, cards, lines, bytes }`, the result
kept; only a cancel fails it.

**A package's own scope** (AR-647, Decision 14). `effective::resolve(store, ctx, limits, budget)`
resolves the package `ctx` names over a snapshot store, reading no diagram or appearance: every
element the package owns, placed or not, as a local element record, and each element's members
(attributes, operations, literals) as member records under its key, a nested classifier as an
element under its holder. A nested package is one record, never entered; the names around the
package are not its members; relationships and an association's own ends are left to the
relationship step (AR-655), an association class kept as a class. Each record has one local contribution
with no route, and every display path (the package's, each record's owner's, each source's own)
is read from the same store. The walk is an iterative worklist in UUID order, an element entered
past the depth limit fails as `Stopped::Limit`, and a cancel stops it as `Stopped::Cancelled`; a
context naming no package is `ResolveError::NoPackage`. Every read of the store goes through an
`effective::Reader` (AR-874), which spends from the request's budget before it reads, a unit for
each element the read reaches: each one a list or the referrers give, the holder a container read
gives (so each level of a path), the element a UUID or a reference names; what is read of an
element it reached, its metaclass, UUID, name, whether it is alive, spends nothing more. Each
contribution, route edge, carrier edge and finding a unit too. The import pass and the merge rules
read with the same budget by their own rules. `effective::resolve_over` resolves through a
`Reader` the caller holds, whose `reads()` count the units its reads spent.

**A package's imported scope** (AR-650). `resolve` then adds the imported members the package
admits (`imports::members_reached`): each identity one element record of Imported origin, its
`names` every name the package gives it (`names_of_member`, so two aliases are two names of one
record; an owned record holds its one name), whatever the number of imports that reach it, with a
contribution for each import it enters by and end of the routes it starts (a package that owns
it, or the identity itself by an element import), its real owner's display path, and its members
after it. Every import edge that carries an admitted identity, onward ones through other packages
included (`imports::Reach`, followed in what each package passes on, budget-ticked), is one route
edge, so `effective::pages::sources` pages the whole route, C→B→A, from a graph, never a list of
paths. `Provenance::carriers` keeps, for each imported record, the places of the edges that carry
it, and `sources` follows only those for it and its members, so it never lists a route through an
edge that brought something else. Beyond the package's own imports only public ones carry a member
onward, and a route back to the package is none of its, so no contribution names a route `sources`
would refuse; each contribution spends a unit of the request's budget, and so does each finding
and each name in its paths. A source page of an imported result reads only its element's carrying
edges, a unit each. A candidate the
package excludes is no record but the imports' finding about it (`import_findings`, with the
store's paths); an import cycle with no one stable answer fails the request as
`ResolveError::UnresolvedNamespaceResolution` with the candidates it leaves unsettled, never part
of a result. The import walk ticks the request's budget, so a cancel stops it too
(`CandidatesError::Cancelled`).

**A package's merged results** (AR-651). For a package that merges others, `resolve` keys its own
scope by the merge contribution graph (`merge::contributions`, read through `Evaluation` over the
request's budget): a receiving element and the merged elements it matches are one record of Local and
Merged origin under the `LocalKey` of all their sources, and what only the merges bring (a merged
element with no match, its members, a copied nested package's contents) a record of Merged origin at
the receiving package's paths, with a contribution for each merged source and route, its package the
merged package the route ends at, at any depth. A merge diamond's shared element is one record with
a contribution by each route. An element reached by an import and a merge is one record with both
origins; what a package both merges and imports is its own, the import adding nothing. The
receiving package's ElementImports stay imports (T2), their targets not merged, and a merge of
nothing brings nothing. `Provenance::carriers` holds, for each root record by its key
(`effective::Carriers`), the import edges it comes by and the edges of the merges that make it, one
list for each package's merges, shared by its results, built once and charged, and counted once
by `accounted_bytes`; a merged source and its members page just those, each carrier edge a unit. A merged relationship is left to the relationship step, as the package's own are. What a merge brings is owned by
the receiving package for its importers: `imports` admits a merged result (`contributions::received`)
as it admits an authored member, its collisions and visibility included (public when one of its
sources is, T5). A result no element of the receiving package matches is an element of its own
(`imports::Candidate::made_by`, the package that makes it): meeting the element it was made from,
or another package's result of it, is a collision, whose finding names the source and the packages
that make them. So an importer of the
receiving package sees the receiving package's result, at its path, by the import and then the merge.
So does an element import of the receiving package's element that its merges make a result of
(AR-873): its route edge ends at the receiving package, so `sources` pages the import and then the merges.
A cancel during the merge part stops the request as `Stopped::Cancelled` (`merge::Failed::Cancelled`).

**A package's relationships** (AR-655, 398-F). Last, `resolve` adds the associations,
generalizations, dependencies (realizations among them), includes, imports and merges that touch the result:
those the package owns, as its own or its merges' result, and those with an end at, or held by, an
element record's source. The imports and merges its routes follow are provenance, not relationships.
Each is a result keyed `Role::Relationship` by its metatype and the authored relationships it is made
of: the merges' result of matching ones (two associations of one name) is one relationship with
every source, its ends the receiving one's. Its ends, in its own order, are `End::Result` with the one element record their
authored element is a source of, so an end at a merged element is the merge's result, or
`End::Outside` with that element when no one record is. Every end a result: drawn. An end outside:
the package's own is a generic read-only member, a `Record` among the elements under the same key
(`LocalKey::metatype` names its kind), never a line nor only a count; any other stays a
`Relationship`, not drawn, listed on the records it touches and counted, no record made for the
outside end. Each source contributes as it enters: a merges' result as its contribution graph
says, any other as what holds it does (the element record its owner is a source of, or the
receiving package with no route, or another package by the routes of the records whose routes end
there, a package none of whose records are in the result by no route and with no origin), and its
origins follow those routes. Every read spends as the `Reader` charges it and each contribution
and route edge a unit; the relationships come in the order of their keys.

**Types, dangling types and status** (AR-653, design "Optional types and merge result precision").
`resolve` checks every merge rule over the merges of each package it reads (`merge::check`, as a
stored model, on the request's budget), which gives the contribution graph, each result's type and
T4's rewrites. Each record that is a typed element has `Record::ty`, a `merge::types::ResultType`:
`Absent` for an untyped element, `Resolved` to a `merge::transformations::Target` (a result's key, or
an authored element outside the merges), or `Unresolved` with each source and its own type, shown
as "Type unresolved", never absent, any type or an invented supertype. A merged result's type is
C6's; one C6 finds a violation in is `Unresolved` too. A record no merge makes has its authored type,
where T4 points it among a merge's results (unresolved where it points nowhere yet), else itself.
Each record knows the merge contexts that made it (AR-874): the package whose merges made it, or
none for an authored element as stored. Records of one key join, their names and origins with them,
and their contexts settle the type whatever order they came in: the merges' contexts settle a record
an authored one joins; two merges' contexts that give it different types (an alias admitting one
element's results of two packages' merges under two names) leave it `Unresolved` with each source's
own type and the finding `merge.integrity.conflicting-results`, never whichever came first. A
type reference to no element fails the request as `ResolveError::DanglingType` with its findings
(`merge.integrity.dangling-type`): a record's own, or any of a merge check's once the result holds a
result of those merges, never an absent type or Not fully verified. The findings of the merges whose
results the result holds join the imports', each once by key, and the header's `status` is
`merge::Outcome::of` all of them as a stored model: a known violation dominates unresolved findings.

**Control methods** (ADR 0006, 398-K1, 398-K2). `methods::METHODS` lists, beside the command table, the control methods
UML answers through the shell's agent hook: `uml.package.effective.request {package, request?}`, `.status {request}` and
`.cancel {request}` (`methods::EFFECTIVE_REQUEST`, `EFFECTIVE_STATUS`, `EFFECTIVE_CANCEL`), and the pages of a ready
request's result, `.members` and `.findings {request, cursor?, page_size = 100}` and `.sources {request, cursor,
page_size = 100}` (`EFFECTIVE_MEMBERS`, `EFFECTIVE_FINDINGS`, `EFFECTIVE_SOURCES`), a page's size 1 to 100, each an
`engine::MethodSpec` that only reads. The composition lists them on UML's part (`archforge_notations::Part::methods`), so the command-line tool
offers their MCP tools before Archforge runs; UML's screens answer them on the effective worker (`archforge-uml-ui`).

**Limits** (400-7, AR-643). `limits` names every cap of one request once: depth 256 and work
2,000,000; an input snapshot's 64 MiB, 100,000 records and 200,000 references; a result's 64 MiB,
50,000 records and 100,000 edges; a view's 5,000 cards, 10,000 lines and 64 MiB; the 10 s `DEADLINE`. A page
holds at most `pages::PAGE_MAX`. `Limits` holds them, the design's by default (`Limits::DESIGN`),
smaller in tests; `Limits::check` refuses a count one past its cap as a `LimitReached` with the
`Resource`, the value attempted and the cap. `Budget::new` spends out of 2,000,000 units and is
never cancelled; `Budget::cancellable` spends out of its limits' work and `tick` reads the request's
cancel flag at least every 256 units, stopping as `Stopped::Cancelled`, which is no limit reached;
`Budget::until` gives it a time, past which `check` and `tick` stop it as `Resource::Deadline`.
The effective resolver checks a finished result against its caps (398-H): `EffectiveResult::records`
(elements, members and relationships), `EffectiveResult::edges` (relationship ends, type references,
contributions, route edges and carrier links) and `accounted_bytes`, paths included, each counted
exactly once its findings are concluded. Every key a result holds is made in one `effective::Keys`
table, the merges' keys among them (`merge::Evaluation::keys`), so equal keys are one allocation
from the start and the account counts each once (AR-874). One past its cap fails the request with
the exact count and gives no result.

**Package merge rules** (AR-613). `merge` is a pure module, like `imports`, that holds the merge
rules' catalogue: `Rule` has one id for each numbered constraint and transformation of UML 2.5.1's
clauses on package merge (`merge.general.C1`–`C8` and `T1`–`T13`, `merge.package`, `merge.class`,
`merge.property`, `merge.association`, `merge.operation`, `merge.enumeration`, `merge.constraint`),
each with the clause and item it comes from (`Rule::clause`, `UML 2.5.1 §12.2.3.3 C1`), and the
design's `merge.integrity.dangling-type` (§7.8.22.5): a reference to a type that does not exist,
never an absent type, and `merge.integrity.conflicting-results` (§12.2.3.3 T4), which only the
effective resolver finds: one element's results of two packages' merges, met in one result, typed
differently. A check ends in an `Outcome`: none found in the checked scope, Not fully
verified, Refused for a proposed edit or invalid stored model for a stored one (`Checking`). A known
violation dominates unresolved findings, and a diagnostic decides nothing. `Outcome::status` gives
the effective result's `Status`: `NoViolations`, `NotFullyVerified`, and `Violations` for both
Refused and invalid stored model; `NotChecked` is a result's status before its merges are checked,
which `effective::resolve` never answers.
An `Evaluation` is made with the revision it reads (`Inspected`), which each of its findings
carries, as every findings contributor's do. It spends each step's work from the request's
`limits::Budget`; reaching the cap fails
it (`Failed::Limit`), for good and whatever it found before, so a check that did not finish never
passes as one with nothing found, and a cancelled request's budget fails it as `Failed::Cancelled`. The merge findings join UML's findings source in a later step.

**Merge matching** (AR-614). `merge::matching` pairs a receiving package's elements with those of
every package it merges (§12.2.3.4): one `Matched` result for each name and exact metaclass (a
profile matches a profile, a package a package), with its receiving and merged elements; an unnamed
element matches nothing. Matching nested packages are matched again inside, at any depth, and a
merged nested package with no match is copied with its contents (T1), so the whole receiving context
is matched, not only its direct members. The results come as a list, the receiving package first and
each holder before what it holds. The receiving packages' ElementImports are kept on their result
(T2), and their targets are not merged unless the receiving package also merges the package that
owns one. On the way, a classifier without a qualified name, or one that another member of its package
cannot be told apart from (a name shared with a conforming metaclass, as UML's isDistinguishableFrom
has it), is a `merge.package.C1` violation in a merged package and a `C2` one in a receiving package;
two nested packages that cannot be told apart leave T1 unresolved. Everything is read in UUID order,
so the answer, its findings and its work never depend on the order the store holds them in. Each
read and comparison spends from the `Evaluation`, each nesting level is entered through
`Evaluation::enter` against the depth cap, and either cap fails it. It changes nothing. C1 and C2
leave associations out, as Archforge's rule (owner, 2026-12-03): an unnamed association refuses
nothing there, while an association class is checked, as a class.

**Merge check** (AR-627). `merge::check` runs every merge rule over a receiving package's merges in
one fixed order: the transformation (matching with the package rules and the association rules' end
mapping, and the dangling types), C4, T5–T13, C6, C7, C8, the property, operation, association,
enumeration and constraint rules, and C5 last. A pair of constraints the property C3 found is not
found again by the constraint C1 (owner, 2026-12-02). The merge commands run it before they answer.
It gives the transformed merges and each result's type by C6, which an effective result's records
take (AR-653).

**Measured** (release, M4 Max): a million UML objects (classes with three typed attributes and
their multiplicity literals), rename p99 well inside a frame; see the test's output.

**Testing feature.** With the feature `testing`, which the crate's own tests turn on, every undoable UML command and UML element's
removal is checked against a full scan of the objects' cards, a link object's among them, as every card was sized before a change's
reach was read from its ops: a card the reach missed, a link object's card sized otherwise than the full scan sizes it, an object's card
that became one included, a link object's card left an object's and not grown to its rows, or a link object left an object alone with a
line, fails the change, naming it, so whatever test runs that change fails (AR-946). `testing::unchecked(f)` runs `f` without the scan on
its thread, for a test that times commands over many link objects. What a change's fit costs is counted on the thread, scanned or
not, a cost a test asserts that no clock sways: `testing::cards_reached()` the cards its reach found, `testing::objects_visited()` the
objects the reach read to find them, and `testing::cards_sized()` each time a link object's card was sized by its own rows, which a
pass over the model's cards does once a card wherever it runs. `testing::measured()` counts each time a UML card was measured where it
is drawn, which a screen's test reads to tell a frame that reads its index from one that measures again, and `testing::outlined()` each
time a figure's outline was worked out. It is never on in a build that ships.

**Tests.** `tests/core_over_uml.rs`: the shared core and UML in one store (a Folder holding a
Package, comments, tags and links across the two, destroy with links and undo, the core's rules, the
sweep). `tests/uml.rs`: the universe builds with the file's counts and the key inheritance and
derived-union facts; a package with a class and a typed attribute behaves as UML says through the
store (both ends of `ownedAttribute` and `class`, containment, `ownedElement`, `ownedMember`,
`attribute`, defaults, destroy and undo); the adversarial sweep over a session of generic commands;
the million-object test (release only). `tests/merge.rs` (AR-613): every rule id in the clauses'
order with its clause and item; a violation over unresolved findings, both checkings and each
outcome's status; a reached work cap fails the evaluation, whatever it found, and the cap itself does
not. Matching (AR-614): nested packages matched inside and others copied, a profile no package's
match; unnamed elements match nothing; indistinguishable nested packages leave T1 unresolved; C1
and C2 for indistinguishable and unnamed classifiers, a namespace above included, each merged package
checked once; a receiving ElementImport kept and its target not merged, unless also merged; a merge
or import without its target brings nothing; the same answer, findings and work in the reversed store
order; the work and depth caps fail it. `tests/effective_keys.rs` (AR-642): the whole key tuple decides
even when every hash collides, source order, repeats and display paths do not, `counterpart` finds
one match or none, and accounted bytes count every string and each key allocation once, a
contribution's result and its parents to the root included. `tests/limits.rs` (AR-643): each cap at one below, at and one past it, each resource reading its own cap, a cancel seen within 256 units and never a limit, a budget made as before never cancelled. `tests/effective_pages.rs` (AR-657): 99, 100 and 101 members; the same order for any insertion order; a cursor of another context, request, commit, list or result, or one that does not read, refused; a 24-level merge diamond's 2^24 routes paged within a few hundred units, first page and last; routes through a cycle once each; a list cut short never complete; a merge edge two carrier lists share paged as one edge (AR-873). `tests/effective.rs` (AR-650, imports): an imported Money at its owner's path with its route and attribute; two aliases of one identity, two names of one record; a chain C→B→A paging its whole route, a diamond keeping each edge once; a source paging only the edges that carry it; a private import carrying nothing onward; no route back to the package resolved; two routes to one identity, one record with both; two distinct Orders both findings, never records; the reversed order the same, a private import passing nothing on; a converging cycle and one without a stable answer failing whole; a cancel in the import pass. `tests/effective_merge.rs` (AR-651): P2 merging P1, its A one record of both A's with a and b and their provenance, what the merge alone brings merged, P1's A keeping a, an importer of P1 seeing the original and an importer of P2 P2's result by the import and then the merge, a private merged element not passed on; a merged element and another package's of one name both findings for their importer; a merged result public when one of its sources is; a package both merging and importing one element owning it; R with S and T the same for every insertion order; a merge diamond's shared element one record with both routes, paged at the shared list's cost, which resolving charges once, and one contribution for an importer of the diamond; a merged interface's operation merged and a merged dependency left out; a receiving ElementImport kept, its target not merged; paths from the store resolved after a live rename; an element and a merged copy of it two elements of one name, both excluded; two packages' results of one first source colliding, the finding naming the source and both packages; an unsettled merged result's finding naming its package; an unmerged result of a merging package carried by its import; a merge of nothing bringing nothing; a merged nested package one record, as an own one is; an element import of a merging package importing the package at its owner's path; an element import of P2's A seeing P2's result, paging the import and then the merge, keeping its alias, passed on only when public, colliding as an authored A does, and one record with a package import's, while P2's rule, which its merges do not make, is imported as itself, and so is an A only another package's merges make (AR-873); two results sharing a source never both reaching one package by imports, and two records sharing one, told apart by an alias, each paging its own routes; a cancel during the merge part. `tests/effective_generated.rs` (AR-874): small models made from seeds, the same on every run (packages, classes, attributes typed by a class or by a gone one, package and element imports with aliases, merges in chains and diamonds, associations), every package of each resolved: equal keys one allocation, a record two merge contexts give two types unresolved, and the units the reads spent within the request's, a budget of exactly that much resolving it and one unit less stopping at the work limit; a model that breaks one is shrunk an item at a time and printed. `tests/defaults.rs` (AR-575): each
state of a package's default built by hand under fixed ids: bound to a diagram that is not the first
made, none yet, missing, duplicate, a wrong-kind and a foreign target, a dead target read from
rows (a dangling id refused as they are read), a profile; a store's problems in id order, the same
read back. `tests/packages.rs` (AR-562): packages of another branch, the root, an owner and the
diagram's own placed without a package made or an owner changed, undone and redone exactly, the rows
read back; one shown already, one of another project's store and one on a profile's diagram
refused, typed, with no undo step; one outside the model shown on no diagram; the list's paths.
(AR-567): a package moved keeps its appearances on diagrams of two branches, their bounds, a note's
link and the bindings, and gains none, undone, redone and read back exactly; a refused move and one
to its own parent change nothing, no undo step. (AR-577): bound packages removed nested, under the root and with no
parent, each one undo step bringing the bindings back under their ids; a diagram that is no default
removed alone. `tests/appearances.rs` (AR-572): a package
shown in two branches moved where its new owner's diagram lacks it and where it has it, gaining no
appearance and keeping each one, its bounds and a route beside it; a later placement its own undo
step; the rows read back; an earlier version built from its rows unchanged and read-only; the
package removed with every appearance in one undo step; an agent's commands giving the store the
interface's give. `tests/structure.rs` (AR-556): a fresh project's structure diagram showing a
child package, a class, an interface and an enumeration, each box by its element's own id, no
element copied, moved or changed, each keeping its owner, the diagram's kind and notation kept; a
dependency from a class to a package and back dashed with an open arrow at the supplier's box;
every step undone and redone exactly; an agent's `diagram.add` and placements giving the store the
Package and classifier tools give. `tests/defaults.rs` (AR-578): a default diagram's removal refused with no undo step,
another diagram's leaving the binding, and a foreign binding keeping its diagram and the package
that holds it, while a nested package that holds one hands it up and goes; that package and the
binding's owner removed together in either order, as one undo step; the diagram of an association
class that goes with its end kept the same way; a default removed with a replacement in one undo
step, the binding keeping its id and the replacement its boxes, and every replacement that cannot
take its place refused with nothing changed (AR-640); a new empty replacement made, bound and the
default removed in one undo step, which Undo takes away and Redo makes again under the same id,
and both replacements or a bad name refused with no diagram made (AR-641).
`tests/default_replacement.rs` (AR-658): a replacement chosen before an agent's
`uml.package.default.set` refused as stale in both forms, then judged afresh on the revision read
now; the interface's labelled step and an agent's command giving the same answer, ids and store,
each one undo step undone and redone exactly; a whole package removed, nested or top-level,
handing its diagrams up and making no replacement. `tests/skills.rs`: skills on a package, a class, an
attribute and an operation, each one undo step; a relationship and an association's end refused;
the kinds a skill aims at; inheritance down the package tree with an override by name; a skill
going with its element, a nested package's too, and back with undo. `tests/generalization_sets.rs` (AR-129): a set made, renamed, made complete and disjoint, given and
losing members, each one undo step; a mixed selection and the other wrong sets refused, changing nothing; a generalization
in two sets; a member's reconnection refused; a set emptied by a deletion going in the same step; its label placed on two
diagrams; rows read back identical; the sweep. `tests/templates.rs` (AR-130): parameters added, edited,
moved and removed, each one undo step, the signature made and gone with them; identity and the
members typed by a parameter kept across rename, reorder and kind; value and operation refused;
defaults and constraints checked by kind; a parameter's classifier kept the template's own; a
binding keeping its parameters; the box on two diagrams; rows read back identical; the sweep; and
(AR-131) a binding made with its substitutions in one undo step, its line and label on two
diagrams, distinct from a dependency; a missing argument, one that does not fit and the other wrong
bindings refused; a parameter left out using its default; arguments, bound element and template
edited with undo and redo, and its ends reconnected; an argument's removal refused, the binding
gone with its bound element or its template; rows read back identical; the sweep. `tests/profiles.rs` (AR-134): profiles and stereotypes made, extending and owning properties, one undo step each; unsupported metaclasses and property types refused; a profile applied and unapplied; unapplying, removing and moving refused while stereotype applications use them, the uses counted; the library out of types and reads; a profile's names a package's; rows read back identical; the profile's diagram; the sweep; and (AR-135) stereotypes applied and unapplied one step each, the picker's offers and refusals, every extended kind, values read by type and multiplicity, defaults apart from values set, cards, members and lines, each diagram's values choice, nothing lost unseen, rows read back through moves, and the sweep. `tests/qualifiers.rs` (AR-127): qualifiers added, edited, moved and removed, each one undo
step; a duplicate name and the other wrong edits refused, changing nothing; a built-in type or the
model's own; kept apart from attributes and roles and gone with their association; kept through
renaming and reconnecting; the box on two diagrams; rows read back identical; the sweep. `tests/participations.rs` (AR-977): an
actor and a use case associated from either side; every pair of kinds made or refused with its sort of reason; what a file has beyond
that kept; either end moved; a common subject refused however it is written, and a file that has one repaired. What a use case
diagram draws of them is in `tests/use_case_diagrams.rs`.
`tests/inclusions.rs` (AR-978): one use case including many and included by many; every kind of element refused at either end; a
pair once; a circle refused with the way back, by command, by batch and however it is written; the other relationships of use cases
making none; either end and both moved, judged without the include that moves; a file with a circle and a pair twice kept and repaired; gone with
either use case; `Choice` held against `problem` on graphs at random; a thousand in a row judged well within a frame.
`tests/nary_associations.rs` (AR-128):
made with three and four ends, each one undo step, and drawn as one; too few ends and a data type refused; a class at two
ends with different roles; no aggregation on an n-ary end; ends added, removed and reconnected with their legs on two
diagrams; removing one of three ends kept or made binary; Remove from this diagram apart from Delete from the model; a
card's legs gone and back; a binary association still a line; rows read back identical; the sweep. `tests/modifiers.rs` (AR-126):
each modifier set and cleared on an attribute and an end, one undo step each; defaults for every
built-in type, an enumeration and opaque text, and the type-change refusal; Subsets and Redefines
valid and refused; each refusal's typed reason; the card's and the line's notation; rows read back identical; the sweep; a
default typed as its property, and the same default retyped across a type change and an end reconnected (AR-943).
`tests/values.rs` (AR-935): each form's text read, made, kept as a property's default and read back as typed and as a
card writes it; nothing typed is no value; a malformed or too-long value refused with its sentence and typed reason; a
String's inner quotes written escaped and read back as the same value (AR-937); every value specification typed by its
feature's type, and an InstanceValue of an instance other than a literal read back as that instance (AR-943); an
Integer's largest and smallest and an UnlimitedNatural's largest read, one past each refused naming the limit (AR-944);
null a value no text reads as, and each read-only kind told with its metaclass and what it says (AR-952).
`tests/slots.rs` (AR-952): the slottable features of a class, of its generals at any depth, of several classifiers, of a
data type, an interface and an association class, a redefined one left out wherever the redefinition sits, and a circle
walked once; a value set by its feature's name or id, read and typed by its type, one undo step each; null, no value and
the text `null` told apart; order kept and fewer than the lower bound taken; a slot and its values edited in place, their ids
kept; every refusal typed, changing neither the model nor its history; two slots for one feature and a left-over one
cleared; a read-only value kept by every edit elsewhere; rows read back identical. A card's rows (AR-953): their order and
words, `^`, a typed row beside an untyped one, before a stereotype's values, cut at a row's length; the card grown by a
value and never shrunk; the types a diagram shows kept apart from another's, refused, undone, left by what is removed and
read back from their rows. Objects as values (AR-955): given by id or name, of a class specializing the type or realizing
it, each refusal typed, one object never twice in a unique feature, the ids kept as one is swapped, and a rename followed;
the values naming an object gone with it whatever holds them, with a slot left empty, in one undo step; and an object a
slot names kept an instance of its type.
`tests/object_findings.rs` (AR-939): each rule's violation with its paths, after an edit to the class model where one can
bring it about and from a file where none can; each kind of value against each kind of type; each case the model cannot
tell unresolved; a partial example, a specializing class, a realizing one, a substituting one, an inherited literal and
nulls without a finding; a link object read as a link and as an object (AR-946); undone and reopened; the command's findings those of the
source, of the model and of a package, its pages and its refused cursors; and, ignored, the time the rules take on 500
objects and 1,000 links. `tests/object_leaks.rs` (AR-948, AR-939): what objects set or are classified by kept from a removal,
and an attribute retyped, narrowed or made unique going through and reported.

**Known lacks.** No derived getters yet (`Classifier::general`, `MultiplicityElement::lower`, …
read as Derived until a notation writes them). No hand-written rules beyond the core's. No
documentation strings.

**Non-goals.** Rendering, commands, OCL, XMI import or export of models.
