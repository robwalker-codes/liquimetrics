use crate::rng::{RngError, Seed, StreamId};
use std::iter::FusedIterator;

const MAX_BITS: usize = 32;
const MAX_DIMENSION: usize = 4;
const INITIAL_M: [&[u32]; MAX_DIMENSION] = [&[1], &[1, 3], &[1, 3, 5], &[1, 1, 5]];
const POLY_S: [usize; MAX_DIMENSION] = [1, 2, 3, 3];
const POLY_A: [u32; MAX_DIMENSION] = [0, 1, 1, 2];

/// Lightweight Sobol sequence sampler supporting up to four dimensions.
#[derive(Clone, Debug)]
pub struct SobolSampler {
    dimension: usize,
    index: u64,
    directions: Vec<[u32; MAX_BITS]>,
    state: Vec<u32>,
}

impl SobolSampler {
    pub fn new(dimension: usize) -> Result<Self, RngError> {
        if dimension == 0 || dimension > MAX_DIMENSION {
            return Err(RngError::InvalidDimension);
        }
        let directions = (0..dimension)
            .map(compute_direction_numbers)
            .collect::<Vec<_>>();
        let state = vec![0u32; dimension];
        Ok(Self {
            dimension,
            index: 0,
            directions,
            state,
        })
    }

    pub fn with_seed(dimension: usize, seed: Seed, stream: StreamId) -> Result<Self, RngError> {
        let mut sampler = Self::new(dimension)?;
        let skip = seed.value() ^ stream.0;
        sampler.set_index(skip);
        Ok(sampler)
    }

    pub fn next_vector(&mut self) -> Vec<f64> {
        let result = self
            .state
            .iter()
            .map(|&value| value as f64 / (u32::MAX as f64 + 1.0))
            .collect::<Vec<_>>();
        let trailing = (!self.index).trailing_zeros() as usize;
        for dim in 0..self.dimension {
            self.state[dim] ^= self.directions[dim][trailing];
        }
        self.index += 1;
        result
    }

    pub fn skip(&mut self, n: u64) {
        let target = self.index + n;
        self.set_index(target);
    }

    pub fn dimension(&self) -> usize {
        self.dimension
    }

    fn set_index(&mut self, index: u64) {
        self.index = index;
        for dim in 0..self.dimension {
            let mut value = 0u32;
            for bit in 0..MAX_BITS {
                if (index >> bit) & 1 == 1 {
                    value ^= self.directions[dim][bit];
                }
            }
            self.state[dim] = value;
        }
    }
}

impl Iterator for SobolSampler {
    type Item = Vec<f64>;

    fn next(&mut self) -> Option<Self::Item> {
        Some(self.next_vector())
    }
}

impl FusedIterator for SobolSampler {}

fn compute_direction_numbers(dimension: usize) -> [u32; MAX_BITS] {
    let mut v = [0u32; MAX_BITS];
    let s = POLY_S[dimension];
    let a = POLY_A[dimension];
    let m = INITIAL_M[dimension];
    for i in 0..s {
        v[i] = m[i] << (32 - (i + 1));
    }
    for i in s..MAX_BITS {
        let mut value = v[i - s] ^ (v[i - s] >> s);
        for k in 1..s {
            if ((a >> (s - 1 - k)) & 1) == 1 {
                value ^= v[i - k];
            }
        }
        v[i] = value;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reproducible_sequences() {
        let mut sampler_a = SobolSampler::with_seed(2, Seed::new(7), StreamId(1)).unwrap();
        let mut sampler_b = SobolSampler::with_seed(2, Seed::new(7), StreamId(1)).unwrap();
        for _ in 0..16 {
            assert_eq!(sampler_a.next(), sampler_b.next());
        }
    }
}
