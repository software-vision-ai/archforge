//! What an ER model may hold once, beside its names ([`crate::names::kind`]), as a merge of two
//! branches keeps it: what the commands refuse a second of on one branch.

use archforge_mof::claims::{Claim, Key};

use crate::{CHECK_CONSTRAINT, ENTITY, FOREIGN_KEY, GENERALIZATION, PRIMARY_KEY, TABLE_INDEX, UNIQUE_CONSTRAINT, generalization};

/// The constraints of a schema's tables share one set of names ([`crate::rules::constraint_name_free`]);
/// a domain's check is in no table, so its name is its domain's alone. A subtype has one supertype.
pub const CLAIMS: &[Claim] = &[
    Claim {
        of: "er constraint name",
        classes: &[PRIMARY_KEY, UNIQUE_CONSTRAINT, FOREIGN_KEY, CHECK_CONSTRAINT, TABLE_INDEX],
        key: &[Key::OwnerOf(ENTITY), Key::Name],
    },
    Claim { of: "er supertype", classes: &[GENERALIZATION], key: &[Key::One(generalization::SUBTYPE)] },
];
