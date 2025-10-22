use std::collections::VecDeque;

use mc_core::rng::{RngFactory, Seed, StreamId};
use rand::seq::SliceRandom;
use rand::Rng;
use rand_distr::{Distribution, Normal, Poisson, StudentT};
use serde::{Deserialize, Serialize};

use crate::domain::money::Money;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RevenueModelConfig {
    SeasonalJumpGbm {
        base: DriftVol,
        jumps: JumpConfig,
        seasonality: Seasonality,
    },
    StudentTAr {
        df: f64,
        phi: f64,
        scale: f64,
        seasonality: Seasonality,
    },
    BlockBootstrap {
        receipts: Vec<Money>,
        block_length: usize,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftVol {
    pub mu_pa: f64,
    pub sigma_pa: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JumpConfig {
    pub lambda_pa: f64,
    pub mean: f64,
    pub std: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Seasonality {
    pub monthly_factors: Vec<f64>,
}

impl Seasonality {
    pub fn factor_for_day(&self, day_index: usize) -> f64 {
        if self.monthly_factors.is_empty() {
            return 1.0;
        }
        let month_index = (day_index / 30) % self.monthly_factors.len();
        self.monthly_factors[month_index]
    }
}

pub enum RevenueProcess {
    SeasonalJump(SeasonalJumpGbm),
    StudentT(StudentTArProcess),
    Bootstrap(BlockBootstrapProcess),
}

impl RevenueProcess {
    pub fn next_amount(&mut self, day: usize, rng: &mut rand_chacha::ChaCha20Rng) -> Money {
        match self {
            RevenueProcess::SeasonalJump(model) => model.next(day, rng),
            RevenueProcess::StudentT(model) => model.next(day, rng),
            RevenueProcess::Bootstrap(model) => model.next(day, rng),
        }
    }
}

pub fn build_revenue_process(
    config: &RevenueModelConfig,
    seed: Seed,
    path_index: u64,
) -> RevenueProcess {
    let factory = RngFactory::chacha(seed);
    let mut rng = factory.stream(StreamId(path_index)).into_chacha();
    match config {
        RevenueModelConfig::SeasonalJumpGbm {
            base,
            jumps,
            seasonality,
        } => RevenueProcess::SeasonalJump(SeasonalJumpGbm::new(
            base.clone(),
            jumps.clone(),
            seasonality.clone(),
            &mut rng,
        )),
        RevenueModelConfig::StudentTAr {
            df,
            phi,
            scale,
            seasonality,
        } => RevenueProcess::StudentT(StudentTArProcess::new(
            *df,
            *phi,
            *scale,
            seasonality.clone(),
        )),
        RevenueModelConfig::BlockBootstrap {
            receipts,
            block_length,
        } => RevenueProcess::Bootstrap(BlockBootstrapProcess::new(
            receipts.clone(),
            *block_length,
            &mut rng,
        )),
    }
}

#[derive(Debug, Clone)]
pub struct SeasonalJumpGbm {
    drift: f64,
    vol: f64,
    jump_lambda: f64,
    jump_mean: f64,
    jump_std: f64,
    level: f64,
    seasonality: Seasonality,
}

impl SeasonalJumpGbm {
    fn new(
        base: DriftVol,
        jump: JumpConfig,
        seasonality: Seasonality,
        rng: &mut rand_chacha::ChaCha20Rng,
    ) -> Self {
        let level = 1.0 + rng.gen::<f64>();
        Self {
            drift: base.mu_pa / 252.0,
            vol: base.sigma_pa / 252f64.sqrt(),
            jump_lambda: jump.lambda_pa / 252.0,
            jump_mean: jump.mean,
            jump_std: jump.std,
            level,
            seasonality,
        }
    }

    fn next(&mut self, day: usize, rng: &mut rand_chacha::ChaCha20Rng) -> Money {
        let normal = Normal::new(self.drift, self.vol.max(1e-6)).unwrap();
        let jump_poisson = Poisson::new(self.jump_lambda.max(1e-6)).unwrap();
        let jump_count = jump_poisson.sample(rng);
        let jump_size = if jump_count > 0.0 {
            let jump_dist = Normal::new(self.jump_mean, self.jump_std.max(1e-6)).unwrap();
            jump_dist.sample(rng) * jump_count
        } else {
            0.0
        };
        let shock = normal.sample(rng) + jump_size;
        self.level *= (1.0 + shock).max(0.0);
        let amount = self.level * self.seasonality.factor_for_day(day);
        Money::from(amount * 1_000.0)
    }
}

#[derive(Debug, Clone)]
pub struct StudentTArProcess {
    df: f64,
    phi: f64,
    scale: f64,
    last: f64,
    seasonality: Seasonality,
}

impl StudentTArProcess {
    fn new(df: f64, phi: f64, scale: f64, seasonality: Seasonality) -> Self {
        Self {
            df,
            phi,
            scale,
            last: 0.0,
            seasonality,
        }
    }

    fn next(&mut self, day: usize, rng: &mut rand_chacha::ChaCha20Rng) -> Money {
        let dist = StudentT::new(self.df).unwrap();
        let shock = dist.sample(rng) * self.scale;
        let value = self.phi * self.last + shock;
        self.last = value;
        let base = (1.0 + value).max(0.0);
        Money::from(base * self.seasonality.factor_for_day(day) * 800.0)
    }
}

#[derive(Debug, Clone)]
pub struct BlockBootstrapProcess {
    receipts: Vec<Money>,
    block_length: usize,
    window: VecDeque<Money>,
}

impl BlockBootstrapProcess {
    fn new(receipts: Vec<Money>, block_length: usize, rng: &mut rand_chacha::ChaCha20Rng) -> Self {
        let mut window = VecDeque::with_capacity(block_length.max(1));
        for _ in 0..block_length {
            let sample = receipts.choose(rng).cloned().unwrap_or_else(Money::zero);
            window.push_back(sample);
        }
        Self {
            receipts,
            block_length: block_length.max(1),
            window,
        }
    }

    fn next(&mut self, _day: usize, rng: &mut rand_chacha::ChaCha20Rng) -> Money {
        if self.window.len() >= self.block_length {
            self.window.pop_front();
        }
        let draw = self
            .receipts
            .choose(rng)
            .cloned()
            .unwrap_or_else(Money::zero);
        self.window.push_back(draw);
        draw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revenue_process_repro() {
        let config = RevenueModelConfig::SeasonalJumpGbm {
            base: DriftVol {
                mu_pa: 0.1,
                sigma_pa: 0.3,
            },
            jumps: JumpConfig {
                lambda_pa: 1.2,
                mean: -0.1,
                std: 0.05,
            },
            seasonality: Seasonality {
                monthly_factors: vec![1.0; 12],
            },
        };
        let mut path_a = build_revenue_process(&config, Seed::new(1), 0);
        let mut path_b = build_revenue_process(&config, Seed::new(1), 0);
        let mut rng_a = RngFactory::chacha(Seed::new(1))
            .stream(StreamId(0))
            .into_chacha();
        let mut rng_b = RngFactory::chacha(Seed::new(1))
            .stream(StreamId(0))
            .into_chacha();
        for day in 0..10 {
            let a = path_a.next_amount(day, &mut rng_a);
            let b = path_b.next_amount(day, &mut rng_b);
            assert_eq!(a, b);
        }
    }
}
