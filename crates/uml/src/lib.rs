//! The UML 2.5.1 metamodel as a metamodel of the MOF core: 242 metaclasses, their properties,
//! enumerations and the five primitive types, generated from OMG's UML.xmi by `cargo xtask
//! generate uml`. Nothing here is written by hand except this file: the generated code under
//! `generated/` is what the XMI gives, checked by the gate.

/// The parameter lines `uml.attribute.add` takes for a new attribute's modifiers.
macro_rules! modifier_lines {
    () => {
        concat!(
            "default: string = \"\"; the default value as typed, read by the type: an Integer's a whole number, a Real's a number, a Boolean's true or false, an UnlimitedNatural's a whole number of 0 or more or *, a String's any text, an enumeration's one of its literals' names; any other type's, or no type's, an expression's text; nothing for none\n",
            "derived: bool = false; its value is worked out from others, written / before its name\n",
            "read_only: bool = false; it is not changed once set, written {readOnly}\n",
            "ordered: bool = false; its values have an order, written {ordered} when it holds more than one\n",
            "unique: bool = true; its values are all different; written {nonunique} when false and it holds more than one\n",
            "leaf: bool = false; nothing may redefine it (UML's isLeaf), written {leaf}\n",
            "subsets: array = []; the properties it subsets, each an id or an {id, name} object as the reads give them: of its classifier (an end's: the class at the other end) or one that classifier specializes, named otherwise, whose type its type conforms to, whose upper bound is not below its own, and not subsetting it already; at most 32\n",
            "redefines: array = []; the properties it redefines, each an id or an {id, name} object as the reads give them: of a classifier its classifier specializes, whose type its type conforms to, whose bounds hold its own, not composite unless it is, and not leaf; at most 32"
        )
    };
}

/// The parameter lines `uml.attribute.set` and `uml.association.set-end` take for the modifiers:
/// each may be left out, which keeps what the property has; clearing is said explicitly.
macro_rules! kept_modifier_lines {
    () => {
        concat!(
            "default: string?; the default value as typed, read by the type: an Integer's a whole number, a Real's a number, a Boolean's true or false, an UnlimitedNatural's a whole number of 0 or more or *, a String's any text, an enumeration's one of its literals' names; any other type's, or no type's, an expression's text; \"\" clears it; left out, the default is kept (and read again by a new type, which it must fit)\n",
            "derived: bool?; its value is worked out from others, written / before its name; left out, kept\n",
            "read_only: bool?; it is not changed once set, written {readOnly}; left out, kept\n",
            "ordered: bool?; its values have an order, written {ordered} when it holds more than one; left out, kept\n",
            "unique: bool?; its values are all different; written {nonunique} when false and it holds more than one; left out, kept\n",
            "leaf: bool?; nothing may redefine it (UML's isLeaf), written {leaf}: made leaf only while no property redefines it; cleared, it may be redefined again; left out, kept\n",
            "subsets: array?; the properties it subsets, each an id or an {id, name} object as the reads give them: of its classifier (an end's: the class at the other end) or one that classifier specializes, named otherwise, whose type its type conforms to, whose upper bound is not below its own, and not subsetting it already; at most 32; [] clears them; left out, kept; only properties not there before are checked\n",
            "redefines: array?; the properties it redefines, each an id or an {id, name} object as the reads give them: of a classifier its classifier specializes, whose type its type conforms to, whose bounds hold its own, not composite unless it is, and not leaf; at most 32; [] clears them; left out, kept; only properties not there before are checked"
        )
    };
}

/// Registers a UML command as the engine's `cmd!` does, but runs every undoable one through
/// `refit::fitting`: once it ran, each link object's card whose rows it could have changed is sized
/// by those rows, whatever the command changed that the card lists, so no command leaves one cut
/// (AR-946). A query and a command with no undo step change no document, so they run as they are.
macro_rules! cmd {
    (query $($spec:tt)*) => {
        archforge_engine::cmd!(query $($spec)*)
    };
    (noundo $($spec:tt)*) => {
        archforge_engine::cmd!(noundo $($spec)*)
    };
    ($id:expr, $label:expr, $menu:expr, $shortcut:expr, $params:expr, $enabled:expr, $run:expr) => {
        archforge_engine::cmd!($id, $label, $menu, $shortcut, $params, $enabled, {
            // Named apart from every command's own function, which `$run` names.
            fn run_fitted(
                ctx: &mut archforge_engine::Ctx<'_, archforge_mof::Store, archforge_diagram::ProjectView>,
                p: &archforge_engine::Params,
            ) -> Result<serde_json::Value, archforge_engine::CommandError> {
                $crate::refit::fitting(ctx, p, $run)
            }
            run_fitted
        })
    };
}

pub mod actors;
pub mod applications;
pub mod bindings;
pub mod claims;
pub mod commands;
pub mod constraints;
pub mod contexts;
pub mod convert;
pub mod data_values;
pub mod defaults;
pub mod descriptions;
pub mod effective;
pub mod figures;
pub mod findings;
pub mod generalization_sets;
mod generated;
pub mod import_findings;
pub mod imports;
pub mod limits;
pub mod links;
pub mod lists;
pub mod matches;
pub mod members;
pub mod merge;
pub mod merge_findings;
pub mod methods;
pub mod modifiers;
pub mod names;
pub mod nary;
pub mod nesting;
pub mod object_findings;
pub mod objects;
pub mod package_relationships;
pub mod pages;
pub mod profiles;
pub mod qualifiers;
pub mod reads;
mod refit;
pub mod relations;
pub mod revalidation;
pub mod slot_paths;
pub mod slot_types;
pub mod slots;
pub mod templates;
#[cfg(feature = "testing")]
pub mod testing;
pub mod values;

use std::sync::Arc;

use archforge_diagram::figure::{Card, Line, stick};
use archforge_diagram::grid::Outline;
use archforge_diagram::{LineRole, Notation, ProjectView, Rect};
use archforge_mof::{ClassId, MetaError, Obj, Store, Universe};

pub use generated::classes::*;
pub use generated::meta::*;
pub use generated::schema::{JUNCTIONS, TABLES};
pub use generated::slabs::UmlSlabs;

/// A universe of UML alone.
pub fn universe() -> Result<Arc<Universe>, MetaError> {
    Ok(Arc::new(Universe::new(vec![metamodel()?])?))
}

/// The UML structure diagram kind: a diagram of a package that holds its classes and packages and
/// shows its classes as cards. It is stored as `uml.structure`; a model holding a diagram of the
/// earlier `uml.class` kind is refused, never read as this one (AR-551).
pub const STRUCTURE_DIAGRAM: &str = "uml.structure";

/// The UML use case diagram kind (UML 2.5.1, 18): a diagram of a package or a classifier, its context
/// ([`contexts`]), without types, stored as `uml.use-case`. It is never a package's default diagram
/// and keeps its own name when its context is renamed. It shows actors, each as a stick figure
/// (AR-1073), and notes.
pub const USE_CASE_DIAGRAM: &str = "uml.use-case";

/// The key of a class diagram, the type a UML structure diagram has unless it has another
/// (AR-956).
pub const CLASS_DIAGRAM_TYPE: &str = "class";
/// The key of a package diagram, a UML structure diagram of packages (UML Annex A).
pub const PACKAGE_DIAGRAM_TYPE: &str = "package";
/// The key of an object diagram, a UML structure diagram of instances (UML Annex A).
pub const OBJECT_DIAGRAM_TYPE: &str = "object";
/// The types of a UML structure diagram (UML Annex A, B.3.2), the default first, as their keys:
/// one kind with three types, each kept in a core tag ([`archforge_diagram::types`]), so a
/// release without types still opens the project.
pub const STRUCTURE_TYPES: [&str; 3] = [CLASS_DIAGRAM_TYPE, PACKAGE_DIAGRAM_TYPE, OBJECT_DIAGRAM_TYPE];

/// The kinds of classifier a UML structure diagram places, each a card with its members: a class, an
/// interface, an enumeration, whose members are its literals, a data type, a value without
/// identity with attributes and operations as a class has, a primitive type, a value with no
/// members at all (AR-124), and an association class, a class and an association at once, whose
/// card sits above its line (AR-125). Each is matched by its exact metaclass, never by conformance: an
/// enumeration and a primitive type are DataTypes in UML's metamodel, but the data type kind is the
/// DataType metaclass alone, and a skill for every data type reaches neither (a primitive type is a
/// skill kind of its own). The built-in types, Integer, String and the others kept in the package
/// Types, are primitive types too ([`members::is_built_in`]).
pub const CLASSIFIERS: [ClassId; 6] = [CLASS, INTERFACE, ENUMERATION, DATA_TYPE, PRIMITIVE_TYPE, ASSOCIATION_CLASS];

/// Whether `class` is one of the [`CLASSIFIERS`].
pub fn is_classifier(class: ClassId) -> bool {
    CLASSIFIERS.contains(&class)
}

/// The relationships a UML structure diagram draws as lines: associations, generalizations, dependencies,
/// interface realizations, association classes, which have a card of their own besides
/// (AR-125): one element shown twice on a diagram, a node and an edge, so no view record is new;
/// and template bindings (AR-131), from the bound element to its template.
pub const RELATIONSHIPS: [ClassId; 6] = [ASSOCIATION, GENERALIZATION, DEPENDENCY, INTERFACE_REALIZATION, ASSOCIATION_CLASS, TEMPLATE_BINDING];

/// The relationships between packages alone: package imports, public and private (AR-589), and
/// package merges (AR-612). They are kept apart from the [`RELATIONSHIPS`], whose commands
/// (`uml.relationship.reconnect` among them) move a classifier's relationships and take neither; a
/// structure diagram draws them as lines all the same (AR-591, AR-612).
pub const PACKAGE_RELATIONSHIPS: [ClassId; 2] = [PACKAGE_IMPORT, PACKAGE_MERGE];

/// Whether `class` is an association or an association class: what has ends to set, roles,
/// multiplicities, navigability and aggregation.
pub fn is_association(class: ClassId) -> bool {
    class == ASSOCIATION || class == ASSOCIATION_CLASS
}

/// Whether `class` is one of the [`RELATIONSHIPS`].
pub fn is_relationship(class: ClassId) -> bool {
    RELATIONSHIPS.contains(&class)
}

/// A class card's width and height when the user names none: the header, an attribute row, an
/// operation row and the line between them.
pub const CLASS_SIZE: (f64, f64) = (240.0, 146.0);
/// A primitive type's card as it is placed: its header alone, the `«primitive»` eyebrow over its
/// name, with no compartment under it.
pub const PRIMITIVE_TYPE_SIZE: (f64, f64) = (240.0, 66.0);
/// A package's card as it is placed: its name, and a few of what it holds.
pub const PACKAGE_SIZE: (f64, f64) = (240.0, 148.0);
/// The narrowest an object's card is placed: its eyebrow whole over a short title.
pub const OBJECT_MIN_WIDTH: f64 = 120.0;
/// The room an object's card is placed with for its title, over the title's own width: a quarter
/// more. A title shrinks with its card down to 50 % zoom and no further, so this keeps it whole to
/// 40 %.
pub const OBJECT_SPARE: f32 = 1.25;

/// An actor's node as it is placed ([`figures::actor_size`]): the stick figure over a line of its name,
/// as wide as the design sets a name before it wraps.
pub const ACTOR_SIZE: (f64, f64) = (172.0, 107.0);

/// UML in a project's view: UML use case diagrams of a package or a classifier showing actors as stick
/// figures, and UML structure
/// diagrams of a package showing its classes, interfaces and data types as plain cards with their attributes and
/// operations, its enumerations with their literals, its primitive types with their name alone, its
/// objects with their underlined title, and the associations, generalizations, dependencies and
/// interface realizations between them as lines (`figures`); an association class as a line and a
/// card of its own; packages and classes removed with what they hold.
pub struct UmlNotation;

impl Notation for UmlNotation {
    fn name(&self) -> &'static str {
        "UML"
    }

    fn metamodel(&self) -> u16 {
        INDEX
    }

    /// The diagram kinds UML draws: the UML structure diagram and the UML use case diagram.
    fn kinds(&self) -> &'static [&'static str] {
        &[STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM]
    }

    /// A UML structure diagram is a class, package or object diagram, a class diagram unless said
    /// otherwise ([`STRUCTURE_TYPES`]).
    fn types(&self, kind: &str) -> &'static [&'static str] {
        if kind == STRUCTURE_DIAGRAM { &STRUCTURE_TYPES } else { &[] }
    }

    fn layout(&self, kind: &str, ty: Option<&str>) -> archforge_diagram::arrange::Layout {
        if kind == STRUCTURE_DIAGRAM && ty == Some(OBJECT_DIAGRAM_TYPE) {
            archforge_diagram::arrange::Layout::Graph
        } else {
            archforge_diagram::arrange::Layout::Layers
        }
    }

    /// A UML structure diagram is of a package, or of a profile, showing its stereotypes and the
    /// metaclasses they extend (AR-134); a UML use case diagram of what [`contexts::KINDS`] lists.
    fn is_of(&self, kind: &str, class: ClassId) -> bool {
        match kind {
            STRUCTURE_DIAGRAM => class == PACKAGE || class == PROFILE,
            USE_CASE_DIAGRAM => contexts::takes(class),
            _ => false,
        }
    }

    /// A UML use case diagram asks more of its context than its metaclass: one of the model's own
    /// ([`contexts::problem`]).
    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String> {
        if kind == USE_CASE_DIAGRAM { contexts::problem(store, element) } else { archforge_diagram::of_class_problem(self, store, kind, element) }
    }

    /// A UML diagram is always of an element, whichever its kind.
    fn needs_element(&self, kind: &str) -> bool {
        kind == STRUCTURE_DIAGRAM || kind == USE_CASE_DIAGRAM
    }

    /// A package's first UML structure diagram is its default (Decision 10); a profile, though a kind of
    /// package, has none (AR-579), and a UML use case diagram is never one.
    fn binds_default(&self, kind: &str, class: ClassId) -> bool {
        kind == STRUCTURE_DIAGRAM && class == PACKAGE
    }

    /// A UML structure diagram shows classes, interfaces, enumerations, data types, primitive types,
    /// association classes, objects (AR-942) and packages as cards, constraints as braces or notes
    /// (AR-133), and an n-ary association as its diamond (AR-128); a UML use case diagram actors, as stick
    /// figures (AR-1073).
    fn shows(&self, kind: &str, class: ClassId) -> bool {
        match kind {
            STRUCTURE_DIAGRAM => is_classifier(class) || [PACKAGE, CONSTRAINT, STEREOTYPE, ASSOCIATION, INSTANCE_SPECIFICATION].contains(&class),
            USE_CASE_DIAGRAM => class == ACTOR,
            _ => false,
        }
    }

    /// A package's diagram shows its own classes and, as outsiders, classes of other packages; and
    /// any package of the model, each leading to its own diagram (AR-95): one of another branch,
    /// the root, the diagram's own package or an owner of it, placed without changing its owner
    /// (AR-562). A UML use case diagram shows any actor of the model, whichever package owns it and
    /// whatever its context is (AR-1073).
    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        if contexts::is_use_case_diagram(store, diagram) {
            return store.class_of(element).ok() == Some(ACTOR) && constraints::in_model(store, element);
        }
        if !defaults::is_structure(store, diagram) {
            return false;
        }
        let of = store.get(diagram, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref());
        // A profile's diagram shows its stereotypes and the metaclasses they extend, and nothing
        // else; a package's shows neither (AR-134).
        if of.is_some_and(|p| profiles::is_profile(store, p)) {
            return match store.class_of(element).ok() {
                Some(c) if c == STEREOTYPE => of == profiles::profile_of(store, element),
                Some(c) if c == CLASS => of.is_some_and(|p| profiles::metaclasses_of(store, p).contains(&element)),
                _ => false,
            };
        }
        if profiles::is_stereotype(store, element) || profiles::is_metaclass(store, element) {
            return false;
        }
        match store.class_of(element).ok() {
            Some(c) if c == PACKAGE => of.is_some() && constraints::in_model(store, element),
            // A constraint shows on any UML structure diagram: its elements may be on several.
            Some(c) if c == CONSTRAINT => of.is_some() && constraints::in_model(store, element),
            // An association is a node only as an n-ary one's diamond (AR-128); a binary one is a line.
            Some(c) if c == ASSOCIATION => of.is_some() && nary::is_nary(store, element),
            // An InstanceSpecification is a node only as an object (AR-942) or an n-ary link's
            // diamond (AR-965), never a binary link, a line, or a stereotype's application.
            Some(c) if c == INSTANCE_SPECIFICATION && !objects::is_object(store, element) && !links::is_nary(store, element) => false,
            // A nested classifier belongs in its owner's package (AR-132).
            _ => of.is_some() && nesting::home_package(store, element).is_some(),
        }
    }

    /// A node's size when none is named: a package's card, a primitive type's header alone, an actor's
    /// stick figure over its name, and a class's card for every other kind.
    fn default_size(&self, class: ClassId) -> (f64, f64) {
        match class {
            c if c == PACKAGE => PACKAGE_SIZE,
            c if c == PRIMITIVE_TYPE => PRIMITIVE_TYPE_SIZE,
            c if c == STEREOTYPE => CLASS_SIZE,
            c if c == CONSTRAINT => (constraints::NOTE_WIDTH, 96.0),
            c if c == ASSOCIATION => nary::DIAMOND_SIZE,
            c if c == ACTOR => ACTOR_SIZE,
            _ => CLASS_SIZE,
        }
    }

    /// An object's card by the width of its title (AR-942), an n-ary link's diamond (AR-965), and an
    /// actor's figure over the lines its name takes (AR-1073); any other element its class's size.
    fn new_size(&self, store: &Store, element: Obj, diagram: Obj) -> (f64, f64) {
        if objects::is_object(store, element) {
            return figures::object_size(store, element, diagram);
        }
        if links::is_nary(store, element) {
            return nary::DIAMOND_SIZE;
        }
        store
            .class_of(element)
            .map_or(CLASS_SIZE, |class| if class == ACTOR { figures::actor_size(store, element) } else { self.default_size(class) })
    }

    /// An actor's stick figure and the name under it (AR-1073); any other element fills its node.
    fn outline(&self, store: &Store, element: Obj, at: &Rect) -> Option<Outline> {
        (store.class_of(element).ok() == Some(ACTOR)).then(|| {
            let placed = stick(&archforge_core::name_of(store, element), at);
            Outline { body: placed.figure, name: placed.name.iter().map(|line| line.at).filter(|at| at.width > 0.0).collect() }
        })
    }

    /// Associations, generalizations, dependencies, interface realizations, association classes,
    /// template bindings, and a profile's extensions (AR-134); an n-ary association's end, as
    /// the leg from its diamond to its class (AR-128); package imports (AR-591) and merges
    /// (AR-612); and links, an n-ary link's slot as the leg from its diamond to its object (AR-965).
    /// A UML use case diagram draws none of them.
    fn connects(&self, kind: &str, class: ClassId) -> bool {
        kind == STRUCTURE_DIAGRAM
            && (is_relationship(class)
                || PACKAGE_RELATIONSHIPS.contains(&class)
                || [EXTENSION, PROPERTY, INSTANCE_SPECIFICATION, SLOT].contains(&class))
    }

    /// A relationship's two classes; an n-ary association's end's leg, from its association's
    /// diamond to its class (AR-128); a link's two objects, and an n-ary link's slot's leg, from the
    /// link's diamond to its object (AR-965).
    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        figures::ends(store, element).or_else(|| nary::leg_ends(store, element)).or_else(|| links::line_ends(store, element))
    }

    /// The texts a line of `class` places along it.
    fn text_slots(&self, class: ClassId) -> &'static [&'static str] {
        figures::text_slots(class)
    }

    /// A class, an interface or a data type: its name, a class's slanted when abstract, its
    /// attributes, then its operations, a static one underlined; an enumeration: its name and its literals; a primitive type:
    /// its name alone; an object: its title; an actor: a stick figure and its name.
    fn card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<Card> {
        figures::card(store, element, diagram)
    }

    fn card_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Card> {
        figures::card_on(store, element, diagram, row_lines)
    }

    fn card_rows_given_back(&self, store: &Store, element: Obj, diagram: Obj) -> f32 {
        #[cfg(feature = "testing")]
        testing::measure();
        figures::rows_given_back(store, element, diagram)
    }

    fn own_card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<Card> {
        figures::own_card(store, element, diagram)
    }

    /// A link object's card, sized to show its own rows whole (AR-946).
    fn fitted_size(&self, store: &Store, element: Obj, diagram: Obj) -> Option<(f64, f64)> {
        figures::fitted_size(store, element, diagram)
    }

    fn line(&self, store: &Store, element: Obj) -> Option<Line> {
        figures::line(store, element)
    }

    /// A binary link's line writes its name also while the diagram draws a slot's path between its
    /// two objects (AR-951).
    fn line_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Line> {
        figures::line_on(store, element, diagram, row_lines)
    }

    /// A nested classifier's owner, tied to it on a diagram by a line ending in ⊕ at the owner
    /// (AR-132).
    fn nested_in(&self, store: &Store, element: Obj) -> Option<Obj> {
        nesting::classifier_owner(store, element)
    }

    /// The text of a line's slot `slot`: its name, an end's role or multiplicity, a link's end's name.
    fn slot_text(&self, store: &Store, element: Obj, slot: &str) -> String {
        figures::slot_text(store, element, slot)
    }

    /// An n-ary association's end, whose leg was clicked, selects its association (AR-128), and an
    /// n-ary link's slot its link (AR-965).
    fn selects_as(&self, store: &Store, element: Obj) -> Obj {
        nary::association_of_end(store, element).or_else(|| links::leg_of(store, element).map(|leg| leg.link)).unwrap_or(element)
    }

    /// A qualifier draws its association selected: its line (AR-127) and an association class's
    /// card (AR-803).
    fn drawn_selected_with(&self, store: &Store, element: Obj) -> Option<Obj> {
        qualifiers::association_of(store, element).map(|(a, _)| a)
    }

    /// An n-ary association's leg moves only its class end, by its own handle, so its line shows
    /// none (AR-128), and so does an n-ary link's (AR-965) and a slot's path, whose ends its value
    /// says (AR-951); an association class keeps its line's handles beside its card.
    fn line_handles(&self, store: &Store, element: Obj) -> bool {
        nary::association_of_end(store, element).is_none()
            && links::leg_of(store, element).is_none()
            && slot_paths::ends(store, element).is_none()
            && (figures::is_line_with_card(store, element) || archforge_diagram::views_of(store, element).2.is_empty())
    }

    /// What a diagram of either kind shows as nodes, but a binary association (AR-128) and a binary link
    /// (AR-965), which are lines, and a stereotype's application (AR-942).
    fn drawn_as_card(&self, store: &Store, element: Obj) -> bool {
        store.class_of(element).is_ok_and(|class| match class {
            c if c == ASSOCIATION => nary::is_nary(store, element),
            c if c == INSTANCE_SPECIFICATION => objects::is_object(store, element) || links::is_nary(store, element),
            c => self.kinds().iter().any(|kind| self.shows(kind, c)),
        })
    }

    /// A package's card, which its preview fills, so a class or a note placed over it stays in
    /// sight (AR-570).
    fn drawn_behind(&self, store: &Store, element: Obj) -> bool {
        store.class_of(element).ok() == Some(PACKAGE)
    }

    /// A generalization set's label, drawn with its set's lines (AR-129).
    fn is_label(&self, store: &Store, element: Obj) -> bool {
        generalization_sets::is_set(store, element)
    }

    /// A slot's path says its card's row; one a merge left at another card than its value names is
    /// hidden, the card's row saying the value until the next `uml.slot.set` or `uml.slot.show-path`
    /// mends it (AR-951).
    fn line_role(&self, store: &Store, edge: Obj) -> LineRole {
        slot_paths::role(store, edge)
    }

    /// A skill sits on a package, a class, an interface, an enumeration, a data type, a primitive
    /// type of the model's own, an association class, an attribute or an operation; it aims at
    /// every class, interface, enumeration, data type, primitive type, association class,
    /// attribute, operation or association below its subject (owner decision: an interface carries
    /// skills as a class does, and an enumeration, a data type and a primitive type as an interface
    /// does; an association class carries them as the class it is, AR-125).
    fn skill_subjects(&self) -> &'static [ClassId] {
        &[PACKAGE, CLASS, INTERFACE, ENUMERATION, DATA_TYPE, PRIMITIVE_TYPE, ASSOCIATION_CLASS, PROPERTY, OPERATION]
    }

    /// The kinds a package skill may aim at, each with the word that names it. An association
    /// class is a Class and an Association alike in UML's metamodel, conforming to both equally, so
    /// it is a kind of its own (AR-125): the core's closer-kind rule then keeps a skill for every
    /// class and one for every association off it, as a skill for every data type misses an
    /// enumeration; a skill for every association class reaches it.
    fn skill_kinds(&self) -> &'static [(ClassId, &'static str)] {
        &[
            (CLASS, "class"),
            (INTERFACE, "interface"),
            (ENUMERATION, "enumeration"),
            (DATA_TYPE, "data type"),
            (PRIMITIVE_TYPE, "primitive type"),
            (ASSOCIATION_CLASS, "association class"),
            (PROPERTY, "attribute"),
            (OPERATION, "operation"),
            (ASSOCIATION, "association"),
        ]
    }

    /// An association's end is a property but no attribute: its association carries the skill. A
    /// built-in type (Integer, String and the others in the package Types) is the same in every
    /// project and carries none, nor is it aimed at by a skill for every primitive type; a primitive
    /// type of the model's own does.
    fn skill_problem(&self, store: &Store, element: Obj) -> Option<&'static str> {
        if members::is_built_in(store, element) {
            return Some("a built-in type carries no skill; a primitive type of the model's own does");
        }
        // A template parameter's classifier is its template's (AR-130).
        if templates::is_parameter_element(store, element) {
            return Some("a template parameter carries no skill; its template does");
        }
        // UML's own metaclasses are no element of the model (AR-134).
        if profiles::in_library(store, element) {
            return Some("a UML metaclass carries no skill; a stereotype extending it is the model's own");
        }
        // A qualifier is its end's, not an attribute (AR-127).
        if qualifiers::is_qualifier(store, element) {
            return Some("a qualifier carries no skill; its association's classes do");
        }
        let end = store.class_of(element).ok() == Some(PROPERTY) && store.get(element, property::ASSOCIATION).ok().and_then(|v| v.as_ref()).is_some();
        end.then_some("an association's end carries no skill; its association's classes do")
    }

    /// Removes UML elements with what they hold and what shows them; an enumeration with its
    /// literals. Counts what went and what a nested package handed up (AR-675). Each link object's
    /// card left is sized by its own rows after, as a UML command's is (`refit::fitting`): one whose
    /// line went with a card lists the rows the line said again (AR-946).
    fn remove(&self, store: &mut Store, objs: &[Obj]) -> Result<archforge_diagram::Removed, archforge_engine::CommandError> {
        let mark = refit::Mark::take(store);
        let removed = commands::remove_elements(store, objs);
        mark.fit(store, removed.is_ok())?;
        removed
    }

    /// Whether a UML element takes a description ([`descriptions::describable`]); nothing of UML's
    /// own library does.
    fn takes_description(&self, store: &Store, obj: Obj) -> bool {
        descriptions::describable(store, obj) && !profiles::in_library(store, obj)
    }

    /// Sets a UML element's description, kept as a Comment the element owns (AR-186).
    fn describe(&self, store: &mut Store, obj: Obj, text: &str) -> Result<(), archforge_engine::CommandError> {
        // UML's own library and its metaclasses carry none; the refusal names no parameter.
        if let Some(refused) = profiles::library_refusal(store, "element", obj) {
            return Err(archforge_engine::CommandError { key: None, ..refused });
        }
        descriptions::describe_element(store, obj, text)
    }

    /// A UML element's description: its description Comment's body (AR-186).
    fn description(&self, store: &Store, obj: Obj) -> String {
        descriptions::description_of(store, obj)
    }

    /// Every default-diagram binding problem in `store`, as [`defaults::problems`] orders them:
    /// the element it concerns (a package, or a profile or none for a binding that is wrong
    /// whatever it names), the bindings and diagram it names, and its English words.
    fn open_problems(&self, store: &Store) -> Vec<archforge_diagram::OpenProblem> {
        let report = |d: defaults::Diagnosis| archforge_diagram::OpenProblem {
            notation: self.name(),
            owner: d.owner,
            code: d.problem.code(),
            objects: d.problem.objects(),
            message: d.problem.to_string(),
        };
        defaults::problems(store).into_iter().map(report).collect()
    }

    /// A model from before the root package (owner, 2026-11-04): its top-level packages go into
    /// the root, named after the project, through `uml.model.root`. None once there is a root, or
    /// while the model holds no package.
    fn open_step(&self, store: &Store) -> Option<archforge_diagram::OpenStep> {
        (!commands::packages(store).is_empty() && commands::root_package(store).is_none()).then(|| archforge_diagram::OpenStep {
            command: "uml.model.root",
            params: serde_json::json!({}),
            failed: "the model's packages could not be put under its root package",
        })
    }
}

/// A project's notations when it holds UML alone.
pub static ALONE: &[&dyn Notation] = &[&UmlNotation];

/// The words UML's figures say, for the catalogues: the texts, and the plural.
pub const WORDS: &[&str] = &[
    "Class",
    "Class · {package}",
    "«interface»",
    "«interface» · {package}",
    "«enumeration»",
    "«enumeration» · {package}",
    "«dataType»",
    "«dataType» · {package}",
    "«primitive»",
    "«primitive» · {package}",
    "Association class",
    "Association class · {package}",
    "Object",
    "Object · {package}",
    "Link object",
    "Link object · {package}",
    "Package",
    "Constraint · not evaluated",
    "«stereotype»",
    "«metaclass»",
    "N-ary association",
    "Link",
    "{keywords} · {package}",
    effective::render::TYPE_UNRESOLVED,
];
pub const PLURALS: &[&str] = &["+ {n} more member", "+ {n} more literal", "+ {n} more slot", "+ {n} more element", "+ {n} more line"];

/// UML's own commands, in the order the command table lists them: the one list that UML's registry
/// and the composed notations take them from.
pub fn specs() -> Vec<archforge_engine::CommandSpec<Store, ProjectView>> {
    let modules = [
        commands::specs,
        actors::specs,
        members::specs,
        relations::specs,
        package_relationships::specs,
        constraints::specs,
        generalization_sets::specs,
        qualifiers::specs,
        nary::specs,
        nesting::specs,
        templates::specs,
        profiles::specs,
        bindings::specs,
        applications::specs,
        objects::specs,
        object_findings::specs,
        slots::specs,
        links::specs,
    ];
    modules.iter().flat_map(|specs| specs()).collect()
}

/// The command registry of UML alone: the edit area, the shared element commands, UML's, the
/// diagrams' and the skills', every change checked against the merges it affects as it is about to
/// be kept ([`revalidation::commit_check`]).
pub fn registry() -> Result<Arc<archforge_engine::Registry<Store, ProjectView>>, String> {
    let mut specs = archforge_engine::cmd::edit::specs();
    specs.extend(archforge_diagram::project::specs());
    specs.extend(self::specs());
    specs.extend(archforge_diagram::commands::specs::<ProjectView>());
    specs.extend(archforge_core::skills::specs::<ProjectView>());
    archforge_engine::Registry::with_commit_check(specs, revalidation::commit_check)
}
