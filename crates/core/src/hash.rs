//! A fast hasher for the maps a render looks things up in millions of
//! times (words already shaped, sizes already worked out).
//!
//! It folds 64 × 64 → 128-bit products, as wyhash and its descendants do,
//! from two secrets drawn once per process from the standard library's
//! random keys. The keys of these maps come from the document (its words,
//! the widths its boxes give), so a fixed hash would let a document be
//! written whose keys all collide. Every step here multiplies by a value
//! that depends on a secret, so which keys collide is not known outside
//! the process; and the maps die with the render, which tells nobody how
//! long a lookup took. It is no cryptographic hash: maps that live across
//! renders and are looked up seldom keep the standard one.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::OnceLock;

/// A [`HashMap`] with [`Seeded`] hashes.
pub(crate) type FastMap<K, V> = HashMap<K, V, Seeded>;

/// Makes [`FoldHasher`]s from the secrets of the process.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seeded([u64; 2]);

impl Default for Seeded {
    fn default() -> Self {
        static SECRETS: OnceLock<[u64; 2]> = OnceLock::new();
        Self(*SECRETS.get_or_init(|| {
            let keys = RandomState::new();
            [keys.hash_one(1u8), keys.hash_one(2u8) | 1]
        }))
    }
}

impl BuildHasher for Seeded {
    type Hasher = FoldHasher;

    fn build_hasher(&self) -> FoldHasher {
        FoldHasher {
            state: self.0[0],
            secret: self.0[1],
        }
    }
}

/// See the [module](self).
#[derive(Debug)]
pub(crate) struct FoldHasher {
    state: u64,
    secret: u64,
}

/// The two halves of `a * b`, folded.
fn fold(a: u64, b: u64) -> u64 {
    let product = u128::from(a) * u128::from(b);
    (product as u64) ^ ((product >> 64) as u64)
}

impl FoldHasher {
    fn mix(&mut self, v: u64) {
        self.state = fold(self.state ^ v, self.secret).wrapping_add(self.secret);
    }
}

impl Hasher for FoldHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.mix(u64::from_le_bytes(c.try_into().unwrap_or_default()));
        }
        let tail = chunks.remainder();
        let last = tail
            .iter()
            .rev()
            .fold(0u64, |v, &b| (v << 8) | u64::from(b));
        self.mix(last | (bytes.len() as u64) << 56);
    }

    fn write_u8(&mut self, v: u8) {
        self.mix(u64::from(v));
    }

    fn write_u16(&mut self, v: u16) {
        self.mix(u64::from(v));
    }

    fn write_u32(&mut self, v: u32) {
        self.mix(u64::from(v));
    }

    fn write_u64(&mut self, v: u64) {
        self.mix(v);
    }

    fn write_usize(&mut self, v: usize) {
        self.mix(v as u64);
    }

    fn finish(&self) -> u64 {
        fold(self.state, self.secret)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Keys that differ in a few low or high bits, or only in length,
    /// spread over the whole range of a table and of its 7-bit tags.
    #[test]
    fn close_keys_spread() {
        let hashes = Seeded::default();
        let mut all: Vec<u64> = (0..4096u64).map(|k| hashes.hash_one(k)).collect();
        all.extend((0..4096u64).map(|k| hashes.hash_one((k as f32).to_bits())));
        all.extend((0..4096u64).map(|k| hashes.hash_one(format!("word {k}"))));
        all.extend((0..512).map(|n| hashes.hash_one("\0".repeat(n))));
        let distinct: HashSet<u64> = all.iter().copied().collect();
        assert!(all.len() - distinct.len() < 8);
        for bits in [0, 57] {
            let mut counts = [0usize; 128];
            for h in &all {
                counts[((h >> bits) & 127) as usize] += 1;
            }
            let mean = all.len() / 128;
            assert!(counts.iter().all(|&c| c > mean / 2 && c < mean * 2));
        }
    }

    #[test]
    fn equal_keys_hash_alike() {
        let hashes = Seeded::default();
        let owned: Box<str> = "documentation".into();
        assert_eq!(
            hashes.hash_one(&*owned),
            Seeded::default().hash_one("documentation")
        );
    }
}
