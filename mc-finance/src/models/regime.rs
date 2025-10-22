use std::collections::HashMap;

use mc_core::rng::{RngFactory, Seed, StreamId};
use rand::Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegimeSwitchingConfig {
    pub states: Vec<String>,
    pub transition: Vec<Vec<f64>>,
    pub effects: HashMap<String, RegimeEffectConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RegimeEffectConfig {
    #[serde(default)]
    pub payment_delay_days_mean_delta: Option<i64>,
    #[serde(default)]
    pub volatility_scale: Option<f64>,
    #[serde(default)]
    pub credit_spread_pa_delta: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct RegimeChain {
    config: RegimeSwitchingConfig,
    index: usize,
    rng_factory: RngFactory,
}

impl RegimeChain {
    pub fn new(config: RegimeSwitchingConfig, seed: Seed, path: u64) -> Self {
        let rng_factory = RngFactory::chacha(seed.derive(StreamId(path)));
        Self {
            config,
            index: 0,
            rng_factory,
        }
    }

    pub fn current(&self) -> &str {
        &self.config.states[self.index]
    }

    pub fn effect(&self) -> Option<&RegimeEffectConfig> {
        self.config.effects.get(self.current())
    }

    pub fn advance(&mut self, day: usize) {
        let mut rng = self.rng_factory.stream(StreamId(day as u64)).into_chacha();
        let row = &self.config.transition[self.index];
        let draw: f64 = rng.gen();
        let mut cumulative = 0.0;
        for (i, prob) in row.iter().enumerate() {
            cumulative += *prob;
            if draw <= cumulative {
                self.index = i;
                return;
            }
        }
        self.index = row.len() - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regime_switching_cycles() {
        let config = RegimeSwitchingConfig {
            states: vec!["benign".into(), "tight".into()],
            transition: vec![vec![0.5, 0.5], vec![0.5, 0.5]],
            effects: HashMap::new(),
        };
        let mut chain = RegimeChain::new(config, Seed::new(7), 0);
        chain.advance(0);
        assert!(chain.current() == "benign" || chain.current() == "tight");
    }
}
