#![allow(clippy::too_many_lines, clippy::unreadable_literal)]

use std::sync::{Arc, LazyLock};

use archforge_mof::{Builder, ClassId, DataId, DataKind, MetaError, Metamodel, PropId, PropertySpec, TypeRef, Value};

pub const INDEX: u16 = 2;
pub const URI: &str = "http://www.omg.org/spec/UML/20161101";
pub const VERSION: &str = "2.5.1";
pub const CONTENT_HASH: &str = "28130e4e7cea905d";

pub const BOOLEAN: DataId = DataId::new(INDEX, 0);
pub const INTEGER: DataId = DataId::new(INDEX, 1);
pub const REAL: DataId = DataId::new(INDEX, 2);
pub const STRING: DataId = DataId::new(INDEX, 3);
pub const UNLIMITED_NATURAL: DataId = DataId::new(INDEX, 4);
pub const OBJECT_NODE_ORDERING_KIND: DataId = DataId::new(INDEX, 5);
pub const CONNECTOR_KIND: DataId = DataId::new(INDEX, 6);
pub const PSEUDOSTATE_KIND: DataId = DataId::new(INDEX, 7);
pub const TRANSITION_KIND: DataId = DataId::new(INDEX, 8);
pub const INTERACTION_OPERATOR_KIND: DataId = DataId::new(INDEX, 9);
pub const MESSAGE_KIND: DataId = DataId::new(INDEX, 10);
pub const MESSAGE_SORT: DataId = DataId::new(INDEX, 11);
pub const VISIBILITY_KIND: DataId = DataId::new(INDEX, 12);
pub const AGGREGATION_KIND: DataId = DataId::new(INDEX, 13);
pub const CALL_CONCURRENCY_KIND: DataId = DataId::new(INDEX, 14);
pub const PARAMETER_DIRECTION_KIND: DataId = DataId::new(INDEX, 15);
pub const PARAMETER_EFFECT_KIND: DataId = DataId::new(INDEX, 16);
pub const EXPANSION_KIND: DataId = DataId::new(INDEX, 17);

pub const ELEMENT: ClassId = ClassId::new(INDEX, 0);
pub const NAMED_ELEMENT: ClassId = ClassId::new(INDEX, 1);
pub const NAMESPACE: ClassId = ClassId::new(INDEX, 2);
pub const PARAMETERABLE_ELEMENT: ClassId = ClassId::new(INDEX, 3);
pub const PACKAGEABLE_ELEMENT: ClassId = ClassId::new(INDEX, 4);
pub const TYPE: ClassId = ClassId::new(INDEX, 5);
pub const TEMPLATEABLE_ELEMENT: ClassId = ClassId::new(INDEX, 6);
pub const REDEFINABLE_ELEMENT: ClassId = ClassId::new(INDEX, 7);
pub const CLASSIFIER: ClassId = ClassId::new(INDEX, 8);
pub const BEHAVIORED_CLASSIFIER: ClassId = ClassId::new(INDEX, 9);
pub const STRUCTURED_CLASSIFIER: ClassId = ClassId::new(INDEX, 10);
pub const ENCAPSULATED_CLASSIFIER: ClassId = ClassId::new(INDEX, 11);
pub const CLASS: ClassId = ClassId::new(INDEX, 12);
pub const BEHAVIOR: ClassId = ClassId::new(INDEX, 13);
pub const ACTIVITY: ClassId = ClassId::new(INDEX, 14);
pub const ACTIVITY_EDGE: ClassId = ClassId::new(INDEX, 15);
pub const ACTIVITY_NODE: ClassId = ClassId::new(INDEX, 16);
pub const CONTROL_NODE: ClassId = ClassId::new(INDEX, 17);
pub const FINAL_NODE: ClassId = ClassId::new(INDEX, 18);
pub const ACTIVITY_FINAL_NODE: ClassId = ClassId::new(INDEX, 19);
pub const ACTIVITY_GROUP: ClassId = ClassId::new(INDEX, 20);
pub const TYPED_ELEMENT: ClassId = ClassId::new(INDEX, 21);
pub const OBJECT_NODE: ClassId = ClassId::new(INDEX, 22);
pub const ACTIVITY_PARAMETER_NODE: ClassId = ClassId::new(INDEX, 23);
pub const ACTIVITY_PARTITION: ClassId = ClassId::new(INDEX, 24);
pub const CENTRAL_BUFFER_NODE: ClassId = ClassId::new(INDEX, 25);
pub const CONTROL_FLOW: ClassId = ClassId::new(INDEX, 26);
pub const DATA_STORE_NODE: ClassId = ClassId::new(INDEX, 27);
pub const DECISION_NODE: ClassId = ClassId::new(INDEX, 28);
pub const EXCEPTION_HANDLER: ClassId = ClassId::new(INDEX, 29);
pub const EXECUTABLE_NODE: ClassId = ClassId::new(INDEX, 30);
pub const FLOW_FINAL_NODE: ClassId = ClassId::new(INDEX, 31);
pub const FORK_NODE: ClassId = ClassId::new(INDEX, 32);
pub const INITIAL_NODE: ClassId = ClassId::new(INDEX, 33);
pub const INTERRUPTIBLE_ACTIVITY_REGION: ClassId = ClassId::new(INDEX, 34);
pub const JOIN_NODE: ClassId = ClassId::new(INDEX, 35);
pub const MERGE_NODE: ClassId = ClassId::new(INDEX, 36);
pub const OBJECT_FLOW: ClassId = ClassId::new(INDEX, 37);
pub const CONNECTABLE_ELEMENT: ClassId = ClassId::new(INDEX, 38);
pub const MULTIPLICITY_ELEMENT: ClassId = ClassId::new(INDEX, 39);
pub const VARIABLE: ClassId = ClassId::new(INDEX, 40);
pub const VALUE_SPECIFICATION: ClassId = ClassId::new(INDEX, 41);
pub const DURATION: ClassId = ClassId::new(INDEX, 42);
pub const CONSTRAINT: ClassId = ClassId::new(INDEX, 43);
pub const INTERVAL_CONSTRAINT: ClassId = ClassId::new(INDEX, 44);
pub const DURATION_CONSTRAINT: ClassId = ClassId::new(INDEX, 45);
pub const INTERVAL: ClassId = ClassId::new(INDEX, 46);
pub const DURATION_INTERVAL: ClassId = ClassId::new(INDEX, 47);
pub const OBSERVATION: ClassId = ClassId::new(INDEX, 48);
pub const DURATION_OBSERVATION: ClassId = ClassId::new(INDEX, 49);
pub const EXPRESSION: ClassId = ClassId::new(INDEX, 50);
pub const LITERAL_SPECIFICATION: ClassId = ClassId::new(INDEX, 51);
pub const LITERAL_BOOLEAN: ClassId = ClassId::new(INDEX, 52);
pub const LITERAL_INTEGER: ClassId = ClassId::new(INDEX, 53);
pub const LITERAL_NULL: ClassId = ClassId::new(INDEX, 54);
pub const LITERAL_REAL: ClassId = ClassId::new(INDEX, 55);
pub const LITERAL_STRING: ClassId = ClassId::new(INDEX, 56);
pub const LITERAL_UNLIMITED_NATURAL: ClassId = ClassId::new(INDEX, 57);
pub const OPAQUE_EXPRESSION: ClassId = ClassId::new(INDEX, 58);
pub const STRING_EXPRESSION: ClassId = ClassId::new(INDEX, 59);
pub const TIME_CONSTRAINT: ClassId = ClassId::new(INDEX, 60);
pub const TIME_EXPRESSION: ClassId = ClassId::new(INDEX, 61);
pub const TIME_INTERVAL: ClassId = ClassId::new(INDEX, 62);
pub const TIME_OBSERVATION: ClassId = ClassId::new(INDEX, 63);
pub const ACTOR: ClassId = ClassId::new(INDEX, 64);
pub const RELATIONSHIP: ClassId = ClassId::new(INDEX, 65);
pub const DIRECTED_RELATIONSHIP: ClassId = ClassId::new(INDEX, 66);
pub const EXTEND: ClassId = ClassId::new(INDEX, 67);
pub const EXTENSION_POINT: ClassId = ClassId::new(INDEX, 68);
pub const INCLUDE: ClassId = ClassId::new(INDEX, 69);
pub const USE_CASE: ClassId = ClassId::new(INDEX, 70);
pub const ASSOCIATION: ClassId = ClassId::new(INDEX, 71);
pub const ASSOCIATION_CLASS: ClassId = ClassId::new(INDEX, 72);
pub const COLLABORATION: ClassId = ClassId::new(INDEX, 73);
pub const COLLABORATION_USE: ClassId = ClassId::new(INDEX, 74);
pub const COMPONENT: ClassId = ClassId::new(INDEX, 75);
pub const DEPENDENCY: ClassId = ClassId::new(INDEX, 76);
pub const ABSTRACTION: ClassId = ClassId::new(INDEX, 77);
pub const REALIZATION: ClassId = ClassId::new(INDEX, 78);
pub const COMPONENT_REALIZATION: ClassId = ClassId::new(INDEX, 79);
pub const TEMPLATE_PARAMETER: ClassId = ClassId::new(INDEX, 80);
pub const CONNECTABLE_ELEMENT_TEMPLATE_PARAMETER: ClassId = ClassId::new(INDEX, 81);
pub const FEATURE: ClassId = ClassId::new(INDEX, 82);
pub const CONNECTOR: ClassId = ClassId::new(INDEX, 83);
pub const CONNECTOR_END: ClassId = ClassId::new(INDEX, 84);
pub const DEPLOYMENT_TARGET: ClassId = ClassId::new(INDEX, 85);
pub const STRUCTURAL_FEATURE: ClassId = ClassId::new(INDEX, 86);
pub const PROPERTY: ClassId = ClassId::new(INDEX, 87);
pub const PORT: ClassId = ClassId::new(INDEX, 88);
pub const VERTEX: ClassId = ClassId::new(INDEX, 89);
pub const CONNECTION_POINT_REFERENCE: ClassId = ClassId::new(INDEX, 90);
pub const STATE: ClassId = ClassId::new(INDEX, 91);
pub const FINAL_STATE: ClassId = ClassId::new(INDEX, 92);
pub const PROTOCOL_CONFORMANCE: ClassId = ClassId::new(INDEX, 93);
pub const STATE_MACHINE: ClassId = ClassId::new(INDEX, 94);
pub const PROTOCOL_STATE_MACHINE: ClassId = ClassId::new(INDEX, 95);
pub const TRANSITION: ClassId = ClassId::new(INDEX, 96);
pub const PROTOCOL_TRANSITION: ClassId = ClassId::new(INDEX, 97);
pub const PSEUDOSTATE: ClassId = ClassId::new(INDEX, 98);
pub const REGION: ClassId = ClassId::new(INDEX, 99);
pub const DATA_TYPE: ClassId = ClassId::new(INDEX, 100);
pub const ENUMERATION: ClassId = ClassId::new(INDEX, 101);
pub const DEPLOYED_ARTIFACT: ClassId = ClassId::new(INDEX, 102);
pub const INSTANCE_SPECIFICATION: ClassId = ClassId::new(INDEX, 103);
pub const ENUMERATION_LITERAL: ClassId = ClassId::new(INDEX, 104);
pub const INTERFACE: ClassId = ClassId::new(INDEX, 105);
pub const INTERFACE_REALIZATION: ClassId = ClassId::new(INDEX, 106);
pub const PRIMITIVE_TYPE: ClassId = ClassId::new(INDEX, 107);
pub const BEHAVIORAL_FEATURE: ClassId = ClassId::new(INDEX, 108);
pub const RECEPTION: ClassId = ClassId::new(INDEX, 109);
pub const SIGNAL: ClassId = ClassId::new(INDEX, 110);
pub const EXTENSION: ClassId = ClassId::new(INDEX, 111);
pub const EXTENSION_END: ClassId = ClassId::new(INDEX, 112);
pub const IMAGE: ClassId = ClassId::new(INDEX, 113);
pub const PACKAGE: ClassId = ClassId::new(INDEX, 114);
pub const MODEL: ClassId = ClassId::new(INDEX, 115);
pub const PACKAGE_MERGE: ClassId = ClassId::new(INDEX, 116);
pub const PROFILE: ClassId = ClassId::new(INDEX, 117);
pub const PROFILE_APPLICATION: ClassId = ClassId::new(INDEX, 118);
pub const STEREOTYPE: ClassId = ClassId::new(INDEX, 119);
pub const INTERACTION_FRAGMENT: ClassId = ClassId::new(INDEX, 120);
pub const EXECUTION_SPECIFICATION: ClassId = ClassId::new(INDEX, 121);
pub const ACTION_EXECUTION_SPECIFICATION: ClassId = ClassId::new(INDEX, 122);
pub const BEHAVIOR_EXECUTION_SPECIFICATION: ClassId = ClassId::new(INDEX, 123);
pub const COMBINED_FRAGMENT: ClassId = ClassId::new(INDEX, 124);
pub const CONSIDER_IGNORE_FRAGMENT: ClassId = ClassId::new(INDEX, 125);
pub const CONTINUATION: ClassId = ClassId::new(INDEX, 126);
pub const MESSAGE_END: ClassId = ClassId::new(INDEX, 127);
pub const OCCURRENCE_SPECIFICATION: ClassId = ClassId::new(INDEX, 128);
pub const MESSAGE_OCCURRENCE_SPECIFICATION: ClassId = ClassId::new(INDEX, 129);
pub const DESTRUCTION_OCCURRENCE_SPECIFICATION: ClassId = ClassId::new(INDEX, 130);
pub const EXECUTION_OCCURRENCE_SPECIFICATION: ClassId = ClassId::new(INDEX, 131);
pub const GATE: ClassId = ClassId::new(INDEX, 132);
pub const GENERAL_ORDERING: ClassId = ClassId::new(INDEX, 133);
pub const INTERACTION: ClassId = ClassId::new(INDEX, 134);
pub const INTERACTION_CONSTRAINT: ClassId = ClassId::new(INDEX, 135);
pub const INTERACTION_OPERAND: ClassId = ClassId::new(INDEX, 136);
pub const INTERACTION_USE: ClassId = ClassId::new(INDEX, 137);
pub const LIFELINE: ClassId = ClassId::new(INDEX, 138);
pub const MESSAGE: ClassId = ClassId::new(INDEX, 139);
pub const PART_DECOMPOSITION: ClassId = ClassId::new(INDEX, 140);
pub const STATE_INVARIANT: ClassId = ClassId::new(INDEX, 141);
pub const INFORMATION_FLOW: ClassId = ClassId::new(INDEX, 142);
pub const INFORMATION_ITEM: ClassId = ClassId::new(INDEX, 143);
pub const ARTIFACT: ClassId = ClassId::new(INDEX, 144);
pub const COMMUNICATION_PATH: ClassId = ClassId::new(INDEX, 145);
pub const DEPLOYMENT: ClassId = ClassId::new(INDEX, 146);
pub const DEPLOYMENT_SPECIFICATION: ClassId = ClassId::new(INDEX, 147);
pub const NODE: ClassId = ClassId::new(INDEX, 148);
pub const DEVICE: ClassId = ClassId::new(INDEX, 149);
pub const EXECUTION_ENVIRONMENT: ClassId = ClassId::new(INDEX, 150);
pub const MANIFESTATION: ClassId = ClassId::new(INDEX, 151);
pub const COMMENT: ClassId = ClassId::new(INDEX, 152);
pub const ELEMENT_IMPORT: ClassId = ClassId::new(INDEX, 153);
pub const PACKAGE_IMPORT: ClassId = ClassId::new(INDEX, 154);
pub const TEMPLATE_BINDING: ClassId = ClassId::new(INDEX, 155);
pub const TEMPLATE_PARAMETER_SUBSTITUTION: ClassId = ClassId::new(INDEX, 156);
pub const TEMPLATE_SIGNATURE: ClassId = ClassId::new(INDEX, 157);
pub const USAGE: ClassId = ClassId::new(INDEX, 158);
pub const EVENT: ClassId = ClassId::new(INDEX, 159);
pub const MESSAGE_EVENT: ClassId = ClassId::new(INDEX, 160);
pub const ANY_RECEIVE_EVENT: ClassId = ClassId::new(INDEX, 161);
pub const CALL_EVENT: ClassId = ClassId::new(INDEX, 162);
pub const CHANGE_EVENT: ClassId = ClassId::new(INDEX, 163);
pub const OPAQUE_BEHAVIOR: ClassId = ClassId::new(INDEX, 164);
pub const FUNCTION_BEHAVIOR: ClassId = ClassId::new(INDEX, 165);
pub const SIGNAL_EVENT: ClassId = ClassId::new(INDEX, 166);
pub const TIME_EVENT: ClassId = ClassId::new(INDEX, 167);
pub const TRIGGER: ClassId = ClassId::new(INDEX, 168);
pub const SUBSTITUTION: ClassId = ClassId::new(INDEX, 169);
pub const CLASSIFIER_TEMPLATE_PARAMETER: ClassId = ClassId::new(INDEX, 170);
pub const GENERALIZATION: ClassId = ClassId::new(INDEX, 171);
pub const GENERALIZATION_SET: ClassId = ClassId::new(INDEX, 172);
pub const INSTANCE_VALUE: ClassId = ClassId::new(INDEX, 173);
pub const OPERATION: ClassId = ClassId::new(INDEX, 174);
pub const OPERATION_TEMPLATE_PARAMETER: ClassId = ClassId::new(INDEX, 175);
pub const PARAMETER: ClassId = ClassId::new(INDEX, 176);
pub const PARAMETER_SET: ClassId = ClassId::new(INDEX, 177);
pub const REDEFINABLE_TEMPLATE_SIGNATURE: ClassId = ClassId::new(INDEX, 178);
pub const SLOT: ClassId = ClassId::new(INDEX, 179);
pub const ACTION: ClassId = ClassId::new(INDEX, 180);
pub const VALUE_SPECIFICATION_ACTION: ClassId = ClassId::new(INDEX, 181);
pub const VARIABLE_ACTION: ClassId = ClassId::new(INDEX, 182);
pub const LINK_ACTION: ClassId = ClassId::new(INDEX, 183);
pub const WRITE_LINK_ACTION: ClassId = ClassId::new(INDEX, 184);
pub const STRUCTURAL_FEATURE_ACTION: ClassId = ClassId::new(INDEX, 185);
pub const WRITE_STRUCTURAL_FEATURE_ACTION: ClassId = ClassId::new(INDEX, 186);
pub const WRITE_VARIABLE_ACTION: ClassId = ClassId::new(INDEX, 187);
pub const ACCEPT_EVENT_ACTION: ClassId = ClassId::new(INDEX, 188);
pub const ACCEPT_CALL_ACTION: ClassId = ClassId::new(INDEX, 189);
pub const PIN: ClassId = ClassId::new(INDEX, 190);
pub const INPUT_PIN: ClassId = ClassId::new(INDEX, 191);
pub const ACTION_INPUT_PIN: ClassId = ClassId::new(INDEX, 192);
pub const ADD_STRUCTURAL_FEATURE_VALUE_ACTION: ClassId = ClassId::new(INDEX, 193);
pub const ADD_VARIABLE_VALUE_ACTION: ClassId = ClassId::new(INDEX, 194);
pub const INVOCATION_ACTION: ClassId = ClassId::new(INDEX, 195);
pub const BROADCAST_SIGNAL_ACTION: ClassId = ClassId::new(INDEX, 196);
pub const CALL_ACTION: ClassId = ClassId::new(INDEX, 197);
pub const CALL_BEHAVIOR_ACTION: ClassId = ClassId::new(INDEX, 198);
pub const CALL_OPERATION_ACTION: ClassId = ClassId::new(INDEX, 199);
pub const CLAUSE: ClassId = ClassId::new(INDEX, 200);
pub const CLEAR_ASSOCIATION_ACTION: ClassId = ClassId::new(INDEX, 201);
pub const CLEAR_STRUCTURAL_FEATURE_ACTION: ClassId = ClassId::new(INDEX, 202);
pub const CLEAR_VARIABLE_ACTION: ClassId = ClassId::new(INDEX, 203);
pub const STRUCTURED_ACTIVITY_NODE: ClassId = ClassId::new(INDEX, 204);
pub const CONDITIONAL_NODE: ClassId = ClassId::new(INDEX, 205);
pub const CREATE_LINK_ACTION: ClassId = ClassId::new(INDEX, 206);
pub const CREATE_LINK_OBJECT_ACTION: ClassId = ClassId::new(INDEX, 207);
pub const CREATE_OBJECT_ACTION: ClassId = ClassId::new(INDEX, 208);
pub const DESTROY_LINK_ACTION: ClassId = ClassId::new(INDEX, 209);
pub const DESTROY_OBJECT_ACTION: ClassId = ClassId::new(INDEX, 210);
pub const EXPANSION_NODE: ClassId = ClassId::new(INDEX, 211);
pub const EXPANSION_REGION: ClassId = ClassId::new(INDEX, 212);
pub const LINK_END_DATA: ClassId = ClassId::new(INDEX, 213);
pub const LINK_END_CREATION_DATA: ClassId = ClassId::new(INDEX, 214);
pub const LINK_END_DESTRUCTION_DATA: ClassId = ClassId::new(INDEX, 215);
pub const LOOP_NODE: ClassId = ClassId::new(INDEX, 216);
pub const OPAQUE_ACTION: ClassId = ClassId::new(INDEX, 217);
pub const OUTPUT_PIN: ClassId = ClassId::new(INDEX, 218);
pub const QUALIFIER_VALUE: ClassId = ClassId::new(INDEX, 219);
pub const RAISE_EXCEPTION_ACTION: ClassId = ClassId::new(INDEX, 220);
pub const READ_EXTENT_ACTION: ClassId = ClassId::new(INDEX, 221);
pub const READ_IS_CLASSIFIED_OBJECT_ACTION: ClassId = ClassId::new(INDEX, 222);
pub const READ_LINK_ACTION: ClassId = ClassId::new(INDEX, 223);
pub const READ_LINK_OBJECT_END_ACTION: ClassId = ClassId::new(INDEX, 224);
pub const READ_LINK_OBJECT_END_QUALIFIER_ACTION: ClassId = ClassId::new(INDEX, 225);
pub const READ_SELF_ACTION: ClassId = ClassId::new(INDEX, 226);
pub const READ_STRUCTURAL_FEATURE_ACTION: ClassId = ClassId::new(INDEX, 227);
pub const READ_VARIABLE_ACTION: ClassId = ClassId::new(INDEX, 228);
pub const RECLASSIFY_OBJECT_ACTION: ClassId = ClassId::new(INDEX, 229);
pub const REDUCE_ACTION: ClassId = ClassId::new(INDEX, 230);
pub const REMOVE_STRUCTURAL_FEATURE_VALUE_ACTION: ClassId = ClassId::new(INDEX, 231);
pub const REMOVE_VARIABLE_VALUE_ACTION: ClassId = ClassId::new(INDEX, 232);
pub const REPLY_ACTION: ClassId = ClassId::new(INDEX, 233);
pub const SEND_OBJECT_ACTION: ClassId = ClassId::new(INDEX, 234);
pub const SEND_SIGNAL_ACTION: ClassId = ClassId::new(INDEX, 235);
pub const SEQUENCE_NODE: ClassId = ClassId::new(INDEX, 236);
pub const START_CLASSIFIER_BEHAVIOR_ACTION: ClassId = ClassId::new(INDEX, 237);
pub const START_OBJECT_BEHAVIOR_ACTION: ClassId = ClassId::new(INDEX, 238);
pub const TEST_IDENTITY_ACTION: ClassId = ClassId::new(INDEX, 239);
pub const UNMARSHALL_ACTION: ClassId = ClassId::new(INDEX, 240);
pub const VALUE_PIN: ClassId = ClassId::new(INDEX, 241);

pub mod element {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_COMMENT: PropId = PropId::new(INDEX, 0);
    pub const OWNED_ELEMENT: PropId = PropId::new(INDEX, 1);
    pub const OWNER: PropId = PropId::new(INDEX, 2);
}
pub mod named_element {
    use super::INDEX;
    use super::PropId;
    pub const CLIENT_DEPENDENCY: PropId = PropId::new(INDEX, 3);
    pub const NAME: PropId = PropId::new(INDEX, 4);
    pub const NAME_EXPRESSION: PropId = PropId::new(INDEX, 5);
    pub const NAMESPACE: PropId = PropId::new(INDEX, 6);
    pub const QUALIFIED_NAME: PropId = PropId::new(INDEX, 7);
    pub const VISIBILITY: PropId = PropId::new(INDEX, 8);
}
pub mod namespace {
    use super::INDEX;
    use super::PropId;
    pub const ELEMENT_IMPORT: PropId = PropId::new(INDEX, 9);
    pub const IMPORTED_MEMBER: PropId = PropId::new(INDEX, 10);
    pub const MEMBER: PropId = PropId::new(INDEX, 11);
    pub const OWNED_MEMBER: PropId = PropId::new(INDEX, 12);
    pub const OWNED_RULE: PropId = PropId::new(INDEX, 13);
    pub const PACKAGE_IMPORT: PropId = PropId::new(INDEX, 14);
}
pub mod parameterable_element {
    use super::INDEX;
    use super::PropId;
    pub const OWNING_TEMPLATE_PARAMETER: PropId = PropId::new(INDEX, 15);
    pub const TEMPLATE_PARAMETER: PropId = PropId::new(INDEX, 16);
}
pub mod packageable_element {
    use super::INDEX;
    use super::PropId;
    pub const VISIBILITY: PropId = PropId::new(INDEX, 17);
}
pub mod type_ {
    use super::INDEX;
    use super::PropId;
    pub const PACKAGE: PropId = PropId::new(INDEX, 18);
}
pub mod templateable_element {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_TEMPLATE_SIGNATURE: PropId = PropId::new(INDEX, 19);
    pub const TEMPLATE_BINDING: PropId = PropId::new(INDEX, 20);
}
pub mod redefinable_element {
    use super::INDEX;
    use super::PropId;
    pub const IS_LEAF: PropId = PropId::new(INDEX, 21);
    pub const REDEFINED_ELEMENT: PropId = PropId::new(INDEX, 22);
    pub const REDEFINITION_CONTEXT: PropId = PropId::new(INDEX, 23);
}
pub mod classifier {
    use super::INDEX;
    use super::PropId;
    pub const ATTRIBUTE: PropId = PropId::new(INDEX, 24);
    pub const COLLABORATION_USE: PropId = PropId::new(INDEX, 25);
    pub const FEATURE: PropId = PropId::new(INDEX, 26);
    pub const GENERAL: PropId = PropId::new(INDEX, 27);
    pub const GENERALIZATION: PropId = PropId::new(INDEX, 28);
    pub const INHERITED_MEMBER: PropId = PropId::new(INDEX, 29);
    pub const IS_ABSTRACT: PropId = PropId::new(INDEX, 30);
    pub const IS_FINAL_SPECIALIZATION: PropId = PropId::new(INDEX, 31);
    pub const OWNED_TEMPLATE_SIGNATURE: PropId = PropId::new(INDEX, 32);
    pub const OWNED_USE_CASE: PropId = PropId::new(INDEX, 33);
    pub const POWERTYPE_EXTENT: PropId = PropId::new(INDEX, 34);
    pub const REDEFINED_CLASSIFIER: PropId = PropId::new(INDEX, 35);
    pub const REPRESENTATION: PropId = PropId::new(INDEX, 36);
    pub const SUBSTITUTION: PropId = PropId::new(INDEX, 37);
    pub const TEMPLATE_PARAMETER: PropId = PropId::new(INDEX, 38);
    pub const USE_CASE: PropId = PropId::new(INDEX, 39);
}
pub mod behaviored_classifier {
    use super::INDEX;
    use super::PropId;
    pub const CLASSIFIER_BEHAVIOR: PropId = PropId::new(INDEX, 40);
    pub const INTERFACE_REALIZATION: PropId = PropId::new(INDEX, 41);
    pub const OWNED_BEHAVIOR: PropId = PropId::new(INDEX, 42);
}
pub mod structured_classifier {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_ATTRIBUTE: PropId = PropId::new(INDEX, 43);
    pub const OWNED_CONNECTOR: PropId = PropId::new(INDEX, 44);
    pub const PART: PropId = PropId::new(INDEX, 45);
    pub const ROLE: PropId = PropId::new(INDEX, 46);
}
pub mod encapsulated_classifier {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_PORT: PropId = PropId::new(INDEX, 47);
}
pub mod class {
    use super::INDEX;
    use super::PropId;
    pub const EXTENSION: PropId = PropId::new(INDEX, 48);
    pub const IS_ABSTRACT: PropId = PropId::new(INDEX, 49);
    pub const IS_ACTIVE: PropId = PropId::new(INDEX, 50);
    pub const NESTED_CLASSIFIER: PropId = PropId::new(INDEX, 51);
    pub const OWNED_ATTRIBUTE: PropId = PropId::new(INDEX, 52);
    pub const OWNED_OPERATION: PropId = PropId::new(INDEX, 53);
    pub const OWNED_RECEPTION: PropId = PropId::new(INDEX, 54);
    pub const SUPER_CLASS: PropId = PropId::new(INDEX, 55);
}
pub mod behavior {
    use super::INDEX;
    use super::PropId;
    pub const CONTEXT: PropId = PropId::new(INDEX, 56);
    pub const IS_REENTRANT: PropId = PropId::new(INDEX, 57);
    pub const OWNED_PARAMETER: PropId = PropId::new(INDEX, 58);
    pub const OWNED_PARAMETER_SET: PropId = PropId::new(INDEX, 59);
    pub const POSTCONDITION: PropId = PropId::new(INDEX, 60);
    pub const PRECONDITION: PropId = PropId::new(INDEX, 61);
    pub const SPECIFICATION: PropId = PropId::new(INDEX, 62);
    pub const REDEFINED_BEHAVIOR: PropId = PropId::new(INDEX, 63);
}
pub mod activity {
    use super::INDEX;
    use super::PropId;
    pub const EDGE: PropId = PropId::new(INDEX, 64);
    pub const GROUP: PropId = PropId::new(INDEX, 65);
    pub const IS_READ_ONLY: PropId = PropId::new(INDEX, 66);
    pub const IS_SINGLE_EXECUTION: PropId = PropId::new(INDEX, 67);
    pub const NODE: PropId = PropId::new(INDEX, 68);
    pub const PARTITION: PropId = PropId::new(INDEX, 69);
    pub const STRUCTURED_NODE: PropId = PropId::new(INDEX, 70);
    pub const VARIABLE: PropId = PropId::new(INDEX, 71);
}
pub mod activity_edge {
    use super::INDEX;
    use super::PropId;
    pub const ACTIVITY: PropId = PropId::new(INDEX, 72);
    pub const GUARD: PropId = PropId::new(INDEX, 73);
    pub const IN_GROUP: PropId = PropId::new(INDEX, 74);
    pub const IN_PARTITION: PropId = PropId::new(INDEX, 75);
    pub const IN_STRUCTURED_NODE: PropId = PropId::new(INDEX, 76);
    pub const INTERRUPTS: PropId = PropId::new(INDEX, 77);
    pub const REDEFINED_EDGE: PropId = PropId::new(INDEX, 78);
    pub const SOURCE: PropId = PropId::new(INDEX, 79);
    pub const TARGET: PropId = PropId::new(INDEX, 80);
    pub const WEIGHT: PropId = PropId::new(INDEX, 81);
}
pub mod activity_node {
    use super::INDEX;
    use super::PropId;
    pub const ACTIVITY: PropId = PropId::new(INDEX, 82);
    pub const IN_GROUP: PropId = PropId::new(INDEX, 83);
    pub const IN_INTERRUPTIBLE_REGION: PropId = PropId::new(INDEX, 84);
    pub const IN_PARTITION: PropId = PropId::new(INDEX, 85);
    pub const IN_STRUCTURED_NODE: PropId = PropId::new(INDEX, 86);
    pub const INCOMING: PropId = PropId::new(INDEX, 87);
    pub const OUTGOING: PropId = PropId::new(INDEX, 88);
    pub const REDEFINED_NODE: PropId = PropId::new(INDEX, 89);
}
pub mod activity_group {
    use super::INDEX;
    use super::PropId;
    pub const CONTAINED_EDGE: PropId = PropId::new(INDEX, 90);
    pub const CONTAINED_NODE: PropId = PropId::new(INDEX, 91);
    pub const IN_ACTIVITY: PropId = PropId::new(INDEX, 92);
    pub const SUBGROUP: PropId = PropId::new(INDEX, 93);
    pub const SUPER_GROUP: PropId = PropId::new(INDEX, 94);
}
pub mod typed_element {
    use super::INDEX;
    use super::PropId;
    pub const TYPE: PropId = PropId::new(INDEX, 95);
}
pub mod object_node {
    use super::INDEX;
    use super::PropId;
    pub const IN_STATE: PropId = PropId::new(INDEX, 96);
    pub const IS_CONTROL_TYPE: PropId = PropId::new(INDEX, 97);
    pub const ORDERING: PropId = PropId::new(INDEX, 98);
    pub const SELECTION: PropId = PropId::new(INDEX, 99);
    pub const UPPER_BOUND: PropId = PropId::new(INDEX, 100);
}
pub mod activity_parameter_node {
    use super::INDEX;
    use super::PropId;
    pub const PARAMETER: PropId = PropId::new(INDEX, 101);
}
pub mod activity_partition {
    use super::INDEX;
    use super::PropId;
    pub const EDGE: PropId = PropId::new(INDEX, 102);
    pub const IS_DIMENSION: PropId = PropId::new(INDEX, 103);
    pub const IS_EXTERNAL: PropId = PropId::new(INDEX, 104);
    pub const NODE: PropId = PropId::new(INDEX, 105);
    pub const REPRESENTS: PropId = PropId::new(INDEX, 106);
    pub const SUBPARTITION: PropId = PropId::new(INDEX, 107);
    pub const SUPER_PARTITION: PropId = PropId::new(INDEX, 108);
}
pub mod decision_node {
    use super::INDEX;
    use super::PropId;
    pub const DECISION_INPUT: PropId = PropId::new(INDEX, 109);
    pub const DECISION_INPUT_FLOW: PropId = PropId::new(INDEX, 110);
}
pub mod exception_handler {
    use super::INDEX;
    use super::PropId;
    pub const EXCEPTION_INPUT: PropId = PropId::new(INDEX, 111);
    pub const EXCEPTION_TYPE: PropId = PropId::new(INDEX, 112);
    pub const HANDLER_BODY: PropId = PropId::new(INDEX, 113);
    pub const PROTECTED_NODE: PropId = PropId::new(INDEX, 114);
}
pub mod executable_node {
    use super::INDEX;
    use super::PropId;
    pub const HANDLER: PropId = PropId::new(INDEX, 115);
}
pub mod interruptible_activity_region {
    use super::INDEX;
    use super::PropId;
    pub const INTERRUPTING_EDGE: PropId = PropId::new(INDEX, 116);
    pub const NODE: PropId = PropId::new(INDEX, 117);
}
pub mod join_node {
    use super::INDEX;
    use super::PropId;
    pub const IS_COMBINE_DUPLICATE: PropId = PropId::new(INDEX, 118);
    pub const JOIN_SPEC: PropId = PropId::new(INDEX, 119);
}
pub mod object_flow {
    use super::INDEX;
    use super::PropId;
    pub const IS_MULTICAST: PropId = PropId::new(INDEX, 120);
    pub const IS_MULTIRECEIVE: PropId = PropId::new(INDEX, 121);
    pub const SELECTION: PropId = PropId::new(INDEX, 122);
    pub const TRANSFORMATION: PropId = PropId::new(INDEX, 123);
}
pub mod connectable_element {
    use super::INDEX;
    use super::PropId;
    pub const END: PropId = PropId::new(INDEX, 124);
    pub const TEMPLATE_PARAMETER: PropId = PropId::new(INDEX, 125);
}
pub mod multiplicity_element {
    use super::INDEX;
    use super::PropId;
    pub const IS_ORDERED: PropId = PropId::new(INDEX, 126);
    pub const IS_UNIQUE: PropId = PropId::new(INDEX, 127);
    pub const LOWER: PropId = PropId::new(INDEX, 128);
    pub const LOWER_VALUE: PropId = PropId::new(INDEX, 129);
    pub const UPPER: PropId = PropId::new(INDEX, 130);
    pub const UPPER_VALUE: PropId = PropId::new(INDEX, 131);
}
pub mod variable {
    use super::INDEX;
    use super::PropId;
    pub const ACTIVITY_SCOPE: PropId = PropId::new(INDEX, 132);
    pub const SCOPE: PropId = PropId::new(INDEX, 133);
}
pub mod duration {
    use super::INDEX;
    use super::PropId;
    pub const EXPR: PropId = PropId::new(INDEX, 134);
    pub const OBSERVATION: PropId = PropId::new(INDEX, 135);
}
pub mod constraint {
    use super::INDEX;
    use super::PropId;
    pub const CONSTRAINED_ELEMENT: PropId = PropId::new(INDEX, 136);
    pub const CONTEXT: PropId = PropId::new(INDEX, 137);
    pub const SPECIFICATION: PropId = PropId::new(INDEX, 138);
}
pub mod interval_constraint {
    use super::INDEX;
    use super::PropId;
    pub const SPECIFICATION: PropId = PropId::new(INDEX, 139);
}
pub mod duration_constraint {
    use super::INDEX;
    use super::PropId;
    pub const FIRST_EVENT: PropId = PropId::new(INDEX, 140);
    pub const SPECIFICATION: PropId = PropId::new(INDEX, 141);
}
pub mod interval {
    use super::INDEX;
    use super::PropId;
    pub const MAX: PropId = PropId::new(INDEX, 142);
    pub const MIN: PropId = PropId::new(INDEX, 143);
}
pub mod duration_interval {
    use super::INDEX;
    use super::PropId;
    pub const MAX: PropId = PropId::new(INDEX, 144);
    pub const MIN: PropId = PropId::new(INDEX, 145);
}
pub mod duration_observation {
    use super::INDEX;
    use super::PropId;
    pub const EVENT: PropId = PropId::new(INDEX, 146);
    pub const FIRST_EVENT: PropId = PropId::new(INDEX, 147);
}
pub mod expression {
    use super::INDEX;
    use super::PropId;
    pub const OPERAND: PropId = PropId::new(INDEX, 148);
    pub const SYMBOL: PropId = PropId::new(INDEX, 149);
}
pub mod literal_boolean {
    use super::INDEX;
    use super::PropId;
    pub const VALUE: PropId = PropId::new(INDEX, 150);
}
pub mod literal_integer {
    use super::INDEX;
    use super::PropId;
    pub const VALUE: PropId = PropId::new(INDEX, 151);
}
pub mod literal_real {
    use super::INDEX;
    use super::PropId;
    pub const VALUE: PropId = PropId::new(INDEX, 152);
}
pub mod literal_string {
    use super::INDEX;
    use super::PropId;
    pub const VALUE: PropId = PropId::new(INDEX, 153);
}
pub mod literal_unlimited_natural {
    use super::INDEX;
    use super::PropId;
    pub const VALUE: PropId = PropId::new(INDEX, 154);
}
pub mod opaque_expression {
    use super::INDEX;
    use super::PropId;
    pub const BEHAVIOR: PropId = PropId::new(INDEX, 155);
    pub const BODY: PropId = PropId::new(INDEX, 156);
    pub const LANGUAGE: PropId = PropId::new(INDEX, 157);
    pub const RESULT: PropId = PropId::new(INDEX, 158);
}
pub mod string_expression {
    use super::INDEX;
    use super::PropId;
    pub const OWNING_EXPRESSION: PropId = PropId::new(INDEX, 159);
    pub const SUB_EXPRESSION: PropId = PropId::new(INDEX, 160);
}
pub mod time_constraint {
    use super::INDEX;
    use super::PropId;
    pub const FIRST_EVENT: PropId = PropId::new(INDEX, 161);
    pub const SPECIFICATION: PropId = PropId::new(INDEX, 162);
}
pub mod time_expression {
    use super::INDEX;
    use super::PropId;
    pub const EXPR: PropId = PropId::new(INDEX, 163);
    pub const OBSERVATION: PropId = PropId::new(INDEX, 164);
}
pub mod time_interval {
    use super::INDEX;
    use super::PropId;
    pub const MAX: PropId = PropId::new(INDEX, 165);
    pub const MIN: PropId = PropId::new(INDEX, 166);
}
pub mod time_observation {
    use super::INDEX;
    use super::PropId;
    pub const EVENT: PropId = PropId::new(INDEX, 167);
    pub const FIRST_EVENT: PropId = PropId::new(INDEX, 168);
}
pub mod relationship {
    use super::INDEX;
    use super::PropId;
    pub const RELATED_ELEMENT: PropId = PropId::new(INDEX, 169);
}
pub mod directed_relationship {
    use super::INDEX;
    use super::PropId;
    pub const SOURCE: PropId = PropId::new(INDEX, 170);
    pub const TARGET: PropId = PropId::new(INDEX, 171);
}
pub mod extend {
    use super::INDEX;
    use super::PropId;
    pub const CONDITION: PropId = PropId::new(INDEX, 172);
    pub const EXTENDED_CASE: PropId = PropId::new(INDEX, 173);
    pub const EXTENSION: PropId = PropId::new(INDEX, 174);
    pub const EXTENSION_LOCATION: PropId = PropId::new(INDEX, 175);
}
pub mod extension_point {
    use super::INDEX;
    use super::PropId;
    pub const USE_CASE: PropId = PropId::new(INDEX, 176);
}
pub mod include {
    use super::INDEX;
    use super::PropId;
    pub const ADDITION: PropId = PropId::new(INDEX, 177);
    pub const INCLUDING_CASE: PropId = PropId::new(INDEX, 178);
}
pub mod use_case {
    use super::INDEX;
    use super::PropId;
    pub const EXTEND: PropId = PropId::new(INDEX, 179);
    pub const EXTENSION_POINT: PropId = PropId::new(INDEX, 180);
    pub const INCLUDE: PropId = PropId::new(INDEX, 181);
    pub const SUBJECT: PropId = PropId::new(INDEX, 182);
}
pub mod association {
    use super::INDEX;
    use super::PropId;
    pub const END_TYPE: PropId = PropId::new(INDEX, 183);
    pub const IS_DERIVED: PropId = PropId::new(INDEX, 184);
    pub const MEMBER_END: PropId = PropId::new(INDEX, 185);
    pub const NAVIGABLE_OWNED_END: PropId = PropId::new(INDEX, 186);
    pub const OWNED_END: PropId = PropId::new(INDEX, 187);
}
pub mod collaboration {
    use super::INDEX;
    use super::PropId;
    pub const COLLABORATION_ROLE: PropId = PropId::new(INDEX, 188);
}
pub mod collaboration_use {
    use super::INDEX;
    use super::PropId;
    pub const ROLE_BINDING: PropId = PropId::new(INDEX, 189);
    pub const TYPE: PropId = PropId::new(INDEX, 190);
}
pub mod component {
    use super::INDEX;
    use super::PropId;
    pub const IS_INDIRECTLY_INSTANTIATED: PropId = PropId::new(INDEX, 191);
    pub const PACKAGED_ELEMENT: PropId = PropId::new(INDEX, 192);
    pub const PROVIDED: PropId = PropId::new(INDEX, 193);
    pub const REALIZATION: PropId = PropId::new(INDEX, 194);
    pub const REQUIRED: PropId = PropId::new(INDEX, 195);
}
pub mod dependency {
    use super::INDEX;
    use super::PropId;
    pub const CLIENT: PropId = PropId::new(INDEX, 196);
    pub const SUPPLIER: PropId = PropId::new(INDEX, 197);
}
pub mod abstraction {
    use super::INDEX;
    use super::PropId;
    pub const MAPPING: PropId = PropId::new(INDEX, 198);
}
pub mod component_realization {
    use super::INDEX;
    use super::PropId;
    pub const ABSTRACTION: PropId = PropId::new(INDEX, 199);
    pub const REALIZING_CLASSIFIER: PropId = PropId::new(INDEX, 200);
}
pub mod template_parameter {
    use super::INDEX;
    use super::PropId;
    pub const DEFAULT: PropId = PropId::new(INDEX, 201);
    pub const OWNED_DEFAULT: PropId = PropId::new(INDEX, 202);
    pub const OWNED_PARAMETERED_ELEMENT: PropId = PropId::new(INDEX, 203);
    pub const PARAMETERED_ELEMENT: PropId = PropId::new(INDEX, 204);
    pub const SIGNATURE: PropId = PropId::new(INDEX, 205);
}
pub mod connectable_element_template_parameter {
    use super::INDEX;
    use super::PropId;
    pub const PARAMETERED_ELEMENT: PropId = PropId::new(INDEX, 206);
}
pub mod feature {
    use super::INDEX;
    use super::PropId;
    pub const FEATURING_CLASSIFIER: PropId = PropId::new(INDEX, 207);
    pub const IS_STATIC: PropId = PropId::new(INDEX, 208);
}
pub mod connector {
    use super::INDEX;
    use super::PropId;
    pub const CONTRACT: PropId = PropId::new(INDEX, 209);
    pub const END: PropId = PropId::new(INDEX, 210);
    pub const KIND: PropId = PropId::new(INDEX, 211);
    pub const REDEFINED_CONNECTOR: PropId = PropId::new(INDEX, 212);
    pub const TYPE: PropId = PropId::new(INDEX, 213);
}
pub mod connector_end {
    use super::INDEX;
    use super::PropId;
    pub const DEFINING_END: PropId = PropId::new(INDEX, 214);
    pub const PART_WITH_PORT: PropId = PropId::new(INDEX, 215);
    pub const ROLE: PropId = PropId::new(INDEX, 216);
}
pub mod deployment_target {
    use super::INDEX;
    use super::PropId;
    pub const DEPLOYED_ELEMENT: PropId = PropId::new(INDEX, 217);
    pub const DEPLOYMENT: PropId = PropId::new(INDEX, 218);
}
pub mod structural_feature {
    use super::INDEX;
    use super::PropId;
    pub const IS_READ_ONLY: PropId = PropId::new(INDEX, 219);
}
pub mod property {
    use super::INDEX;
    use super::PropId;
    pub const AGGREGATION: PropId = PropId::new(INDEX, 220);
    pub const ASSOCIATION: PropId = PropId::new(INDEX, 221);
    pub const ASSOCIATION_END: PropId = PropId::new(INDEX, 222);
    pub const CLASS: PropId = PropId::new(INDEX, 223);
    pub const DATATYPE: PropId = PropId::new(INDEX, 224);
    pub const DEFAULT_VALUE: PropId = PropId::new(INDEX, 225);
    pub const INTERFACE: PropId = PropId::new(INDEX, 226);
    pub const IS_COMPOSITE: PropId = PropId::new(INDEX, 227);
    pub const IS_DERIVED: PropId = PropId::new(INDEX, 228);
    pub const IS_DERIVED_UNION: PropId = PropId::new(INDEX, 229);
    pub const IS_ID: PropId = PropId::new(INDEX, 230);
    pub const OPPOSITE: PropId = PropId::new(INDEX, 231);
    pub const OWNING_ASSOCIATION: PropId = PropId::new(INDEX, 232);
    pub const QUALIFIER: PropId = PropId::new(INDEX, 233);
    pub const REDEFINED_PROPERTY: PropId = PropId::new(INDEX, 234);
    pub const SUBSETTED_PROPERTY: PropId = PropId::new(INDEX, 235);
}
pub mod port {
    use super::INDEX;
    use super::PropId;
    pub const IS_BEHAVIOR: PropId = PropId::new(INDEX, 236);
    pub const IS_CONJUGATED: PropId = PropId::new(INDEX, 237);
    pub const IS_SERVICE: PropId = PropId::new(INDEX, 238);
    pub const PROTOCOL: PropId = PropId::new(INDEX, 239);
    pub const PROVIDED: PropId = PropId::new(INDEX, 240);
    pub const REDEFINED_PORT: PropId = PropId::new(INDEX, 241);
    pub const REQUIRED: PropId = PropId::new(INDEX, 242);
}
pub mod vertex {
    use super::INDEX;
    use super::PropId;
    pub const CONTAINER: PropId = PropId::new(INDEX, 243);
    pub const INCOMING: PropId = PropId::new(INDEX, 244);
    pub const OUTGOING: PropId = PropId::new(INDEX, 245);
    pub const REDEFINITION_CONTEXT: PropId = PropId::new(INDEX, 246);
    pub const REDEFINED_VERTEX: PropId = PropId::new(INDEX, 247);
}
pub mod connection_point_reference {
    use super::INDEX;
    use super::PropId;
    pub const ENTRY: PropId = PropId::new(INDEX, 248);
    pub const EXIT: PropId = PropId::new(INDEX, 249);
    pub const STATE: PropId = PropId::new(INDEX, 250);
}
pub mod state {
    use super::INDEX;
    use super::PropId;
    pub const CONNECTION: PropId = PropId::new(INDEX, 251);
    pub const CONNECTION_POINT: PropId = PropId::new(INDEX, 252);
    pub const DEFERRABLE_TRIGGER: PropId = PropId::new(INDEX, 253);
    pub const DO_ACTIVITY: PropId = PropId::new(INDEX, 254);
    pub const ENTRY: PropId = PropId::new(INDEX, 255);
    pub const EXIT: PropId = PropId::new(INDEX, 256);
    pub const IS_COMPOSITE: PropId = PropId::new(INDEX, 257);
    pub const IS_ORTHOGONAL: PropId = PropId::new(INDEX, 258);
    pub const IS_SIMPLE: PropId = PropId::new(INDEX, 259);
    pub const IS_SUBMACHINE_STATE: PropId = PropId::new(INDEX, 260);
    pub const REGION: PropId = PropId::new(INDEX, 261);
    pub const STATE_INVARIANT: PropId = PropId::new(INDEX, 262);
    pub const SUBMACHINE: PropId = PropId::new(INDEX, 263);
}
pub mod protocol_conformance {
    use super::INDEX;
    use super::PropId;
    pub const GENERAL_MACHINE: PropId = PropId::new(INDEX, 264);
    pub const SPECIFIC_MACHINE: PropId = PropId::new(INDEX, 265);
}
pub mod state_machine {
    use super::INDEX;
    use super::PropId;
    pub const CONNECTION_POINT: PropId = PropId::new(INDEX, 266);
    pub const EXTENDED_STATE_MACHINE: PropId = PropId::new(INDEX, 267);
    pub const REGION: PropId = PropId::new(INDEX, 268);
    pub const SUBMACHINE_STATE: PropId = PropId::new(INDEX, 269);
}
pub mod protocol_state_machine {
    use super::INDEX;
    use super::PropId;
    pub const CONFORMANCE: PropId = PropId::new(INDEX, 270);
}
pub mod transition {
    use super::INDEX;
    use super::PropId;
    pub const CONTAINER: PropId = PropId::new(INDEX, 271);
    pub const EFFECT: PropId = PropId::new(INDEX, 272);
    pub const GUARD: PropId = PropId::new(INDEX, 273);
    pub const KIND: PropId = PropId::new(INDEX, 274);
    pub const REDEFINED_TRANSITION: PropId = PropId::new(INDEX, 275);
    pub const REDEFINITION_CONTEXT: PropId = PropId::new(INDEX, 276);
    pub const SOURCE: PropId = PropId::new(INDEX, 277);
    pub const TARGET: PropId = PropId::new(INDEX, 278);
    pub const TRIGGER: PropId = PropId::new(INDEX, 279);
}
pub mod protocol_transition {
    use super::INDEX;
    use super::PropId;
    pub const POST_CONDITION: PropId = PropId::new(INDEX, 280);
    pub const PRE_CONDITION: PropId = PropId::new(INDEX, 281);
    pub const REFERRED: PropId = PropId::new(INDEX, 282);
}
pub mod pseudostate {
    use super::INDEX;
    use super::PropId;
    pub const KIND: PropId = PropId::new(INDEX, 283);
    pub const STATE: PropId = PropId::new(INDEX, 284);
    pub const STATE_MACHINE: PropId = PropId::new(INDEX, 285);
}
pub mod region {
    use super::INDEX;
    use super::PropId;
    pub const EXTENDED_REGION: PropId = PropId::new(INDEX, 286);
    pub const REDEFINITION_CONTEXT: PropId = PropId::new(INDEX, 287);
    pub const STATE: PropId = PropId::new(INDEX, 288);
    pub const STATE_MACHINE: PropId = PropId::new(INDEX, 289);
    pub const SUBVERTEX: PropId = PropId::new(INDEX, 290);
    pub const TRANSITION: PropId = PropId::new(INDEX, 291);
}
pub mod data_type {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_ATTRIBUTE: PropId = PropId::new(INDEX, 292);
    pub const OWNED_OPERATION: PropId = PropId::new(INDEX, 293);
}
pub mod enumeration {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_LITERAL: PropId = PropId::new(INDEX, 294);
}
pub mod instance_specification {
    use super::INDEX;
    use super::PropId;
    pub const CLASSIFIER: PropId = PropId::new(INDEX, 295);
    pub const SLOT: PropId = PropId::new(INDEX, 296);
    pub const SPECIFICATION: PropId = PropId::new(INDEX, 297);
}
pub mod enumeration_literal {
    use super::INDEX;
    use super::PropId;
    pub const CLASSIFIER: PropId = PropId::new(INDEX, 298);
    pub const ENUMERATION: PropId = PropId::new(INDEX, 299);
}
pub mod interface {
    use super::INDEX;
    use super::PropId;
    pub const NESTED_CLASSIFIER: PropId = PropId::new(INDEX, 300);
    pub const OWNED_ATTRIBUTE: PropId = PropId::new(INDEX, 301);
    pub const OWNED_OPERATION: PropId = PropId::new(INDEX, 302);
    pub const OWNED_RECEPTION: PropId = PropId::new(INDEX, 303);
    pub const PROTOCOL: PropId = PropId::new(INDEX, 304);
    pub const REDEFINED_INTERFACE: PropId = PropId::new(INDEX, 305);
}
pub mod interface_realization {
    use super::INDEX;
    use super::PropId;
    pub const CONTRACT: PropId = PropId::new(INDEX, 306);
    pub const IMPLEMENTING_CLASSIFIER: PropId = PropId::new(INDEX, 307);
}
pub mod behavioral_feature {
    use super::INDEX;
    use super::PropId;
    pub const CONCURRENCY: PropId = PropId::new(INDEX, 308);
    pub const IS_ABSTRACT: PropId = PropId::new(INDEX, 309);
    pub const METHOD: PropId = PropId::new(INDEX, 310);
    pub const OWNED_PARAMETER: PropId = PropId::new(INDEX, 311);
    pub const OWNED_PARAMETER_SET: PropId = PropId::new(INDEX, 312);
    pub const RAISED_EXCEPTION: PropId = PropId::new(INDEX, 313);
}
pub mod reception {
    use super::INDEX;
    use super::PropId;
    pub const SIGNAL: PropId = PropId::new(INDEX, 314);
}
pub mod signal {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_ATTRIBUTE: PropId = PropId::new(INDEX, 315);
}
pub mod extension {
    use super::INDEX;
    use super::PropId;
    pub const IS_REQUIRED: PropId = PropId::new(INDEX, 316);
    pub const METACLASS: PropId = PropId::new(INDEX, 317);
    pub const OWNED_END: PropId = PropId::new(INDEX, 318);
}
pub mod extension_end {
    use super::INDEX;
    use super::PropId;
    pub const LOWER: PropId = PropId::new(INDEX, 319);
    pub const TYPE: PropId = PropId::new(INDEX, 320);
}
pub mod image {
    use super::INDEX;
    use super::PropId;
    pub const CONTENT: PropId = PropId::new(INDEX, 321);
    pub const FORMAT: PropId = PropId::new(INDEX, 322);
    pub const LOCATION: PropId = PropId::new(INDEX, 323);
}
pub mod package {
    use super::INDEX;
    use super::PropId;
    pub const URI: PropId = PropId::new(INDEX, 324);
    pub const NESTED_PACKAGE: PropId = PropId::new(INDEX, 325);
    pub const NESTING_PACKAGE: PropId = PropId::new(INDEX, 326);
    pub const OWNED_STEREOTYPE: PropId = PropId::new(INDEX, 327);
    pub const OWNED_TYPE: PropId = PropId::new(INDEX, 328);
    pub const PACKAGE_MERGE: PropId = PropId::new(INDEX, 329);
    pub const PACKAGED_ELEMENT: PropId = PropId::new(INDEX, 330);
    pub const PROFILE_APPLICATION: PropId = PropId::new(INDEX, 331);
}
pub mod model {
    use super::INDEX;
    use super::PropId;
    pub const VIEWPOINT: PropId = PropId::new(INDEX, 332);
}
pub mod package_merge {
    use super::INDEX;
    use super::PropId;
    pub const MERGED_PACKAGE: PropId = PropId::new(INDEX, 333);
    pub const RECEIVING_PACKAGE: PropId = PropId::new(INDEX, 334);
}
pub mod profile {
    use super::INDEX;
    use super::PropId;
    pub const METACLASS_REFERENCE: PropId = PropId::new(INDEX, 335);
    pub const METAMODEL_REFERENCE: PropId = PropId::new(INDEX, 336);
}
pub mod profile_application {
    use super::INDEX;
    use super::PropId;
    pub const APPLIED_PROFILE: PropId = PropId::new(INDEX, 337);
    pub const APPLYING_PACKAGE: PropId = PropId::new(INDEX, 338);
    pub const IS_STRICT: PropId = PropId::new(INDEX, 339);
}
pub mod stereotype {
    use super::INDEX;
    use super::PropId;
    pub const ICON: PropId = PropId::new(INDEX, 340);
    pub const PROFILE: PropId = PropId::new(INDEX, 341);
}
pub mod interaction_fragment {
    use super::INDEX;
    use super::PropId;
    pub const COVERED: PropId = PropId::new(INDEX, 342);
    pub const ENCLOSING_INTERACTION: PropId = PropId::new(INDEX, 343);
    pub const ENCLOSING_OPERAND: PropId = PropId::new(INDEX, 344);
    pub const GENERAL_ORDERING: PropId = PropId::new(INDEX, 345);
}
pub mod execution_specification {
    use super::INDEX;
    use super::PropId;
    pub const FINISH: PropId = PropId::new(INDEX, 346);
    pub const START: PropId = PropId::new(INDEX, 347);
}
pub mod action_execution_specification {
    use super::INDEX;
    use super::PropId;
    pub const ACTION: PropId = PropId::new(INDEX, 348);
}
pub mod behavior_execution_specification {
    use super::INDEX;
    use super::PropId;
    pub const BEHAVIOR: PropId = PropId::new(INDEX, 349);
}
pub mod combined_fragment {
    use super::INDEX;
    use super::PropId;
    pub const CFRAGMENT_GATE: PropId = PropId::new(INDEX, 350);
    pub const INTERACTION_OPERATOR: PropId = PropId::new(INDEX, 351);
    pub const OPERAND: PropId = PropId::new(INDEX, 352);
}
pub mod consider_ignore_fragment {
    use super::INDEX;
    use super::PropId;
    pub const MESSAGE: PropId = PropId::new(INDEX, 353);
}
pub mod continuation {
    use super::INDEX;
    use super::PropId;
    pub const SETTING: PropId = PropId::new(INDEX, 354);
}
pub mod message_end {
    use super::INDEX;
    use super::PropId;
    pub const MESSAGE: PropId = PropId::new(INDEX, 355);
}
pub mod occurrence_specification {
    use super::INDEX;
    use super::PropId;
    pub const COVERED: PropId = PropId::new(INDEX, 356);
    pub const TO_AFTER: PropId = PropId::new(INDEX, 357);
    pub const TO_BEFORE: PropId = PropId::new(INDEX, 358);
}
pub mod execution_occurrence_specification {
    use super::INDEX;
    use super::PropId;
    pub const EXECUTION: PropId = PropId::new(INDEX, 359);
}
pub mod general_ordering {
    use super::INDEX;
    use super::PropId;
    pub const AFTER: PropId = PropId::new(INDEX, 360);
    pub const BEFORE: PropId = PropId::new(INDEX, 361);
}
pub mod interaction {
    use super::INDEX;
    use super::PropId;
    pub const ACTION: PropId = PropId::new(INDEX, 362);
    pub const FORMAL_GATE: PropId = PropId::new(INDEX, 363);
    pub const FRAGMENT: PropId = PropId::new(INDEX, 364);
    pub const LIFELINE: PropId = PropId::new(INDEX, 365);
    pub const MESSAGE: PropId = PropId::new(INDEX, 366);
}
pub mod interaction_constraint {
    use super::INDEX;
    use super::PropId;
    pub const MAXINT: PropId = PropId::new(INDEX, 367);
    pub const MININT: PropId = PropId::new(INDEX, 368);
}
pub mod interaction_operand {
    use super::INDEX;
    use super::PropId;
    pub const FRAGMENT: PropId = PropId::new(INDEX, 369);
    pub const GUARD: PropId = PropId::new(INDEX, 370);
}
pub mod interaction_use {
    use super::INDEX;
    use super::PropId;
    pub const ACTUAL_GATE: PropId = PropId::new(INDEX, 371);
    pub const ARGUMENT: PropId = PropId::new(INDEX, 372);
    pub const REFERS_TO: PropId = PropId::new(INDEX, 373);
    pub const RETURN_VALUE: PropId = PropId::new(INDEX, 374);
    pub const RETURN_VALUE_RECIPIENT: PropId = PropId::new(INDEX, 375);
}
pub mod lifeline {
    use super::INDEX;
    use super::PropId;
    pub const COVERED_BY: PropId = PropId::new(INDEX, 376);
    pub const DECOMPOSED_AS: PropId = PropId::new(INDEX, 377);
    pub const INTERACTION: PropId = PropId::new(INDEX, 378);
    pub const REPRESENTS: PropId = PropId::new(INDEX, 379);
    pub const SELECTOR: PropId = PropId::new(INDEX, 380);
}
pub mod message {
    use super::INDEX;
    use super::PropId;
    pub const ARGUMENT: PropId = PropId::new(INDEX, 381);
    pub const CONNECTOR: PropId = PropId::new(INDEX, 382);
    pub const INTERACTION: PropId = PropId::new(INDEX, 383);
    pub const MESSAGE_KIND: PropId = PropId::new(INDEX, 384);
    pub const MESSAGE_SORT: PropId = PropId::new(INDEX, 385);
    pub const RECEIVE_EVENT: PropId = PropId::new(INDEX, 386);
    pub const SEND_EVENT: PropId = PropId::new(INDEX, 387);
    pub const SIGNATURE: PropId = PropId::new(INDEX, 388);
}
pub mod state_invariant {
    use super::INDEX;
    use super::PropId;
    pub const COVERED: PropId = PropId::new(INDEX, 389);
    pub const INVARIANT: PropId = PropId::new(INDEX, 390);
}
pub mod information_flow {
    use super::INDEX;
    use super::PropId;
    pub const CONVEYED: PropId = PropId::new(INDEX, 391);
    pub const INFORMATION_SOURCE: PropId = PropId::new(INDEX, 392);
    pub const INFORMATION_TARGET: PropId = PropId::new(INDEX, 393);
    pub const REALIZATION: PropId = PropId::new(INDEX, 394);
    pub const REALIZING_ACTIVITY_EDGE: PropId = PropId::new(INDEX, 395);
    pub const REALIZING_CONNECTOR: PropId = PropId::new(INDEX, 396);
    pub const REALIZING_MESSAGE: PropId = PropId::new(INDEX, 397);
}
pub mod information_item {
    use super::INDEX;
    use super::PropId;
    pub const REPRESENTED: PropId = PropId::new(INDEX, 398);
}
pub mod artifact {
    use super::INDEX;
    use super::PropId;
    pub const FILE_NAME: PropId = PropId::new(INDEX, 399);
    pub const MANIFESTATION: PropId = PropId::new(INDEX, 400);
    pub const NESTED_ARTIFACT: PropId = PropId::new(INDEX, 401);
    pub const OWNED_ATTRIBUTE: PropId = PropId::new(INDEX, 402);
    pub const OWNED_OPERATION: PropId = PropId::new(INDEX, 403);
}
pub mod deployment {
    use super::INDEX;
    use super::PropId;
    pub const CONFIGURATION: PropId = PropId::new(INDEX, 404);
    pub const DEPLOYED_ARTIFACT: PropId = PropId::new(INDEX, 405);
    pub const LOCATION: PropId = PropId::new(INDEX, 406);
}
pub mod deployment_specification {
    use super::INDEX;
    use super::PropId;
    pub const DEPLOYMENT: PropId = PropId::new(INDEX, 407);
    pub const DEPLOYMENT_LOCATION: PropId = PropId::new(INDEX, 408);
    pub const EXECUTION_LOCATION: PropId = PropId::new(INDEX, 409);
}
pub mod node {
    use super::INDEX;
    use super::PropId;
    pub const NESTED_NODE: PropId = PropId::new(INDEX, 410);
}
pub mod manifestation {
    use super::INDEX;
    use super::PropId;
    pub const UTILIZED_ELEMENT: PropId = PropId::new(INDEX, 411);
}
pub mod comment {
    use super::INDEX;
    use super::PropId;
    pub const ANNOTATED_ELEMENT: PropId = PropId::new(INDEX, 412);
    pub const BODY: PropId = PropId::new(INDEX, 413);
}
pub mod element_import {
    use super::INDEX;
    use super::PropId;
    pub const ALIAS: PropId = PropId::new(INDEX, 414);
    pub const IMPORTED_ELEMENT: PropId = PropId::new(INDEX, 415);
    pub const IMPORTING_NAMESPACE: PropId = PropId::new(INDEX, 416);
    pub const VISIBILITY: PropId = PropId::new(INDEX, 417);
}
pub mod package_import {
    use super::INDEX;
    use super::PropId;
    pub const IMPORTED_PACKAGE: PropId = PropId::new(INDEX, 418);
    pub const IMPORTING_NAMESPACE: PropId = PropId::new(INDEX, 419);
    pub const VISIBILITY: PropId = PropId::new(INDEX, 420);
}
pub mod template_binding {
    use super::INDEX;
    use super::PropId;
    pub const BOUND_ELEMENT: PropId = PropId::new(INDEX, 421);
    pub const PARAMETER_SUBSTITUTION: PropId = PropId::new(INDEX, 422);
    pub const SIGNATURE: PropId = PropId::new(INDEX, 423);
}
pub mod template_parameter_substitution {
    use super::INDEX;
    use super::PropId;
    pub const ACTUAL: PropId = PropId::new(INDEX, 424);
    pub const FORMAL: PropId = PropId::new(INDEX, 425);
    pub const OWNED_ACTUAL: PropId = PropId::new(INDEX, 426);
    pub const TEMPLATE_BINDING: PropId = PropId::new(INDEX, 427);
}
pub mod template_signature {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_PARAMETER: PropId = PropId::new(INDEX, 428);
    pub const PARAMETER: PropId = PropId::new(INDEX, 429);
    pub const TEMPLATE: PropId = PropId::new(INDEX, 430);
}
pub mod call_event {
    use super::INDEX;
    use super::PropId;
    pub const OPERATION: PropId = PropId::new(INDEX, 431);
}
pub mod change_event {
    use super::INDEX;
    use super::PropId;
    pub const CHANGE_EXPRESSION: PropId = PropId::new(INDEX, 432);
}
pub mod opaque_behavior {
    use super::INDEX;
    use super::PropId;
    pub const BODY: PropId = PropId::new(INDEX, 433);
    pub const LANGUAGE: PropId = PropId::new(INDEX, 434);
}
pub mod signal_event {
    use super::INDEX;
    use super::PropId;
    pub const SIGNAL: PropId = PropId::new(INDEX, 435);
}
pub mod time_event {
    use super::INDEX;
    use super::PropId;
    pub const IS_RELATIVE: PropId = PropId::new(INDEX, 436);
    pub const WHEN: PropId = PropId::new(INDEX, 437);
}
pub mod trigger {
    use super::INDEX;
    use super::PropId;
    pub const EVENT: PropId = PropId::new(INDEX, 438);
    pub const PORT: PropId = PropId::new(INDEX, 439);
}
pub mod substitution {
    use super::INDEX;
    use super::PropId;
    pub const CONTRACT: PropId = PropId::new(INDEX, 440);
    pub const SUBSTITUTING_CLASSIFIER: PropId = PropId::new(INDEX, 441);
}
pub mod classifier_template_parameter {
    use super::INDEX;
    use super::PropId;
    pub const ALLOW_SUBSTITUTABLE: PropId = PropId::new(INDEX, 442);
    pub const CONSTRAINING_CLASSIFIER: PropId = PropId::new(INDEX, 443);
    pub const PARAMETERED_ELEMENT: PropId = PropId::new(INDEX, 444);
}
pub mod generalization {
    use super::INDEX;
    use super::PropId;
    pub const GENERAL: PropId = PropId::new(INDEX, 445);
    pub const GENERALIZATION_SET: PropId = PropId::new(INDEX, 446);
    pub const IS_SUBSTITUTABLE: PropId = PropId::new(INDEX, 447);
    pub const SPECIFIC: PropId = PropId::new(INDEX, 448);
}
pub mod generalization_set {
    use super::INDEX;
    use super::PropId;
    pub const GENERALIZATION: PropId = PropId::new(INDEX, 449);
    pub const IS_COVERING: PropId = PropId::new(INDEX, 450);
    pub const IS_DISJOINT: PropId = PropId::new(INDEX, 451);
    pub const POWERTYPE: PropId = PropId::new(INDEX, 452);
}
pub mod instance_value {
    use super::INDEX;
    use super::PropId;
    pub const INSTANCE: PropId = PropId::new(INDEX, 453);
}
pub mod operation {
    use super::INDEX;
    use super::PropId;
    pub const BODY_CONDITION: PropId = PropId::new(INDEX, 454);
    pub const CLASS: PropId = PropId::new(INDEX, 455);
    pub const DATATYPE: PropId = PropId::new(INDEX, 456);
    pub const INTERFACE: PropId = PropId::new(INDEX, 457);
    pub const IS_ORDERED: PropId = PropId::new(INDEX, 458);
    pub const IS_QUERY: PropId = PropId::new(INDEX, 459);
    pub const IS_UNIQUE: PropId = PropId::new(INDEX, 460);
    pub const LOWER: PropId = PropId::new(INDEX, 461);
    pub const OWNED_PARAMETER: PropId = PropId::new(INDEX, 462);
    pub const POSTCONDITION: PropId = PropId::new(INDEX, 463);
    pub const PRECONDITION: PropId = PropId::new(INDEX, 464);
    pub const RAISED_EXCEPTION: PropId = PropId::new(INDEX, 465);
    pub const REDEFINED_OPERATION: PropId = PropId::new(INDEX, 466);
    pub const TEMPLATE_PARAMETER: PropId = PropId::new(INDEX, 467);
    pub const TYPE: PropId = PropId::new(INDEX, 468);
    pub const UPPER: PropId = PropId::new(INDEX, 469);
}
pub mod operation_template_parameter {
    use super::INDEX;
    use super::PropId;
    pub const PARAMETERED_ELEMENT: PropId = PropId::new(INDEX, 470);
}
pub mod parameter {
    use super::INDEX;
    use super::PropId;
    pub const DEFAULT: PropId = PropId::new(INDEX, 471);
    pub const DEFAULT_VALUE: PropId = PropId::new(INDEX, 472);
    pub const DIRECTION: PropId = PropId::new(INDEX, 473);
    pub const EFFECT: PropId = PropId::new(INDEX, 474);
    pub const IS_EXCEPTION: PropId = PropId::new(INDEX, 475);
    pub const IS_STREAM: PropId = PropId::new(INDEX, 476);
    pub const OPERATION: PropId = PropId::new(INDEX, 477);
    pub const PARAMETER_SET: PropId = PropId::new(INDEX, 478);
}
pub mod parameter_set {
    use super::INDEX;
    use super::PropId;
    pub const CONDITION: PropId = PropId::new(INDEX, 479);
    pub const PARAMETER: PropId = PropId::new(INDEX, 480);
}
pub mod redefinable_template_signature {
    use super::INDEX;
    use super::PropId;
    pub const CLASSIFIER: PropId = PropId::new(INDEX, 481);
    pub const EXTENDED_SIGNATURE: PropId = PropId::new(INDEX, 482);
    pub const INHERITED_PARAMETER: PropId = PropId::new(INDEX, 483);
}
pub mod slot {
    use super::INDEX;
    use super::PropId;
    pub const DEFINING_FEATURE: PropId = PropId::new(INDEX, 484);
    pub const OWNING_INSTANCE: PropId = PropId::new(INDEX, 485);
    pub const VALUE: PropId = PropId::new(INDEX, 486);
}
pub mod action {
    use super::INDEX;
    use super::PropId;
    pub const CONTEXT: PropId = PropId::new(INDEX, 487);
    pub const INPUT: PropId = PropId::new(INDEX, 488);
    pub const IS_LOCALLY_REENTRANT: PropId = PropId::new(INDEX, 489);
    pub const LOCAL_POSTCONDITION: PropId = PropId::new(INDEX, 490);
    pub const LOCAL_PRECONDITION: PropId = PropId::new(INDEX, 491);
    pub const OUTPUT: PropId = PropId::new(INDEX, 492);
}
pub mod value_specification_action {
    use super::INDEX;
    use super::PropId;
    pub const RESULT: PropId = PropId::new(INDEX, 493);
    pub const VALUE: PropId = PropId::new(INDEX, 494);
}
pub mod variable_action {
    use super::INDEX;
    use super::PropId;
    pub const VARIABLE: PropId = PropId::new(INDEX, 495);
}
pub mod link_action {
    use super::INDEX;
    use super::PropId;
    pub const END_DATA: PropId = PropId::new(INDEX, 496);
    pub const INPUT_VALUE: PropId = PropId::new(INDEX, 497);
}
pub mod structural_feature_action {
    use super::INDEX;
    use super::PropId;
    pub const OBJECT: PropId = PropId::new(INDEX, 498);
    pub const STRUCTURAL_FEATURE: PropId = PropId::new(INDEX, 499);
}
pub mod write_structural_feature_action {
    use super::INDEX;
    use super::PropId;
    pub const RESULT: PropId = PropId::new(INDEX, 500);
    pub const VALUE: PropId = PropId::new(INDEX, 501);
}
pub mod write_variable_action {
    use super::INDEX;
    use super::PropId;
    pub const VALUE: PropId = PropId::new(INDEX, 502);
}
pub mod accept_event_action {
    use super::INDEX;
    use super::PropId;
    pub const IS_UNMARSHALL: PropId = PropId::new(INDEX, 503);
    pub const RESULT: PropId = PropId::new(INDEX, 504);
    pub const TRIGGER: PropId = PropId::new(INDEX, 505);
}
pub mod accept_call_action {
    use super::INDEX;
    use super::PropId;
    pub const RETURN_INFORMATION: PropId = PropId::new(INDEX, 506);
}
pub mod pin {
    use super::INDEX;
    use super::PropId;
    pub const IS_CONTROL: PropId = PropId::new(INDEX, 507);
}
pub mod action_input_pin {
    use super::INDEX;
    use super::PropId;
    pub const FROM_ACTION: PropId = PropId::new(INDEX, 508);
}
pub mod add_structural_feature_value_action {
    use super::INDEX;
    use super::PropId;
    pub const INSERT_AT: PropId = PropId::new(INDEX, 509);
    pub const IS_REPLACE_ALL: PropId = PropId::new(INDEX, 510);
}
pub mod add_variable_value_action {
    use super::INDEX;
    use super::PropId;
    pub const INSERT_AT: PropId = PropId::new(INDEX, 511);
    pub const IS_REPLACE_ALL: PropId = PropId::new(INDEX, 512);
}
pub mod invocation_action {
    use super::INDEX;
    use super::PropId;
    pub const ARGUMENT: PropId = PropId::new(INDEX, 513);
    pub const ON_PORT: PropId = PropId::new(INDEX, 514);
}
pub mod broadcast_signal_action {
    use super::INDEX;
    use super::PropId;
    pub const SIGNAL: PropId = PropId::new(INDEX, 515);
}
pub mod call_action {
    use super::INDEX;
    use super::PropId;
    pub const IS_SYNCHRONOUS: PropId = PropId::new(INDEX, 516);
    pub const RESULT: PropId = PropId::new(INDEX, 517);
}
pub mod call_behavior_action {
    use super::INDEX;
    use super::PropId;
    pub const BEHAVIOR: PropId = PropId::new(INDEX, 518);
}
pub mod call_operation_action {
    use super::INDEX;
    use super::PropId;
    pub const OPERATION: PropId = PropId::new(INDEX, 519);
    pub const TARGET: PropId = PropId::new(INDEX, 520);
}
pub mod clause {
    use super::INDEX;
    use super::PropId;
    pub const BODY: PropId = PropId::new(INDEX, 521);
    pub const BODY_OUTPUT: PropId = PropId::new(INDEX, 522);
    pub const DECIDER: PropId = PropId::new(INDEX, 523);
    pub const PREDECESSOR_CLAUSE: PropId = PropId::new(INDEX, 524);
    pub const SUCCESSOR_CLAUSE: PropId = PropId::new(INDEX, 525);
    pub const TEST: PropId = PropId::new(INDEX, 526);
}
pub mod clear_association_action {
    use super::INDEX;
    use super::PropId;
    pub const ASSOCIATION: PropId = PropId::new(INDEX, 527);
    pub const OBJECT: PropId = PropId::new(INDEX, 528);
}
pub mod clear_structural_feature_action {
    use super::INDEX;
    use super::PropId;
    pub const RESULT: PropId = PropId::new(INDEX, 529);
}
pub mod structured_activity_node {
    use super::INDEX;
    use super::PropId;
    pub const ACTIVITY: PropId = PropId::new(INDEX, 530);
    pub const EDGE: PropId = PropId::new(INDEX, 531);
    pub const MUST_ISOLATE: PropId = PropId::new(INDEX, 532);
    pub const NODE: PropId = PropId::new(INDEX, 533);
    pub const STRUCTURED_NODE_INPUT: PropId = PropId::new(INDEX, 534);
    pub const STRUCTURED_NODE_OUTPUT: PropId = PropId::new(INDEX, 535);
    pub const VARIABLE: PropId = PropId::new(INDEX, 536);
}
pub mod conditional_node {
    use super::INDEX;
    use super::PropId;
    pub const CLAUSE: PropId = PropId::new(INDEX, 537);
    pub const IS_ASSURED: PropId = PropId::new(INDEX, 538);
    pub const IS_DETERMINATE: PropId = PropId::new(INDEX, 539);
    pub const RESULT: PropId = PropId::new(INDEX, 540);
}
pub mod create_link_action {
    use super::INDEX;
    use super::PropId;
    pub const END_DATA: PropId = PropId::new(INDEX, 541);
}
pub mod create_link_object_action {
    use super::INDEX;
    use super::PropId;
    pub const RESULT: PropId = PropId::new(INDEX, 542);
}
pub mod create_object_action {
    use super::INDEX;
    use super::PropId;
    pub const CLASSIFIER: PropId = PropId::new(INDEX, 543);
    pub const RESULT: PropId = PropId::new(INDEX, 544);
}
pub mod destroy_link_action {
    use super::INDEX;
    use super::PropId;
    pub const END_DATA: PropId = PropId::new(INDEX, 545);
}
pub mod destroy_object_action {
    use super::INDEX;
    use super::PropId;
    pub const IS_DESTROY_LINKS: PropId = PropId::new(INDEX, 546);
    pub const IS_DESTROY_OWNED_OBJECTS: PropId = PropId::new(INDEX, 547);
    pub const TARGET: PropId = PropId::new(INDEX, 548);
}
pub mod expansion_node {
    use super::INDEX;
    use super::PropId;
    pub const REGION_AS_INPUT: PropId = PropId::new(INDEX, 549);
    pub const REGION_AS_OUTPUT: PropId = PropId::new(INDEX, 550);
}
pub mod expansion_region {
    use super::INDEX;
    use super::PropId;
    pub const INPUT_ELEMENT: PropId = PropId::new(INDEX, 551);
    pub const MODE: PropId = PropId::new(INDEX, 552);
    pub const OUTPUT_ELEMENT: PropId = PropId::new(INDEX, 553);
}
pub mod link_end_data {
    use super::INDEX;
    use super::PropId;
    pub const END: PropId = PropId::new(INDEX, 554);
    pub const QUALIFIER: PropId = PropId::new(INDEX, 555);
    pub const VALUE: PropId = PropId::new(INDEX, 556);
}
pub mod link_end_creation_data {
    use super::INDEX;
    use super::PropId;
    pub const INSERT_AT: PropId = PropId::new(INDEX, 557);
    pub const IS_REPLACE_ALL: PropId = PropId::new(INDEX, 558);
}
pub mod link_end_destruction_data {
    use super::INDEX;
    use super::PropId;
    pub const DESTROY_AT: PropId = PropId::new(INDEX, 559);
    pub const IS_DESTROY_DUPLICATES: PropId = PropId::new(INDEX, 560);
}
pub mod loop_node {
    use super::INDEX;
    use super::PropId;
    pub const BODY_OUTPUT: PropId = PropId::new(INDEX, 561);
    pub const BODY_PART: PropId = PropId::new(INDEX, 562);
    pub const DECIDER: PropId = PropId::new(INDEX, 563);
    pub const IS_TESTED_FIRST: PropId = PropId::new(INDEX, 564);
    pub const LOOP_VARIABLE: PropId = PropId::new(INDEX, 565);
    pub const LOOP_VARIABLE_INPUT: PropId = PropId::new(INDEX, 566);
    pub const RESULT: PropId = PropId::new(INDEX, 567);
    pub const SETUP_PART: PropId = PropId::new(INDEX, 568);
    pub const TEST: PropId = PropId::new(INDEX, 569);
}
pub mod opaque_action {
    use super::INDEX;
    use super::PropId;
    pub const BODY: PropId = PropId::new(INDEX, 570);
    pub const INPUT_VALUE: PropId = PropId::new(INDEX, 571);
    pub const LANGUAGE: PropId = PropId::new(INDEX, 572);
    pub const OUTPUT_VALUE: PropId = PropId::new(INDEX, 573);
}
pub mod qualifier_value {
    use super::INDEX;
    use super::PropId;
    pub const QUALIFIER: PropId = PropId::new(INDEX, 574);
    pub const VALUE: PropId = PropId::new(INDEX, 575);
}
pub mod raise_exception_action {
    use super::INDEX;
    use super::PropId;
    pub const EXCEPTION: PropId = PropId::new(INDEX, 576);
}
pub mod read_extent_action {
    use super::INDEX;
    use super::PropId;
    pub const CLASSIFIER: PropId = PropId::new(INDEX, 577);
    pub const RESULT: PropId = PropId::new(INDEX, 578);
}
pub mod read_is_classified_object_action {
    use super::INDEX;
    use super::PropId;
    pub const CLASSIFIER: PropId = PropId::new(INDEX, 579);
    pub const IS_DIRECT: PropId = PropId::new(INDEX, 580);
    pub const OBJECT: PropId = PropId::new(INDEX, 581);
    pub const RESULT: PropId = PropId::new(INDEX, 582);
}
pub mod read_link_action {
    use super::INDEX;
    use super::PropId;
    pub const RESULT: PropId = PropId::new(INDEX, 583);
}
pub mod read_link_object_end_action {
    use super::INDEX;
    use super::PropId;
    pub const END: PropId = PropId::new(INDEX, 584);
    pub const OBJECT: PropId = PropId::new(INDEX, 585);
    pub const RESULT: PropId = PropId::new(INDEX, 586);
}
pub mod read_link_object_end_qualifier_action {
    use super::INDEX;
    use super::PropId;
    pub const OBJECT: PropId = PropId::new(INDEX, 587);
    pub const QUALIFIER: PropId = PropId::new(INDEX, 588);
    pub const RESULT: PropId = PropId::new(INDEX, 589);
}
pub mod read_self_action {
    use super::INDEX;
    use super::PropId;
    pub const RESULT: PropId = PropId::new(INDEX, 590);
}
pub mod read_structural_feature_action {
    use super::INDEX;
    use super::PropId;
    pub const RESULT: PropId = PropId::new(INDEX, 591);
}
pub mod read_variable_action {
    use super::INDEX;
    use super::PropId;
    pub const RESULT: PropId = PropId::new(INDEX, 592);
}
pub mod reclassify_object_action {
    use super::INDEX;
    use super::PropId;
    pub const IS_REPLACE_ALL: PropId = PropId::new(INDEX, 593);
    pub const NEW_CLASSIFIER: PropId = PropId::new(INDEX, 594);
    pub const OBJECT: PropId = PropId::new(INDEX, 595);
    pub const OLD_CLASSIFIER: PropId = PropId::new(INDEX, 596);
}
pub mod reduce_action {
    use super::INDEX;
    use super::PropId;
    pub const COLLECTION: PropId = PropId::new(INDEX, 597);
    pub const IS_ORDERED: PropId = PropId::new(INDEX, 598);
    pub const REDUCER: PropId = PropId::new(INDEX, 599);
    pub const RESULT: PropId = PropId::new(INDEX, 600);
}
pub mod remove_structural_feature_value_action {
    use super::INDEX;
    use super::PropId;
    pub const IS_REMOVE_DUPLICATES: PropId = PropId::new(INDEX, 601);
    pub const REMOVE_AT: PropId = PropId::new(INDEX, 602);
}
pub mod remove_variable_value_action {
    use super::INDEX;
    use super::PropId;
    pub const IS_REMOVE_DUPLICATES: PropId = PropId::new(INDEX, 603);
    pub const REMOVE_AT: PropId = PropId::new(INDEX, 604);
}
pub mod reply_action {
    use super::INDEX;
    use super::PropId;
    pub const REPLY_TO_CALL: PropId = PropId::new(INDEX, 605);
    pub const REPLY_VALUE: PropId = PropId::new(INDEX, 606);
    pub const RETURN_INFORMATION: PropId = PropId::new(INDEX, 607);
}
pub mod send_object_action {
    use super::INDEX;
    use super::PropId;
    pub const REQUEST: PropId = PropId::new(INDEX, 608);
    pub const TARGET: PropId = PropId::new(INDEX, 609);
}
pub mod send_signal_action {
    use super::INDEX;
    use super::PropId;
    pub const SIGNAL: PropId = PropId::new(INDEX, 610);
    pub const TARGET: PropId = PropId::new(INDEX, 611);
}
pub mod sequence_node {
    use super::INDEX;
    use super::PropId;
    pub const EXECUTABLE_NODE: PropId = PropId::new(INDEX, 612);
}
pub mod start_classifier_behavior_action {
    use super::INDEX;
    use super::PropId;
    pub const OBJECT: PropId = PropId::new(INDEX, 613);
}
pub mod start_object_behavior_action {
    use super::INDEX;
    use super::PropId;
    pub const OBJECT: PropId = PropId::new(INDEX, 614);
}
pub mod test_identity_action {
    use super::INDEX;
    use super::PropId;
    pub const FIRST: PropId = PropId::new(INDEX, 615);
    pub const RESULT: PropId = PropId::new(INDEX, 616);
    pub const SECOND: PropId = PropId::new(INDEX, 617);
}
pub mod unmarshall_action {
    use super::INDEX;
    use super::PropId;
    pub const OBJECT: PropId = PropId::new(INDEX, 618);
    pub const RESULT: PropId = PropId::new(INDEX, 619);
    pub const UNMARSHALL_TYPE: PropId = PropId::new(INDEX, 620);
}
pub mod value_pin {
    use super::INDEX;
    use super::PropId;
    pub const VALUE: PropId = PropId::new(INDEX, 621);
}

fn build() -> Result<Arc<Metamodel>, MetaError> {
    let mut b = Builder::new(INDEX, URI, "uml", VERSION, CONTENT_HASH);
    b.data_type("Boolean", DataKind::Boolean, "")?;
    b.data_type("Integer", DataKind::Integer, "")?;
    b.data_type("Real", DataKind::Real, "")?;
    b.data_type("String", DataKind::String, "")?;
    b.data_type("UnlimitedNatural", DataKind::UnlimitedNatural, "")?;
    b.data_type("ObjectNodeOrderingKind", DataKind::Enumeration(vec!["unordered".into(), "ordered".into(), "LIFO".into(), "FIFO".into()]), "")?;
    b.data_type("ConnectorKind", DataKind::Enumeration(vec!["assembly".into(), "delegation".into()]), "")?;
    b.data_type(
        "PseudostateKind",
        DataKind::Enumeration(vec![
            "initial".into(),
            "deepHistory".into(),
            "shallowHistory".into(),
            "join".into(),
            "fork".into(),
            "junction".into(),
            "choice".into(),
            "entryPoint".into(),
            "exitPoint".into(),
            "terminate".into(),
        ]),
        "",
    )?;
    b.data_type("TransitionKind", DataKind::Enumeration(vec!["internal".into(), "local".into(), "external".into()]), "")?;
    b.data_type(
        "InteractionOperatorKind",
        DataKind::Enumeration(vec![
            "seq".into(),
            "alt".into(),
            "opt".into(),
            "break".into(),
            "par".into(),
            "strict".into(),
            "loop".into(),
            "critical".into(),
            "neg".into(),
            "assert".into(),
            "ignore".into(),
            "consider".into(),
        ]),
        "",
    )?;
    b.data_type("MessageKind", DataKind::Enumeration(vec!["complete".into(), "lost".into(), "found".into(), "unknown".into()]), "")?;
    b.data_type(
        "MessageSort",
        DataKind::Enumeration(vec![
            "synchCall".into(),
            "asynchCall".into(),
            "asynchSignal".into(),
            "createMessage".into(),
            "deleteMessage".into(),
            "reply".into(),
        ]),
        "",
    )?;
    b.data_type("VisibilityKind", DataKind::Enumeration(vec!["public".into(), "private".into(), "protected".into(), "package".into()]), "")?;
    b.data_type("AggregationKind", DataKind::Enumeration(vec!["none".into(), "shared".into(), "composite".into()]), "")?;
    b.data_type("CallConcurrencyKind", DataKind::Enumeration(vec!["sequential".into(), "guarded".into(), "concurrent".into()]), "")?;
    b.data_type("ParameterDirectionKind", DataKind::Enumeration(vec!["in".into(), "inout".into(), "out".into(), "return".into()]), "")?;
    b.data_type("ParameterEffectKind", DataKind::Enumeration(vec!["create".into(), "read".into(), "update".into(), "delete".into()]), "")?;
    b.data_type("ExpansionKind", DataKind::Enumeration(vec!["parallel".into(), "iterative".into(), "stream".into()]), "")?;
    b.class("Element", true, &[], "")?;
    b.class("NamedElement", true, &[ELEMENT], "")?;
    b.class("Namespace", true, &[NAMED_ELEMENT], "")?;
    b.class("ParameterableElement", true, &[ELEMENT], "")?;
    b.class("PackageableElement", true, &[PARAMETERABLE_ELEMENT, NAMED_ELEMENT], "")?;
    b.class("Type", true, &[PACKAGEABLE_ELEMENT], "")?;
    b.class("TemplateableElement", true, &[ELEMENT], "")?;
    b.class("RedefinableElement", true, &[NAMED_ELEMENT], "")?;
    b.class("Classifier", true, &[NAMESPACE, TYPE, TEMPLATEABLE_ELEMENT, REDEFINABLE_ELEMENT], "")?;
    b.class("BehavioredClassifier", true, &[CLASSIFIER], "")?;
    b.class("StructuredClassifier", true, &[CLASSIFIER], "")?;
    b.class("EncapsulatedClassifier", true, &[STRUCTURED_CLASSIFIER], "")?;
    b.class("Class", false, &[BEHAVIORED_CLASSIFIER, ENCAPSULATED_CLASSIFIER], "")?;
    b.class("Behavior", true, &[CLASS], "")?;
    b.class("Activity", false, &[BEHAVIOR], "")?;
    b.class("ActivityEdge", true, &[REDEFINABLE_ELEMENT], "")?;
    b.class("ActivityNode", true, &[REDEFINABLE_ELEMENT], "")?;
    b.class("ControlNode", true, &[ACTIVITY_NODE], "")?;
    b.class("FinalNode", true, &[CONTROL_NODE], "")?;
    b.class("ActivityFinalNode", false, &[FINAL_NODE], "")?;
    b.class("ActivityGroup", true, &[NAMED_ELEMENT], "")?;
    b.class("TypedElement", true, &[NAMED_ELEMENT], "")?;
    b.class("ObjectNode", true, &[TYPED_ELEMENT, ACTIVITY_NODE], "")?;
    b.class("ActivityParameterNode", false, &[OBJECT_NODE], "")?;
    b.class("ActivityPartition", false, &[ACTIVITY_GROUP], "")?;
    b.class("CentralBufferNode", false, &[OBJECT_NODE], "")?;
    b.class("ControlFlow", false, &[ACTIVITY_EDGE], "")?;
    b.class("DataStoreNode", false, &[CENTRAL_BUFFER_NODE], "")?;
    b.class("DecisionNode", false, &[CONTROL_NODE], "")?;
    b.class("ExceptionHandler", false, &[ELEMENT], "")?;
    b.class("ExecutableNode", true, &[ACTIVITY_NODE], "")?;
    b.class("FlowFinalNode", false, &[FINAL_NODE], "")?;
    b.class("ForkNode", false, &[CONTROL_NODE], "")?;
    b.class("InitialNode", false, &[CONTROL_NODE], "")?;
    b.class("InterruptibleActivityRegion", false, &[ACTIVITY_GROUP], "")?;
    b.class("JoinNode", false, &[CONTROL_NODE], "")?;
    b.class("MergeNode", false, &[CONTROL_NODE], "")?;
    b.class("ObjectFlow", false, &[ACTIVITY_EDGE], "")?;
    b.class("ConnectableElement", true, &[TYPED_ELEMENT, PARAMETERABLE_ELEMENT], "")?;
    b.class("MultiplicityElement", true, &[ELEMENT], "")?;
    b.class("Variable", false, &[CONNECTABLE_ELEMENT, MULTIPLICITY_ELEMENT], "")?;
    b.class("ValueSpecification", true, &[TYPED_ELEMENT, PACKAGEABLE_ELEMENT], "")?;
    b.class("Duration", false, &[VALUE_SPECIFICATION], "")?;
    b.class("Constraint", false, &[PACKAGEABLE_ELEMENT], "")?;
    b.class("IntervalConstraint", false, &[CONSTRAINT], "")?;
    b.class("DurationConstraint", false, &[INTERVAL_CONSTRAINT], "")?;
    b.class("Interval", false, &[VALUE_SPECIFICATION], "")?;
    b.class("DurationInterval", false, &[INTERVAL], "")?;
    b.class("Observation", true, &[PACKAGEABLE_ELEMENT], "")?;
    b.class("DurationObservation", false, &[OBSERVATION], "")?;
    b.class("Expression", false, &[VALUE_SPECIFICATION], "")?;
    b.class("LiteralSpecification", true, &[VALUE_SPECIFICATION], "")?;
    b.class("LiteralBoolean", false, &[LITERAL_SPECIFICATION], "")?;
    b.class("LiteralInteger", false, &[LITERAL_SPECIFICATION], "")?;
    b.class("LiteralNull", false, &[LITERAL_SPECIFICATION], "")?;
    b.class("LiteralReal", false, &[LITERAL_SPECIFICATION], "")?;
    b.class("LiteralString", false, &[LITERAL_SPECIFICATION], "")?;
    b.class("LiteralUnlimitedNatural", false, &[LITERAL_SPECIFICATION], "")?;
    b.class("OpaqueExpression", false, &[VALUE_SPECIFICATION], "")?;
    b.class("StringExpression", false, &[TEMPLATEABLE_ELEMENT, EXPRESSION], "")?;
    b.class("TimeConstraint", false, &[INTERVAL_CONSTRAINT], "")?;
    b.class("TimeExpression", false, &[VALUE_SPECIFICATION], "")?;
    b.class("TimeInterval", false, &[INTERVAL], "")?;
    b.class("TimeObservation", false, &[OBSERVATION], "")?;
    b.class("Actor", false, &[BEHAVIORED_CLASSIFIER], "")?;
    b.class("Relationship", true, &[ELEMENT], "")?;
    b.class("DirectedRelationship", true, &[RELATIONSHIP], "")?;
    b.class("Extend", false, &[NAMED_ELEMENT, DIRECTED_RELATIONSHIP], "")?;
    b.class("ExtensionPoint", false, &[REDEFINABLE_ELEMENT], "")?;
    b.class("Include", false, &[DIRECTED_RELATIONSHIP, NAMED_ELEMENT], "")?;
    b.class("UseCase", false, &[BEHAVIORED_CLASSIFIER], "")?;
    b.class("Association", false, &[RELATIONSHIP, CLASSIFIER], "")?;
    b.class("AssociationClass", false, &[CLASS, ASSOCIATION], "")?;
    b.class("Collaboration", false, &[STRUCTURED_CLASSIFIER, BEHAVIORED_CLASSIFIER], "")?;
    b.class("CollaborationUse", false, &[NAMED_ELEMENT], "")?;
    b.class("Component", false, &[CLASS], "")?;
    b.class("Dependency", false, &[DIRECTED_RELATIONSHIP, PACKAGEABLE_ELEMENT], "")?;
    b.class("Abstraction", false, &[DEPENDENCY], "")?;
    b.class("Realization", false, &[ABSTRACTION], "")?;
    b.class("ComponentRealization", false, &[REALIZATION], "")?;
    b.class("TemplateParameter", false, &[ELEMENT], "")?;
    b.class("ConnectableElementTemplateParameter", false, &[TEMPLATE_PARAMETER], "")?;
    b.class("Feature", true, &[REDEFINABLE_ELEMENT], "")?;
    b.class("Connector", false, &[FEATURE], "")?;
    b.class("ConnectorEnd", false, &[MULTIPLICITY_ELEMENT], "")?;
    b.class("DeploymentTarget", true, &[NAMED_ELEMENT], "")?;
    b.class("StructuralFeature", true, &[MULTIPLICITY_ELEMENT, TYPED_ELEMENT, FEATURE], "")?;
    b.class("Property", false, &[CONNECTABLE_ELEMENT, DEPLOYMENT_TARGET, STRUCTURAL_FEATURE], "")?;
    b.class("Port", false, &[PROPERTY], "")?;
    b.class("Vertex", true, &[NAMED_ELEMENT, REDEFINABLE_ELEMENT], "")?;
    b.class("ConnectionPointReference", false, &[VERTEX], "")?;
    b.class("State", false, &[NAMESPACE, VERTEX], "")?;
    b.class("FinalState", false, &[STATE], "")?;
    b.class("ProtocolConformance", false, &[DIRECTED_RELATIONSHIP], "")?;
    b.class("StateMachine", false, &[BEHAVIOR], "")?;
    b.class("ProtocolStateMachine", false, &[STATE_MACHINE], "")?;
    b.class("Transition", false, &[NAMESPACE, REDEFINABLE_ELEMENT], "")?;
    b.class("ProtocolTransition", false, &[TRANSITION], "")?;
    b.class("Pseudostate", false, &[VERTEX], "")?;
    b.class("Region", false, &[NAMESPACE, REDEFINABLE_ELEMENT], "")?;
    b.class("DataType", false, &[CLASSIFIER], "")?;
    b.class("Enumeration", false, &[DATA_TYPE], "")?;
    b.class("DeployedArtifact", true, &[NAMED_ELEMENT], "")?;
    b.class("InstanceSpecification", false, &[DEPLOYMENT_TARGET, PACKAGEABLE_ELEMENT, DEPLOYED_ARTIFACT], "")?;
    b.class("EnumerationLiteral", false, &[INSTANCE_SPECIFICATION], "")?;
    b.class("Interface", false, &[CLASSIFIER], "")?;
    b.class("InterfaceRealization", false, &[REALIZATION], "")?;
    b.class("PrimitiveType", false, &[DATA_TYPE], "")?;
    b.class("BehavioralFeature", true, &[FEATURE, NAMESPACE], "")?;
    b.class("Reception", false, &[BEHAVIORAL_FEATURE], "")?;
    b.class("Signal", false, &[CLASSIFIER], "")?;
    b.class("Extension", false, &[ASSOCIATION], "")?;
    b.class("ExtensionEnd", false, &[PROPERTY], "")?;
    b.class("Image", false, &[ELEMENT], "")?;
    b.class("Package", false, &[PACKAGEABLE_ELEMENT, TEMPLATEABLE_ELEMENT, NAMESPACE], "")?;
    b.class("Model", false, &[PACKAGE], "")?;
    b.class("PackageMerge", false, &[DIRECTED_RELATIONSHIP], "")?;
    b.class("Profile", false, &[PACKAGE], "")?;
    b.class("ProfileApplication", false, &[DIRECTED_RELATIONSHIP], "")?;
    b.class("Stereotype", false, &[CLASS], "")?;
    b.class("InteractionFragment", true, &[NAMED_ELEMENT], "")?;
    b.class("ExecutionSpecification", true, &[INTERACTION_FRAGMENT], "")?;
    b.class("ActionExecutionSpecification", false, &[EXECUTION_SPECIFICATION], "")?;
    b.class("BehaviorExecutionSpecification", false, &[EXECUTION_SPECIFICATION], "")?;
    b.class("CombinedFragment", false, &[INTERACTION_FRAGMENT], "")?;
    b.class("ConsiderIgnoreFragment", false, &[COMBINED_FRAGMENT], "")?;
    b.class("Continuation", false, &[INTERACTION_FRAGMENT], "")?;
    b.class("MessageEnd", true, &[NAMED_ELEMENT], "")?;
    b.class("OccurrenceSpecification", false, &[INTERACTION_FRAGMENT], "")?;
    b.class("MessageOccurrenceSpecification", false, &[MESSAGE_END, OCCURRENCE_SPECIFICATION], "")?;
    b.class("DestructionOccurrenceSpecification", false, &[MESSAGE_OCCURRENCE_SPECIFICATION], "")?;
    b.class("ExecutionOccurrenceSpecification", false, &[OCCURRENCE_SPECIFICATION], "")?;
    b.class("Gate", false, &[MESSAGE_END], "")?;
    b.class("GeneralOrdering", false, &[NAMED_ELEMENT], "")?;
    b.class("Interaction", false, &[INTERACTION_FRAGMENT, BEHAVIOR], "")?;
    b.class("InteractionConstraint", false, &[CONSTRAINT], "")?;
    b.class("InteractionOperand", false, &[INTERACTION_FRAGMENT, NAMESPACE], "")?;
    b.class("InteractionUse", false, &[INTERACTION_FRAGMENT], "")?;
    b.class("Lifeline", false, &[NAMED_ELEMENT], "")?;
    b.class("Message", false, &[NAMED_ELEMENT], "")?;
    b.class("PartDecomposition", false, &[INTERACTION_USE], "")?;
    b.class("StateInvariant", false, &[INTERACTION_FRAGMENT], "")?;
    b.class("InformationFlow", false, &[DIRECTED_RELATIONSHIP, PACKAGEABLE_ELEMENT], "")?;
    b.class("InformationItem", false, &[CLASSIFIER], "")?;
    b.class("Artifact", false, &[CLASSIFIER, DEPLOYED_ARTIFACT], "")?;
    b.class("CommunicationPath", false, &[ASSOCIATION], "")?;
    b.class("Deployment", false, &[DEPENDENCY], "")?;
    b.class("DeploymentSpecification", false, &[ARTIFACT], "")?;
    b.class("Node", false, &[CLASS, DEPLOYMENT_TARGET], "")?;
    b.class("Device", false, &[NODE], "")?;
    b.class("ExecutionEnvironment", false, &[NODE], "")?;
    b.class("Manifestation", false, &[ABSTRACTION], "")?;
    b.class("Comment", false, &[ELEMENT], "")?;
    b.class("ElementImport", false, &[DIRECTED_RELATIONSHIP], "")?;
    b.class("PackageImport", false, &[DIRECTED_RELATIONSHIP], "")?;
    b.class("TemplateBinding", false, &[DIRECTED_RELATIONSHIP], "")?;
    b.class("TemplateParameterSubstitution", false, &[ELEMENT], "")?;
    b.class("TemplateSignature", false, &[ELEMENT], "")?;
    b.class("Usage", false, &[DEPENDENCY], "")?;
    b.class("Event", true, &[PACKAGEABLE_ELEMENT], "")?;
    b.class("MessageEvent", true, &[EVENT], "")?;
    b.class("AnyReceiveEvent", false, &[MESSAGE_EVENT], "")?;
    b.class("CallEvent", false, &[MESSAGE_EVENT], "")?;
    b.class("ChangeEvent", false, &[EVENT], "")?;
    b.class("OpaqueBehavior", false, &[BEHAVIOR], "")?;
    b.class("FunctionBehavior", false, &[OPAQUE_BEHAVIOR], "")?;
    b.class("SignalEvent", false, &[MESSAGE_EVENT], "")?;
    b.class("TimeEvent", false, &[EVENT], "")?;
    b.class("Trigger", false, &[NAMED_ELEMENT], "")?;
    b.class("Substitution", false, &[REALIZATION], "")?;
    b.class("ClassifierTemplateParameter", false, &[TEMPLATE_PARAMETER], "")?;
    b.class("Generalization", false, &[DIRECTED_RELATIONSHIP], "")?;
    b.class("GeneralizationSet", false, &[PACKAGEABLE_ELEMENT], "")?;
    b.class("InstanceValue", false, &[VALUE_SPECIFICATION], "")?;
    b.class("Operation", false, &[TEMPLATEABLE_ELEMENT, PARAMETERABLE_ELEMENT, BEHAVIORAL_FEATURE], "")?;
    b.class("OperationTemplateParameter", false, &[TEMPLATE_PARAMETER], "")?;
    b.class("Parameter", false, &[MULTIPLICITY_ELEMENT, CONNECTABLE_ELEMENT], "")?;
    b.class("ParameterSet", false, &[NAMED_ELEMENT], "")?;
    b.class("RedefinableTemplateSignature", false, &[REDEFINABLE_ELEMENT, TEMPLATE_SIGNATURE], "")?;
    b.class("Slot", false, &[ELEMENT], "")?;
    b.class("Action", true, &[EXECUTABLE_NODE], "")?;
    b.class("ValueSpecificationAction", false, &[ACTION], "")?;
    b.class("VariableAction", true, &[ACTION], "")?;
    b.class("LinkAction", true, &[ACTION], "")?;
    b.class("WriteLinkAction", true, &[LINK_ACTION], "")?;
    b.class("StructuralFeatureAction", true, &[ACTION], "")?;
    b.class("WriteStructuralFeatureAction", true, &[STRUCTURAL_FEATURE_ACTION], "")?;
    b.class("WriteVariableAction", true, &[VARIABLE_ACTION], "")?;
    b.class("AcceptEventAction", false, &[ACTION], "")?;
    b.class("AcceptCallAction", false, &[ACCEPT_EVENT_ACTION], "")?;
    b.class("Pin", true, &[OBJECT_NODE, MULTIPLICITY_ELEMENT], "")?;
    b.class("InputPin", false, &[PIN], "")?;
    b.class("ActionInputPin", false, &[INPUT_PIN], "")?;
    b.class("AddStructuralFeatureValueAction", false, &[WRITE_STRUCTURAL_FEATURE_ACTION], "")?;
    b.class("AddVariableValueAction", false, &[WRITE_VARIABLE_ACTION], "")?;
    b.class("InvocationAction", true, &[ACTION], "")?;
    b.class("BroadcastSignalAction", false, &[INVOCATION_ACTION], "")?;
    b.class("CallAction", true, &[INVOCATION_ACTION], "")?;
    b.class("CallBehaviorAction", false, &[CALL_ACTION], "")?;
    b.class("CallOperationAction", false, &[CALL_ACTION], "")?;
    b.class("Clause", false, &[ELEMENT], "")?;
    b.class("ClearAssociationAction", false, &[ACTION], "")?;
    b.class("ClearStructuralFeatureAction", false, &[STRUCTURAL_FEATURE_ACTION], "")?;
    b.class("ClearVariableAction", false, &[VARIABLE_ACTION], "")?;
    b.class("StructuredActivityNode", false, &[NAMESPACE, ACTIVITY_GROUP, ACTION], "")?;
    b.class("ConditionalNode", false, &[STRUCTURED_ACTIVITY_NODE], "")?;
    b.class("CreateLinkAction", false, &[WRITE_LINK_ACTION], "")?;
    b.class("CreateLinkObjectAction", false, &[CREATE_LINK_ACTION], "")?;
    b.class("CreateObjectAction", false, &[ACTION], "")?;
    b.class("DestroyLinkAction", false, &[WRITE_LINK_ACTION], "")?;
    b.class("DestroyObjectAction", false, &[ACTION], "")?;
    b.class("ExpansionNode", false, &[OBJECT_NODE], "")?;
    b.class("ExpansionRegion", false, &[STRUCTURED_ACTIVITY_NODE], "")?;
    b.class("LinkEndData", false, &[ELEMENT], "")?;
    b.class("LinkEndCreationData", false, &[LINK_END_DATA], "")?;
    b.class("LinkEndDestructionData", false, &[LINK_END_DATA], "")?;
    b.class("LoopNode", false, &[STRUCTURED_ACTIVITY_NODE], "")?;
    b.class("OpaqueAction", false, &[ACTION], "")?;
    b.class("OutputPin", false, &[PIN], "")?;
    b.class("QualifierValue", false, &[ELEMENT], "")?;
    b.class("RaiseExceptionAction", false, &[ACTION], "")?;
    b.class("ReadExtentAction", false, &[ACTION], "")?;
    b.class("ReadIsClassifiedObjectAction", false, &[ACTION], "")?;
    b.class("ReadLinkAction", false, &[LINK_ACTION], "")?;
    b.class("ReadLinkObjectEndAction", false, &[ACTION], "")?;
    b.class("ReadLinkObjectEndQualifierAction", false, &[ACTION], "")?;
    b.class("ReadSelfAction", false, &[ACTION], "")?;
    b.class("ReadStructuralFeatureAction", false, &[STRUCTURAL_FEATURE_ACTION], "")?;
    b.class("ReadVariableAction", false, &[VARIABLE_ACTION], "")?;
    b.class("ReclassifyObjectAction", false, &[ACTION], "")?;
    b.class("ReduceAction", false, &[ACTION], "")?;
    b.class("RemoveStructuralFeatureValueAction", false, &[WRITE_STRUCTURAL_FEATURE_ACTION], "")?;
    b.class("RemoveVariableValueAction", false, &[WRITE_VARIABLE_ACTION], "")?;
    b.class("ReplyAction", false, &[ACTION], "")?;
    b.class("SendObjectAction", false, &[INVOCATION_ACTION], "")?;
    b.class("SendSignalAction", false, &[INVOCATION_ACTION], "")?;
    b.class("SequenceNode", false, &[STRUCTURED_ACTIVITY_NODE], "")?;
    b.class("StartClassifierBehaviorAction", false, &[ACTION], "")?;
    b.class("StartObjectBehaviorAction", false, &[CALL_ACTION], "")?;
    b.class("TestIdentityAction", false, &[ACTION], "")?;
    b.class("UnmarshallAction", false, &[ACTION], "")?;
    b.class("ValuePin", false, &[INPUT_PIN], "")?;
    b.property(PropertySpec {
        name: "ownedComment",
        owner: ELEMENT,
        ty: TypeRef::Class(COMMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedElement",
        owner: ELEMENT,
        ty: TypeRef::Class(ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "owner",
        owner: ELEMENT,
        ty: TypeRef::Class(ELEMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "clientDependency",
        owner: NAMED_ELEMENT,
        ty: TypeRef::Class(DEPENDENCY),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "name",
        owner: NAMED_ELEMENT,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: true,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nameExpression",
        owner: NAMED_ELEMENT,
        ty: TypeRef::Class(STRING_EXPRESSION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "namespace",
        owner: NAMED_ELEMENT,
        ty: TypeRef::Class(NAMESPACE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "qualifiedName",
        owner: NAMED_ELEMENT,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "visibility",
        owner: NAMED_ELEMENT,
        ty: TypeRef::Data(VISIBILITY_KIND),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "elementImport",
        owner: NAMESPACE,
        ty: TypeRef::Class(ELEMENT_IMPORT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(element_import::IMPORTING_NAMESPACE),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "importedMember",
        owner: NAMESPACE,
        ty: TypeRef::Class(PACKAGEABLE_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "member",
        owner: NAMESPACE,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedMember",
        owner: NAMESPACE,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT, namespace::MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedRule",
        owner: NAMESPACE,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(constraint::CONTEXT),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "packageImport",
        owner: NAMESPACE,
        ty: TypeRef::Class(PACKAGE_IMPORT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(package_import::IMPORTING_NAMESPACE),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "owningTemplateParameter",
        owner: PARAMETERABLE_ELEMENT,
        ty: TypeRef::Class(TEMPLATE_PARAMETER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(template_parameter::OWNED_PARAMETERED_ELEMENT),
        subsets: &[element::OWNER, parameterable_element::TEMPLATE_PARAMETER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "templateParameter",
        owner: PARAMETERABLE_ELEMENT,
        ty: TypeRef::Class(TEMPLATE_PARAMETER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(template_parameter::PARAMETERED_ELEMENT),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "visibility",
        owner: PACKAGEABLE_ELEMENT,
        ty: TypeRef::Data(VISIBILITY_KIND),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[named_element::VISIBILITY],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "package",
        owner: TYPE,
        ty: TypeRef::Class(PACKAGE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedTemplateSignature",
        owner: TEMPLATEABLE_ELEMENT,
        ty: TypeRef::Class(TEMPLATE_SIGNATURE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(template_signature::TEMPLATE),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "templateBinding",
        owner: TEMPLATEABLE_ELEMENT,
        ty: TypeRef::Class(TEMPLATE_BINDING),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(template_binding::BOUND_ELEMENT),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isLeaf",
        owner: REDEFINABLE_ELEMENT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedElement",
        owner: REDEFINABLE_ELEMENT,
        ty: TypeRef::Class(REDEFINABLE_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinitionContext",
        owner: REDEFINABLE_ELEMENT,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "attribute",
        owner: CLASSIFIER,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::FEATURE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "collaborationUse",
        owner: CLASSIFIER,
        ty: TypeRef::Class(COLLABORATION_USE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "feature",
        owner: CLASSIFIER,
        ty: TypeRef::Class(FEATURE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "general",
        owner: CLASSIFIER,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "generalization",
        owner: CLASSIFIER,
        ty: TypeRef::Class(GENERALIZATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(generalization::SPECIFIC),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inheritedMember",
        owner: CLASSIFIER,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isAbstract",
        owner: CLASSIFIER,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isFinalSpecialization",
        owner: CLASSIFIER,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedTemplateSignature",
        owner: CLASSIFIER,
        ty: TypeRef::Class(REDEFINABLE_TEMPLATE_SIGNATURE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(redefinable_template_signature::CLASSIFIER),
        subsets: &[],
        redefines: &[templateable_element::OWNED_TEMPLATE_SIGNATURE],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedUseCase",
        owner: CLASSIFIER,
        ty: TypeRef::Class(USE_CASE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "powertypeExtent",
        owner: CLASSIFIER,
        ty: TypeRef::Class(GENERALIZATION_SET),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(generalization_set::POWERTYPE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedClassifier",
        owner: CLASSIFIER,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "representation",
        owner: CLASSIFIER,
        ty: TypeRef::Class(COLLABORATION_USE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::COLLABORATION_USE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "substitution",
        owner: CLASSIFIER,
        ty: TypeRef::Class(SUBSTITUTION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(substitution::SUBSTITUTING_CLASSIFIER),
        subsets: &[element::OWNED_ELEMENT, named_element::CLIENT_DEPENDENCY],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "templateParameter",
        owner: CLASSIFIER,
        ty: TypeRef::Class(CLASSIFIER_TEMPLATE_PARAMETER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(classifier_template_parameter::PARAMETERED_ELEMENT),
        subsets: &[],
        redefines: &[parameterable_element::TEMPLATE_PARAMETER],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "useCase",
        owner: CLASSIFIER,
        ty: TypeRef::Class(USE_CASE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(use_case::SUBJECT),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "classifierBehavior",
        owner: BEHAVIORED_CLASSIFIER,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[behaviored_classifier::OWNED_BEHAVIOR],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "interfaceRealization",
        owner: BEHAVIORED_CLASSIFIER,
        ty: TypeRef::Class(INTERFACE_REALIZATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interface_realization::IMPLEMENTING_CLASSIFIER),
        subsets: &[element::OWNED_ELEMENT, named_element::CLIENT_DEPENDENCY],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedBehavior",
        owner: BEHAVIORED_CLASSIFIER,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedAttribute",
        owner: STRUCTURED_CLASSIFIER,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::ATTRIBUTE, namespace::OWNED_MEMBER, structured_classifier::ROLE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedConnector",
        owner: STRUCTURED_CLASSIFIER,
        ty: TypeRef::Class(CONNECTOR),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::FEATURE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "part",
        owner: STRUCTURED_CLASSIFIER,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "role",
        owner: STRUCTURED_CLASSIFIER,
        ty: TypeRef::Class(CONNECTABLE_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedPort",
        owner: ENCAPSULATED_CLASSIFIER,
        ty: TypeRef::Class(PORT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[structured_classifier::OWNED_ATTRIBUTE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extension",
        owner: CLASS,
        ty: TypeRef::Class(EXTENSION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isAbstract",
        owner: CLASS,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[classifier::IS_ABSTRACT],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isActive",
        owner: CLASS,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nestedClassifier",
        owner: CLASS,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedAttribute",
        owner: CLASS,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(property::CLASS),
        subsets: &[classifier::ATTRIBUTE, namespace::OWNED_MEMBER],
        redefines: &[structured_classifier::OWNED_ATTRIBUTE],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedOperation",
        owner: CLASS,
        ty: TypeRef::Class(OPERATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(operation::CLASS),
        subsets: &[classifier::FEATURE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedReception",
        owner: CLASS,
        ty: TypeRef::Class(RECEPTION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::FEATURE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "superClass",
        owner: CLASS,
        ty: TypeRef::Class(CLASS),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[classifier::GENERAL],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "context",
        owner: BEHAVIOR,
        ty: TypeRef::Class(BEHAVIORED_CLASSIFIER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINITION_CONTEXT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isReentrant",
        owner: BEHAVIOR,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedParameter",
        owner: BEHAVIOR,
        ty: TypeRef::Class(PARAMETER),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedParameterSet",
        owner: BEHAVIOR,
        ty: TypeRef::Class(PARAMETER_SET),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "postcondition",
        owner: BEHAVIOR,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_RULE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "precondition",
        owner: BEHAVIOR,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_RULE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "specification",
        owner: BEHAVIOR,
        ty: TypeRef::Class(BEHAVIORAL_FEATURE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(behavioral_feature::METHOD),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedBehavior",
        owner: BEHAVIOR,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::REDEFINED_CLASSIFIER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "edge",
        owner: ACTIVITY,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_edge::ACTIVITY),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "group",
        owner: ACTIVITY,
        ty: TypeRef::Class(ACTIVITY_GROUP),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_group::IN_ACTIVITY),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isReadOnly",
        owner: ACTIVITY,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isSingleExecution",
        owner: ACTIVITY,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "node",
        owner: ACTIVITY,
        ty: TypeRef::Class(ACTIVITY_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_node::ACTIVITY),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "partition",
        owner: ACTIVITY,
        ty: TypeRef::Class(ACTIVITY_PARTITION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[activity::GROUP],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "structuredNode",
        owner: ACTIVITY,
        ty: TypeRef::Class(STRUCTURED_ACTIVITY_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(structured_activity_node::ACTIVITY),
        subsets: &[activity::GROUP, activity::NODE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "variable",
        owner: ACTIVITY,
        ty: TypeRef::Class(VARIABLE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(variable::ACTIVITY_SCOPE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "activity",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(ACTIVITY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity::EDGE),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "guard",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inGroup",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(ACTIVITY_GROUP),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inPartition",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(ACTIVITY_PARTITION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_partition::EDGE),
        subsets: &[activity_edge::IN_GROUP],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inStructuredNode",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(STRUCTURED_ACTIVITY_NODE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(structured_activity_node::EDGE),
        subsets: &[activity_edge::IN_GROUP, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "interrupts",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(INTERRUPTIBLE_ACTIVITY_REGION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interruptible_activity_region::INTERRUPTING_EDGE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedEdge",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "source",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(ACTIVITY_NODE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_node::OUTGOING),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "target",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(ACTIVITY_NODE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_node::INCOMING),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "weight",
        owner: ACTIVITY_EDGE,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "activity",
        owner: ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity::NODE),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inGroup",
        owner: ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY_GROUP),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inInterruptibleRegion",
        owner: ACTIVITY_NODE,
        ty: TypeRef::Class(INTERRUPTIBLE_ACTIVITY_REGION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interruptible_activity_region::NODE),
        subsets: &[activity_node::IN_GROUP],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inPartition",
        owner: ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY_PARTITION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_partition::NODE),
        subsets: &[activity_node::IN_GROUP],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inStructuredNode",
        owner: ACTIVITY_NODE,
        ty: TypeRef::Class(STRUCTURED_ACTIVITY_NODE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(structured_activity_node::NODE),
        subsets: &[activity_node::IN_GROUP, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "incoming",
        owner: ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_edge::TARGET),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "outgoing",
        owner: ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_edge::SOURCE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedNode",
        owner: ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "containedEdge",
        owner: ACTIVITY_GROUP,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "containedNode",
        owner: ACTIVITY_GROUP,
        ty: TypeRef::Class(ACTIVITY_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inActivity",
        owner: ACTIVITY_GROUP,
        ty: TypeRef::Class(ACTIVITY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity::GROUP),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subgroup",
        owner: ACTIVITY_GROUP,
        ty: TypeRef::Class(ACTIVITY_GROUP),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "superGroup",
        owner: ACTIVITY_GROUP,
        ty: TypeRef::Class(ACTIVITY_GROUP),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "type",
        owner: TYPED_ELEMENT,
        ty: TypeRef::Class(TYPE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inState",
        owner: OBJECT_NODE,
        ty: TypeRef::Class(STATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isControlType",
        owner: OBJECT_NODE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ordering",
        owner: OBJECT_NODE,
        ty: TypeRef::Data(OBJECT_NODE_ORDERING_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(3)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "selection",
        owner: OBJECT_NODE,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "upperBound",
        owner: OBJECT_NODE,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameter",
        owner: ACTIVITY_PARAMETER_NODE,
        ty: TypeRef::Class(PARAMETER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "edge",
        owner: ACTIVITY_PARTITION,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_edge::IN_PARTITION),
        subsets: &[activity_group::CONTAINED_EDGE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDimension",
        owner: ACTIVITY_PARTITION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isExternal",
        owner: ACTIVITY_PARTITION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "node",
        owner: ACTIVITY_PARTITION,
        ty: TypeRef::Class(ACTIVITY_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_node::IN_PARTITION),
        subsets: &[activity_group::CONTAINED_NODE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "represents",
        owner: ACTIVITY_PARTITION,
        ty: TypeRef::Class(ELEMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subpartition",
        owner: ACTIVITY_PARTITION,
        ty: TypeRef::Class(ACTIVITY_PARTITION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_partition::SUPER_PARTITION),
        subsets: &[activity_group::SUBGROUP],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "superPartition",
        owner: ACTIVITY_PARTITION,
        ty: TypeRef::Class(ACTIVITY_PARTITION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_partition::SUBPARTITION),
        subsets: &[activity_group::SUPER_GROUP],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "decisionInput",
        owner: DECISION_NODE,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "decisionInputFlow",
        owner: DECISION_NODE,
        ty: TypeRef::Class(OBJECT_FLOW),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "exceptionInput",
        owner: EXCEPTION_HANDLER,
        ty: TypeRef::Class(OBJECT_NODE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "exceptionType",
        owner: EXCEPTION_HANDLER,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "handlerBody",
        owner: EXCEPTION_HANDLER,
        ty: TypeRef::Class(EXECUTABLE_NODE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "protectedNode",
        owner: EXCEPTION_HANDLER,
        ty: TypeRef::Class(EXECUTABLE_NODE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(executable_node::HANDLER),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "handler",
        owner: EXECUTABLE_NODE,
        ty: TypeRef::Class(EXCEPTION_HANDLER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(exception_handler::PROTECTED_NODE),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "interruptingEdge",
        owner: INTERRUPTIBLE_ACTIVITY_REGION,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_edge::INTERRUPTS),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "node",
        owner: INTERRUPTIBLE_ACTIVITY_REGION,
        ty: TypeRef::Class(ACTIVITY_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_node::IN_INTERRUPTIBLE_REGION),
        subsets: &[activity_group::CONTAINED_NODE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isCombineDuplicate",
        owner: JOIN_NODE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "joinSpec",
        owner: JOIN_NODE,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isMulticast",
        owner: OBJECT_FLOW,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isMultireceive",
        owner: OBJECT_FLOW,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "selection",
        owner: OBJECT_FLOW,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "transformation",
        owner: OBJECT_FLOW,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "end",
        owner: CONNECTABLE_ELEMENT,
        ty: TypeRef::Class(CONNECTOR_END),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "templateParameter",
        owner: CONNECTABLE_ELEMENT,
        ty: TypeRef::Class(CONNECTABLE_ELEMENT_TEMPLATE_PARAMETER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(connectable_element_template_parameter::PARAMETERED_ELEMENT),
        subsets: &[],
        redefines: &[parameterable_element::TEMPLATE_PARAMETER],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isOrdered",
        owner: MULTIPLICITY_ELEMENT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isUnique",
        owner: MULTIPLICITY_ELEMENT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "lower",
        owner: MULTIPLICITY_ELEMENT,
        ty: TypeRef::Data(INTEGER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "lowerValue",
        owner: MULTIPLICITY_ELEMENT,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "upper",
        owner: MULTIPLICITY_ELEMENT,
        ty: TypeRef::Data(UNLIMITED_NATURAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "upperValue",
        owner: MULTIPLICITY_ELEMENT,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "activityScope",
        owner: VARIABLE,
        ty: TypeRef::Class(ACTIVITY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity::VARIABLE),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "scope",
        owner: VARIABLE,
        ty: TypeRef::Class(STRUCTURED_ACTIVITY_NODE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(structured_activity_node::VARIABLE),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "expr",
        owner: DURATION,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "observation",
        owner: DURATION,
        ty: TypeRef::Class(OBSERVATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "constrainedElement",
        owner: CONSTRAINT,
        ty: TypeRef::Class(ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "context",
        owner: CONSTRAINT,
        ty: TypeRef::Class(NAMESPACE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(namespace::OWNED_RULE),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "specification",
        owner: CONSTRAINT,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "specification",
        owner: INTERVAL_CONSTRAINT,
        ty: TypeRef::Class(INTERVAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[constraint::SPECIFICATION],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "firstEvent",
        owner: DURATION_CONSTRAINT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 0,
        upper: Some(2),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "specification",
        owner: DURATION_CONSTRAINT,
        ty: TypeRef::Class(DURATION_INTERVAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[interval_constraint::SPECIFICATION],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "max",
        owner: INTERVAL,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "min",
        owner: INTERVAL,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "max",
        owner: DURATION_INTERVAL,
        ty: TypeRef::Class(DURATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[interval::MAX],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "min",
        owner: DURATION_INTERVAL,
        ty: TypeRef::Class(DURATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[interval::MIN],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "event",
        owner: DURATION_OBSERVATION,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 1,
        upper: Some(2),
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "firstEvent",
        owner: DURATION_OBSERVATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 0,
        upper: Some(2),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "operand",
        owner: EXPRESSION,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "symbol",
        owner: EXPRESSION,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: LITERAL_BOOLEAN,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: LITERAL_INTEGER,
        ty: TypeRef::Data(INTEGER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Int(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: LITERAL_REAL,
        ty: TypeRef::Data(REAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: LITERAL_STRING,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: LITERAL_UNLIMITED_NATURAL,
        ty: TypeRef::Data(UNLIMITED_NATURAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Unlimited(Some(0))),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "behavior",
        owner: OPAQUE_EXPRESSION,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "body",
        owner: OPAQUE_EXPRESSION,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: false,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "language",
        owner: OPAQUE_EXPRESSION,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: OPAQUE_EXPRESSION,
        ty: TypeRef::Class(PARAMETER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "owningExpression",
        owner: STRING_EXPRESSION,
        ty: TypeRef::Class(STRING_EXPRESSION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(string_expression::SUB_EXPRESSION),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subExpression",
        owner: STRING_EXPRESSION,
        ty: TypeRef::Class(STRING_EXPRESSION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(string_expression::OWNING_EXPRESSION),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "firstEvent",
        owner: TIME_CONSTRAINT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "specification",
        owner: TIME_CONSTRAINT,
        ty: TypeRef::Class(TIME_INTERVAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[interval_constraint::SPECIFICATION],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "expr",
        owner: TIME_EXPRESSION,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "observation",
        owner: TIME_EXPRESSION,
        ty: TypeRef::Class(OBSERVATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "max",
        owner: TIME_INTERVAL,
        ty: TypeRef::Class(TIME_EXPRESSION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[interval::MAX],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "min",
        owner: TIME_INTERVAL,
        ty: TypeRef::Class(TIME_EXPRESSION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[interval::MIN],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "event",
        owner: TIME_OBSERVATION,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "firstEvent",
        owner: TIME_OBSERVATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "relatedElement",
        owner: RELATIONSHIP,
        ty: TypeRef::Class(ELEMENT),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "source",
        owner: DIRECTED_RELATIONSHIP,
        ty: TypeRef::Class(ELEMENT),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[relationship::RELATED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "target",
        owner: DIRECTED_RELATIONSHIP,
        ty: TypeRef::Class(ELEMENT),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[relationship::RELATED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "condition",
        owner: EXTEND,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extendedCase",
        owner: EXTEND,
        ty: TypeRef::Class(USE_CASE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extension",
        owner: EXTEND,
        ty: TypeRef::Class(USE_CASE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(use_case::EXTEND),
        subsets: &[directed_relationship::SOURCE, named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extensionLocation",
        owner: EXTEND,
        ty: TypeRef::Class(EXTENSION_POINT),
        lower: 1,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "useCase",
        owner: EXTENSION_POINT,
        ty: TypeRef::Class(USE_CASE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(use_case::EXTENSION_POINT),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "addition",
        owner: INCLUDE,
        ty: TypeRef::Class(USE_CASE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "includingCase",
        owner: INCLUDE,
        ty: TypeRef::Class(USE_CASE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(use_case::INCLUDE),
        subsets: &[directed_relationship::SOURCE, named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extend",
        owner: USE_CASE,
        ty: TypeRef::Class(EXTEND),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(extend::EXTENSION),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extensionPoint",
        owner: USE_CASE,
        ty: TypeRef::Class(EXTENSION_POINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(extension_point::USE_CASE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "include",
        owner: USE_CASE,
        ty: TypeRef::Class(INCLUDE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(include::INCLUDING_CASE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subject",
        owner: USE_CASE,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(classifier::USE_CASE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "endType",
        owner: ASSOCIATION,
        ty: TypeRef::Class(TYPE),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[relationship::RELATED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDerived",
        owner: ASSOCIATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "memberEnd",
        owner: ASSOCIATION,
        ty: TypeRef::Class(PROPERTY),
        lower: 2,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(property::ASSOCIATION),
        subsets: &[namespace::MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "navigableOwnedEnd",
        owner: ASSOCIATION,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[association::OWNED_END],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedEnd",
        owner: ASSOCIATION,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(property::OWNING_ASSOCIATION),
        subsets: &[association::MEMBER_END, classifier::FEATURE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "collaborationRole",
        owner: COLLABORATION,
        ty: TypeRef::Class(CONNECTABLE_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[structured_classifier::ROLE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "roleBinding",
        owner: COLLABORATION_USE,
        ty: TypeRef::Class(DEPENDENCY),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "type",
        owner: COLLABORATION_USE,
        ty: TypeRef::Class(COLLABORATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isIndirectlyInstantiated",
        owner: COMPONENT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "packagedElement",
        owner: COMPONENT,
        ty: TypeRef::Class(PACKAGEABLE_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "provided",
        owner: COMPONENT,
        ty: TypeRef::Class(INTERFACE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "realization",
        owner: COMPONENT,
        ty: TypeRef::Class(COMPONENT_REALIZATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(component_realization::ABSTRACTION),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "required",
        owner: COMPONENT,
        ty: TypeRef::Class(INTERFACE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "client",
        owner: DEPENDENCY,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::SOURCE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "supplier",
        owner: DEPENDENCY,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "mapping",
        owner: ABSTRACTION,
        ty: TypeRef::Class(OPAQUE_EXPRESSION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "abstraction",
        owner: COMPONENT_REALIZATION,
        ty: TypeRef::Class(COMPONENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(component::REALIZATION),
        subsets: &[dependency::SUPPLIER, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "realizingClassifier",
        owner: COMPONENT_REALIZATION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[dependency::CLIENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "default",
        owner: TEMPLATE_PARAMETER,
        ty: TypeRef::Class(PARAMETERABLE_ELEMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedDefault",
        owner: TEMPLATE_PARAMETER,
        ty: TypeRef::Class(PARAMETERABLE_ELEMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT, template_parameter::DEFAULT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedParameteredElement",
        owner: TEMPLATE_PARAMETER,
        ty: TypeRef::Class(PARAMETERABLE_ELEMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(parameterable_element::OWNING_TEMPLATE_PARAMETER),
        subsets: &[element::OWNED_ELEMENT, template_parameter::PARAMETERED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameteredElement",
        owner: TEMPLATE_PARAMETER,
        ty: TypeRef::Class(PARAMETERABLE_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(parameterable_element::TEMPLATE_PARAMETER),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "signature",
        owner: TEMPLATE_PARAMETER,
        ty: TypeRef::Class(TEMPLATE_SIGNATURE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(template_signature::OWNED_PARAMETER),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameteredElement",
        owner: CONNECTABLE_ELEMENT_TEMPLATE_PARAMETER,
        ty: TypeRef::Class(CONNECTABLE_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(connectable_element::TEMPLATE_PARAMETER),
        subsets: &[],
        redefines: &[template_parameter::PARAMETERED_ELEMENT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "featuringClassifier",
        owner: FEATURE,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isStatic",
        owner: FEATURE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "contract",
        owner: CONNECTOR,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "end",
        owner: CONNECTOR,
        ty: TypeRef::Class(CONNECTOR_END),
        lower: 2,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "kind",
        owner: CONNECTOR,
        ty: TypeRef::Data(CONNECTOR_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedConnector",
        owner: CONNECTOR,
        ty: TypeRef::Class(CONNECTOR),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "type",
        owner: CONNECTOR,
        ty: TypeRef::Class(ASSOCIATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "definingEnd",
        owner: CONNECTOR_END,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "partWithPort",
        owner: CONNECTOR_END,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "role",
        owner: CONNECTOR_END,
        ty: TypeRef::Class(CONNECTABLE_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "deployedElement",
        owner: DEPLOYMENT_TARGET,
        ty: TypeRef::Class(PACKAGEABLE_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "deployment",
        owner: DEPLOYMENT_TARGET,
        ty: TypeRef::Class(DEPLOYMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(deployment::LOCATION),
        subsets: &[element::OWNED_ELEMENT, named_element::CLIENT_DEPENDENCY],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isReadOnly",
        owner: STRUCTURAL_FEATURE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "aggregation",
        owner: PROPERTY,
        ty: TypeRef::Data(AGGREGATION_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "association",
        owner: PROPERTY,
        ty: TypeRef::Class(ASSOCIATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(association::MEMBER_END),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "associationEnd",
        owner: PROPERTY,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(property::QUALIFIER),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "class",
        owner: PROPERTY,
        ty: TypeRef::Class(CLASS),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(class::OWNED_ATTRIBUTE),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "datatype",
        owner: PROPERTY,
        ty: TypeRef::Class(DATA_TYPE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(data_type::OWNED_ATTRIBUTE),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "defaultValue",
        owner: PROPERTY,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "interface",
        owner: PROPERTY,
        ty: TypeRef::Class(INTERFACE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interface::OWNED_ATTRIBUTE),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isComposite",
        owner: PROPERTY,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDerived",
        owner: PROPERTY,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDerivedUnion",
        owner: PROPERTY,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isID",
        owner: PROPERTY,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "opposite",
        owner: PROPERTY,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "owningAssociation",
        owner: PROPERTY,
        ty: TypeRef::Class(ASSOCIATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(association::OWNED_END),
        subsets: &[feature::FEATURING_CLASSIFIER, named_element::NAMESPACE, property::ASSOCIATION, redefinable_element::REDEFINITION_CONTEXT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "qualifier",
        owner: PROPERTY,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(property::ASSOCIATION_END),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedProperty",
        owner: PROPERTY,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subsettedProperty",
        owner: PROPERTY,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isBehavior",
        owner: PORT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isConjugated",
        owner: PORT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isService",
        owner: PORT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "protocol",
        owner: PORT,
        ty: TypeRef::Class(PROTOCOL_STATE_MACHINE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "provided",
        owner: PORT,
        ty: TypeRef::Class(INTERFACE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedPort",
        owner: PORT,
        ty: TypeRef::Class(PORT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[property::REDEFINED_PROPERTY],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "required",
        owner: PORT,
        ty: TypeRef::Class(INTERFACE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "container",
        owner: VERTEX,
        ty: TypeRef::Class(REGION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(region::SUBVERTEX),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "incoming",
        owner: VERTEX,
        ty: TypeRef::Class(TRANSITION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "outgoing",
        owner: VERTEX,
        ty: TypeRef::Class(TRANSITION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinitionContext",
        owner: VERTEX,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[redefinable_element::REDEFINITION_CONTEXT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedVertex",
        owner: VERTEX,
        ty: TypeRef::Class(VERTEX),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "entry",
        owner: CONNECTION_POINT_REFERENCE,
        ty: TypeRef::Class(PSEUDOSTATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "exit",
        owner: CONNECTION_POINT_REFERENCE,
        ty: TypeRef::Class(PSEUDOSTATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "state",
        owner: CONNECTION_POINT_REFERENCE,
        ty: TypeRef::Class(STATE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(state::CONNECTION),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "connection",
        owner: STATE,
        ty: TypeRef::Class(CONNECTION_POINT_REFERENCE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(connection_point_reference::STATE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "connectionPoint",
        owner: STATE,
        ty: TypeRef::Class(PSEUDOSTATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(pseudostate::STATE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "deferrableTrigger",
        owner: STATE,
        ty: TypeRef::Class(TRIGGER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "doActivity",
        owner: STATE,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "entry",
        owner: STATE,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "exit",
        owner: STATE,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isComposite",
        owner: STATE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isOrthogonal",
        owner: STATE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isSimple",
        owner: STATE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isSubmachineState",
        owner: STATE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "region",
        owner: STATE,
        ty: TypeRef::Class(REGION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(region::STATE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "stateInvariant",
        owner: STATE,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_RULE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "submachine",
        owner: STATE,
        ty: TypeRef::Class(STATE_MACHINE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(state_machine::SUBMACHINE_STATE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "generalMachine",
        owner: PROTOCOL_CONFORMANCE,
        ty: TypeRef::Class(PROTOCOL_STATE_MACHINE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "specificMachine",
        owner: PROTOCOL_CONFORMANCE,
        ty: TypeRef::Class(PROTOCOL_STATE_MACHINE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(protocol_state_machine::CONFORMANCE),
        subsets: &[directed_relationship::SOURCE, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "connectionPoint",
        owner: STATE_MACHINE,
        ty: TypeRef::Class(PSEUDOSTATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(pseudostate::STATE_MACHINE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extendedStateMachine",
        owner: STATE_MACHINE,
        ty: TypeRef::Class(STATE_MACHINE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[behavior::REDEFINED_BEHAVIOR],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "region",
        owner: STATE_MACHINE,
        ty: TypeRef::Class(REGION),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(region::STATE_MACHINE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "submachineState",
        owner: STATE_MACHINE,
        ty: TypeRef::Class(STATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(state::SUBMACHINE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "conformance",
        owner: PROTOCOL_STATE_MACHINE,
        ty: TypeRef::Class(PROTOCOL_CONFORMANCE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(protocol_conformance::SPECIFIC_MACHINE),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "container",
        owner: TRANSITION,
        ty: TypeRef::Class(REGION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(region::TRANSITION),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "effect",
        owner: TRANSITION,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "guard",
        owner: TRANSITION,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_RULE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "kind",
        owner: TRANSITION,
        ty: TypeRef::Data(TRANSITION_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(2)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedTransition",
        owner: TRANSITION,
        ty: TypeRef::Class(TRANSITION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinitionContext",
        owner: TRANSITION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[redefinable_element::REDEFINITION_CONTEXT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "source",
        owner: TRANSITION,
        ty: TypeRef::Class(VERTEX),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "target",
        owner: TRANSITION,
        ty: TypeRef::Class(VERTEX),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "trigger",
        owner: TRANSITION,
        ty: TypeRef::Class(TRIGGER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "postCondition",
        owner: PROTOCOL_TRANSITION,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_RULE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "preCondition",
        owner: PROTOCOL_TRANSITION,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[transition::GUARD],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "referred",
        owner: PROTOCOL_TRANSITION,
        ty: TypeRef::Class(OPERATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "kind",
        owner: PSEUDOSTATE,
        ty: TypeRef::Data(PSEUDOSTATE_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "state",
        owner: PSEUDOSTATE,
        ty: TypeRef::Class(STATE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(state::CONNECTION_POINT),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "stateMachine",
        owner: PSEUDOSTATE,
        ty: TypeRef::Class(STATE_MACHINE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(state_machine::CONNECTION_POINT),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extendedRegion",
        owner: REGION,
        ty: TypeRef::Class(REGION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinitionContext",
        owner: REGION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[redefinable_element::REDEFINITION_CONTEXT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "state",
        owner: REGION,
        ty: TypeRef::Class(STATE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(state::REGION),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "stateMachine",
        owner: REGION,
        ty: TypeRef::Class(STATE_MACHINE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(state_machine::REGION),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subvertex",
        owner: REGION,
        ty: TypeRef::Class(VERTEX),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(vertex::CONTAINER),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "transition",
        owner: REGION,
        ty: TypeRef::Class(TRANSITION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(transition::CONTAINER),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedAttribute",
        owner: DATA_TYPE,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(property::DATATYPE),
        subsets: &[classifier::ATTRIBUTE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedOperation",
        owner: DATA_TYPE,
        ty: TypeRef::Class(OPERATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(operation::DATATYPE),
        subsets: &[classifier::FEATURE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedLiteral",
        owner: ENUMERATION,
        ty: TypeRef::Class(ENUMERATION_LITERAL),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(enumeration_literal::ENUMERATION),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "classifier",
        owner: INSTANCE_SPECIFICATION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "slot",
        owner: INSTANCE_SPECIFICATION,
        ty: TypeRef::Class(SLOT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(slot::OWNING_INSTANCE),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "specification",
        owner: INSTANCE_SPECIFICATION,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "classifier",
        owner: ENUMERATION_LITERAL,
        ty: TypeRef::Class(ENUMERATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[instance_specification::CLASSIFIER],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "enumeration",
        owner: ENUMERATION_LITERAL,
        ty: TypeRef::Class(ENUMERATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(enumeration::OWNED_LITERAL),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nestedClassifier",
        owner: INTERFACE,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedAttribute",
        owner: INTERFACE,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(property::INTERFACE),
        subsets: &[classifier::ATTRIBUTE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedOperation",
        owner: INTERFACE,
        ty: TypeRef::Class(OPERATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(operation::INTERFACE),
        subsets: &[classifier::FEATURE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedReception",
        owner: INTERFACE,
        ty: TypeRef::Class(RECEPTION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::FEATURE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "protocol",
        owner: INTERFACE,
        ty: TypeRef::Class(PROTOCOL_STATE_MACHINE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedInterface",
        owner: INTERFACE,
        ty: TypeRef::Class(INTERFACE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::REDEFINED_CLASSIFIER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "contract",
        owner: INTERFACE_REALIZATION,
        ty: TypeRef::Class(INTERFACE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[dependency::SUPPLIER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "implementingClassifier",
        owner: INTERFACE_REALIZATION,
        ty: TypeRef::Class(BEHAVIORED_CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(behaviored_classifier::INTERFACE_REALIZATION),
        subsets: &[dependency::CLIENT, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "concurrency",
        owner: BEHAVIORAL_FEATURE,
        ty: TypeRef::Data(CALL_CONCURRENCY_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isAbstract",
        owner: BEHAVIORAL_FEATURE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "method",
        owner: BEHAVIORAL_FEATURE,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(behavior::SPECIFICATION),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedParameter",
        owner: BEHAVIORAL_FEATURE,
        ty: TypeRef::Class(PARAMETER),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedParameterSet",
        owner: BEHAVIORAL_FEATURE,
        ty: TypeRef::Class(PARAMETER_SET),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "raisedException",
        owner: BEHAVIORAL_FEATURE,
        ty: TypeRef::Class(TYPE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "signal",
        owner: RECEPTION,
        ty: TypeRef::Class(SIGNAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedAttribute",
        owner: SIGNAL,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::ATTRIBUTE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isRequired",
        owner: EXTENSION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "metaclass",
        owner: EXTENSION,
        ty: TypeRef::Class(CLASS),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedEnd",
        owner: EXTENSION,
        ty: TypeRef::Class(EXTENSION_END),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[association::OWNED_END],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "lower",
        owner: EXTENSION_END,
        ty: TypeRef::Data(INTEGER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[multiplicity_element::LOWER],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "type",
        owner: EXTENSION_END,
        ty: TypeRef::Class(STEREOTYPE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[typed_element::TYPE],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "content",
        owner: IMAGE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "format",
        owner: IMAGE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "location",
        owner: IMAGE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "URI",
        owner: PACKAGE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nestedPackage",
        owner: PACKAGE,
        ty: TypeRef::Class(PACKAGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[package::PACKAGED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nestingPackage",
        owner: PACKAGE,
        ty: TypeRef::Class(PACKAGE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedStereotype",
        owner: PACKAGE,
        ty: TypeRef::Class(STEREOTYPE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[package::PACKAGED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedType",
        owner: PACKAGE,
        ty: TypeRef::Class(TYPE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[package::PACKAGED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "packageMerge",
        owner: PACKAGE,
        ty: TypeRef::Class(PACKAGE_MERGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(package_merge::RECEIVING_PACKAGE),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "packagedElement",
        owner: PACKAGE,
        ty: TypeRef::Class(PACKAGEABLE_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "profileApplication",
        owner: PACKAGE,
        ty: TypeRef::Class(PROFILE_APPLICATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(profile_application::APPLYING_PACKAGE),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "viewpoint",
        owner: MODEL,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "mergedPackage",
        owner: PACKAGE_MERGE,
        ty: TypeRef::Class(PACKAGE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "receivingPackage",
        owner: PACKAGE_MERGE,
        ty: TypeRef::Class(PACKAGE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(package::PACKAGE_MERGE),
        subsets: &[directed_relationship::SOURCE, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "metaclassReference",
        owner: PROFILE,
        ty: TypeRef::Class(ELEMENT_IMPORT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::ELEMENT_IMPORT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "metamodelReference",
        owner: PROFILE,
        ty: TypeRef::Class(PACKAGE_IMPORT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::PACKAGE_IMPORT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "appliedProfile",
        owner: PROFILE_APPLICATION,
        ty: TypeRef::Class(PROFILE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "applyingPackage",
        owner: PROFILE_APPLICATION,
        ty: TypeRef::Class(PACKAGE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(package::PROFILE_APPLICATION),
        subsets: &[directed_relationship::SOURCE, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isStrict",
        owner: PROFILE_APPLICATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "icon",
        owner: STEREOTYPE,
        ty: TypeRef::Class(IMAGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "profile",
        owner: STEREOTYPE,
        ty: TypeRef::Class(PROFILE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "covered",
        owner: INTERACTION_FRAGMENT,
        ty: TypeRef::Class(LIFELINE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(lifeline::COVERED_BY),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "enclosingInteraction",
        owner: INTERACTION_FRAGMENT,
        ty: TypeRef::Class(INTERACTION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interaction::FRAGMENT),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "enclosingOperand",
        owner: INTERACTION_FRAGMENT,
        ty: TypeRef::Class(INTERACTION_OPERAND),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interaction_operand::FRAGMENT),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "generalOrdering",
        owner: INTERACTION_FRAGMENT,
        ty: TypeRef::Class(GENERAL_ORDERING),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "finish",
        owner: EXECUTION_SPECIFICATION,
        ty: TypeRef::Class(OCCURRENCE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "start",
        owner: EXECUTION_SPECIFICATION,
        ty: TypeRef::Class(OCCURRENCE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "action",
        owner: ACTION_EXECUTION_SPECIFICATION,
        ty: TypeRef::Class(ACTION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "behavior",
        owner: BEHAVIOR_EXECUTION_SPECIFICATION,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "cfragmentGate",
        owner: COMBINED_FRAGMENT,
        ty: TypeRef::Class(GATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "interactionOperator",
        owner: COMBINED_FRAGMENT,
        ty: TypeRef::Data(INTERACTION_OPERATOR_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "operand",
        owner: COMBINED_FRAGMENT,
        ty: TypeRef::Class(INTERACTION_OPERAND),
        lower: 1,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "message",
        owner: CONSIDER_IGNORE_FRAGMENT,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "setting",
        owner: CONTINUATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "message",
        owner: MESSAGE_END,
        ty: TypeRef::Class(MESSAGE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "covered",
        owner: OCCURRENCE_SPECIFICATION,
        ty: TypeRef::Class(LIFELINE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[interaction_fragment::COVERED],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "toAfter",
        owner: OCCURRENCE_SPECIFICATION,
        ty: TypeRef::Class(GENERAL_ORDERING),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(general_ordering::BEFORE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "toBefore",
        owner: OCCURRENCE_SPECIFICATION,
        ty: TypeRef::Class(GENERAL_ORDERING),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(general_ordering::AFTER),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "execution",
        owner: EXECUTION_OCCURRENCE_SPECIFICATION,
        ty: TypeRef::Class(EXECUTION_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "after",
        owner: GENERAL_ORDERING,
        ty: TypeRef::Class(OCCURRENCE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(occurrence_specification::TO_BEFORE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "before",
        owner: GENERAL_ORDERING,
        ty: TypeRef::Class(OCCURRENCE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(occurrence_specification::TO_AFTER),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "action",
        owner: INTERACTION,
        ty: TypeRef::Class(ACTION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "formalGate",
        owner: INTERACTION,
        ty: TypeRef::Class(GATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "fragment",
        owner: INTERACTION,
        ty: TypeRef::Class(INTERACTION_FRAGMENT),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interaction_fragment::ENCLOSING_INTERACTION),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "lifeline",
        owner: INTERACTION,
        ty: TypeRef::Class(LIFELINE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(lifeline::INTERACTION),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "message",
        owner: INTERACTION,
        ty: TypeRef::Class(MESSAGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(message::INTERACTION),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "maxint",
        owner: INTERACTION_CONSTRAINT,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "minint",
        owner: INTERACTION_CONSTRAINT,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "fragment",
        owner: INTERACTION_OPERAND,
        ty: TypeRef::Class(INTERACTION_FRAGMENT),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interaction_fragment::ENCLOSING_OPERAND),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "guard",
        owner: INTERACTION_OPERAND,
        ty: TypeRef::Class(INTERACTION_CONSTRAINT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "actualGate",
        owner: INTERACTION_USE,
        ty: TypeRef::Class(GATE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "argument",
        owner: INTERACTION_USE,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "refersTo",
        owner: INTERACTION_USE,
        ty: TypeRef::Class(INTERACTION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "returnValue",
        owner: INTERACTION_USE,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "returnValueRecipient",
        owner: INTERACTION_USE,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "coveredBy",
        owner: LIFELINE,
        ty: TypeRef::Class(INTERACTION_FRAGMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interaction_fragment::COVERED),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "decomposedAs",
        owner: LIFELINE,
        ty: TypeRef::Class(PART_DECOMPOSITION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "interaction",
        owner: LIFELINE,
        ty: TypeRef::Class(INTERACTION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interaction::LIFELINE),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "represents",
        owner: LIFELINE,
        ty: TypeRef::Class(CONNECTABLE_ELEMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "selector",
        owner: LIFELINE,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "argument",
        owner: MESSAGE,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "connector",
        owner: MESSAGE,
        ty: TypeRef::Class(CONNECTOR),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "interaction",
        owner: MESSAGE,
        ty: TypeRef::Class(INTERACTION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interaction::MESSAGE),
        subsets: &[named_element::NAMESPACE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "messageKind",
        owner: MESSAGE,
        ty: TypeRef::Data(MESSAGE_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "messageSort",
        owner: MESSAGE,
        ty: TypeRef::Data(MESSAGE_SORT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "receiveEvent",
        owner: MESSAGE,
        ty: TypeRef::Class(MESSAGE_END),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "sendEvent",
        owner: MESSAGE,
        ty: TypeRef::Class(MESSAGE_END),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "signature",
        owner: MESSAGE,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "covered",
        owner: STATE_INVARIANT,
        ty: TypeRef::Class(LIFELINE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[interaction_fragment::COVERED],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "invariant",
        owner: STATE_INVARIANT,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "conveyed",
        owner: INFORMATION_FLOW,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "informationSource",
        owner: INFORMATION_FLOW,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::SOURCE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "informationTarget",
        owner: INFORMATION_FLOW,
        ty: TypeRef::Class(NAMED_ELEMENT),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "realization",
        owner: INFORMATION_FLOW,
        ty: TypeRef::Class(RELATIONSHIP),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "realizingActivityEdge",
        owner: INFORMATION_FLOW,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "realizingConnector",
        owner: INFORMATION_FLOW,
        ty: TypeRef::Class(CONNECTOR),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "realizingMessage",
        owner: INFORMATION_FLOW,
        ty: TypeRef::Class(MESSAGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "represented",
        owner: INFORMATION_ITEM,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "fileName",
        owner: ARTIFACT,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "manifestation",
        owner: ARTIFACT,
        ty: TypeRef::Class(MANIFESTATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT, named_element::CLIENT_DEPENDENCY],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nestedArtifact",
        owner: ARTIFACT,
        ty: TypeRef::Class(ARTIFACT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedAttribute",
        owner: ARTIFACT,
        ty: TypeRef::Class(PROPERTY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::ATTRIBUTE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedOperation",
        owner: ARTIFACT,
        ty: TypeRef::Class(OPERATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[classifier::FEATURE, namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "configuration",
        owner: DEPLOYMENT,
        ty: TypeRef::Class(DEPLOYMENT_SPECIFICATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(deployment_specification::DEPLOYMENT),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "deployedArtifact",
        owner: DEPLOYMENT,
        ty: TypeRef::Class(DEPLOYED_ARTIFACT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[dependency::SUPPLIER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "location",
        owner: DEPLOYMENT,
        ty: TypeRef::Class(DEPLOYMENT_TARGET),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(deployment_target::DEPLOYMENT),
        subsets: &[dependency::CLIENT, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "deployment",
        owner: DEPLOYMENT_SPECIFICATION,
        ty: TypeRef::Class(DEPLOYMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(deployment::CONFIGURATION),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "deploymentLocation",
        owner: DEPLOYMENT_SPECIFICATION,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "executionLocation",
        owner: DEPLOYMENT_SPECIFICATION,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nestedNode",
        owner: NODE,
        ty: TypeRef::Class(NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "utilizedElement",
        owner: MANIFESTATION,
        ty: TypeRef::Class(PACKAGEABLE_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[dependency::SUPPLIER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "annotatedElement",
        owner: COMMENT,
        ty: TypeRef::Class(ELEMENT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "body",
        owner: COMMENT,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "alias",
        owner: ELEMENT_IMPORT,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "importedElement",
        owner: ELEMENT_IMPORT,
        ty: TypeRef::Class(PACKAGEABLE_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "importingNamespace",
        owner: ELEMENT_IMPORT,
        ty: TypeRef::Class(NAMESPACE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(namespace::ELEMENT_IMPORT),
        subsets: &[directed_relationship::SOURCE, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "visibility",
        owner: ELEMENT_IMPORT,
        ty: TypeRef::Data(VISIBILITY_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "importedPackage",
        owner: PACKAGE_IMPORT,
        ty: TypeRef::Class(PACKAGE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "importingNamespace",
        owner: PACKAGE_IMPORT,
        ty: TypeRef::Class(NAMESPACE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(namespace::PACKAGE_IMPORT),
        subsets: &[directed_relationship::SOURCE, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "visibility",
        owner: PACKAGE_IMPORT,
        ty: TypeRef::Data(VISIBILITY_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "boundElement",
        owner: TEMPLATE_BINDING,
        ty: TypeRef::Class(TEMPLATEABLE_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(templateable_element::TEMPLATE_BINDING),
        subsets: &[directed_relationship::SOURCE, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameterSubstitution",
        owner: TEMPLATE_BINDING,
        ty: TypeRef::Class(TEMPLATE_PARAMETER_SUBSTITUTION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(template_parameter_substitution::TEMPLATE_BINDING),
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "signature",
        owner: TEMPLATE_BINDING,
        ty: TypeRef::Class(TEMPLATE_SIGNATURE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "actual",
        owner: TEMPLATE_PARAMETER_SUBSTITUTION,
        ty: TypeRef::Class(PARAMETERABLE_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "formal",
        owner: TEMPLATE_PARAMETER_SUBSTITUTION,
        ty: TypeRef::Class(TEMPLATE_PARAMETER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedActual",
        owner: TEMPLATE_PARAMETER_SUBSTITUTION,
        ty: TypeRef::Class(PARAMETERABLE_ELEMENT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT, template_parameter_substitution::ACTUAL],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "templateBinding",
        owner: TEMPLATE_PARAMETER_SUBSTITUTION,
        ty: TypeRef::Class(TEMPLATE_BINDING),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(template_binding::PARAMETER_SUBSTITUTION),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedParameter",
        owner: TEMPLATE_SIGNATURE,
        ty: TypeRef::Class(TEMPLATE_PARAMETER),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(template_parameter::SIGNATURE),
        subsets: &[element::OWNED_ELEMENT, template_signature::PARAMETER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameter",
        owner: TEMPLATE_SIGNATURE,
        ty: TypeRef::Class(TEMPLATE_PARAMETER),
        lower: 1,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "template",
        owner: TEMPLATE_SIGNATURE,
        ty: TypeRef::Class(TEMPLATEABLE_ELEMENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(templateable_element::OWNED_TEMPLATE_SIGNATURE),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "operation",
        owner: CALL_EVENT,
        ty: TypeRef::Class(OPERATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "changeExpression",
        owner: CHANGE_EVENT,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "body",
        owner: OPAQUE_BEHAVIOR,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: false,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "language",
        owner: OPAQUE_BEHAVIOR,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "signal",
        owner: SIGNAL_EVENT,
        ty: TypeRef::Class(SIGNAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isRelative",
        owner: TIME_EVENT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "when",
        owner: TIME_EVENT,
        ty: TypeRef::Class(TIME_EXPRESSION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "event",
        owner: TRIGGER,
        ty: TypeRef::Class(EVENT),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "port",
        owner: TRIGGER,
        ty: TypeRef::Class(PORT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "contract",
        owner: SUBSTITUTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[dependency::SUPPLIER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "substitutingClassifier",
        owner: SUBSTITUTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(classifier::SUBSTITUTION),
        subsets: &[dependency::CLIENT, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "allowSubstitutable",
        owner: CLASSIFIER_TEMPLATE_PARAMETER,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "constrainingClassifier",
        owner: CLASSIFIER_TEMPLATE_PARAMETER,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameteredElement",
        owner: CLASSIFIER_TEMPLATE_PARAMETER,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(classifier::TEMPLATE_PARAMETER),
        subsets: &[],
        redefines: &[template_parameter::PARAMETERED_ELEMENT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "general",
        owner: GENERALIZATION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[directed_relationship::TARGET],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "generalizationSet",
        owner: GENERALIZATION,
        ty: TypeRef::Class(GENERALIZATION_SET),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(generalization_set::GENERALIZATION),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isSubstitutable",
        owner: GENERALIZATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "specific",
        owner: GENERALIZATION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(classifier::GENERALIZATION),
        subsets: &[directed_relationship::SOURCE, element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "generalization",
        owner: GENERALIZATION_SET,
        ty: TypeRef::Class(GENERALIZATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(generalization::GENERALIZATION_SET),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isCovering",
        owner: GENERALIZATION_SET,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDisjoint",
        owner: GENERALIZATION_SET,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "powertype",
        owner: GENERALIZATION_SET,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(classifier::POWERTYPE_EXTENT),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "instance",
        owner: INSTANCE_VALUE,
        ty: TypeRef::Class(INSTANCE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "bodyCondition",
        owner: OPERATION,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_RULE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "class",
        owner: OPERATION,
        ty: TypeRef::Class(CLASS),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(class::OWNED_OPERATION),
        subsets: &[feature::FEATURING_CLASSIFIER, named_element::NAMESPACE, redefinable_element::REDEFINITION_CONTEXT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "datatype",
        owner: OPERATION,
        ty: TypeRef::Class(DATA_TYPE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(data_type::OWNED_OPERATION),
        subsets: &[feature::FEATURING_CLASSIFIER, named_element::NAMESPACE, redefinable_element::REDEFINITION_CONTEXT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "interface",
        owner: OPERATION,
        ty: TypeRef::Class(INTERFACE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(interface::OWNED_OPERATION),
        subsets: &[feature::FEATURING_CLASSIFIER, named_element::NAMESPACE, redefinable_element::REDEFINITION_CONTEXT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isOrdered",
        owner: OPERATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isQuery",
        owner: OPERATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isUnique",
        owner: OPERATION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "lower",
        owner: OPERATION,
        ty: TypeRef::Data(INTEGER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedParameter",
        owner: OPERATION,
        ty: TypeRef::Class(PARAMETER),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(parameter::OPERATION),
        subsets: &[],
        redefines: &[behavioral_feature::OWNED_PARAMETER],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "postcondition",
        owner: OPERATION,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_RULE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "precondition",
        owner: OPERATION,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[namespace::OWNED_RULE],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "raisedException",
        owner: OPERATION,
        ty: TypeRef::Class(TYPE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[behavioral_feature::RAISED_EXCEPTION],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "redefinedOperation",
        owner: OPERATION,
        ty: TypeRef::Class(OPERATION),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "templateParameter",
        owner: OPERATION,
        ty: TypeRef::Class(OPERATION_TEMPLATE_PARAMETER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(operation_template_parameter::PARAMETERED_ELEMENT),
        subsets: &[],
        redefines: &[parameterable_element::TEMPLATE_PARAMETER],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "type",
        owner: OPERATION,
        ty: TypeRef::Class(TYPE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "upper",
        owner: OPERATION,
        ty: TypeRef::Data(UNLIMITED_NATURAL),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameteredElement",
        owner: OPERATION_TEMPLATE_PARAMETER,
        ty: TypeRef::Class(OPERATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(operation::TEMPLATE_PARAMETER),
        subsets: &[],
        redefines: &[template_parameter::PARAMETERED_ELEMENT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "default",
        owner: PARAMETER,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "defaultValue",
        owner: PARAMETER,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "direction",
        owner: PARAMETER,
        ty: TypeRef::Data(PARAMETER_DIRECTION_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "effect",
        owner: PARAMETER,
        ty: TypeRef::Data(PARAMETER_EFFECT_KIND),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isException",
        owner: PARAMETER,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isStream",
        owner: PARAMETER,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "operation",
        owner: PARAMETER,
        ty: TypeRef::Class(OPERATION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(operation::OWNED_PARAMETER),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameterSet",
        owner: PARAMETER,
        ty: TypeRef::Class(PARAMETER_SET),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(parameter_set::PARAMETER),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "condition",
        owner: PARAMETER_SET,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "parameter",
        owner: PARAMETER_SET,
        ty: TypeRef::Class(PARAMETER),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(parameter::PARAMETER_SET),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "classifier",
        owner: REDEFINABLE_TEMPLATE_SIGNATURE,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(classifier::OWNED_TEMPLATE_SIGNATURE),
        subsets: &[redefinable_element::REDEFINITION_CONTEXT],
        redefines: &[template_signature::TEMPLATE],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "extendedSignature",
        owner: REDEFINABLE_TEMPLATE_SIGNATURE,
        ty: TypeRef::Class(REDEFINABLE_TEMPLATE_SIGNATURE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[redefinable_element::REDEFINED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inheritedParameter",
        owner: REDEFINABLE_TEMPLATE_SIGNATURE,
        ty: TypeRef::Class(TEMPLATE_PARAMETER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[template_signature::PARAMETER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "definingFeature",
        owner: SLOT,
        ty: TypeRef::Class(STRUCTURAL_FEATURE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "owningInstance",
        owner: SLOT,
        ty: TypeRef::Class(INSTANCE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(instance_specification::SLOT),
        subsets: &[element::OWNER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: SLOT,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "context",
        owner: ACTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: true,
        is_derived_union: false,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "input",
        owner: ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isLocallyReentrant",
        owner: ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "localPostcondition",
        owner: ACTION,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "localPrecondition",
        owner: ACTION,
        ty: TypeRef::Class(CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "output",
        owner: ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: VALUE_SPECIFICATION_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: VALUE_SPECIFICATION_ACTION,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "variable",
        owner: VARIABLE_ACTION,
        ty: TypeRef::Class(VARIABLE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "endData",
        owner: LINK_ACTION,
        ty: TypeRef::Class(LINK_END_DATA),
        lower: 2,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inputValue",
        owner: LINK_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: STRUCTURAL_FEATURE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "structuralFeature",
        owner: STRUCTURAL_FEATURE_ACTION,
        ty: TypeRef::Class(STRUCTURAL_FEATURE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: WRITE_STRUCTURAL_FEATURE_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: WRITE_STRUCTURAL_FEATURE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: WRITE_VARIABLE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isUnmarshall",
        owner: ACCEPT_EVENT_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: ACCEPT_EVENT_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "trigger",
        owner: ACCEPT_EVENT_ACTION,
        ty: TypeRef::Class(TRIGGER),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "returnInformation",
        owner: ACCEPT_CALL_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isControl",
        owner: PIN,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "fromAction",
        owner: ACTION_INPUT_PIN,
        ty: TypeRef::Class(ACTION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "insertAt",
        owner: ADD_STRUCTURAL_FEATURE_VALUE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isReplaceAll",
        owner: ADD_STRUCTURAL_FEATURE_VALUE_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "insertAt",
        owner: ADD_VARIABLE_VALUE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isReplaceAll",
        owner: ADD_VARIABLE_VALUE_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "argument",
        owner: INVOCATION_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "onPort",
        owner: INVOCATION_ACTION,
        ty: TypeRef::Class(PORT),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "signal",
        owner: BROADCAST_SIGNAL_ACTION,
        ty: TypeRef::Class(SIGNAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isSynchronous",
        owner: CALL_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: CALL_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "behavior",
        owner: CALL_BEHAVIOR_ACTION,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "operation",
        owner: CALL_OPERATION_ACTION,
        ty: TypeRef::Class(OPERATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "target",
        owner: CALL_OPERATION_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "body",
        owner: CLAUSE,
        ty: TypeRef::Class(EXECUTABLE_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "bodyOutput",
        owner: CLAUSE,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "decider",
        owner: CLAUSE,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "predecessorClause",
        owner: CLAUSE,
        ty: TypeRef::Class(CLAUSE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(clause::SUCCESSOR_CLAUSE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "successorClause",
        owner: CLAUSE,
        ty: TypeRef::Class(CLAUSE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(clause::PREDECESSOR_CLAUSE),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "test",
        owner: CLAUSE,
        ty: TypeRef::Class(EXECUTABLE_NODE),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "association",
        owner: CLEAR_ASSOCIATION_ACTION,
        ty: TypeRef::Class(ASSOCIATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: CLEAR_ASSOCIATION_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: CLEAR_STRUCTURAL_FEATURE_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "activity",
        owner: STRUCTURED_ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity::STRUCTURED_NODE),
        subsets: &[],
        redefines: &[activity_group::IN_ACTIVITY, activity_node::ACTIVITY],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "edge",
        owner: STRUCTURED_ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY_EDGE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_edge::IN_STRUCTURED_NODE),
        subsets: &[activity_group::CONTAINED_EDGE, element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "mustIsolate",
        owner: STRUCTURED_ACTIVITY_NODE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "node",
        owner: STRUCTURED_ACTIVITY_NODE,
        ty: TypeRef::Class(ACTIVITY_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(activity_node::IN_STRUCTURED_NODE),
        subsets: &[activity_group::CONTAINED_NODE, element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "structuredNodeInput",
        owner: STRUCTURED_ACTIVITY_NODE,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "structuredNodeOutput",
        owner: STRUCTURED_ACTIVITY_NODE,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "variable",
        owner: STRUCTURED_ACTIVITY_NODE,
        ty: TypeRef::Class(VARIABLE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(variable::SCOPE),
        subsets: &[namespace::OWNED_MEMBER],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "clause",
        owner: CONDITIONAL_NODE,
        ty: TypeRef::Class(CLAUSE),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isAssured",
        owner: CONDITIONAL_NODE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDeterminate",
        owner: CONDITIONAL_NODE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: CONDITIONAL_NODE,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[structured_activity_node::STRUCTURED_NODE_OUTPUT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "endData",
        owner: CREATE_LINK_ACTION,
        ty: TypeRef::Class(LINK_END_CREATION_DATA),
        lower: 2,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[link_action::END_DATA],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: CREATE_LINK_OBJECT_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "classifier",
        owner: CREATE_OBJECT_ACTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: CREATE_OBJECT_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "endData",
        owner: DESTROY_LINK_ACTION,
        ty: TypeRef::Class(LINK_END_DESTRUCTION_DATA),
        lower: 2,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[link_action::END_DATA],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDestroyLinks",
        owner: DESTROY_OBJECT_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDestroyOwnedObjects",
        owner: DESTROY_OBJECT_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "target",
        owner: DESTROY_OBJECT_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "regionAsInput",
        owner: EXPANSION_NODE,
        ty: TypeRef::Class(EXPANSION_REGION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(expansion_region::INPUT_ELEMENT),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "regionAsOutput",
        owner: EXPANSION_NODE,
        ty: TypeRef::Class(EXPANSION_REGION),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(expansion_region::OUTPUT_ELEMENT),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inputElement",
        owner: EXPANSION_REGION,
        ty: TypeRef::Class(EXPANSION_NODE),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(expansion_node::REGION_AS_INPUT),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "mode",
        owner: EXPANSION_REGION,
        ty: TypeRef::Data(EXPANSION_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(1)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "outputElement",
        owner: EXPANSION_REGION,
        ty: TypeRef::Class(EXPANSION_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: Some(expansion_node::REGION_AS_OUTPUT),
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "end",
        owner: LINK_END_DATA,
        ty: TypeRef::Class(PROPERTY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "qualifier",
        owner: LINK_END_DATA,
        ty: TypeRef::Class(QUALIFIER_VALUE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: LINK_END_DATA,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "insertAt",
        owner: LINK_END_CREATION_DATA,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isReplaceAll",
        owner: LINK_END_CREATION_DATA,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "destroyAt",
        owner: LINK_END_DESTRUCTION_DATA,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDestroyDuplicates",
        owner: LINK_END_DESTRUCTION_DATA,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "bodyOutput",
        owner: LOOP_NODE,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "bodyPart",
        owner: LOOP_NODE,
        ty: TypeRef::Class(EXECUTABLE_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "decider",
        owner: LOOP_NODE,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isTestedFirst",
        owner: LOOP_NODE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "loopVariable",
        owner: LOOP_NODE,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "loopVariableInput",
        owner: LOOP_NODE,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[structured_activity_node::STRUCTURED_NODE_INPUT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: LOOP_NODE,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[structured_activity_node::STRUCTURED_NODE_OUTPUT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "setupPart",
        owner: LOOP_NODE,
        ty: TypeRef::Class(EXECUTABLE_NODE),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "test",
        owner: LOOP_NODE,
        ty: TypeRef::Class(EXECUTABLE_NODE),
        lower: 1,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "body",
        owner: OPAQUE_ACTION,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: false,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "inputValue",
        owner: OPAQUE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "language",
        owner: OPAQUE_ACTION,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "outputValue",
        owner: OPAQUE_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "qualifier",
        owner: QUALIFIER_VALUE,
        ty: TypeRef::Class(PROPERTY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: QUALIFIER_VALUE,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "exception",
        owner: RAISE_EXCEPTION_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "classifier",
        owner: READ_EXTENT_ACTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: READ_EXTENT_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "classifier",
        owner: READ_IS_CLASSIFIED_OBJECT_ACTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isDirect",
        owner: READ_IS_CLASSIFIED_OBJECT_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: READ_IS_CLASSIFIED_OBJECT_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: READ_IS_CLASSIFIED_OBJECT_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: READ_LINK_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "end",
        owner: READ_LINK_OBJECT_END_ACTION,
        ty: TypeRef::Class(PROPERTY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: READ_LINK_OBJECT_END_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: READ_LINK_OBJECT_END_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: READ_LINK_OBJECT_END_QUALIFIER_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "qualifier",
        owner: READ_LINK_OBJECT_END_QUALIFIER_ACTION,
        ty: TypeRef::Class(PROPERTY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: READ_LINK_OBJECT_END_QUALIFIER_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: READ_SELF_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: READ_STRUCTURAL_FEATURE_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: READ_VARIABLE_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isReplaceAll",
        owner: RECLASSIFY_OBJECT_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "newClassifier",
        owner: RECLASSIFY_OBJECT_ACTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: RECLASSIFY_OBJECT_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "oldClassifier",
        owner: RECLASSIFY_OBJECT_ACTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "collection",
        owner: REDUCE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isOrdered",
        owner: REDUCE_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "reducer",
        owner: REDUCE_ACTION,
        ty: TypeRef::Class(BEHAVIOR),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: REDUCE_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isRemoveDuplicates",
        owner: REMOVE_STRUCTURAL_FEATURE_VALUE_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "removeAt",
        owner: REMOVE_STRUCTURAL_FEATURE_VALUE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "isRemoveDuplicates",
        owner: REMOVE_VARIABLE_VALUE_ACTION,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "removeAt",
        owner: REMOVE_VARIABLE_VALUE_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "replyToCall",
        owner: REPLY_ACTION,
        ty: TypeRef::Class(TRIGGER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "replyValue",
        owner: REPLY_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "returnInformation",
        owner: REPLY_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "request",
        owner: SEND_OBJECT_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[invocation_action::ARGUMENT],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "target",
        owner: SEND_OBJECT_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "signal",
        owner: SEND_SIGNAL_ACTION,
        ty: TypeRef::Class(SIGNAL),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "target",
        owner: SEND_SIGNAL_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "executableNode",
        owner: SEQUENCE_NODE,
        ty: TypeRef::Class(EXECUTABLE_NODE),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[structured_activity_node::NODE],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: START_CLASSIFIER_BEHAVIOR_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: START_OBJECT_BEHAVIOR_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "first",
        owner: TEST_IDENTITY_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: TEST_IDENTITY_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "second",
        owner: TEST_IDENTITY_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "object",
        owner: UNMARSHALL_ACTION,
        ty: TypeRef::Class(INPUT_PIN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::INPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "result",
        owner: UNMARSHALL_ACTION,
        ty: TypeRef::Class(OUTPUT_PIN),
        lower: 1,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[action::OUTPUT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "unmarshallType",
        owner: UNMARSHALL_ACTION,
        ty: TypeRef::Class(CLASSIFIER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "value",
        owner: VALUE_PIN,
        ty: TypeRef::Class(VALUE_SPECIFICATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    Ok(b.finish())
}

static METAMODEL: LazyLock<Result<Arc<Metamodel>, MetaError>> = LazyLock::new(build);

pub fn metamodel() -> Result<Arc<Metamodel>, MetaError> {
    METAMODEL.clone()
}
