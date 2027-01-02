pub mod cmd;
mod error;
pub mod params;
mod session;
mod snapshot;
#[cfg(feature = "testing")]
pub mod testing;

pub use cmd::{
    CommandInfo, CommandSpec, CommitCheck, Ctx, EXPECTED_REVISION, Facts, Handler, MethodInfo, MethodSpec, ParamInfo, Registry, Revision, always,
    expected_revision, expected_revision_if_given,
};
pub use error::{
    Accepted, AppliedTo, BindingFault, CommandError, CommonSubject, DefaultKind, End, EndMend, EndMisfit, EngineError, GenerationRule, InUse,
    InclusionRule, Instance, InvalidStoredModel, LiteralValued, MappingRule, MergeViolation, MultiplicityFault, Named, NoProperty, NotOneOf,
    ObjectsName, Parameter, ParticipationRule, Reason, ResourceLimit, SequenceRule, SizeRule, SlotNames, SlotRule, SubjectDepicted, TargetRule,
    TypeInUse, Unextended, Used, ValueMisfit, Values, WholeLimit, WordPlace,
};
pub use params::{ParamDoc, Params, parse_params};
pub use session::{Batch, Dropped, GroupEnd, JournalEntry, MAX_GROUPS, Options, Outcome, Session, history_start, seed_histories};
pub use snapshot::{Replace, Snapshot, Snapshotted};

pub trait Document: Send + 'static {
    type Delta: Clone + Send + 'static;
    fn begin(&mut self);
    fn end(&mut self) -> Option<Self::Delta>;
    fn apply(&mut self, delta: &Self::Delta) -> Result<(), String>;
    fn invert(delta: &Self::Delta) -> Self::Delta;
    fn stamp(&self) -> u64 {
        0
    }
    fn back_at(&mut self, _stamp: u64) {}
    fn compose(first: Self::Delta, second: Self::Delta) -> Self::Delta;
    fn is_empty(delta: &Self::Delta) -> bool;
    fn weight(delta: &Self::Delta) -> usize;
    fn may_keep(&self, _delta: &Self::Delta) -> Result<(), CommandError> {
        Ok(())
    }
}

pub trait View<D>: Clone + PartialEq + Default + Send + 'static {
    fn retain_valid(&mut self, doc: &D);
}
