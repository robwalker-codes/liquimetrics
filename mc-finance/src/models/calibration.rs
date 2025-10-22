/// Estimates monthly seasonality factors from historical receipts.
pub fn estimate_seasonality(monthly: &[f64]) -> Vec<f64> {
    if monthly.is_empty() {
        return vec![1.0; 12];
    }
    let mean: f64 = monthly.iter().sum::<f64>() / monthly.len() as f64;
    monthly.iter().map(|value| value / mean).collect()
}

/// Fits a Student-t distribution scale parameter by matching sample variance.
pub fn fit_student_t_scale(residuals: &[f64], df: f64) -> f64 {
    if residuals.is_empty() {
        return 1.0;
    }
    let mean = residuals.iter().sum::<f64>() / residuals.len() as f64;
    let variance =
        residuals.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / residuals.len() as f64;
    let factor = df / (df - 2.0);
    (variance / factor).sqrt()
}

/// Estimates the linear correlation matrix between factors.
pub fn estimate_correlation(samples: &[Vec<f64>]) -> Vec<Vec<f64>> {
    if samples.is_empty() {
        return vec![vec![1.0]];
    }
    let dim = samples[0].len();
    let mut corr = vec![vec![0.0; dim]; dim];
    for (i, row) in corr.iter_mut().enumerate() {
        for (j, value) in row.iter_mut().enumerate() {
            *value = pearson(samples, i, j);
        }
    }
    corr
}

fn pearson(samples: &[Vec<f64>], i: usize, j: usize) -> f64 {
    let n = samples.len() as f64;
    let mean_i = samples.iter().map(|row| row[i]).sum::<f64>() / n;
    let mean_j = samples.iter().map(|row| row[j]).sum::<f64>() / n;
    let mut cov = 0.0;
    let mut var_i = 0.0;
    let mut var_j = 0.0;
    for row in samples {
        let di = row[i] - mean_i;
        let dj = row[j] - mean_j;
        cov += di * dj;
        var_i += di * di;
        var_j += dj * dj;
    }
    let denom = (var_i * var_j).sqrt();
    if denom == 0.0 {
        0.0
    } else {
        cov / denom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seasonality_normalised() {
        let factors = estimate_seasonality(&[1.0, 2.0, 3.0]);
        assert!((factors.iter().sum::<f64>() - 3.0).abs() < 1e-6);
    }
}
