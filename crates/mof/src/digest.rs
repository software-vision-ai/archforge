use crate::id::Uuid;

const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest(u128);

impl Digest {
    pub fn of(word: &str) -> Digest {
        Digest(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d).with(word.as_bytes())
    }

    #[must_use]
    pub fn with(self, bytes: &[u8]) -> Digest {
        let step = |h: u128, b: &u8| (h ^ u128::from(*b)).wrapping_mul(PRIME);
        let length = match u8::try_from(bytes.len()) {
            Ok(short) => step(self.0.wrapping_mul(PRIME.wrapping_pow(7)), &short),
            Err(_) => (bytes.len() as u64).to_be_bytes().iter().fold(self.0, step),
        };
        Digest(bytes.iter().fold(length, step))
    }

    pub fn bytes(self) -> [u8; 16] {
        self.0.to_be_bytes()
    }

    pub fn id(self) -> Uuid {
        Uuid(self.bytes())
    }

    pub fn element(self) -> Uuid {
        let mut id = self.bytes();
        id[6] = (id[6] & 0x0f) | 0x80;
        id[8] = (id[8] & 0x3f) | 0x80;
        Uuid(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_digested_as_its_length_and_its_bytes_one_by_one() {
        for length in [0usize, 1, 16, 254, 255, 256, 257, 70_000] {
            let word: Vec<u8> = (0..length).map(|n| (n * 7 + 3) as u8).collect();
            let before = Digest::of("before");
            let bytes = (length as u64).to_be_bytes().into_iter().chain(word.iter().copied());
            let plain = bytes.fold(before.0, |h, b| (h ^ u128::from(b)).wrapping_mul((1 << 88) + 0x13b));
            assert_eq!(before.with(&word).0, plain, "{length} bytes");
        }
    }

    #[test]
    fn a_step_gives_the_id_it_always_gave() {
        let id = Digest::of("a step").with(&[7; 16]).element();
        assert_eq!(id.to_string(), "ef8548a2-5be1-8de3-858c-7ef0791f8868");
    }
}
