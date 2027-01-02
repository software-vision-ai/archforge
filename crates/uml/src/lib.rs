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

macro_rules! cmd {
    (query $($spec:tt)*) => {
        archforge_engine::cmd!(query $($spec)*)
    };
    (noundo $($spec:tt)*) => {
        archforge_engine::cmd!(noundo $($spec)*)
    };
    ($id:expr, $label:expr, $menu:expr, $shortcut:expr, $params:expr, $enabled:expr, $run:expr) => {
        archforge_engine::cmd!($id, $label, $menu, $shortcut, $params, $enabled, {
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
pub mod boundaries;
pub mod claims;
pub mod commands;
pub mod components;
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
pub mod inclusions;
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
pub mod order;
pub mod package_relationships;
pub mod pages;
pub mod participations;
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
pub mod use_cases;
pub mod values;

use std::sync::Arc;

use archforge_diagram::figure::{Card, Line, stick};
use archforge_diagram::grid::Outline;
use archforge_diagram::{Depth, LineRole, Notation, ProjectView, Rect, Routing};
use archforge_mof::{ClassId, MetaError, Obj, Store, Universe};

pub use generated::classes::*;
pub use generated::meta::*;
pub use generated::schema::{JUNCTIONS, TABLES};
pub use generated::slabs::UmlSlabs;

pub fn universe() -> Result<Arc<Universe>, MetaError> {
    Ok(Arc::new(Universe::new(vec![metamodel()?])?))
}

pub const STRUCTURE_DIAGRAM: &str = "uml.structure";

pub const USE_CASE_DIAGRAM: &str = "uml.use-case";

pub const CLASS_DIAGRAM_TYPE: &str = "class";
pub const PACKAGE_DIAGRAM_TYPE: &str = "package";
pub const OBJECT_DIAGRAM_TYPE: &str = "object";
pub const STRUCTURE_TYPES: [&str; 3] = [CLASS_DIAGRAM_TYPE, PACKAGE_DIAGRAM_TYPE, OBJECT_DIAGRAM_TYPE];

pub const CLASSIFIERS: [ClassId; 6] = [CLASS, INTERFACE, ENUMERATION, DATA_TYPE, PRIMITIVE_TYPE, ASSOCIATION_CLASS];

pub fn is_classifier(class: ClassId) -> bool {
    CLASSIFIERS.contains(&class)
}

pub const RELATIONSHIPS: [ClassId; 6] = [ASSOCIATION, GENERALIZATION, DEPENDENCY, INTERFACE_REALIZATION, ASSOCIATION_CLASS, TEMPLATE_BINDING];

pub const PACKAGE_RELATIONSHIPS: [ClassId; 2] = [PACKAGE_IMPORT, PACKAGE_MERGE];

pub fn is_association(class: ClassId) -> bool {
    class == ASSOCIATION || class == ASSOCIATION_CLASS
}

pub fn is_relationship(class: ClassId) -> bool {
    RELATIONSHIPS.contains(&class)
}

pub const CLASS_SIZE: (f64, f64) = (240.0, 146.0);
pub const PRIMITIVE_TYPE_SIZE: (f64, f64) = (240.0, 66.0);
pub const PACKAGE_SIZE: (f64, f64) = (240.0, 148.0);
pub const OBJECT_MIN_WIDTH: f64 = 120.0;
pub const OBJECT_SPARE: f32 = 1.25;

pub const ACTOR_SIZE: (f64, f64) = (172.0, 107.0);
pub const USE_CASE_SIZE: (f64, f64) = (240.0, 92.0);

pub const BOUNDARY_SIZE: (f64, f64) = (480.0, 400.0);

pub const USE_CASE_FIGURES: [ClassId; 4] = [ACTOR, USE_CASE, CLASS, COMPONENT];

pub struct UmlNotation;

impl Notation for UmlNotation {
    fn name(&self) -> &'static str {
        "UML"
    }

    fn metamodel(&self) -> u16 {
        INDEX
    }

    fn kinds(&self) -> &'static [&'static str] {
        &[STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM]
    }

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

    fn routing(&self, kind: &str) -> Routing {
        if kind == USE_CASE_DIAGRAM { Routing::Straight } else { Routing::RightAngled }
    }

    fn is_of(&self, kind: &str, class: ClassId) -> bool {
        match kind {
            STRUCTURE_DIAGRAM => class == PACKAGE || class == PROFILE,
            USE_CASE_DIAGRAM => contexts::takes(class),
            _ => false,
        }
    }

    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String> {
        if kind == USE_CASE_DIAGRAM { contexts::problem(store, element) } else { archforge_diagram::of_class_problem(self, store, kind, element) }
    }

    fn needs_element(&self, kind: &str) -> bool {
        kind == STRUCTURE_DIAGRAM || kind == USE_CASE_DIAGRAM
    }

    fn binds_default(&self, kind: &str, class: ClassId) -> bool {
        kind == STRUCTURE_DIAGRAM && class == PACKAGE
    }

    fn shows(&self, kind: &str, class: ClassId) -> bool {
        match kind {
            STRUCTURE_DIAGRAM => is_classifier(class) || [PACKAGE, CONSTRAINT, STEREOTYPE, ASSOCIATION, INSTANCE_SPECIFICATION].contains(&class),
            USE_CASE_DIAGRAM => USE_CASE_FIGURES.contains(&class),
            _ => false,
        }
    }

    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        if contexts::is_use_case_diagram(store, diagram) {
            return store.class_of(element).is_ok_and(|class| self.shows(USE_CASE_DIAGRAM, class)) && contexts::held(store, element);
        }
        if !defaults::is_structure(store, diagram) {
            return false;
        }
        let of = store.get(diagram, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref());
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
            Some(c) if c == CONSTRAINT => of.is_some() && constraints::in_model(store, element),
            Some(c) if c == ASSOCIATION => of.is_some() && nary::is_nary(store, element),
            Some(c) if c == INSTANCE_SPECIFICATION && !objects::is_object(store, element) && !links::is_nary(store, element) => false,
            _ => of.is_some() && nesting::home_package(store, element).is_some(),
        }
    }

    fn default_size(&self, class: ClassId) -> (f64, f64) {
        match class {
            c if c == PACKAGE => PACKAGE_SIZE,
            c if c == PRIMITIVE_TYPE => PRIMITIVE_TYPE_SIZE,
            c if c == STEREOTYPE => CLASS_SIZE,
            c if c == CONSTRAINT => (constraints::NOTE_WIDTH, 96.0),
            c if c == ASSOCIATION => nary::DIAMOND_SIZE,
            c if c == ACTOR => ACTOR_SIZE,
            c if c == USE_CASE => USE_CASE_SIZE,
            _ => CLASS_SIZE,
        }
    }

    fn new_size(&self, store: &Store, element: Obj, diagram: Obj) -> (f64, f64) {
        if objects::is_object(store, element) {
            return figures::object_size(store, element, diagram);
        }
        if links::is_nary(store, element) {
            return nary::DIAMOND_SIZE;
        }
        if figures::is_boundary(store, element, diagram) {
            return BOUNDARY_SIZE;
        }
        store
            .class_of(element)
            .map_or(CLASS_SIZE, |class| if class == ACTOR { figures::actor_size(store, element) } else { self.default_size(class) })
    }

    fn outline(&self, store: &Store, element: Obj, at: &Rect) -> Option<Outline> {
        #[cfg(any(test, feature = "testing"))]
        testing::outline();
        match store.class_of(element).ok()? {
            c if c == ACTOR => {
                let placed = stick(&archforge_core::name_of(store, element), at);
                Some(Outline::stick(placed.figure, placed.letters()))
            }
            c if c == USE_CASE => Some(Outline::ellipse(*at)),
            _ => None,
        }
    }

    fn connects(&self, kind: &str, class: ClassId) -> bool {
        match kind {
            STRUCTURE_DIAGRAM => {
                is_relationship(class)
                    || PACKAGE_RELATIONSHIPS.contains(&class)
                    || [EXTENSION, PROPERTY, INSTANCE_SPECIFICATION, SLOT].contains(&class)
            }
            USE_CASE_DIAGRAM => class == ASSOCIATION || class == INCLUDE,
            _ => false,
        }
    }

    fn line_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<archforge_engine::CommandError> {
        (kind == USE_CASE_DIAGRAM).then(|| participations::drawn_refusal(store, element)).flatten()
    }

    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        figures::ends(store, element).or_else(|| nary::leg_ends(store, element)).or_else(|| links::line_ends(store, element))
    }

    fn text_slots(&self, class: ClassId) -> &'static [&'static str] {
        figures::text_slots(class)
    }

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

    fn fitted_size(&self, store: &Store, element: Obj, diagram: Obj) -> Option<(f64, f64)> {
        figures::fitted_size(store, element, diagram)
    }

    fn line(&self, store: &Store, element: Obj) -> Option<Line> {
        figures::line(store, element)
    }

    fn line_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Line> {
        figures::line_on(store, element, diagram, row_lines)
    }

    fn nested_in(&self, store: &Store, element: Obj, diagram: Obj) -> Option<Obj> {
        nesting::classifier_owner(store, element).filter(|_| !figures::is_boundary(store, element, diagram))
    }

    fn slot_text(&self, store: &Store, element: Obj, slot: &str) -> String {
        figures::slot_text(store, element, slot)
    }

    fn selects_as(&self, store: &Store, element: Obj) -> Obj {
        nary::association_of_end(store, element).or_else(|| links::leg_of(store, element).map(|leg| leg.link)).unwrap_or(element)
    }

    fn drawn_selected_with(&self, store: &Store, element: Obj) -> Option<Obj> {
        qualifiers::association_of(store, element).map(|(a, _)| a)
    }

    fn line_handles(&self, store: &Store, element: Obj) -> bool {
        nary::association_of_end(store, element).is_none()
            && links::leg_of(store, element).is_none()
            && slot_paths::ends(store, element).is_none()
            && (figures::is_line_with_card(store, element) || archforge_diagram::views_of(store, element).2.is_empty())
    }

    fn drawn_as_card(&self, store: &Store, element: Obj) -> bool {
        store.class_of(element).is_ok_and(|class| match class {
            c if c == ASSOCIATION => nary::is_nary(store, element),
            c if c == INSTANCE_SPECIFICATION => objects::is_object(store, element) || links::is_nary(store, element),
            c => self.kinds().iter().any(|kind| self.shows(kind, c)),
        })
    }

    fn depth(&self, store: &Store, element: Obj, diagram: Obj) -> Depth {
        if figures::is_boundary(store, element, diagram) {
            Depth::Ground
        } else if store.class_of(element).ok() == Some(PACKAGE) {
            Depth::Behind
        } else {
            Depth::Front
        }
    }

    fn is_label(&self, store: &Store, element: Obj) -> bool {
        generalization_sets::is_set(store, element)
    }

    fn line_role(&self, store: &Store, edge: Obj) -> LineRole {
        slot_paths::role(store, edge)
    }

    fn skill_subjects(&self) -> &'static [ClassId] {
        &[PACKAGE, CLASS, INTERFACE, ENUMERATION, DATA_TYPE, PRIMITIVE_TYPE, ASSOCIATION_CLASS, PROPERTY, OPERATION]
    }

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

    fn skill_problem(&self, store: &Store, element: Obj) -> Option<&'static str> {
        if members::is_built_in(store, element) {
            return Some("a built-in type carries no skill; a primitive type of the model's own does");
        }
        if templates::is_parameter_element(store, element) {
            return Some("a template parameter carries no skill; its template does");
        }
        if profiles::in_library(store, element) {
            return Some("a UML metaclass carries no skill; a stereotype extending it is the model's own");
        }
        if qualifiers::is_qualifier(store, element) {
            return Some("a qualifier carries no skill; its association's classes do");
        }
        if store.class_of(element).ok() == Some(COMPONENT) {
            return Some("a component carries no skill; its package does");
        }
        let end = store.class_of(element).ok() == Some(PROPERTY) && store.get(element, property::ASSOCIATION).ok().and_then(|v| v.as_ref()).is_some();
        end.then_some("an association's end carries no skill; its association's classes do")
    }

    fn remove(&self, store: &mut Store, objs: &[Obj]) -> Result<archforge_diagram::Removed, archforge_engine::CommandError> {
        let mark = refit::Mark::take(store);
        let removed = commands::remove_elements(store, objs);
        mark.fit(store, removed.is_ok())?;
        removed
    }

    fn takes_description(&self, store: &Store, obj: Obj) -> bool {
        descriptions::describable(store, obj) && !profiles::in_library(store, obj)
    }

    fn describe(&self, store: &mut Store, obj: Obj, text: &str) -> Result<(), archforge_engine::CommandError> {
        if let Some(refused) = profiles::library_refusal(store, "element", obj) {
            return Err(archforge_engine::CommandError { key: None, ..refused });
        }
        descriptions::describe_element(store, obj, text)
    }

    fn description(&self, store: &Store, obj: Obj) -> String {
        descriptions::description_of(store, obj)
    }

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

    fn open_step(&self, store: &Store) -> Option<archforge_diagram::OpenStep> {
        (!commands::packages(store).is_empty() && commands::root_package(store).is_none()).then(|| archforge_diagram::OpenStep {
            command: "uml.model.root",
            params: serde_json::json!({}),
            failed: "the model's packages could not be put under its root package",
        })
    }
}

pub static ALONE: &[&dyn Notation] = &[&UmlNotation];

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
    "«class»",
    "«component»",
    "N-ary association",
    "Link",
    "{keywords} · {package}",
    effective::render::TYPE_UNRESOLVED,
];
pub const PLURALS: &[&str] = &["+ {n} more member", "+ {n} more literal", "+ {n} more slot", "+ {n} more element", "+ {n} more line"];

pub fn specs() -> Vec<archforge_engine::CommandSpec<Store, ProjectView>> {
    let modules = [
        commands::specs,
        actors::specs,
        components::specs,
        use_cases::specs,
        inclusions::specs,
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

pub fn registry() -> Result<Arc<archforge_engine::Registry<Store, ProjectView>>, String> {
    let mut specs = archforge_engine::cmd::edit::specs();
    specs.extend(archforge_diagram::project::specs());
    specs.extend(self::specs());
    specs.extend(archforge_diagram::commands::specs::<ProjectView>());
    specs.extend(archforge_core::skills::specs::<ProjectView>());
    archforge_engine::Registry::with_commit_check(specs, revalidation::commit_check)
}
