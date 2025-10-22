use serde::{Deserialize, Serialize};

/// Streaming statistics using Welford's algorithm.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningStats {
    count: u64,
    mean: f64,
    m2: f64,
}

impl Default for RunningStats {
    fn default() -> Self {
        Self {
            count: 0,
            mean: 0.0,
            m2: 0.0,
        }
    }
}

impl RunningStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, value: f64) {
        self.count += 1;
        let delta = value - self.mean;
        self.mean += delta / self.count as f64;
        let delta2 = value - self.mean;
        self.m2 += delta * delta2;
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    pub fn mean(&self) -> Option<f64> {
        if self.count > 0 {
            Some(self.mean)
        } else {
            None
        }
    }

    pub fn variance(&self) -> Option<f64> {
        if self.count > 1 {
            Some(self.m2 / (self.count - 1) as f64)
        } else {
            None
        }
    }

    pub fn std_dev(&self) -> Option<f64> {
        self.variance().map(|var| var.sqrt())
    }
}

/// Simple quantile estimator storing samples. Suitable for moderate path counts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuantileEstimator {
    samples: Vec<f64>,
}

impl QuantileEstimator {
    pub fn push(&mut self, value: f64) {
        self.samples.push(value);
    }

    pub fn quantile(&mut self, probability: f64) -> Option<f64> {
        if self.samples.is_empty() {
            return None;
        }
        self.samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let rank = ((self.samples.len() - 1) as f64 * probability).floor() as usize;
        self.samples.get(rank).copied()
    }

    pub fn cvar(&mut self, alpha: f64) -> Option<f64> {
        if self.samples.is_empty() {
            return None;
        }
        self.samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let cutoff = ((self.samples.len() as f64) * alpha).ceil() as usize;
        if cutoff == 0 {
            return self.samples.first().copied();
        }
        let slice = &self.samples[..cutoff.min(self.samples.len())];
        Some(slice.iter().copied().sum::<f64>() / slice.len() as f64)
    }
}

/// Computes drawdown series metrics.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DrawdownMetrics {
    pub max_drawdown: f64,
    pub time_underwater: u32,
}

impl DrawdownMetrics {
    pub fn update_from_series(series: &[f64]) -> Self {
        let mut peak = f64::NEG_INFINITY;
        let mut max_drawdown = 0.0;
        let mut current_underwater = 0;
        let mut longest_underwater = 0;
        for &value in series {
            if value > peak {
                peak = value;
                if current_underwater > longest_underwater {
                    longest_underwater = current_underwater;
                }
                current_underwater = 0;
            } else {
                current_underwater += 1;
                let drawdown = peak - value;
                if drawdown > max_drawdown {
                    max_drawdown = drawdown;
                }
            }
        }
        if current_underwater > longest_underwater {
            longest_underwater = current_underwater;
        }
        Self {
            max_drawdown,
            time_underwater: longest_underwater,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_stats_basic() {
        let mut stats = RunningStats::new();
        stats.push(1.0);
        stats.push(2.0);
        stats.push(3.0);
        assert_eq!(stats.count(), 3);
        assert_eq!(stats.mean().unwrap(), 2.0);
    }

    #[test]
    fn quantile_estimator() {
        let mut estimator = QuantileEstimator::default();
        for value in [1.0, 2.0, 3.0, 4.0] {
            estimator.push(value);
        }
        assert_eq!(estimator.quantile(0.5).unwrap(), 2.0);
    }

    #[test]
    fn drawdown_metrics() {
        let series = [10.0, 9.0, 8.0, 11.0, 9.0];
        let metrics = DrawdownMetrics::update_from_series(&series);
        assert!(metrics.max_drawdown > 2.0 - 1e-6);
        assert!(metrics.time_underwater >= 1);
    }
}
