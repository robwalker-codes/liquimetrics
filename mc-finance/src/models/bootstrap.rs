use mc_core::rng::{RngFactory, Seed, StreamId};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use crate::domain::money::Money;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapConfig {
    pub receipts: Vec<Money>,
    pub block_length: usize,
}

pub fn block_bootstrap_samples(config: &BootstrapConfig, seed: Seed, path: u64) -> Vec<Money> {
    let factory = RngFactory::chacha(seed);
    let mut rng = factory.stream(StreamId(path)).into_chacha();
    let mut result = Vec::with_capacity(config.block_length);
    for _ in 0..config.block_length {
        let draw = config
            .receipts
            .choose(&mut rng)
            .cloned()
            .unwrap_or_else(Money::zero);
        result.push(draw);
    }
    result
}
