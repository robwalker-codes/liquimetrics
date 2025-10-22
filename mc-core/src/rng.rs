use rand::prelude::*;
use rand::RngCore;
use rand_chacha::ChaCha20Rng;
use rand_xoshiro::Xoshiro256StarStar;
use serde::{Deserialize, Serialize};
use std::fmt::{self, Debug};
use std::sync::Arc;

/// Primary error type for RNG construction.
#[derive(thiserror::Error, Debug)]
pub enum RngError {
    #[error("dimension must be positive")]
    InvalidDimension,
}

/// Deterministic seed wrapper used throughout the workspace.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Seed(u64);

impl Seed {
    /// Creates a new seed from a primitive value.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the underlying value.
    pub const fn value(self) -> u64 {
        self.0
    }

    /// Derives a child seed based on a stream identifier.
    pub fn derive(self, stream: StreamId) -> Self {
        let mut state = self.0 ^ stream.0 ^ 0x9E3779B97F4A7C15u64;
        state = splitmix64(state);
        Self(state)
    }
}

impl Debug for Seed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Seed({})", self.0)
    }
}

/// Identifier for deterministic stream derivation.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Debug)]
pub struct StreamId(pub u64);

impl From<u64> for StreamId {
    fn from(value: u64) -> Self {
        StreamId(value)
    }
}

/// Deterministic RNG factory capable of producing reproducible sub-streams.
#[derive(Clone, Debug)]
pub struct RngFactory {
    seed: Seed,
    algorithm: RngAlgorithm,
}

impl RngFactory {
    pub fn chacha(seed: Seed) -> Self {
        Self {
            seed,
            algorithm: RngAlgorithm::ChaCha,
        }
    }

    pub fn xoshiro(seed: Seed) -> Self {
        Self {
            seed,
            algorithm: RngAlgorithm::Xoshiro,
        }
    }

    /// Creates a new RNG instance deterministically derived from the base seed.
    pub fn stream(&self, stream: impl Into<StreamId>) -> DeterministicRng {
        let stream = stream.into();
        match self.algorithm {
            RngAlgorithm::ChaCha => {
                let derived = expand_seed(self.seed, stream);
                DeterministicRng::ChaCha(Box::new(ChaCha20Rng::from_seed(derived)))
            }
            RngAlgorithm::Xoshiro => {
                let derived = expand_seed_bytes(self.seed, stream);
                DeterministicRng::Xoshiro(Xoshiro256StarStar::from_seed(derived))
            }
        }
    }

    /// Produces a lazily-evaluated iterator over derived seeds for `n` streams.
    pub fn stream_iter(&self, count: usize) -> impl Iterator<Item = DeterministicRng> + '_ {
        (0..count as u64).map(|index| self.stream(StreamId(index)))
    }
}

#[derive(Clone, Copy, Debug)]
enum RngAlgorithm {
    ChaCha,
    Xoshiro,
}

/// Enumeration over supported deterministic RNGs.
pub enum DeterministicRng {
    ChaCha(Box<ChaCha20Rng>),
    Xoshiro(Xoshiro256StarStar),
}

impl Debug for DeterministicRng {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeterministicRng::ChaCha(_) => f.debug_tuple("ChaCha").finish(),
            DeterministicRng::Xoshiro(_) => f.debug_tuple("Xoshiro").finish(),
        }
    }
}

impl RngCore for DeterministicRng {
    fn next_u32(&mut self) -> u32 {
        match self {
            DeterministicRng::ChaCha(rng) => rng.next_u32(),
            DeterministicRng::Xoshiro(rng) => rng.next_u32(),
        }
    }

    fn next_u64(&mut self) -> u64 {
        match self {
            DeterministicRng::ChaCha(rng) => rng.next_u64(),
            DeterministicRng::Xoshiro(rng) => rng.next_u64(),
        }
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        match self {
            DeterministicRng::ChaCha(rng) => rng.fill_bytes(dest),
            DeterministicRng::Xoshiro(rng) => rng.fill_bytes(dest),
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand::Error> {
        match self {
            DeterministicRng::ChaCha(rng) => rng.try_fill_bytes(dest),
            DeterministicRng::Xoshiro(rng) => rng.try_fill_bytes(dest),
        }
    }
}

impl SeedableRng for DeterministicRng {
    type Seed = [u8; 32];

    fn from_seed(seed: Self::Seed) -> Self {
        DeterministicRng::ChaCha(Box::new(ChaCha20Rng::from_seed(seed)))
    }

    fn seed_from_u64(state: u64) -> Self {
        DeterministicRng::ChaCha(Box::new(ChaCha20Rng::seed_from_u64(state)))
    }
}

impl DeterministicRng {
    pub fn into_chacha(self) -> ChaCha20Rng {
        match self {
            DeterministicRng::ChaCha(rng) => *rng,
            DeterministicRng::Xoshiro(_) => ChaCha20Rng::from_seed([0; 32]),
        }
    }
}

/// Parallel-friendly seeding helper that provides deterministic sub-streams per index.
#[derive(Clone)]
pub struct StreamPool {
    factory: Arc<RngFactory>,
}

impl StreamPool {
    pub fn new(factory: RngFactory) -> Self {
        Self {
            factory: Arc::new(factory),
        }
    }

    pub fn stream(&self, index: u64) -> DeterministicRng {
        self.factory.stream(StreamId(index))
    }
}

fn expand_seed(seed: Seed, stream: StreamId) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    let mut state = seed.0 ^ stream.0;
    for chunk in bytes.chunks_mut(8) {
        state = splitmix64(state);
        chunk.copy_from_slice(&state.to_le_bytes());
    }
    bytes
}

fn expand_seed_bytes(seed: Seed, stream: StreamId) -> [u8; 32] {
    let mut out_words = [0u64; 4];
    let mut state = seed.0 ^ stream.0;
    for word in &mut out_words {
        state = splitmix64(state);
        *word = state;
    }
    let mut bytes = [0u8; 32];
    for (i, word) in out_words.iter().enumerate() {
        bytes[i * 8..(i + 1) * 8].copy_from_slice(&word.to_le_bytes());
    }
    bytes
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_seeds_are_distinct() {
        let seed = Seed::new(1234);
        let a = seed.derive(StreamId(1)).value();
        let b = seed.derive(StreamId(2)).value();
        assert_ne!(a, b);
    }

    #[test]
    fn stream_factory_reproducible() {
        let factory = RngFactory::chacha(Seed::new(42));
        let mut stream_a = factory.stream(StreamId(7));
        let mut stream_b = factory.stream(StreamId(7));
        let a: Vec<u64> = (0..10).map(|_| stream_a.next_u64()).collect();
        let b: Vec<u64> = (0..10).map(|_| stream_b.next_u64()).collect();
        assert_eq!(a, b);
    }
}
