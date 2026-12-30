use archforge_mof::claims::{Claim, Key};

use crate::{CHECK_CONSTRAINT, ENTITY, FOREIGN_KEY, GENERALIZATION, PRIMARY_KEY, TABLE_INDEX, UNIQUE_CONSTRAINT, generalization};

pub const CLAIMS: &[Claim] = &[
    Claim {
        of: "er constraint name",
        classes: &[PRIMARY_KEY, UNIQUE_CONSTRAINT, FOREIGN_KEY, CHECK_CONSTRAINT, TABLE_INDEX],
        key: &[Key::OwnerOf(ENTITY), Key::Name],
    },
    Claim { of: "er supertype", classes: &[GENERALIZATION], key: &[Key::One(generalization::SUBTYPE)] },
];
