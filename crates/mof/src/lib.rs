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
