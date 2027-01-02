use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum EngineError {
    UnknownCommand { id: String, close: Vec<String>, count: usize },
    NotAnObject,
    TooLarge { bytes: usize, max: usize },
    TooDeep { max: usize },
    UnknownKey { key: String, accepted: Vec<String> },
    MissingKey { key: String },
    WrongType { key: String, expected: &'static str },
    OutOfRange { key: String, range: String },
    NotAChoice { key: String, choices: Vec<String> },
    TooLong { key: String, max: usize },
    Disabled { id: String, reason: &'static str },
    Failed { id: String, error: CommandError },
    Internal { id: String, message: String },
    Poisoned { message: String },
    ReadOnly,
    InteractionRunning,
    NoInteraction,
    NotInBatch { id: String },
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<EngineError>() == 120 && std::mem::size_of::<Reason>() == 48);

const ECHO: usize = 200;

pub(crate) fn echo(s: &str) -> String {
    if s.chars().count() <= ECHO {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(ECHO).collect();
        out.push_str("... (truncated)");
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandError {
    pub message: String,
    pub key: Option<String>,
    pub reason: Option<Reason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    NameTaken { kind: &'static str, name: String },
    DependsOnItself { kind: &'static str },
    PackageIntoItself,
    RootPackageStays,
    TypesPackageKept,
    TypesPackageExists,
    HoldsBuiltInName { kind: &'static str, name: String },
    OwnPackageTaken { kind: &'static str, name: String },
    RootPackageKept,
    BuiltInKept { name: String },
    NameReserved { name: String },
    NameEmpty,
    NameNotText,
    TextEmpty,
    TooLong { max: usize },
    ControlCharacter,
    EdgeSpace,
    SpecializesOnlyItsKind { kind: &'static str },
    OnlyItsKindSpecializes { kind: &'static str },
    CannotSpecialize { kind: &'static str, general: &'static str },
    SpecializesNothing { kind: &'static str },
    NothingSpecializes { kind: &'static str },
    Final { name: String },
    Itself { relationship: &'static str, kind: &'static str },
    Again { relationship: &'static str },
    Cycle { relationship: &'static str },
    KindsDiffer { relationship: &'static str },
    WrongEnd { relationship: &'static str, end: End, kind: &'static str },
    TooFew { kind: &'static str, min: usize },
    ParentsDiffer(Box<[(String, String)]>),
    OtherEndAggregates,
    WholeAllowsMany,
    WholeAllowsOne,
    WholeNavigable,
    NaryAggregates,
    Participation(ParticipationRule),
    CommonSubject(Box<CommonSubject>),
    SubjectDepicted(Box<SubjectDepicted>),
    Inclusion(Box<InclusionRule>),
    KindNotSupported { kind: &'static str },
    TooMany { kind: &'static str, max: usize },
    NeedsArgument(Box<[Parameter]>),
    Misfit(Box<Parameter>),
    DefaultMisfit(Box<Parameter>),
    NeedsDefault(Box<Parameter>),
    WouldNotFit(Box<Parameter>),
    ParameterInUse(Box<Parameter>),
    DefaultWouldNotFit(Box<Parameter>),
    ArgumentInUse(Box<Parameter>),
    DefaultInUse(Box<Parameter>),
    LastParameter(Box<Parameter>),
    BuiltInTaken { kind: &'static str, name: String },
    InUse(Box<InUse>),
    TypeInUse(Box<TypeInUse>),
    UmlOwn { metaclass: Option<String> },
    ProfileApplied { package: Box<str>, profile: Box<str> },
    ProfileNotApplied { package: Box<str>, profile: Box<str> },
    MetaclassNotExtendable { name: String },
    NotAMetaclass { name: String },
    NamedTwice { kind: &'static str, name: String },
    ExtensionEnd { name: String },
    ExtensionName { name: String },
    TypesNoStereotypeProperty { name: String, kind: &'static str },
    MultiplicityUnread(MultiplicityFault),
    ValuesSet { name: String, elements: usize },
    ObjectsSet { name: Box<str>, objects: Box<[String]>, count: usize, kind: Instance },
    ObjectsClassified { name: Box<str>, objects: Box<[String]>, count: usize, kind: Instance },
    ObjectsName(Box<ObjectsName>),
    ClassifiesNoObject { name: Box<str>, kind: &'static str },
    NotAnObject { name: Box<str>, kind: &'static str },
    SlotRefused { object: Box<str>, feature: Box<str>, why: SlotRule },
    EndCount { association: Box<str>, ends: usize, given: usize },
    EndMisfit(Box<EndMisfit>),
    SlotNames(Box<SlotNames>),
    SpecificationUnfit { value: Box<str>, classifiers: Box<[String]>, kept: bool },
    InNoProfile,
    NamesExpected { kind: &'static str },
    ItemsExpected { kind: &'static str },
    LiteralName { name: Box<str>, why: Box<Reason> },
    IsApplication,
    NotInModel,
    InProfile { name: String },
    TakesNoStereotype { name: String },
    StereotypeApplied { stereotype: Box<str>, element: Box<str> },
    Unextended(Box<Unextended>),
    ProfileOutOfScope { profile: Box<str>, package: Box<str> },
    NotApplied { stereotype: Box<str>, element: Box<str> },
    NoProperty(Box<NoProperty>),
    NoProperties { stereotype: Box<str>, name: Box<str> },
    NotA { kind: &'static str, name: String },
    ValuesExpected,
    IdEmpty { kind: &'static str },
    Gone,
    ParameterElement { name: Box<str>, template: Box<str> },
    NoExpression,
    NotAContext,
    NotConstrainable,
    BracesNoElement,
    NoContext,
    NoPlace { kind: &'static str, at: i64, last: usize },
    OneCoordinate,
    CoordinateNotANumber { axis: &'static str },
    CoordinateTooFar { axis: &'static str },
    TakesNoDescription,
    TooManyComments { max: usize },
    IdsExpected { kind: &'static str },
    NotAnItemKey { key: String },
    UnknownKey { key: String, takes: &'static [&'static str] },
    NoElement { id: String },
    BuiltInNotLeaf { name: String },
    Redefined(Box<[String]>),
    Values(Box<Values>),
    ValuesMisfit { name: Box<str>, elements: usize, bounds: Box<str> },
    ValuesRepeat { name: Box<str>, elements: usize },
    LiteralValued(Box<LiteralValued>),
    DefaultTooLong { max: usize },
    DefaultUnread { value: Box<str>, kind: DefaultKind },
    DefaultPastLimit { value: Box<str>, limit: WholeLimit },
    DefaultUnfit { value: Box<str>, ty: Option<Box<str>> },
    TargetBreaks { name: Box<str>, rule: TargetRule, redefining: bool },
    SizeOutOfRange { side: &'static str },
    NotShown { name: String },
    OutsideDiagram { name: String },
    NotOnDiagram { name: Box<str>, diagram: Box<str> },
    ShownAlready { name: String },
    OtherDiagram,
    ShowsElement,
    StraightLink,
    NoRelationship,
    LacksEnd,
    NotAtEnd { end: End },
    NotLinkable,
    TargetOtherDiagram,
    LinkUnlabelled,
    Labelled { slot: &'static str },
    NotAColour { part: &'static str },
    ArrangedTooFar,
    NotRemovable { notation: &'static str },
    ElementNotRemovable { name: String },
    RemovedWhereEdited,
    SubtypeKeyPart,
    NotDescribable { notation: &'static str },
    NotAPlainWord,
    NotOneOf(Box<NotOneOf>),
    NotColumnOf { column: Box<str>, table: Box<str> },
    NullableKeyColumn { name: String },
    ColumnCount { columns: usize, table: Box<str>, key: usize },
    TypesDiffer { column: Box<str>, target: Box<str>, types: Box<[Option<Box<str>>; 2]> },
    KeyInUse { foreign_key: Box<str>, table: Box<str> },
    NoPrimaryKey { table: String },
    KeyNotOf { table: Box<str> },
    NoKeyColumns { table: Box<str> },
    IdentifyingCycle { child: Box<str>, parent: Box<str> },
    SetNullNotNullable { column: Box<str> },
    RelationshipNotJoining { table: Box<str>, references: Box<str> },
    IdentifyingOutsideKey { column: Box<str> },
    SchemasDiffer { relationship: &'static str },
    HasSupertype { table: Box<str> },
    InSubtypeKey,
    IdentifyingWithoutForeignKey,
    KeyWithoutForeignKey,
    ManyToManyForeignKey,
    RoleNeeded,
    RoleWithoutLetter,
    WouldBreak { kind: &'static str, name: Box<str>, why: Box<Reason> },
    TooDeep { kind: &'static str, max: u32 },
    Mapping(MappingRule),
    Sequence(SequenceRule),
    ColumnOfOtherSchema { column: Box<str> },
    InNoTable { column: Box<str> },
    NotIntegerType { column: Box<str>, ty: Box<str> },
    Generation(GenerationRule),
    NotNullable,
    AttributeAndExpression { column: Box<str> },
    NoAttributeNorExpression,
    SizeMisfit { rule: SizeRule, ty: Box<str>, value: i64 },
    SizeInTypeName,
    DomainAndEnum,
    DomainGives { what: &'static str },
    EnumTypeTakesNo { what: &'static str },
    FollowsNoColumn { name: Box<str> },
    PastLastColumn { columns: usize },
    StaleRevision { expected: Option<crate::cmd::Revision>, current: crate::cmd::Revision },
    InvalidBinding { fault: BindingFault, own: bool },
    ParentDefaultUnsound { parent: Box<str>, fault: Option<BindingFault>, own: bool },
    DefaultDiagramOf { package: Box<str>, fault: Option<BindingFault>, own: bool },
    ConnectionExists { relationship: &'static str, existing: Box<str> },
    StaleChoice { candidates: Box<[Box<str>]> },
    SurvivorNeeded { candidates: Box<[Box<str>]> },
    MergeViolation(Box<MergeViolation>),
    ResourceLimit(Box<ResourceLimit>),
    InvalidStoredModel(Box<InvalidStoredModel>),
    SameKind { relationship: &'static str },
    VisibilityNeeded,
    InvalidLabelSlot { slot: Box<str>, diagram: Box<str> },
    DuplicateAppearanceIntegrity { diagram: Box<str>, edges: Box<[Box<str>]> },
    UnsupportedReferenceMapping { referrer: Box<str>, field: Box<str> },
    InapplicableStereotype { stereotype: Box<str>, metaclass: Box<str> },
    ConflictingStereotype { stereotype: Box<str>, property: Box<str> },
    ReviewRequired,
    ExpiredResult,
    DeadlineExceeded,
    Cancelled,
    UnresolvedNamespaceResolution,
    PreviewSpent { old: Box<str>, new: Box<str> },
    PreviewTokenMissing,
    PreviewUnverifiable,
    NotOwnDiagram { diagram: Box<str>, package: Box<str>, own: bool },
    NoDiagramYet { package: Box<str> },
    ReplacementIsRemoved,
    ReplacementNotNeeded { diagram: Box<str> },
    OneReplacement,
    NotReplacement { diagram: Box<str>, package: Box<str> },
}

impl Reason {
    pub fn word(&self) -> Option<&'static str> {
        Some(match self {
            Reason::ResourceLimit(_) => "resourceLimit",
            Reason::DeadlineExceeded => "deadlineExceeded",
            Reason::Cancelled => "cancelled",
            Reason::UnresolvedNamespaceResolution => "unresolvedNamespaceResolution",
            Reason::InvalidStoredModel(_) => "invalidStoredModel",
            Reason::ExpiredResult => "expiredResult",
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticipationRule {
    ActorPartner,
    OnlyActorWithGoal,
    TwoEnds,
    KeepsKind,
    Plain,
    DrawnBetweenBoth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonSubject {
    pub goal: Box<str>,
    pub other: Option<Box<str>>,
    pub subject: Box<str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectDepicted {
    pub goal: Box<str>,
    pub subject: Box<str>,
    pub diagrams: Box<[String]>,
    pub omitted: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InclusionRule {
    Again { including: Named, included: Named },
    Circle { included: Named, through: Box<[Named]>, omitted: usize, including: Named },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiplicityFault {
    Malformed,
    TooLarge { max: u64 },
    LowerMany,
    Reversed { lower: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingFault {
    Missing,
    Duplicate,
    DeadTarget,
    WrongKind,
    WrongOwner,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MappingRule {
    NotManyToMany,
    LacksEnd,
    TwoForeignKeys,
    NoRelationship { foreign_key: Box<str> },
    NoKey { foreign_key: Box<str> },
    OwnRelationship,
    OwnColumns,
    ColumnsOutsideKey,
    UniqueConstraint,
    Check,
    Index,
    KeysInPrimaryKey { table: Box<str>, keys: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequenceRule {
    IncrementZero,
    MinimumUnread { value: Box<str> },
    MaximumUnread { value: Box<str> },
    MaximumNotAbove { maximum: i64, minimum: i64 },
    StartBelow { start: i64, minimum: i64 },
    StartAbove { start: i64, maximum: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerationRule {
    ExpressionNeedsComputed,
    ComputedNeedsExpression,
    ComputedTakesNoDefault,
    IdentityNeedsInteger,
    IdentityNotNullable,
    IdentityTakesNoDefault,
    IdentityTakesNoExpression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeRule {
    OutOfRange,
    TakesNoLength,
    TakesNoPrecision,
    TakesNoScale,
    BinaryTooLong,
    ScaleOverPrecision,
    ScaleWithoutPrecision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotOneOf {
    pub what: WordPlace,
    pub word: String,
    pub known: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WordPlace {
    DiagramKind,
    DiagramType,
    TextSlot,
    IndexDirection,
    IndexNulls,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Values {
    pub property: String,
    pub misfit: ValueMisfit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotRule {
    NotItsFeature,
    SharedName,
    HasSeveral,
    HasNone,
    HasNoneToShow,
    NoPath,
    LineEnd,
    NotItsValue,
    EndShape(EndMend),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndMend {
    Clear,
    Redraw,
    Set,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueMisfit {
    TooMany { max: usize },
    Empty,
    Missing,
    NullAmongValues,
    TooLong { max: usize },
    Unread { value: String, accepted: Accepted },
    PastLimit { value: String, limit: WholeLimit },
    Count { given: usize, lower: u64, upper: Option<u64> },
    Twice { value: String },
    NoObject { value: String },
    SeveralObjects { name: String, count: usize },
    NotAnObject { name: String, kind: &'static str },
    NoInstance { object: String, ty: String },
    NoField { field: String, data_type: String, fields: Vec<String> },
    NotHeld { value: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accepted {
    Integer,
    Real,
    Boolean,
    UnlimitedNatural,
    Text,
    Literals(Vec<String>),
    NoLiterals { enumeration: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiteralValued {
    pub literal: String,
    pub property: String,
    pub stereotype: String,
    pub element: AppliedTo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppliedTo {
    Element(Named),
    Nothing,
}

impl From<&str> for AppliedTo {
    fn from(name: &str) -> Self {
        Self::Element(Named::from(name))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WholeLimit {
    IntegerMax { max: i64 },
    IntegerMin { min: i64 },
    UnlimitedNaturalMax { max: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultKind {
    Integer,
    Real,
    Boolean,
    UnlimitedNatural,
    Literal(Box<str>),
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetRule {
    NotAProperty,
    Itself,
    Unnamed,
    OutOfReach,
    SameName,
    Cycle,
    Type,
    Upper,
    Multiplicity,
    Composite,
    Leaf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectsName {
    pub named: Box<str>,
    pub property: Box<str>,
    pub objects: Box<[String]>,
    pub count: usize,
    pub kind: Instance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instance {
    Object,
    Link,
    Literal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotNames {
    pub slot: Box<str>,
    pub object: Box<str>,
    pub ty: Box<str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndMisfit {
    pub object: Box<str>,
    pub end: Box<str>,
    pub ty: Box<str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoProperty {
    pub stereotype: String,
    pub name: String,
    pub has: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unextended {
    pub stereotype: String,
    pub metaclass: &'static str,
    pub extends: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InUse {
    pub what: Used,
    pub uses: Vec<(String, Vec<Named>, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    Name(String),
    Unnamed { kind: &'static str },
}

impl From<&str> for Named {
    fn from(name: &str) -> Self {
        Self::Name(name.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeViolation {
    pub rule: &'static str,
    pub route: Box<[Box<str>]>,
    pub omitted: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidStoredModel {
    pub violations: Box<[MergeViolation]>,
    pub total: usize,
}

impl InvalidStoredModel {
    pub const KEPT: usize = 100;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceLimit {
    pub resource: &'static str,
    pub attempted: u64,
    pub cap: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeInUse {
    pub name: String,
    pub columns: Vec<String>,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Used {
    Element(String),
    Moved(String),
    MovedAway(String),
    ProfileIn { profile: String, package: String },
    Extension { stereotype: String, metaclass: String },
    HeldProfile { package: String, profile: String },
    AppliedProfiles { package: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub kind: &'static str,
    pub constraint: Option<String>,
    pub template: String,
    pub bound: String,
    pub argument: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Source,
    Target,
    Any,
}

impl CommandError {
    pub fn new(message: impl Into<String>) -> CommandError {
        CommandError { message: message.into(), key: None, reason: None }
    }

    pub fn about(key: &str, message: impl Into<String>) -> CommandError {
        CommandError { message: message.into(), key: Some(key.to_string()), reason: None }
    }

    #[must_use]
    pub fn because(self, reason: Reason) -> CommandError {
        CommandError { reason: Some(reason), ..self }
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.key {
            Some(k) => write!(f, "{k}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::UnknownCommand { id, close, count } if close.is_empty() => write!(f, "no command {id:?}; {count} commands are known"),
            EngineError::UnknownCommand { id, close, count } => write!(f, "no command {id:?}; close ones: {} (of {count})", close.join(", ")),
            EngineError::NotAnObject => f.write_str("the parameters must be a JSON object"),
            EngineError::TooLarge { bytes, max } => write!(f, "the parameters weigh over {bytes} bytes; the limit is {max}"),
            EngineError::TooDeep { max } => write!(f, "the parameters nest deeper than {max} levels"),
            EngineError::UnknownKey { key, accepted } if accepted.is_empty() => write!(f, "unknown parameter {key:?}; this command takes none"),
            EngineError::UnknownKey { key, accepted } => write!(f, "unknown parameter {key:?}; accepted: {}", accepted.join(", ")),
            EngineError::MissingKey { key } => write!(f, "the parameter {key:?} is required"),
            EngineError::WrongType { key, expected } => write!(f, "the parameter {key:?} must be of type {expected}"),
            EngineError::OutOfRange { key, range } => write!(f, "the parameter {key:?} must be within {range}"),
            EngineError::NotAChoice { key, choices } => write!(f, "the parameter {key:?} must be one of {}", choices.join(", ")),
            EngineError::TooLong { key, max } => write!(f, "the parameter {key:?} is longer than {max} bytes"),
            EngineError::Disabled { id, reason } => write!(f, "{id} is not available: {reason}"),
            EngineError::Failed { id, error } => write!(f, "{id} failed: {error}"),
            EngineError::Internal { id, message } => write!(f, "{id} stopped on an internal error ({message}); nothing was changed"),
            EngineError::Poisoned { message } => {
                write!(f, "the session's state could not be restored after a failure ({message}); reopen the project")
            }
            EngineError::ReadOnly => f.write_str("the model cannot be changed at the moment; nothing was changed"),
            EngineError::InteractionRunning => f.write_str("a gesture is in progress; retry after the gesture"),
            EngineError::NoInteraction => f.write_str("no gesture is in progress"),
            EngineError::NotInBatch { id } => write!(f, "{id} cannot run inside a batch"),
        }
    }
}

impl std::error::Error for EngineError {}
