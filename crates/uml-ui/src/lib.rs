//! UML's screens (ADR 0002, "Notations are plugins"): what UML brings to the shell through the
//! shell's interfaces (`archforge-shell-api`), and nothing of the shell itself. Its screens part,
//! [`UML`], gives the shell UML's notation (`NotationUi`: its rows in Models, its search entries,
//! Properties' bodies and editors, its problems, refusals and words, with its own catalogues) and
//! its two diagram kinds (`DiagramKind`), the UML structure diagram's (its tools and gestures, its
//! cards, lines and overlays, and package navigation) and the UML use case diagram's; the app
//! registers it. Each screen reaches the shell through
//! the narrow context, never the whole shell, and draws through the design (`ux`, with the icons
//! only UML draws).
//!
//! Its modules are its own, but [`effective`], a package's effective contents on one background
//! worker per open project, for UML's view of them and the agents' requests. Behind the `snapshot` feature, `snapshot` lists what the app's
//! screenshot tool, its tests across every catalogue and its window tests reach in them; only the
//! app links this crate (ADR 0004). It sits on the notations' screens' layer (10), above the
//! shell's interfaces (9) and below the shell (11), and builds for the portable target.

pub mod effective;
mod uml_actor_draw;
mod uml_actors;
mod uml_adornments;
mod uml_bindings;
mod uml_classifier;
mod uml_constraint_draw;
mod uml_constraints;
mod uml_convert;
mod uml_diagram_types;
mod uml_findings;
mod uml_imports;
mod uml_inline;
mod uml_link_draw;
mod uml_links;
mod uml_merges;
mod uml_nary;
mod uml_nav_route;
mod uml_nesting;
mod uml_object_pick;
mod uml_objects;
mod uml_package;
mod uml_package_nav;
mod uml_panel;
mod uml_profiles;
mod uml_qualifiers;
mod uml_relate;
mod uml_removal;
mod uml_said;
mod uml_sets;
mod uml_slot_paths;
mod uml_slots;
mod uml_state;
mod uml_stereotypes;
mod uml_supplier;
mod uml_templates;
mod uml_ui;
mod uml_use_case;
mod uml_values;
mod ux;

#[cfg(feature = "snapshot")]
pub mod snapshot;

#[cfg(test)]
mod tests;

pub use uml_ui::UML;
