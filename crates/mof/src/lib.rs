//! The MOF core: the meta-metamodel a metamodel is described in, the store that holds objects of
//! any metamodel in one id space, change sets with exact inverses for undo, the semantics the
//! store enforces on every change (types, multiplicities, containment, opposites, subsets), the
//! indexes it keeps (who refers to whom, names), the order of lists as two branches may change it
//! ([`places`]), and the reflective access generic tools use.
//!
//! Generated code (one crate per metamodel) brings the typed slabs and the `Reflect` for each
//! metaclass; this crate knows no metamodel of its own. Pure: it builds for the portable target.

pub mod claims;
pub mod compare;
pub mod digest;
mod id;
pub mod meta;
mod names;
pub mod places;
pub mod rows;
pub mod schema;
pub mod store;
#[cfg(feature = "testing")]
pub mod toy;
mod value;

pub use id::Uuid;
pub use meta::{
    Builder, Class, ClassId, ClassInfo, DataId, DataKind, DataType, MetaError, Metamodel, PropId, Property, PropertySpec, TypeRef, Universe,
};
pub use names::{first_twice, name_key, same_name};
pub use store::{CompositeSlabs, Delta, Frozen, Invalid, Marked, NameKind, Obj, Op, Placing, Problem, Reflect, Slabs, Store};
pub use value::{MAX_STRING, Value};
