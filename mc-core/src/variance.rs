use serde::{Deserialize, Serialize};

/// Declarative configuration for variance reduction strategies.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct VarianceReductionOptions {
    pub antithetic: bool,
    pub sobol: bool,
    pub control_variates: Vec<String>,
}

/// Describes a single control variate adjustment.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ControlVariate {
    pub name: String,
    pub coefficient: f64,
    pub expected_value: f64,
}

impl ControlVariate {
    pub fn apply(&self, observed: f64, control_sample: f64) -> f64 {
        observed - self.coefficient * (control_sample - self.expected_value)
    }
}

/// Applies all configured control variates sequentially.
pub fn apply_control_variates(value: f64, variates: &[ControlVariate], samples: &[f64]) -> f64 {
    let mut adjusted = value;
    for (vari, sample) in variates.iter().zip(samples.iter()) {
        adjusted = vari.apply(adjusted, *sample);
    }
    adjusted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_variates_shift() {
        let variate = ControlVariate {
            name: "trend".into(),
            coefficient: 0.5,
            expected_value: 1.0,
        };
        let adjusted = apply_control_variates(2.0, &[variate], &[1.2]);
        assert!((adjusted - 1.9).abs() < 1e-6);
    }
}
