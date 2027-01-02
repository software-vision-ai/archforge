pub mod effective;
mod uml_actors;
mod uml_adornments;
mod uml_bindings;
mod uml_classifier;
mod uml_components;
mod uml_constraint_draw;
mod uml_constraints;
mod uml_convert;
mod uml_diagram_types;
mod uml_figures;
mod uml_findings;
mod uml_imports;
mod uml_include_cycle;
mod uml_inclusion;
mod uml_inline;
mod uml_link_draw;
mod uml_links;
mod uml_merges;
mod uml_move_use_case;
mod uml_nary;
mod uml_nav_route;
mod uml_nesting;
mod uml_new_element;
mod uml_object_pick;
mod uml_objects;
mod uml_package;
mod uml_package_nav;
mod uml_panel;
mod uml_participation;
mod uml_profiles;
mod uml_qualifiers;
mod uml_relate;
mod uml_related;
mod uml_removal;
mod uml_roles;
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
mod uml_use_case_lines;
mod uml_use_cases;
mod uml_values;
mod ux;

#[cfg(feature = "snapshot")]
pub mod snapshot;

#[cfg(test)]
mod tests;

pub use uml_ui::UML;
