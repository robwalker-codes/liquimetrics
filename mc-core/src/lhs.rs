use rand::distributions::Uniform;
use rand::seq::SliceRandom;
use rand::Rng;

use crate::rng::{RngFactory, Seed, StreamId};

/// Latin hypercube sampler producing stratified unit-cube samples.
#[derive(Debug, Clone)]
pub struct LatinHypercube {
    dimension: usize,
    strata: usize,
    rng_factory: RngFactory,
}

impl LatinHypercube {
    pub fn new(dimension: usize, strata: usize, seed: Seed) -> Self {
        Self {
            dimension,
            strata,
            rng_factory: RngFactory::chacha(seed),
        }
    }

    pub fn sample(&self, stream: StreamId) -> Vec<Vec<f64>> {
        let mut rng = self.rng_factory.stream(stream);
        let permutations: Vec<Vec<usize>> = (0..self.dimension)
            .map(|_| {
                let mut buckets: Vec<usize> = (0..self.strata).collect();
                buckets.shuffle(&mut rng);
                buckets
            })
            .collect();

        let mut samples = Vec::with_capacity(self.strata);
        for stratum in 0..self.strata {
            let mut point = Vec::with_capacity(self.dimension);
            for buckets in permutations.iter() {
                let bucket = buckets[stratum];
                let uniform = Uniform::new(
                    bucket as f64 / self.strata as f64,
                    (bucket + 1) as f64 / self.strata as f64,
                );
                point.push(rng.sample(uniform));
            }
            samples.push(point);
        }
        samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_in_unit_cube() {
        let sampler = LatinHypercube::new(3, 16, Seed::new(99));
        let draws = sampler.sample(StreamId(0));
        for vector in draws {
            for value in vector {
                assert!((0.0..=1.0).contains(&value));
            }
        }
    }
}
