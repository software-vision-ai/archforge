use archforge_mof::{ClassId, Reflect, Slabs};

use super::classes::*;
use super::meta::*;

#[derive(Debug, Default, Clone)]
pub struct UmlSlabs {
    pub classes: Vec<ClassObj>,
    pub activities: Vec<ActivityObj>,
    pub activity_final_nodes: Vec<ActivityFinalNodeObj>,
    pub activity_parameter_nodes: Vec<ActivityParameterNodeObj>,
    pub activity_partitions: Vec<ActivityPartitionObj>,
    pub central_buffer_nodes: Vec<CentralBufferNodeObj>,
    pub control_flows: Vec<ControlFlowObj>,
    pub data_store_nodes: Vec<DataStoreNodeObj>,
    pub decision_nodes: Vec<DecisionNodeObj>,
    pub exception_handlers: Vec<ExceptionHandlerObj>,
    pub flow_final_nodes: Vec<FlowFinalNodeObj>,
    pub fork_nodes: Vec<ForkNodeObj>,
    pub initial_nodes: Vec<InitialNodeObj>,
    pub interruptible_activity_regions: Vec<InterruptibleActivityRegionObj>,
    pub join_nodes: Vec<JoinNodeObj>,
    pub merge_nodes: Vec<MergeNodeObj>,
    pub object_flows: Vec<ObjectFlowObj>,
    pub variables: Vec<VariableObj>,
    pub durations: Vec<DurationObj>,
    pub constraints: Vec<ConstraintObj>,
    pub interval_constraints: Vec<IntervalConstraintObj>,
    pub duration_constraints: Vec<DurationConstraintObj>,
    pub intervals: Vec<IntervalObj>,
    pub duration_intervals: Vec<DurationIntervalObj>,
    pub duration_observations: Vec<DurationObservationObj>,
    pub expressions: Vec<ExpressionObj>,
    pub literal_booleans: Vec<LiteralBooleanObj>,
    pub literal_integers: Vec<LiteralIntegerObj>,
    pub literal_nulls: Vec<LiteralNullObj>,
    pub literal_reals: Vec<LiteralRealObj>,
    pub literal_strings: Vec<LiteralStringObj>,
    pub literal_unlimited_naturals: Vec<LiteralUnlimitedNaturalObj>,
    pub opaque_expressions: Vec<OpaqueExpressionObj>,
    pub string_expressions: Vec<StringExpressionObj>,
    pub time_constraints: Vec<TimeConstraintObj>,
    pub time_expressions: Vec<TimeExpressionObj>,
    pub time_intervals: Vec<TimeIntervalObj>,
    pub time_observations: Vec<TimeObservationObj>,
    pub actors: Vec<ActorObj>,
    pub extends: Vec<ExtendObj>,
    pub extension_points: Vec<ExtensionPointObj>,
    pub includes: Vec<IncludeObj>,
    pub use_cases: Vec<UseCaseObj>,
    pub associations: Vec<AssociationObj>,
    pub association_classes: Vec<AssociationClassObj>,
    pub collaborations: Vec<CollaborationObj>,
    pub collaboration_uses: Vec<CollaborationUseObj>,
    pub components: Vec<ComponentObj>,
    pub dependencies: Vec<DependencyObj>,
    pub abstractions: Vec<AbstractionObj>,
    pub realizations: Vec<RealizationObj>,
    pub component_realizations: Vec<ComponentRealizationObj>,
    pub template_parameters: Vec<TemplateParameterObj>,
    pub connectable_element_template_parameters: Vec<ConnectableElementTemplateParameterObj>,
    pub connectors: Vec<ConnectorObj>,
    pub connector_ends: Vec<ConnectorEndObj>,
    pub properties: Vec<PropertyObj>,
    pub ports: Vec<PortObj>,
    pub connection_point_references: Vec<ConnectionPointReferenceObj>,
    pub states: Vec<StateObj>,
    pub final_states: Vec<FinalStateObj>,
    pub protocol_conformances: Vec<ProtocolConformanceObj>,
    pub state_machines: Vec<StateMachineObj>,
    pub protocol_state_machines: Vec<ProtocolStateMachineObj>,
    pub transitions: Vec<TransitionObj>,
    pub protocol_transitions: Vec<ProtocolTransitionObj>,
    pub pseudostates: Vec<PseudostateObj>,
    pub regions: Vec<RegionObj>,
    pub data_types: Vec<DataTypeObj>,
    pub enumerations: Vec<EnumerationObj>,
    pub instance_specifications: Vec<InstanceSpecificationObj>,
    pub enumeration_literals: Vec<EnumerationLiteralObj>,
    pub interfaces: Vec<InterfaceObj>,
    pub interface_realizations: Vec<InterfaceRealizationObj>,
    pub primitive_types: Vec<PrimitiveTypeObj>,
    pub receptions: Vec<ReceptionObj>,
    pub signals: Vec<SignalObj>,
    pub extensions: Vec<ExtensionObj>,
    pub extension_ends: Vec<ExtensionEndObj>,
    pub images: Vec<ImageObj>,
    pub packages: Vec<PackageObj>,
    pub models: Vec<ModelObj>,
    pub package_merges: Vec<PackageMergeObj>,
    pub profiles: Vec<ProfileObj>,
    pub profile_applications: Vec<ProfileApplicationObj>,
    pub stereotypes: Vec<StereotypeObj>,
    pub action_execution_specifications: Vec<ActionExecutionSpecificationObj>,
    pub behavior_execution_specifications: Vec<BehaviorExecutionSpecificationObj>,
    pub combined_fragments: Vec<CombinedFragmentObj>,
    pub consider_ignore_fragments: Vec<ConsiderIgnoreFragmentObj>,
    pub continuations: Vec<ContinuationObj>,
    pub occurrence_specifications: Vec<OccurrenceSpecificationObj>,
    pub message_occurrence_specifications: Vec<MessageOccurrenceSpecificationObj>,
    pub destruction_occurrence_specifications: Vec<DestructionOccurrenceSpecificationObj>,
    pub execution_occurrence_specifications: Vec<ExecutionOccurrenceSpecificationObj>,
    pub gates: Vec<GateObj>,
    pub general_orderings: Vec<GeneralOrderingObj>,
    pub interactions: Vec<InteractionObj>,
    pub interaction_constraints: Vec<InteractionConstraintObj>,
    pub interaction_operands: Vec<InteractionOperandObj>,
    pub interaction_uses: Vec<InteractionUseObj>,
    pub lifelines: Vec<LifelineObj>,
    pub messages: Vec<MessageObj>,
    pub part_decompositions: Vec<PartDecompositionObj>,
    pub state_invariants: Vec<StateInvariantObj>,
    pub information_flows: Vec<InformationFlowObj>,
    pub information_items: Vec<InformationItemObj>,
    pub artifacts: Vec<ArtifactObj>,
    pub communication_paths: Vec<CommunicationPathObj>,
    pub deployments: Vec<DeploymentObj>,
    pub deployment_specifications: Vec<DeploymentSpecificationObj>,
    pub nodes: Vec<NodeObj>,
    pub devices: Vec<DeviceObj>,
    pub execution_environments: Vec<ExecutionEnvironmentObj>,
    pub manifestations: Vec<ManifestationObj>,
    pub comments: Vec<CommentObj>,
    pub element_imports: Vec<ElementImportObj>,
    pub package_imports: Vec<PackageImportObj>,
    pub template_bindings: Vec<TemplateBindingObj>,
    pub template_parameter_substitutions: Vec<TemplateParameterSubstitutionObj>,
    pub template_signatures: Vec<TemplateSignatureObj>,
    pub usages: Vec<UsageObj>,
    pub any_receive_events: Vec<AnyReceiveEventObj>,
    pub call_events: Vec<CallEventObj>,
    pub change_events: Vec<ChangeEventObj>,
    pub opaque_behaviors: Vec<OpaqueBehaviorObj>,
    pub function_behaviors: Vec<FunctionBehaviorObj>,
    pub signal_events: Vec<SignalEventObj>,
    pub time_events: Vec<TimeEventObj>,
    pub triggers: Vec<TriggerObj>,
    pub substitutions: Vec<SubstitutionObj>,
    pub classifier_template_parameters: Vec<ClassifierTemplateParameterObj>,
    pub generalizations: Vec<GeneralizationObj>,
    pub generalization_sets: Vec<GeneralizationSetObj>,
    pub instance_values: Vec<InstanceValueObj>,
    pub operations: Vec<OperationObj>,
    pub operation_template_parameters: Vec<OperationTemplateParameterObj>,
    pub parameters: Vec<ParameterObj>,
    pub parameter_sets: Vec<ParameterSetObj>,
    pub redefinable_template_signatures: Vec<RedefinableTemplateSignatureObj>,
    pub slots: Vec<SlotObj>,
    pub value_specification_actions: Vec<ValueSpecificationActionObj>,
    pub accept_event_actions: Vec<AcceptEventActionObj>,
    pub accept_call_actions: Vec<AcceptCallActionObj>,
    pub input_pins: Vec<InputPinObj>,
    pub action_input_pins: Vec<ActionInputPinObj>,
    pub add_structural_feature_value_actions: Vec<AddStructuralFeatureValueActionObj>,
    pub add_variable_value_actions: Vec<AddVariableValueActionObj>,
    pub broadcast_signal_actions: Vec<BroadcastSignalActionObj>,
    pub call_behavior_actions: Vec<CallBehaviorActionObj>,
    pub call_operation_actions: Vec<CallOperationActionObj>,
    pub clauses: Vec<ClauseObj>,
    pub clear_association_actions: Vec<ClearAssociationActionObj>,
    pub clear_structural_feature_actions: Vec<ClearStructuralFeatureActionObj>,
    pub clear_variable_actions: Vec<ClearVariableActionObj>,
    pub structured_activity_nodes: Vec<StructuredActivityNodeObj>,
    pub conditional_nodes: Vec<ConditionalNodeObj>,
    pub create_link_actions: Vec<CreateLinkActionObj>,
    pub create_link_object_actions: Vec<CreateLinkObjectActionObj>,
    pub create_object_actions: Vec<CreateObjectActionObj>,
    pub destroy_link_actions: Vec<DestroyLinkActionObj>,
    pub destroy_object_actions: Vec<DestroyObjectActionObj>,
    pub expansion_nodes: Vec<ExpansionNodeObj>,
    pub expansion_regions: Vec<ExpansionRegionObj>,
    pub link_end_datas: Vec<LinkEndDataObj>,
    pub link_end_creation_datas: Vec<LinkEndCreationDataObj>,
    pub link_end_destruction_datas: Vec<LinkEndDestructionDataObj>,
    pub loop_nodes: Vec<LoopNodeObj>,
    pub opaque_actions: Vec<OpaqueActionObj>,
    pub output_pins: Vec<OutputPinObj>,
    pub qualifier_values: Vec<QualifierValueObj>,
    pub raise_exception_actions: Vec<RaiseExceptionActionObj>,
    pub read_extent_actions: Vec<ReadExtentActionObj>,
    pub read_is_classified_object_actions: Vec<ReadIsClassifiedObjectActionObj>,
    pub read_link_actions: Vec<ReadLinkActionObj>,
    pub read_link_object_end_actions: Vec<ReadLinkObjectEndActionObj>,
    pub read_link_object_end_qualifier_actions: Vec<ReadLinkObjectEndQualifierActionObj>,
    pub read_self_actions: Vec<ReadSelfActionObj>,
    pub read_structural_feature_actions: Vec<ReadStructuralFeatureActionObj>,
    pub read_variable_actions: Vec<ReadVariableActionObj>,
    pub reclassify_object_actions: Vec<ReclassifyObjectActionObj>,
    pub reduce_actions: Vec<ReduceActionObj>,
    pub remove_structural_feature_value_actions: Vec<RemoveStructuralFeatureValueActionObj>,
    pub remove_variable_value_actions: Vec<RemoveVariableValueActionObj>,
    pub reply_actions: Vec<ReplyActionObj>,
    pub send_object_actions: Vec<SendObjectActionObj>,
    pub send_signal_actions: Vec<SendSignalActionObj>,
    pub sequence_nodes: Vec<SequenceNodeObj>,
    pub start_classifier_behavior_actions: Vec<StartClassifierBehaviorActionObj>,
    pub start_object_behavior_actions: Vec<StartObjectBehaviorActionObj>,
    pub test_identity_actions: Vec<TestIdentityActionObj>,
    pub unmarshall_actions: Vec<UnmarshallActionObj>,
    pub value_pins: Vec<ValuePinObj>,
}

fn push<T: Default>(v: &mut Vec<T>) -> Option<u32> {
    let slot = u32::try_from(v.len()).ok()?;
    v.push(T::default());
    Some(slot)
}

fn at<T: Reflect>(v: &[T], slot: u32) -> Option<&dyn Reflect> {
    v.get(slot as usize).map(|o| o as &dyn Reflect)
}

fn at_mut<T: Reflect>(v: &mut [T], slot: u32) -> Option<&mut dyn Reflect> {
    v.get_mut(slot as usize).map(|o| o as &mut dyn Reflect)
}

impl Slabs for UmlSlabs {
    fn create(&mut self, class: ClassId) -> Option<u32> {
        match class {
            CLASS => push(&mut self.classes),
            ACTIVITY => push(&mut self.activities),
            ACTIVITY_FINAL_NODE => push(&mut self.activity_final_nodes),
            ACTIVITY_PARAMETER_NODE => push(&mut self.activity_parameter_nodes),
            ACTIVITY_PARTITION => push(&mut self.activity_partitions),
            CENTRAL_BUFFER_NODE => push(&mut self.central_buffer_nodes),
            CONTROL_FLOW => push(&mut self.control_flows),
            DATA_STORE_NODE => push(&mut self.data_store_nodes),
            DECISION_NODE => push(&mut self.decision_nodes),
            EXCEPTION_HANDLER => push(&mut self.exception_handlers),
            FLOW_FINAL_NODE => push(&mut self.flow_final_nodes),
            FORK_NODE => push(&mut self.fork_nodes),
            INITIAL_NODE => push(&mut self.initial_nodes),
            INTERRUPTIBLE_ACTIVITY_REGION => push(&mut self.interruptible_activity_regions),
            JOIN_NODE => push(&mut self.join_nodes),
            MERGE_NODE => push(&mut self.merge_nodes),
            OBJECT_FLOW => push(&mut self.object_flows),
            VARIABLE => push(&mut self.variables),
            DURATION => push(&mut self.durations),
            CONSTRAINT => push(&mut self.constraints),
            INTERVAL_CONSTRAINT => push(&mut self.interval_constraints),
            DURATION_CONSTRAINT => push(&mut self.duration_constraints),
            INTERVAL => push(&mut self.intervals),
            DURATION_INTERVAL => push(&mut self.duration_intervals),
            DURATION_OBSERVATION => push(&mut self.duration_observations),
            EXPRESSION => push(&mut self.expressions),
            LITERAL_BOOLEAN => push(&mut self.literal_booleans),
            LITERAL_INTEGER => push(&mut self.literal_integers),
            LITERAL_NULL => push(&mut self.literal_nulls),
            LITERAL_REAL => push(&mut self.literal_reals),
            LITERAL_STRING => push(&mut self.literal_strings),
            LITERAL_UNLIMITED_NATURAL => push(&mut self.literal_unlimited_naturals),
            OPAQUE_EXPRESSION => push(&mut self.opaque_expressions),
            STRING_EXPRESSION => push(&mut self.string_expressions),
            TIME_CONSTRAINT => push(&mut self.time_constraints),
            TIME_EXPRESSION => push(&mut self.time_expressions),
            TIME_INTERVAL => push(&mut self.time_intervals),
            TIME_OBSERVATION => push(&mut self.time_observations),
            ACTOR => push(&mut self.actors),
            EXTEND => push(&mut self.extends),
            EXTENSION_POINT => push(&mut self.extension_points),
            INCLUDE => push(&mut self.includes),
            USE_CASE => push(&mut self.use_cases),
            ASSOCIATION => push(&mut self.associations),
            ASSOCIATION_CLASS => push(&mut self.association_classes),
            COLLABORATION => push(&mut self.collaborations),
            COLLABORATION_USE => push(&mut self.collaboration_uses),
            COMPONENT => push(&mut self.components),
            DEPENDENCY => push(&mut self.dependencies),
            ABSTRACTION => push(&mut self.abstractions),
            REALIZATION => push(&mut self.realizations),
            COMPONENT_REALIZATION => push(&mut self.component_realizations),
            TEMPLATE_PARAMETER => push(&mut self.template_parameters),
            CONNECTABLE_ELEMENT_TEMPLATE_PARAMETER => push(&mut self.connectable_element_template_parameters),
            CONNECTOR => push(&mut self.connectors),
            CONNECTOR_END => push(&mut self.connector_ends),
            PROPERTY => push(&mut self.properties),
            PORT => push(&mut self.ports),
            CONNECTION_POINT_REFERENCE => push(&mut self.connection_point_references),
            STATE => push(&mut self.states),
            FINAL_STATE => push(&mut self.final_states),
            PROTOCOL_CONFORMANCE => push(&mut self.protocol_conformances),
            STATE_MACHINE => push(&mut self.state_machines),
            PROTOCOL_STATE_MACHINE => push(&mut self.protocol_state_machines),
            TRANSITION => push(&mut self.transitions),
            PROTOCOL_TRANSITION => push(&mut self.protocol_transitions),
            PSEUDOSTATE => push(&mut self.pseudostates),
            REGION => push(&mut self.regions),
            DATA_TYPE => push(&mut self.data_types),
            ENUMERATION => push(&mut self.enumerations),
            INSTANCE_SPECIFICATION => push(&mut self.instance_specifications),
            ENUMERATION_LITERAL => push(&mut self.enumeration_literals),
            INTERFACE => push(&mut self.interfaces),
            INTERFACE_REALIZATION => push(&mut self.interface_realizations),
            PRIMITIVE_TYPE => push(&mut self.primitive_types),
            RECEPTION => push(&mut self.receptions),
            SIGNAL => push(&mut self.signals),
            EXTENSION => push(&mut self.extensions),
            EXTENSION_END => push(&mut self.extension_ends),
            IMAGE => push(&mut self.images),
            PACKAGE => push(&mut self.packages),
            MODEL => push(&mut self.models),
            PACKAGE_MERGE => push(&mut self.package_merges),
            PROFILE => push(&mut self.profiles),
            PROFILE_APPLICATION => push(&mut self.profile_applications),
            STEREOTYPE => push(&mut self.stereotypes),
            ACTION_EXECUTION_SPECIFICATION => push(&mut self.action_execution_specifications),
            BEHAVIOR_EXECUTION_SPECIFICATION => push(&mut self.behavior_execution_specifications),
            COMBINED_FRAGMENT => push(&mut self.combined_fragments),
            CONSIDER_IGNORE_FRAGMENT => push(&mut self.consider_ignore_fragments),
            CONTINUATION => push(&mut self.continuations),
            OCCURRENCE_SPECIFICATION => push(&mut self.occurrence_specifications),
            MESSAGE_OCCURRENCE_SPECIFICATION => push(&mut self.message_occurrence_specifications),
            DESTRUCTION_OCCURRENCE_SPECIFICATION => push(&mut self.destruction_occurrence_specifications),
            EXECUTION_OCCURRENCE_SPECIFICATION => push(&mut self.execution_occurrence_specifications),
            GATE => push(&mut self.gates),
            GENERAL_ORDERING => push(&mut self.general_orderings),
            INTERACTION => push(&mut self.interactions),
            INTERACTION_CONSTRAINT => push(&mut self.interaction_constraints),
            INTERACTION_OPERAND => push(&mut self.interaction_operands),
            INTERACTION_USE => push(&mut self.interaction_uses),
            LIFELINE => push(&mut self.lifelines),
            MESSAGE => push(&mut self.messages),
            PART_DECOMPOSITION => push(&mut self.part_decompositions),
            STATE_INVARIANT => push(&mut self.state_invariants),
            INFORMATION_FLOW => push(&mut self.information_flows),
            INFORMATION_ITEM => push(&mut self.information_items),
            ARTIFACT => push(&mut self.artifacts),
            COMMUNICATION_PATH => push(&mut self.communication_paths),
            DEPLOYMENT => push(&mut self.deployments),
            DEPLOYMENT_SPECIFICATION => push(&mut self.deployment_specifications),
            NODE => push(&mut self.nodes),
            DEVICE => push(&mut self.devices),
            EXECUTION_ENVIRONMENT => push(&mut self.execution_environments),
            MANIFESTATION => push(&mut self.manifestations),
            COMMENT => push(&mut self.comments),
            ELEMENT_IMPORT => push(&mut self.element_imports),
            PACKAGE_IMPORT => push(&mut self.package_imports),
            TEMPLATE_BINDING => push(&mut self.template_bindings),
            TEMPLATE_PARAMETER_SUBSTITUTION => push(&mut self.template_parameter_substitutions),
            TEMPLATE_SIGNATURE => push(&mut self.template_signatures),
            USAGE => push(&mut self.usages),
            ANY_RECEIVE_EVENT => push(&mut self.any_receive_events),
            CALL_EVENT => push(&mut self.call_events),
            CHANGE_EVENT => push(&mut self.change_events),
            OPAQUE_BEHAVIOR => push(&mut self.opaque_behaviors),
            FUNCTION_BEHAVIOR => push(&mut self.function_behaviors),
            SIGNAL_EVENT => push(&mut self.signal_events),
            TIME_EVENT => push(&mut self.time_events),
            TRIGGER => push(&mut self.triggers),
            SUBSTITUTION => push(&mut self.substitutions),
            CLASSIFIER_TEMPLATE_PARAMETER => push(&mut self.classifier_template_parameters),
            GENERALIZATION => push(&mut self.generalizations),
            GENERALIZATION_SET => push(&mut self.generalization_sets),
            INSTANCE_VALUE => push(&mut self.instance_values),
            OPERATION => push(&mut self.operations),
            OPERATION_TEMPLATE_PARAMETER => push(&mut self.operation_template_parameters),
            PARAMETER => push(&mut self.parameters),
            PARAMETER_SET => push(&mut self.parameter_sets),
            REDEFINABLE_TEMPLATE_SIGNATURE => push(&mut self.redefinable_template_signatures),
            SLOT => push(&mut self.slots),
            VALUE_SPECIFICATION_ACTION => push(&mut self.value_specification_actions),
            ACCEPT_EVENT_ACTION => push(&mut self.accept_event_actions),
            ACCEPT_CALL_ACTION => push(&mut self.accept_call_actions),
            INPUT_PIN => push(&mut self.input_pins),
            ACTION_INPUT_PIN => push(&mut self.action_input_pins),
            ADD_STRUCTURAL_FEATURE_VALUE_ACTION => push(&mut self.add_structural_feature_value_actions),
            ADD_VARIABLE_VALUE_ACTION => push(&mut self.add_variable_value_actions),
            BROADCAST_SIGNAL_ACTION => push(&mut self.broadcast_signal_actions),
            CALL_BEHAVIOR_ACTION => push(&mut self.call_behavior_actions),
            CALL_OPERATION_ACTION => push(&mut self.call_operation_actions),
            CLAUSE => push(&mut self.clauses),
            CLEAR_ASSOCIATION_ACTION => push(&mut self.clear_association_actions),
            CLEAR_STRUCTURAL_FEATURE_ACTION => push(&mut self.clear_structural_feature_actions),
            CLEAR_VARIABLE_ACTION => push(&mut self.clear_variable_actions),
            STRUCTURED_ACTIVITY_NODE => push(&mut self.structured_activity_nodes),
            CONDITIONAL_NODE => push(&mut self.conditional_nodes),
            CREATE_LINK_ACTION => push(&mut self.create_link_actions),
            CREATE_LINK_OBJECT_ACTION => push(&mut self.create_link_object_actions),
            CREATE_OBJECT_ACTION => push(&mut self.create_object_actions),
            DESTROY_LINK_ACTION => push(&mut self.destroy_link_actions),
            DESTROY_OBJECT_ACTION => push(&mut self.destroy_object_actions),
            EXPANSION_NODE => push(&mut self.expansion_nodes),
            EXPANSION_REGION => push(&mut self.expansion_regions),
            LINK_END_DATA => push(&mut self.link_end_datas),
            LINK_END_CREATION_DATA => push(&mut self.link_end_creation_datas),
            LINK_END_DESTRUCTION_DATA => push(&mut self.link_end_destruction_datas),
            LOOP_NODE => push(&mut self.loop_nodes),
            OPAQUE_ACTION => push(&mut self.opaque_actions),
            OUTPUT_PIN => push(&mut self.output_pins),
            QUALIFIER_VALUE => push(&mut self.qualifier_values),
            RAISE_EXCEPTION_ACTION => push(&mut self.raise_exception_actions),
            READ_EXTENT_ACTION => push(&mut self.read_extent_actions),
            READ_IS_CLASSIFIED_OBJECT_ACTION => push(&mut self.read_is_classified_object_actions),
            READ_LINK_ACTION => push(&mut self.read_link_actions),
            READ_LINK_OBJECT_END_ACTION => push(&mut self.read_link_object_end_actions),
            READ_LINK_OBJECT_END_QUALIFIER_ACTION => push(&mut self.read_link_object_end_qualifier_actions),
            READ_SELF_ACTION => push(&mut self.read_self_actions),
            READ_STRUCTURAL_FEATURE_ACTION => push(&mut self.read_structural_feature_actions),
            READ_VARIABLE_ACTION => push(&mut self.read_variable_actions),
            RECLASSIFY_OBJECT_ACTION => push(&mut self.reclassify_object_actions),
            REDUCE_ACTION => push(&mut self.reduce_actions),
            REMOVE_STRUCTURAL_FEATURE_VALUE_ACTION => push(&mut self.remove_structural_feature_value_actions),
            REMOVE_VARIABLE_VALUE_ACTION => push(&mut self.remove_variable_value_actions),
            REPLY_ACTION => push(&mut self.reply_actions),
            SEND_OBJECT_ACTION => push(&mut self.send_object_actions),
            SEND_SIGNAL_ACTION => push(&mut self.send_signal_actions),
            SEQUENCE_NODE => push(&mut self.sequence_nodes),
            START_CLASSIFIER_BEHAVIOR_ACTION => push(&mut self.start_classifier_behavior_actions),
            START_OBJECT_BEHAVIOR_ACTION => push(&mut self.start_object_behavior_actions),
            TEST_IDENTITY_ACTION => push(&mut self.test_identity_actions),
            UNMARSHALL_ACTION => push(&mut self.unmarshall_actions),
            VALUE_PIN => push(&mut self.value_pins),
            _ => None,
        }
    }
    fn object(&self, class: ClassId, slot: u32) -> Option<&dyn Reflect> {
        match class {
            CLASS => at(&self.classes, slot),
            ACTIVITY => at(&self.activities, slot),
            ACTIVITY_FINAL_NODE => at(&self.activity_final_nodes, slot),
            ACTIVITY_PARAMETER_NODE => at(&self.activity_parameter_nodes, slot),
            ACTIVITY_PARTITION => at(&self.activity_partitions, slot),
            CENTRAL_BUFFER_NODE => at(&self.central_buffer_nodes, slot),
            CONTROL_FLOW => at(&self.control_flows, slot),
            DATA_STORE_NODE => at(&self.data_store_nodes, slot),
            DECISION_NODE => at(&self.decision_nodes, slot),
            EXCEPTION_HANDLER => at(&self.exception_handlers, slot),
            FLOW_FINAL_NODE => at(&self.flow_final_nodes, slot),
            FORK_NODE => at(&self.fork_nodes, slot),
            INITIAL_NODE => at(&self.initial_nodes, slot),
            INTERRUPTIBLE_ACTIVITY_REGION => at(&self.interruptible_activity_regions, slot),
            JOIN_NODE => at(&self.join_nodes, slot),
            MERGE_NODE => at(&self.merge_nodes, slot),
            OBJECT_FLOW => at(&self.object_flows, slot),
            VARIABLE => at(&self.variables, slot),
            DURATION => at(&self.durations, slot),
            CONSTRAINT => at(&self.constraints, slot),
            INTERVAL_CONSTRAINT => at(&self.interval_constraints, slot),
            DURATION_CONSTRAINT => at(&self.duration_constraints, slot),
            INTERVAL => at(&self.intervals, slot),
            DURATION_INTERVAL => at(&self.duration_intervals, slot),
            DURATION_OBSERVATION => at(&self.duration_observations, slot),
            EXPRESSION => at(&self.expressions, slot),
            LITERAL_BOOLEAN => at(&self.literal_booleans, slot),
            LITERAL_INTEGER => at(&self.literal_integers, slot),
            LITERAL_NULL => at(&self.literal_nulls, slot),
            LITERAL_REAL => at(&self.literal_reals, slot),
            LITERAL_STRING => at(&self.literal_strings, slot),
            LITERAL_UNLIMITED_NATURAL => at(&self.literal_unlimited_naturals, slot),
            OPAQUE_EXPRESSION => at(&self.opaque_expressions, slot),
            STRING_EXPRESSION => at(&self.string_expressions, slot),
            TIME_CONSTRAINT => at(&self.time_constraints, slot),
            TIME_EXPRESSION => at(&self.time_expressions, slot),
            TIME_INTERVAL => at(&self.time_intervals, slot),
            TIME_OBSERVATION => at(&self.time_observations, slot),
            ACTOR => at(&self.actors, slot),
            EXTEND => at(&self.extends, slot),
            EXTENSION_POINT => at(&self.extension_points, slot),
            INCLUDE => at(&self.includes, slot),
            USE_CASE => at(&self.use_cases, slot),
            ASSOCIATION => at(&self.associations, slot),
            ASSOCIATION_CLASS => at(&self.association_classes, slot),
            COLLABORATION => at(&self.collaborations, slot),
            COLLABORATION_USE => at(&self.collaboration_uses, slot),
            COMPONENT => at(&self.components, slot),
            DEPENDENCY => at(&self.dependencies, slot),
            ABSTRACTION => at(&self.abstractions, slot),
            REALIZATION => at(&self.realizations, slot),
            COMPONENT_REALIZATION => at(&self.component_realizations, slot),
            TEMPLATE_PARAMETER => at(&self.template_parameters, slot),
            CONNECTABLE_ELEMENT_TEMPLATE_PARAMETER => at(&self.connectable_element_template_parameters, slot),
            CONNECTOR => at(&self.connectors, slot),
            CONNECTOR_END => at(&self.connector_ends, slot),
            PROPERTY => at(&self.properties, slot),
            PORT => at(&self.ports, slot),
            CONNECTION_POINT_REFERENCE => at(&self.connection_point_references, slot),
            STATE => at(&self.states, slot),
            FINAL_STATE => at(&self.final_states, slot),
            PROTOCOL_CONFORMANCE => at(&self.protocol_conformances, slot),
            STATE_MACHINE => at(&self.state_machines, slot),
            PROTOCOL_STATE_MACHINE => at(&self.protocol_state_machines, slot),
            TRANSITION => at(&self.transitions, slot),
            PROTOCOL_TRANSITION => at(&self.protocol_transitions, slot),
            PSEUDOSTATE => at(&self.pseudostates, slot),
            REGION => at(&self.regions, slot),
            DATA_TYPE => at(&self.data_types, slot),
            ENUMERATION => at(&self.enumerations, slot),
            INSTANCE_SPECIFICATION => at(&self.instance_specifications, slot),
            ENUMERATION_LITERAL => at(&self.enumeration_literals, slot),
            INTERFACE => at(&self.interfaces, slot),
            INTERFACE_REALIZATION => at(&self.interface_realizations, slot),
            PRIMITIVE_TYPE => at(&self.primitive_types, slot),
            RECEPTION => at(&self.receptions, slot),
            SIGNAL => at(&self.signals, slot),
            EXTENSION => at(&self.extensions, slot),
            EXTENSION_END => at(&self.extension_ends, slot),
            IMAGE => at(&self.images, slot),
            PACKAGE => at(&self.packages, slot),
            MODEL => at(&self.models, slot),
            PACKAGE_MERGE => at(&self.package_merges, slot),
            PROFILE => at(&self.profiles, slot),
            PROFILE_APPLICATION => at(&self.profile_applications, slot),
            STEREOTYPE => at(&self.stereotypes, slot),
            ACTION_EXECUTION_SPECIFICATION => at(&self.action_execution_specifications, slot),
            BEHAVIOR_EXECUTION_SPECIFICATION => at(&self.behavior_execution_specifications, slot),
            COMBINED_FRAGMENT => at(&self.combined_fragments, slot),
            CONSIDER_IGNORE_FRAGMENT => at(&self.consider_ignore_fragments, slot),
            CONTINUATION => at(&self.continuations, slot),
            OCCURRENCE_SPECIFICATION => at(&self.occurrence_specifications, slot),
            MESSAGE_OCCURRENCE_SPECIFICATION => at(&self.message_occurrence_specifications, slot),
            DESTRUCTION_OCCURRENCE_SPECIFICATION => at(&self.destruction_occurrence_specifications, slot),
            EXECUTION_OCCURRENCE_SPECIFICATION => at(&self.execution_occurrence_specifications, slot),
            GATE => at(&self.gates, slot),
            GENERAL_ORDERING => at(&self.general_orderings, slot),
            INTERACTION => at(&self.interactions, slot),
            INTERACTION_CONSTRAINT => at(&self.interaction_constraints, slot),
            INTERACTION_OPERAND => at(&self.interaction_operands, slot),
            INTERACTION_USE => at(&self.interaction_uses, slot),
            LIFELINE => at(&self.lifelines, slot),
            MESSAGE => at(&self.messages, slot),
            PART_DECOMPOSITION => at(&self.part_decompositions, slot),
            STATE_INVARIANT => at(&self.state_invariants, slot),
            INFORMATION_FLOW => at(&self.information_flows, slot),
            INFORMATION_ITEM => at(&self.information_items, slot),
            ARTIFACT => at(&self.artifacts, slot),
            COMMUNICATION_PATH => at(&self.communication_paths, slot),
            DEPLOYMENT => at(&self.deployments, slot),
            DEPLOYMENT_SPECIFICATION => at(&self.deployment_specifications, slot),
            NODE => at(&self.nodes, slot),
            DEVICE => at(&self.devices, slot),
            EXECUTION_ENVIRONMENT => at(&self.execution_environments, slot),
            MANIFESTATION => at(&self.manifestations, slot),
            COMMENT => at(&self.comments, slot),
            ELEMENT_IMPORT => at(&self.element_imports, slot),
            PACKAGE_IMPORT => at(&self.package_imports, slot),
            TEMPLATE_BINDING => at(&self.template_bindings, slot),
            TEMPLATE_PARAMETER_SUBSTITUTION => at(&self.template_parameter_substitutions, slot),
            TEMPLATE_SIGNATURE => at(&self.template_signatures, slot),
            USAGE => at(&self.usages, slot),
            ANY_RECEIVE_EVENT => at(&self.any_receive_events, slot),
            CALL_EVENT => at(&self.call_events, slot),
            CHANGE_EVENT => at(&self.change_events, slot),
            OPAQUE_BEHAVIOR => at(&self.opaque_behaviors, slot),
            FUNCTION_BEHAVIOR => at(&self.function_behaviors, slot),
            SIGNAL_EVENT => at(&self.signal_events, slot),
            TIME_EVENT => at(&self.time_events, slot),
            TRIGGER => at(&self.triggers, slot),
            SUBSTITUTION => at(&self.substitutions, slot),
            CLASSIFIER_TEMPLATE_PARAMETER => at(&self.classifier_template_parameters, slot),
            GENERALIZATION => at(&self.generalizations, slot),
            GENERALIZATION_SET => at(&self.generalization_sets, slot),
            INSTANCE_VALUE => at(&self.instance_values, slot),
            OPERATION => at(&self.operations, slot),
            OPERATION_TEMPLATE_PARAMETER => at(&self.operation_template_parameters, slot),
            PARAMETER => at(&self.parameters, slot),
            PARAMETER_SET => at(&self.parameter_sets, slot),
            REDEFINABLE_TEMPLATE_SIGNATURE => at(&self.redefinable_template_signatures, slot),
            SLOT => at(&self.slots, slot),
            VALUE_SPECIFICATION_ACTION => at(&self.value_specification_actions, slot),
            ACCEPT_EVENT_ACTION => at(&self.accept_event_actions, slot),
            ACCEPT_CALL_ACTION => at(&self.accept_call_actions, slot),
            INPUT_PIN => at(&self.input_pins, slot),
            ACTION_INPUT_PIN => at(&self.action_input_pins, slot),
            ADD_STRUCTURAL_FEATURE_VALUE_ACTION => at(&self.add_structural_feature_value_actions, slot),
            ADD_VARIABLE_VALUE_ACTION => at(&self.add_variable_value_actions, slot),
            BROADCAST_SIGNAL_ACTION => at(&self.broadcast_signal_actions, slot),
            CALL_BEHAVIOR_ACTION => at(&self.call_behavior_actions, slot),
            CALL_OPERATION_ACTION => at(&self.call_operation_actions, slot),
            CLAUSE => at(&self.clauses, slot),
            CLEAR_ASSOCIATION_ACTION => at(&self.clear_association_actions, slot),
            CLEAR_STRUCTURAL_FEATURE_ACTION => at(&self.clear_structural_feature_actions, slot),
            CLEAR_VARIABLE_ACTION => at(&self.clear_variable_actions, slot),
            STRUCTURED_ACTIVITY_NODE => at(&self.structured_activity_nodes, slot),
            CONDITIONAL_NODE => at(&self.conditional_nodes, slot),
            CREATE_LINK_ACTION => at(&self.create_link_actions, slot),
            CREATE_LINK_OBJECT_ACTION => at(&self.create_link_object_actions, slot),
            CREATE_OBJECT_ACTION => at(&self.create_object_actions, slot),
            DESTROY_LINK_ACTION => at(&self.destroy_link_actions, slot),
            DESTROY_OBJECT_ACTION => at(&self.destroy_object_actions, slot),
            EXPANSION_NODE => at(&self.expansion_nodes, slot),
            EXPANSION_REGION => at(&self.expansion_regions, slot),
            LINK_END_DATA => at(&self.link_end_datas, slot),
            LINK_END_CREATION_DATA => at(&self.link_end_creation_datas, slot),
            LINK_END_DESTRUCTION_DATA => at(&self.link_end_destruction_datas, slot),
            LOOP_NODE => at(&self.loop_nodes, slot),
            OPAQUE_ACTION => at(&self.opaque_actions, slot),
            OUTPUT_PIN => at(&self.output_pins, slot),
            QUALIFIER_VALUE => at(&self.qualifier_values, slot),
            RAISE_EXCEPTION_ACTION => at(&self.raise_exception_actions, slot),
            READ_EXTENT_ACTION => at(&self.read_extent_actions, slot),
            READ_IS_CLASSIFIED_OBJECT_ACTION => at(&self.read_is_classified_object_actions, slot),
            READ_LINK_ACTION => at(&self.read_link_actions, slot),
            READ_LINK_OBJECT_END_ACTION => at(&self.read_link_object_end_actions, slot),
            READ_LINK_OBJECT_END_QUALIFIER_ACTION => at(&self.read_link_object_end_qualifier_actions, slot),
            READ_SELF_ACTION => at(&self.read_self_actions, slot),
            READ_STRUCTURAL_FEATURE_ACTION => at(&self.read_structural_feature_actions, slot),
            READ_VARIABLE_ACTION => at(&self.read_variable_actions, slot),
            RECLASSIFY_OBJECT_ACTION => at(&self.reclassify_object_actions, slot),
            REDUCE_ACTION => at(&self.reduce_actions, slot),
            REMOVE_STRUCTURAL_FEATURE_VALUE_ACTION => at(&self.remove_structural_feature_value_actions, slot),
            REMOVE_VARIABLE_VALUE_ACTION => at(&self.remove_variable_value_actions, slot),
            REPLY_ACTION => at(&self.reply_actions, slot),
            SEND_OBJECT_ACTION => at(&self.send_object_actions, slot),
            SEND_SIGNAL_ACTION => at(&self.send_signal_actions, slot),
            SEQUENCE_NODE => at(&self.sequence_nodes, slot),
            START_CLASSIFIER_BEHAVIOR_ACTION => at(&self.start_classifier_behavior_actions, slot),
            START_OBJECT_BEHAVIOR_ACTION => at(&self.start_object_behavior_actions, slot),
            TEST_IDENTITY_ACTION => at(&self.test_identity_actions, slot),
            UNMARSHALL_ACTION => at(&self.unmarshall_actions, slot),
            VALUE_PIN => at(&self.value_pins, slot),
            _ => None,
        }
    }
    fn object_mut(&mut self, class: ClassId, slot: u32) -> Option<&mut dyn Reflect> {
        match class {
            CLASS => at_mut(&mut self.classes, slot),
            ACTIVITY => at_mut(&mut self.activities, slot),
            ACTIVITY_FINAL_NODE => at_mut(&mut self.activity_final_nodes, slot),
            ACTIVITY_PARAMETER_NODE => at_mut(&mut self.activity_parameter_nodes, slot),
            ACTIVITY_PARTITION => at_mut(&mut self.activity_partitions, slot),
            CENTRAL_BUFFER_NODE => at_mut(&mut self.central_buffer_nodes, slot),
            CONTROL_FLOW => at_mut(&mut self.control_flows, slot),
            DATA_STORE_NODE => at_mut(&mut self.data_store_nodes, slot),
            DECISION_NODE => at_mut(&mut self.decision_nodes, slot),
            EXCEPTION_HANDLER => at_mut(&mut self.exception_handlers, slot),
            FLOW_FINAL_NODE => at_mut(&mut self.flow_final_nodes, slot),
            FORK_NODE => at_mut(&mut self.fork_nodes, slot),
            INITIAL_NODE => at_mut(&mut self.initial_nodes, slot),
            INTERRUPTIBLE_ACTIVITY_REGION => at_mut(&mut self.interruptible_activity_regions, slot),
            JOIN_NODE => at_mut(&mut self.join_nodes, slot),
            MERGE_NODE => at_mut(&mut self.merge_nodes, slot),
            OBJECT_FLOW => at_mut(&mut self.object_flows, slot),
            VARIABLE => at_mut(&mut self.variables, slot),
            DURATION => at_mut(&mut self.durations, slot),
            CONSTRAINT => at_mut(&mut self.constraints, slot),
            INTERVAL_CONSTRAINT => at_mut(&mut self.interval_constraints, slot),
            DURATION_CONSTRAINT => at_mut(&mut self.duration_constraints, slot),
            INTERVAL => at_mut(&mut self.intervals, slot),
            DURATION_INTERVAL => at_mut(&mut self.duration_intervals, slot),
            DURATION_OBSERVATION => at_mut(&mut self.duration_observations, slot),
            EXPRESSION => at_mut(&mut self.expressions, slot),
            LITERAL_BOOLEAN => at_mut(&mut self.literal_booleans, slot),
            LITERAL_INTEGER => at_mut(&mut self.literal_integers, slot),
            LITERAL_NULL => at_mut(&mut self.literal_nulls, slot),
            LITERAL_REAL => at_mut(&mut self.literal_reals, slot),
            LITERAL_STRING => at_mut(&mut self.literal_strings, slot),
            LITERAL_UNLIMITED_NATURAL => at_mut(&mut self.literal_unlimited_naturals, slot),
            OPAQUE_EXPRESSION => at_mut(&mut self.opaque_expressions, slot),
            STRING_EXPRESSION => at_mut(&mut self.string_expressions, slot),
            TIME_CONSTRAINT => at_mut(&mut self.time_constraints, slot),
            TIME_EXPRESSION => at_mut(&mut self.time_expressions, slot),
            TIME_INTERVAL => at_mut(&mut self.time_intervals, slot),
            TIME_OBSERVATION => at_mut(&mut self.time_observations, slot),
            ACTOR => at_mut(&mut self.actors, slot),
            EXTEND => at_mut(&mut self.extends, slot),
            EXTENSION_POINT => at_mut(&mut self.extension_points, slot),
            INCLUDE => at_mut(&mut self.includes, slot),
            USE_CASE => at_mut(&mut self.use_cases, slot),
            ASSOCIATION => at_mut(&mut self.associations, slot),
            ASSOCIATION_CLASS => at_mut(&mut self.association_classes, slot),
            COLLABORATION => at_mut(&mut self.collaborations, slot),
            COLLABORATION_USE => at_mut(&mut self.collaboration_uses, slot),
            COMPONENT => at_mut(&mut self.components, slot),
            DEPENDENCY => at_mut(&mut self.dependencies, slot),
            ABSTRACTION => at_mut(&mut self.abstractions, slot),
            REALIZATION => at_mut(&mut self.realizations, slot),
            COMPONENT_REALIZATION => at_mut(&mut self.component_realizations, slot),
            TEMPLATE_PARAMETER => at_mut(&mut self.template_parameters, slot),
            CONNECTABLE_ELEMENT_TEMPLATE_PARAMETER => at_mut(&mut self.connectable_element_template_parameters, slot),
            CONNECTOR => at_mut(&mut self.connectors, slot),
            CONNECTOR_END => at_mut(&mut self.connector_ends, slot),
            PROPERTY => at_mut(&mut self.properties, slot),
            PORT => at_mut(&mut self.ports, slot),
            CONNECTION_POINT_REFERENCE => at_mut(&mut self.connection_point_references, slot),
            STATE => at_mut(&mut self.states, slot),
            FINAL_STATE => at_mut(&mut self.final_states, slot),
            PROTOCOL_CONFORMANCE => at_mut(&mut self.protocol_conformances, slot),
            STATE_MACHINE => at_mut(&mut self.state_machines, slot),
            PROTOCOL_STATE_MACHINE => at_mut(&mut self.protocol_state_machines, slot),
            TRANSITION => at_mut(&mut self.transitions, slot),
            PROTOCOL_TRANSITION => at_mut(&mut self.protocol_transitions, slot),
            PSEUDOSTATE => at_mut(&mut self.pseudostates, slot),
            REGION => at_mut(&mut self.regions, slot),
            DATA_TYPE => at_mut(&mut self.data_types, slot),
            ENUMERATION => at_mut(&mut self.enumerations, slot),
            INSTANCE_SPECIFICATION => at_mut(&mut self.instance_specifications, slot),
            ENUMERATION_LITERAL => at_mut(&mut self.enumeration_literals, slot),
            INTERFACE => at_mut(&mut self.interfaces, slot),
            INTERFACE_REALIZATION => at_mut(&mut self.interface_realizations, slot),
            PRIMITIVE_TYPE => at_mut(&mut self.primitive_types, slot),
            RECEPTION => at_mut(&mut self.receptions, slot),
            SIGNAL => at_mut(&mut self.signals, slot),
            EXTENSION => at_mut(&mut self.extensions, slot),
            EXTENSION_END => at_mut(&mut self.extension_ends, slot),
            IMAGE => at_mut(&mut self.images, slot),
            PACKAGE => at_mut(&mut self.packages, slot),
            MODEL => at_mut(&mut self.models, slot),
            PACKAGE_MERGE => at_mut(&mut self.package_merges, slot),
            PROFILE => at_mut(&mut self.profiles, slot),
            PROFILE_APPLICATION => at_mut(&mut self.profile_applications, slot),
            STEREOTYPE => at_mut(&mut self.stereotypes, slot),
            ACTION_EXECUTION_SPECIFICATION => at_mut(&mut self.action_execution_specifications, slot),
            BEHAVIOR_EXECUTION_SPECIFICATION => at_mut(&mut self.behavior_execution_specifications, slot),
            COMBINED_FRAGMENT => at_mut(&mut self.combined_fragments, slot),
            CONSIDER_IGNORE_FRAGMENT => at_mut(&mut self.consider_ignore_fragments, slot),
            CONTINUATION => at_mut(&mut self.continuations, slot),
            OCCURRENCE_SPECIFICATION => at_mut(&mut self.occurrence_specifications, slot),
            MESSAGE_OCCURRENCE_SPECIFICATION => at_mut(&mut self.message_occurrence_specifications, slot),
            DESTRUCTION_OCCURRENCE_SPECIFICATION => at_mut(&mut self.destruction_occurrence_specifications, slot),
            EXECUTION_OCCURRENCE_SPECIFICATION => at_mut(&mut self.execution_occurrence_specifications, slot),
            GATE => at_mut(&mut self.gates, slot),
            GENERAL_ORDERING => at_mut(&mut self.general_orderings, slot),
            INTERACTION => at_mut(&mut self.interactions, slot),
            INTERACTION_CONSTRAINT => at_mut(&mut self.interaction_constraints, slot),
            INTERACTION_OPERAND => at_mut(&mut self.interaction_operands, slot),
            INTERACTION_USE => at_mut(&mut self.interaction_uses, slot),
            LIFELINE => at_mut(&mut self.lifelines, slot),
            MESSAGE => at_mut(&mut self.messages, slot),
            PART_DECOMPOSITION => at_mut(&mut self.part_decompositions, slot),
            STATE_INVARIANT => at_mut(&mut self.state_invariants, slot),
            INFORMATION_FLOW => at_mut(&mut self.information_flows, slot),
            INFORMATION_ITEM => at_mut(&mut self.information_items, slot),
            ARTIFACT => at_mut(&mut self.artifacts, slot),
            COMMUNICATION_PATH => at_mut(&mut self.communication_paths, slot),
            DEPLOYMENT => at_mut(&mut self.deployments, slot),
            DEPLOYMENT_SPECIFICATION => at_mut(&mut self.deployment_specifications, slot),
            NODE => at_mut(&mut self.nodes, slot),
            DEVICE => at_mut(&mut self.devices, slot),
            EXECUTION_ENVIRONMENT => at_mut(&mut self.execution_environments, slot),
            MANIFESTATION => at_mut(&mut self.manifestations, slot),
            COMMENT => at_mut(&mut self.comments, slot),
            ELEMENT_IMPORT => at_mut(&mut self.element_imports, slot),
            PACKAGE_IMPORT => at_mut(&mut self.package_imports, slot),
            TEMPLATE_BINDING => at_mut(&mut self.template_bindings, slot),
            TEMPLATE_PARAMETER_SUBSTITUTION => at_mut(&mut self.template_parameter_substitutions, slot),
            TEMPLATE_SIGNATURE => at_mut(&mut self.template_signatures, slot),
            USAGE => at_mut(&mut self.usages, slot),
            ANY_RECEIVE_EVENT => at_mut(&mut self.any_receive_events, slot),
            CALL_EVENT => at_mut(&mut self.call_events, slot),
            CHANGE_EVENT => at_mut(&mut self.change_events, slot),
            OPAQUE_BEHAVIOR => at_mut(&mut self.opaque_behaviors, slot),
            FUNCTION_BEHAVIOR => at_mut(&mut self.function_behaviors, slot),
            SIGNAL_EVENT => at_mut(&mut self.signal_events, slot),
            TIME_EVENT => at_mut(&mut self.time_events, slot),
            TRIGGER => at_mut(&mut self.triggers, slot),
            SUBSTITUTION => at_mut(&mut self.substitutions, slot),
            CLASSIFIER_TEMPLATE_PARAMETER => at_mut(&mut self.classifier_template_parameters, slot),
            GENERALIZATION => at_mut(&mut self.generalizations, slot),
            GENERALIZATION_SET => at_mut(&mut self.generalization_sets, slot),
            INSTANCE_VALUE => at_mut(&mut self.instance_values, slot),
            OPERATION => at_mut(&mut self.operations, slot),
            OPERATION_TEMPLATE_PARAMETER => at_mut(&mut self.operation_template_parameters, slot),
            PARAMETER => at_mut(&mut self.parameters, slot),
            PARAMETER_SET => at_mut(&mut self.parameter_sets, slot),
            REDEFINABLE_TEMPLATE_SIGNATURE => at_mut(&mut self.redefinable_template_signatures, slot),
            SLOT => at_mut(&mut self.slots, slot),
            VALUE_SPECIFICATION_ACTION => at_mut(&mut self.value_specification_actions, slot),
            ACCEPT_EVENT_ACTION => at_mut(&mut self.accept_event_actions, slot),
            ACCEPT_CALL_ACTION => at_mut(&mut self.accept_call_actions, slot),
            INPUT_PIN => at_mut(&mut self.input_pins, slot),
            ACTION_INPUT_PIN => at_mut(&mut self.action_input_pins, slot),
            ADD_STRUCTURAL_FEATURE_VALUE_ACTION => at_mut(&mut self.add_structural_feature_value_actions, slot),
            ADD_VARIABLE_VALUE_ACTION => at_mut(&mut self.add_variable_value_actions, slot),
            BROADCAST_SIGNAL_ACTION => at_mut(&mut self.broadcast_signal_actions, slot),
            CALL_BEHAVIOR_ACTION => at_mut(&mut self.call_behavior_actions, slot),
            CALL_OPERATION_ACTION => at_mut(&mut self.call_operation_actions, slot),
            CLAUSE => at_mut(&mut self.clauses, slot),
            CLEAR_ASSOCIATION_ACTION => at_mut(&mut self.clear_association_actions, slot),
            CLEAR_STRUCTURAL_FEATURE_ACTION => at_mut(&mut self.clear_structural_feature_actions, slot),
            CLEAR_VARIABLE_ACTION => at_mut(&mut self.clear_variable_actions, slot),
            STRUCTURED_ACTIVITY_NODE => at_mut(&mut self.structured_activity_nodes, slot),
            CONDITIONAL_NODE => at_mut(&mut self.conditional_nodes, slot),
            CREATE_LINK_ACTION => at_mut(&mut self.create_link_actions, slot),
            CREATE_LINK_OBJECT_ACTION => at_mut(&mut self.create_link_object_actions, slot),
            CREATE_OBJECT_ACTION => at_mut(&mut self.create_object_actions, slot),
            DESTROY_LINK_ACTION => at_mut(&mut self.destroy_link_actions, slot),
            DESTROY_OBJECT_ACTION => at_mut(&mut self.destroy_object_actions, slot),
            EXPANSION_NODE => at_mut(&mut self.expansion_nodes, slot),
            EXPANSION_REGION => at_mut(&mut self.expansion_regions, slot),
            LINK_END_DATA => at_mut(&mut self.link_end_datas, slot),
            LINK_END_CREATION_DATA => at_mut(&mut self.link_end_creation_datas, slot),
            LINK_END_DESTRUCTION_DATA => at_mut(&mut self.link_end_destruction_datas, slot),
            LOOP_NODE => at_mut(&mut self.loop_nodes, slot),
            OPAQUE_ACTION => at_mut(&mut self.opaque_actions, slot),
            OUTPUT_PIN => at_mut(&mut self.output_pins, slot),
            QUALIFIER_VALUE => at_mut(&mut self.qualifier_values, slot),
            RAISE_EXCEPTION_ACTION => at_mut(&mut self.raise_exception_actions, slot),
            READ_EXTENT_ACTION => at_mut(&mut self.read_extent_actions, slot),
            READ_IS_CLASSIFIED_OBJECT_ACTION => at_mut(&mut self.read_is_classified_object_actions, slot),
            READ_LINK_ACTION => at_mut(&mut self.read_link_actions, slot),
            READ_LINK_OBJECT_END_ACTION => at_mut(&mut self.read_link_object_end_actions, slot),
            READ_LINK_OBJECT_END_QUALIFIER_ACTION => at_mut(&mut self.read_link_object_end_qualifier_actions, slot),
            READ_SELF_ACTION => at_mut(&mut self.read_self_actions, slot),
            READ_STRUCTURAL_FEATURE_ACTION => at_mut(&mut self.read_structural_feature_actions, slot),
            READ_VARIABLE_ACTION => at_mut(&mut self.read_variable_actions, slot),
            RECLASSIFY_OBJECT_ACTION => at_mut(&mut self.reclassify_object_actions, slot),
            REDUCE_ACTION => at_mut(&mut self.reduce_actions, slot),
            REMOVE_STRUCTURAL_FEATURE_VALUE_ACTION => at_mut(&mut self.remove_structural_feature_value_actions, slot),
            REMOVE_VARIABLE_VALUE_ACTION => at_mut(&mut self.remove_variable_value_actions, slot),
            REPLY_ACTION => at_mut(&mut self.reply_actions, slot),
            SEND_OBJECT_ACTION => at_mut(&mut self.send_object_actions, slot),
            SEND_SIGNAL_ACTION => at_mut(&mut self.send_signal_actions, slot),
            SEQUENCE_NODE => at_mut(&mut self.sequence_nodes, slot),
            START_CLASSIFIER_BEHAVIOR_ACTION => at_mut(&mut self.start_classifier_behavior_actions, slot),
            START_OBJECT_BEHAVIOR_ACTION => at_mut(&mut self.start_object_behavior_actions, slot),
            TEST_IDENTITY_ACTION => at_mut(&mut self.test_identity_actions, slot),
            UNMARSHALL_ACTION => at_mut(&mut self.unmarshall_actions, slot),
            VALUE_PIN => at_mut(&mut self.value_pins, slot),
            _ => None,
        }
    }
    fn bytes(&self) -> usize {
        0usize
            .saturating_add(self.classes.capacity().saturating_mul(size_of::<ClassObj>()))
            .saturating_add(self.activities.capacity().saturating_mul(size_of::<ActivityObj>()))
            .saturating_add(self.activity_final_nodes.capacity().saturating_mul(size_of::<ActivityFinalNodeObj>()))
            .saturating_add(self.activity_parameter_nodes.capacity().saturating_mul(size_of::<ActivityParameterNodeObj>()))
            .saturating_add(self.activity_partitions.capacity().saturating_mul(size_of::<ActivityPartitionObj>()))
            .saturating_add(self.central_buffer_nodes.capacity().saturating_mul(size_of::<CentralBufferNodeObj>()))
            .saturating_add(self.control_flows.capacity().saturating_mul(size_of::<ControlFlowObj>()))
            .saturating_add(self.data_store_nodes.capacity().saturating_mul(size_of::<DataStoreNodeObj>()))
            .saturating_add(self.decision_nodes.capacity().saturating_mul(size_of::<DecisionNodeObj>()))
            .saturating_add(self.exception_handlers.capacity().saturating_mul(size_of::<ExceptionHandlerObj>()))
            .saturating_add(self.flow_final_nodes.capacity().saturating_mul(size_of::<FlowFinalNodeObj>()))
            .saturating_add(self.fork_nodes.capacity().saturating_mul(size_of::<ForkNodeObj>()))
            .saturating_add(self.initial_nodes.capacity().saturating_mul(size_of::<InitialNodeObj>()))
            .saturating_add(self.interruptible_activity_regions.capacity().saturating_mul(size_of::<InterruptibleActivityRegionObj>()))
            .saturating_add(self.join_nodes.capacity().saturating_mul(size_of::<JoinNodeObj>()))
            .saturating_add(self.merge_nodes.capacity().saturating_mul(size_of::<MergeNodeObj>()))
            .saturating_add(self.object_flows.capacity().saturating_mul(size_of::<ObjectFlowObj>()))
            .saturating_add(self.variables.capacity().saturating_mul(size_of::<VariableObj>()))
            .saturating_add(self.durations.capacity().saturating_mul(size_of::<DurationObj>()))
            .saturating_add(self.constraints.capacity().saturating_mul(size_of::<ConstraintObj>()))
            .saturating_add(self.interval_constraints.capacity().saturating_mul(size_of::<IntervalConstraintObj>()))
            .saturating_add(self.duration_constraints.capacity().saturating_mul(size_of::<DurationConstraintObj>()))
            .saturating_add(self.intervals.capacity().saturating_mul(size_of::<IntervalObj>()))
            .saturating_add(self.duration_intervals.capacity().saturating_mul(size_of::<DurationIntervalObj>()))
            .saturating_add(self.duration_observations.capacity().saturating_mul(size_of::<DurationObservationObj>()))
            .saturating_add(self.expressions.capacity().saturating_mul(size_of::<ExpressionObj>()))
            .saturating_add(self.literal_booleans.capacity().saturating_mul(size_of::<LiteralBooleanObj>()))
            .saturating_add(self.literal_integers.capacity().saturating_mul(size_of::<LiteralIntegerObj>()))
            .saturating_add(self.literal_nulls.capacity().saturating_mul(size_of::<LiteralNullObj>()))
            .saturating_add(self.literal_reals.capacity().saturating_mul(size_of::<LiteralRealObj>()))
            .saturating_add(self.literal_strings.capacity().saturating_mul(size_of::<LiteralStringObj>()))
            .saturating_add(self.literal_unlimited_naturals.capacity().saturating_mul(size_of::<LiteralUnlimitedNaturalObj>()))
            .saturating_add(self.opaque_expressions.capacity().saturating_mul(size_of::<OpaqueExpressionObj>()))
            .saturating_add(self.string_expressions.capacity().saturating_mul(size_of::<StringExpressionObj>()))
            .saturating_add(self.time_constraints.capacity().saturating_mul(size_of::<TimeConstraintObj>()))
            .saturating_add(self.time_expressions.capacity().saturating_mul(size_of::<TimeExpressionObj>()))
            .saturating_add(self.time_intervals.capacity().saturating_mul(size_of::<TimeIntervalObj>()))
            .saturating_add(self.time_observations.capacity().saturating_mul(size_of::<TimeObservationObj>()))
            .saturating_add(self.actors.capacity().saturating_mul(size_of::<ActorObj>()))
            .saturating_add(self.extends.capacity().saturating_mul(size_of::<ExtendObj>()))
            .saturating_add(self.extension_points.capacity().saturating_mul(size_of::<ExtensionPointObj>()))
            .saturating_add(self.includes.capacity().saturating_mul(size_of::<IncludeObj>()))
            .saturating_add(self.use_cases.capacity().saturating_mul(size_of::<UseCaseObj>()))
            .saturating_add(self.associations.capacity().saturating_mul(size_of::<AssociationObj>()))
            .saturating_add(self.association_classes.capacity().saturating_mul(size_of::<AssociationClassObj>()))
            .saturating_add(self.collaborations.capacity().saturating_mul(size_of::<CollaborationObj>()))
            .saturating_add(self.collaboration_uses.capacity().saturating_mul(size_of::<CollaborationUseObj>()))
            .saturating_add(self.components.capacity().saturating_mul(size_of::<ComponentObj>()))
            .saturating_add(self.dependencies.capacity().saturating_mul(size_of::<DependencyObj>()))
            .saturating_add(self.abstractions.capacity().saturating_mul(size_of::<AbstractionObj>()))
            .saturating_add(self.realizations.capacity().saturating_mul(size_of::<RealizationObj>()))
            .saturating_add(self.component_realizations.capacity().saturating_mul(size_of::<ComponentRealizationObj>()))
            .saturating_add(self.template_parameters.capacity().saturating_mul(size_of::<TemplateParameterObj>()))
            .saturating_add(
                self.connectable_element_template_parameters.capacity().saturating_mul(size_of::<ConnectableElementTemplateParameterObj>()),
            )
            .saturating_add(self.connectors.capacity().saturating_mul(size_of::<ConnectorObj>()))
            .saturating_add(self.connector_ends.capacity().saturating_mul(size_of::<ConnectorEndObj>()))
            .saturating_add(self.properties.capacity().saturating_mul(size_of::<PropertyObj>()))
            .saturating_add(self.ports.capacity().saturating_mul(size_of::<PortObj>()))
            .saturating_add(self.connection_point_references.capacity().saturating_mul(size_of::<ConnectionPointReferenceObj>()))
            .saturating_add(self.states.capacity().saturating_mul(size_of::<StateObj>()))
            .saturating_add(self.final_states.capacity().saturating_mul(size_of::<FinalStateObj>()))
            .saturating_add(self.protocol_conformances.capacity().saturating_mul(size_of::<ProtocolConformanceObj>()))
            .saturating_add(self.state_machines.capacity().saturating_mul(size_of::<StateMachineObj>()))
            .saturating_add(self.protocol_state_machines.capacity().saturating_mul(size_of::<ProtocolStateMachineObj>()))
            .saturating_add(self.transitions.capacity().saturating_mul(size_of::<TransitionObj>()))
            .saturating_add(self.protocol_transitions.capacity().saturating_mul(size_of::<ProtocolTransitionObj>()))
            .saturating_add(self.pseudostates.capacity().saturating_mul(size_of::<PseudostateObj>()))
            .saturating_add(self.regions.capacity().saturating_mul(size_of::<RegionObj>()))
            .saturating_add(self.data_types.capacity().saturating_mul(size_of::<DataTypeObj>()))
            .saturating_add(self.enumerations.capacity().saturating_mul(size_of::<EnumerationObj>()))
            .saturating_add(self.instance_specifications.capacity().saturating_mul(size_of::<InstanceSpecificationObj>()))
            .saturating_add(self.enumeration_literals.capacity().saturating_mul(size_of::<EnumerationLiteralObj>()))
            .saturating_add(self.interfaces.capacity().saturating_mul(size_of::<InterfaceObj>()))
            .saturating_add(self.interface_realizations.capacity().saturating_mul(size_of::<InterfaceRealizationObj>()))
            .saturating_add(self.primitive_types.capacity().saturating_mul(size_of::<PrimitiveTypeObj>()))
            .saturating_add(self.receptions.capacity().saturating_mul(size_of::<ReceptionObj>()))
            .saturating_add(self.signals.capacity().saturating_mul(size_of::<SignalObj>()))
            .saturating_add(self.extensions.capacity().saturating_mul(size_of::<ExtensionObj>()))
            .saturating_add(self.extension_ends.capacity().saturating_mul(size_of::<ExtensionEndObj>()))
            .saturating_add(self.images.capacity().saturating_mul(size_of::<ImageObj>()))
            .saturating_add(self.packages.capacity().saturating_mul(size_of::<PackageObj>()))
            .saturating_add(self.models.capacity().saturating_mul(size_of::<ModelObj>()))
            .saturating_add(self.package_merges.capacity().saturating_mul(size_of::<PackageMergeObj>()))
            .saturating_add(self.profiles.capacity().saturating_mul(size_of::<ProfileObj>()))
            .saturating_add(self.profile_applications.capacity().saturating_mul(size_of::<ProfileApplicationObj>()))
            .saturating_add(self.stereotypes.capacity().saturating_mul(size_of::<StereotypeObj>()))
            .saturating_add(self.action_execution_specifications.capacity().saturating_mul(size_of::<ActionExecutionSpecificationObj>()))
            .saturating_add(self.behavior_execution_specifications.capacity().saturating_mul(size_of::<BehaviorExecutionSpecificationObj>()))
            .saturating_add(self.combined_fragments.capacity().saturating_mul(size_of::<CombinedFragmentObj>()))
            .saturating_add(self.consider_ignore_fragments.capacity().saturating_mul(size_of::<ConsiderIgnoreFragmentObj>()))
            .saturating_add(self.continuations.capacity().saturating_mul(size_of::<ContinuationObj>()))
            .saturating_add(self.occurrence_specifications.capacity().saturating_mul(size_of::<OccurrenceSpecificationObj>()))
            .saturating_add(self.message_occurrence_specifications.capacity().saturating_mul(size_of::<MessageOccurrenceSpecificationObj>()))
            .saturating_add(self.destruction_occurrence_specifications.capacity().saturating_mul(size_of::<DestructionOccurrenceSpecificationObj>()))
            .saturating_add(self.execution_occurrence_specifications.capacity().saturating_mul(size_of::<ExecutionOccurrenceSpecificationObj>()))
            .saturating_add(self.gates.capacity().saturating_mul(size_of::<GateObj>()))
            .saturating_add(self.general_orderings.capacity().saturating_mul(size_of::<GeneralOrderingObj>()))
            .saturating_add(self.interactions.capacity().saturating_mul(size_of::<InteractionObj>()))
            .saturating_add(self.interaction_constraints.capacity().saturating_mul(size_of::<InteractionConstraintObj>()))
            .saturating_add(self.interaction_operands.capacity().saturating_mul(size_of::<InteractionOperandObj>()))
            .saturating_add(self.interaction_uses.capacity().saturating_mul(size_of::<InteractionUseObj>()))
            .saturating_add(self.lifelines.capacity().saturating_mul(size_of::<LifelineObj>()))
            .saturating_add(self.messages.capacity().saturating_mul(size_of::<MessageObj>()))
            .saturating_add(self.part_decompositions.capacity().saturating_mul(size_of::<PartDecompositionObj>()))
            .saturating_add(self.state_invariants.capacity().saturating_mul(size_of::<StateInvariantObj>()))
            .saturating_add(self.information_flows.capacity().saturating_mul(size_of::<InformationFlowObj>()))
            .saturating_add(self.information_items.capacity().saturating_mul(size_of::<InformationItemObj>()))
            .saturating_add(self.artifacts.capacity().saturating_mul(size_of::<ArtifactObj>()))
            .saturating_add(self.communication_paths.capacity().saturating_mul(size_of::<CommunicationPathObj>()))
            .saturating_add(self.deployments.capacity().saturating_mul(size_of::<DeploymentObj>()))
            .saturating_add(self.deployment_specifications.capacity().saturating_mul(size_of::<DeploymentSpecificationObj>()))
            .saturating_add(self.nodes.capacity().saturating_mul(size_of::<NodeObj>()))
            .saturating_add(self.devices.capacity().saturating_mul(size_of::<DeviceObj>()))
            .saturating_add(self.execution_environments.capacity().saturating_mul(size_of::<ExecutionEnvironmentObj>()))
            .saturating_add(self.manifestations.capacity().saturating_mul(size_of::<ManifestationObj>()))
            .saturating_add(self.comments.capacity().saturating_mul(size_of::<CommentObj>()))
            .saturating_add(self.element_imports.capacity().saturating_mul(size_of::<ElementImportObj>()))
            .saturating_add(self.package_imports.capacity().saturating_mul(size_of::<PackageImportObj>()))
            .saturating_add(self.template_bindings.capacity().saturating_mul(size_of::<TemplateBindingObj>()))
            .saturating_add(self.template_parameter_substitutions.capacity().saturating_mul(size_of::<TemplateParameterSubstitutionObj>()))
            .saturating_add(self.template_signatures.capacity().saturating_mul(size_of::<TemplateSignatureObj>()))
            .saturating_add(self.usages.capacity().saturating_mul(size_of::<UsageObj>()))
            .saturating_add(self.any_receive_events.capacity().saturating_mul(size_of::<AnyReceiveEventObj>()))
            .saturating_add(self.call_events.capacity().saturating_mul(size_of::<CallEventObj>()))
            .saturating_add(self.change_events.capacity().saturating_mul(size_of::<ChangeEventObj>()))
            .saturating_add(self.opaque_behaviors.capacity().saturating_mul(size_of::<OpaqueBehaviorObj>()))
            .saturating_add(self.function_behaviors.capacity().saturating_mul(size_of::<FunctionBehaviorObj>()))
            .saturating_add(self.signal_events.capacity().saturating_mul(size_of::<SignalEventObj>()))
            .saturating_add(self.time_events.capacity().saturating_mul(size_of::<TimeEventObj>()))
            .saturating_add(self.triggers.capacity().saturating_mul(size_of::<TriggerObj>()))
            .saturating_add(self.substitutions.capacity().saturating_mul(size_of::<SubstitutionObj>()))
            .saturating_add(self.classifier_template_parameters.capacity().saturating_mul(size_of::<ClassifierTemplateParameterObj>()))
            .saturating_add(self.generalizations.capacity().saturating_mul(size_of::<GeneralizationObj>()))
            .saturating_add(self.generalization_sets.capacity().saturating_mul(size_of::<GeneralizationSetObj>()))
            .saturating_add(self.instance_values.capacity().saturating_mul(size_of::<InstanceValueObj>()))
            .saturating_add(self.operations.capacity().saturating_mul(size_of::<OperationObj>()))
            .saturating_add(self.operation_template_parameters.capacity().saturating_mul(size_of::<OperationTemplateParameterObj>()))
            .saturating_add(self.parameters.capacity().saturating_mul(size_of::<ParameterObj>()))
            .saturating_add(self.parameter_sets.capacity().saturating_mul(size_of::<ParameterSetObj>()))
            .saturating_add(self.redefinable_template_signatures.capacity().saturating_mul(size_of::<RedefinableTemplateSignatureObj>()))
            .saturating_add(self.slots.capacity().saturating_mul(size_of::<SlotObj>()))
            .saturating_add(self.value_specification_actions.capacity().saturating_mul(size_of::<ValueSpecificationActionObj>()))
            .saturating_add(self.accept_event_actions.capacity().saturating_mul(size_of::<AcceptEventActionObj>()))
            .saturating_add(self.accept_call_actions.capacity().saturating_mul(size_of::<AcceptCallActionObj>()))
            .saturating_add(self.input_pins.capacity().saturating_mul(size_of::<InputPinObj>()))
            .saturating_add(self.action_input_pins.capacity().saturating_mul(size_of::<ActionInputPinObj>()))
            .saturating_add(self.add_structural_feature_value_actions.capacity().saturating_mul(size_of::<AddStructuralFeatureValueActionObj>()))
            .saturating_add(self.add_variable_value_actions.capacity().saturating_mul(size_of::<AddVariableValueActionObj>()))
            .saturating_add(self.broadcast_signal_actions.capacity().saturating_mul(size_of::<BroadcastSignalActionObj>()))
            .saturating_add(self.call_behavior_actions.capacity().saturating_mul(size_of::<CallBehaviorActionObj>()))
            .saturating_add(self.call_operation_actions.capacity().saturating_mul(size_of::<CallOperationActionObj>()))
            .saturating_add(self.clauses.capacity().saturating_mul(size_of::<ClauseObj>()))
            .saturating_add(self.clear_association_actions.capacity().saturating_mul(size_of::<ClearAssociationActionObj>()))
            .saturating_add(self.clear_structural_feature_actions.capacity().saturating_mul(size_of::<ClearStructuralFeatureActionObj>()))
            .saturating_add(self.clear_variable_actions.capacity().saturating_mul(size_of::<ClearVariableActionObj>()))
            .saturating_add(self.structured_activity_nodes.capacity().saturating_mul(size_of::<StructuredActivityNodeObj>()))
            .saturating_add(self.conditional_nodes.capacity().saturating_mul(size_of::<ConditionalNodeObj>()))
            .saturating_add(self.create_link_actions.capacity().saturating_mul(size_of::<CreateLinkActionObj>()))
            .saturating_add(self.create_link_object_actions.capacity().saturating_mul(size_of::<CreateLinkObjectActionObj>()))
            .saturating_add(self.create_object_actions.capacity().saturating_mul(size_of::<CreateObjectActionObj>()))
            .saturating_add(self.destroy_link_actions.capacity().saturating_mul(size_of::<DestroyLinkActionObj>()))
            .saturating_add(self.destroy_object_actions.capacity().saturating_mul(size_of::<DestroyObjectActionObj>()))
            .saturating_add(self.expansion_nodes.capacity().saturating_mul(size_of::<ExpansionNodeObj>()))
            .saturating_add(self.expansion_regions.capacity().saturating_mul(size_of::<ExpansionRegionObj>()))
            .saturating_add(self.link_end_datas.capacity().saturating_mul(size_of::<LinkEndDataObj>()))
            .saturating_add(self.link_end_creation_datas.capacity().saturating_mul(size_of::<LinkEndCreationDataObj>()))
            .saturating_add(self.link_end_destruction_datas.capacity().saturating_mul(size_of::<LinkEndDestructionDataObj>()))
            .saturating_add(self.loop_nodes.capacity().saturating_mul(size_of::<LoopNodeObj>()))
            .saturating_add(self.opaque_actions.capacity().saturating_mul(size_of::<OpaqueActionObj>()))
            .saturating_add(self.output_pins.capacity().saturating_mul(size_of::<OutputPinObj>()))
            .saturating_add(self.qualifier_values.capacity().saturating_mul(size_of::<QualifierValueObj>()))
            .saturating_add(self.raise_exception_actions.capacity().saturating_mul(size_of::<RaiseExceptionActionObj>()))
            .saturating_add(self.read_extent_actions.capacity().saturating_mul(size_of::<ReadExtentActionObj>()))
            .saturating_add(self.read_is_classified_object_actions.capacity().saturating_mul(size_of::<ReadIsClassifiedObjectActionObj>()))
            .saturating_add(self.read_link_actions.capacity().saturating_mul(size_of::<ReadLinkActionObj>()))
            .saturating_add(self.read_link_object_end_actions.capacity().saturating_mul(size_of::<ReadLinkObjectEndActionObj>()))
            .saturating_add(self.read_link_object_end_qualifier_actions.capacity().saturating_mul(size_of::<ReadLinkObjectEndQualifierActionObj>()))
            .saturating_add(self.read_self_actions.capacity().saturating_mul(size_of::<ReadSelfActionObj>()))
            .saturating_add(self.read_structural_feature_actions.capacity().saturating_mul(size_of::<ReadStructuralFeatureActionObj>()))
            .saturating_add(self.read_variable_actions.capacity().saturating_mul(size_of::<ReadVariableActionObj>()))
            .saturating_add(self.reclassify_object_actions.capacity().saturating_mul(size_of::<ReclassifyObjectActionObj>()))
            .saturating_add(self.reduce_actions.capacity().saturating_mul(size_of::<ReduceActionObj>()))
            .saturating_add(
                self.remove_structural_feature_value_actions.capacity().saturating_mul(size_of::<RemoveStructuralFeatureValueActionObj>()),
            )
            .saturating_add(self.remove_variable_value_actions.capacity().saturating_mul(size_of::<RemoveVariableValueActionObj>()))
            .saturating_add(self.reply_actions.capacity().saturating_mul(size_of::<ReplyActionObj>()))
            .saturating_add(self.send_object_actions.capacity().saturating_mul(size_of::<SendObjectActionObj>()))
            .saturating_add(self.send_signal_actions.capacity().saturating_mul(size_of::<SendSignalActionObj>()))
            .saturating_add(self.sequence_nodes.capacity().saturating_mul(size_of::<SequenceNodeObj>()))
            .saturating_add(self.start_classifier_behavior_actions.capacity().saturating_mul(size_of::<StartClassifierBehaviorActionObj>()))
            .saturating_add(self.start_object_behavior_actions.capacity().saturating_mul(size_of::<StartObjectBehaviorActionObj>()))
            .saturating_add(self.test_identity_actions.capacity().saturating_mul(size_of::<TestIdentityActionObj>()))
            .saturating_add(self.unmarshall_actions.capacity().saturating_mul(size_of::<UnmarshallActionObj>()))
            .saturating_add(self.value_pins.capacity().saturating_mul(size_of::<ValuePinObj>()))
    }
    fn duplicate(&self) -> Box<dyn Slabs> {
        Box::new(self.clone())
    }
}
