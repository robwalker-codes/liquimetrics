use mc_core::rng::{RngFactory, Seed, StreamId};
use rand_distr::{ChiSquared, Distribution, Normal};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyConfig {
    pub copula: CopulaKind,
    pub factors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CopulaKind {
    Gaussian { corr: Vec<Vec<f64>> },
    T { df: f64, corr: Vec<Vec<f64>> },
}

pub struct CopulaSampler {
    config: DependencyConfig,
    chol: Vec<Vec<f64>>,
    seed: Seed,
}

impl CopulaSampler {
    pub fn new(config: DependencyConfig, seed: Seed) -> Self {
        let corr = config.correlation();
        let chol = cholesky(&corr);
        Self { config, chol, seed }
    }

    pub fn sample(&self, path: u64, day: usize) -> Vec<f64> {
        let factory = RngFactory::chacha(self.seed);
        let mut rng = factory
            .stream(StreamId(path << 32 | day as u64))
            .into_chacha();
        match &self.config.copula {
            CopulaKind::Gaussian { .. } => gaussian_sample(&mut rng, &self.chol),
            CopulaKind::T { df, .. } => student_t_sample(&mut rng, &self.chol, *df),
        }
    }
}

impl DependencyConfig {
    pub fn correlation(&self) -> Vec<Vec<f64>> {
        match &self.copula {
            CopulaKind::Gaussian { corr } | CopulaKind::T { corr, .. } => corr.clone(),
        }
    }
}

fn gaussian_sample(rng: &mut rand_chacha::ChaCha20Rng, chol: &[Vec<f64>]) -> Vec<f64> {
    let normal = Normal::new(0.0, 1.0).unwrap();
    let mut z: Vec<f64> = (0..chol.len()).map(|_| normal.sample(rng)).collect();
    apply_cholesky(chol, &mut z);
    z
}

fn student_t_sample(rng: &mut rand_chacha::ChaCha20Rng, chol: &[Vec<f64>], df: f64) -> Vec<f64> {
    let normal = Normal::new(0.0, 1.0).unwrap();
    let gamma = ChiSquared::new(df).unwrap();
    let mut z: Vec<f64> = (0..chol.len()).map(|_| normal.sample(rng)).collect();
    apply_cholesky(chol, &mut z);
    let scale = (df / gamma.sample(rng)).sqrt();
    z.iter_mut().for_each(|v| *v *= scale);
    z
}

fn apply_cholesky(chol: &[Vec<f64>], values: &mut [f64]) {
    let mut out = vec![0.0; values.len()];
    for (i, (row, out_value)) in chol.iter().zip(out.iter_mut()).enumerate() {
        let sum = row
            .iter()
            .zip(values.iter())
            .take(i + 1)
            .fold(0.0, |acc, (coef, value)| acc + coef * value);
        *out_value = sum;
    }
    values.copy_from_slice(&out);
}

fn cholesky(matrix: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = matrix.len();
    let mut lower = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = matrix[i][j];
            for k in 0..j {
                sum -= lower[i][k] * lower[j][k];
            }
            if i == j {
                lower[i][j] = sum.max(0.0).sqrt();
            } else {
                lower[i][j] = sum / lower[j][j];
            }
        }
    }
    lower
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cholesky_positive() {
        let corr = vec![vec![1.0, 0.5], vec![0.5, 1.0]];
        let chol = cholesky(&corr);
        assert!(chol[0][0] > 0.0);
    }
}
