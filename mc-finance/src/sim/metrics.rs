use mc_core::stats::QuantileEstimator;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};

use crate::domain::money::Money;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathMetrics {
    pub path_index: usize,
    pub runway_days: usize,
    pub breached: bool,
    pub breach_day: Option<usize>,
    pub min_cash: Money,
    pub terminal_cash: Money,
    pub max_drawdown: Money,
    pub time_underwater: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryMetrics {
    pub breach_probability: f64,
    pub runway_p5: f64,
    pub runway_p50: f64,
    pub runway_p95: f64,
    pub cash_cvar_5: Money,
    pub recommended_buffer: Money,
}

impl SummaryMetrics {
    pub fn from_paths(paths: &[PathMetrics]) -> Self {
        let mut breach_count = 0usize;
        let mut runway_estimator = QuantileEstimator::default();
        let mut shortfalls = Vec::new();
        for metrics in paths {
            if metrics.breached {
                breach_count += 1;
            }
            runway_estimator.push(metrics.runway_days as f64);
            let shortfall = Money::zero() - metrics.min_cash;
            if shortfall > Money::zero() {
                shortfalls.push(shortfall);
            }
        }
        let breach_probability = breach_count as f64 / paths.len().max(1) as f64;
        let mut runway_copy = runway_estimator.clone();
        let runway_p5 = runway_copy.quantile(0.05).unwrap_or_default();
        let runway_p50 = runway_copy.quantile(0.50).unwrap_or_default();
        let runway_p95 = runway_copy.quantile(0.95).unwrap_or_default();
        let mut shortfall_estimator = QuantileEstimator::default();
        for shortfall in &shortfalls {
            shortfall_estimator.push(shortfall.amount().to_f64().unwrap_or_default());
        }
        let mut shortfall_copy = shortfall_estimator.clone();
        let cash_cvar_5 = shortfall_copy
            .cvar(0.05)
            .map(Money::from)
            .unwrap_or_else(Money::zero);
        let recommended_buffer = calculate_buffer(shortfalls, 0.05);
        Self {
            breach_probability,
            runway_p5,
            runway_p50,
            runway_p95,
            cash_cvar_5,
            recommended_buffer,
        }
    }
}

fn calculate_buffer(mut shortfalls: Vec<Money>, target: f64) -> Money {
    if shortfalls.is_empty() {
        return Money::zero();
    }
    shortfalls.sort();
    let index = ((shortfalls.len() as f64) * (1.0 - target)).ceil() as usize;
    shortfalls
        .get(index.min(shortfalls.len() - 1))
        .copied()
        .unwrap_or_else(Money::zero)
}
