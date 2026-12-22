//! A 16-byte digest told apart from every other by what goes into it: what may exist once, what a
//! list went through, and what else two branches have to agree on is kept as one.

use crate::id::Uuid;

/// A 16-byte digest of a word and what follows it, each with its length before it: FNV-1a of 128
/// bits, which its definition fixes, so no change of the toolchain moves what a project holds. It
/// tells contents apart; it keeps nothing secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest(u128);

impl Digest {
    pub fn of(word: &str) -> Digest {
        Digest(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d).with(word.as_bytes())
    }

    #[must_use]
    pub fn with(self, bytes: &[u8]) -> Digest {
        let length = (bytes.len() as u64).to_be_bytes();
        let step = |h: u128, b: &u8| (h ^ u128::from(*b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
        Digest(bytes.iter().fold(length.iter().fold(self.0, step), step))
    }

    pub fn bytes(self) -> [u8; 16] {
        self.0.to_be_bytes()
    }

    pub fn id(self) -> Uuid {
        Uuid(self.bytes())
    }
}
