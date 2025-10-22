use serde::{Deserialize, Serialize};

use crate::domain::money::Money;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenseModelConfig {
    #[serde(default)]
    pub fixed_monthly: Vec<Money>,
    #[serde(default)]
    pub variable_rate_of_revenue: f64,
    #[serde(default)]
    pub lumpy: Vec<LumpyExpense>,
    #[serde(default)]
    pub indexation_cpi_pa: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LumpyExpense {
    pub day: usize,
    pub amount: Money,
}

#[derive(Debug, Clone)]
pub struct ExpenseProcess {
    config: ExpenseModelConfig,
    inflation_daily: f64,
    fixed_daily: f64,
}

impl ExpenseProcess {
    pub fn new(config: ExpenseModelConfig) -> Self {
        let fixed_total: f64 = config
            .fixed_monthly
            .iter()
            .map(|m| m.amount().to_f64().unwrap())
            .sum();
        let fixed_daily = fixed_total / 30.0;
        let inflation_daily = (1.0 + config.indexation_cpi_pa).powf(1.0 / 365.0) - 1.0;
        Self {
            config,
            inflation_daily,
            fixed_daily,
        }
    }

    pub fn next(&self, day: usize, revenue: Money) -> Money {
        let mut base = self.fixed_daily * (1.0 + self.inflation_daily).powi(day as i32);
        base += revenue.amount().to_f64().unwrap() * self.config.variable_rate_of_revenue;
        let mut amount = Money::from(base);
        for lumpy in &self.config.lumpy {
            if lumpy.day == day {
                amount += lumpy.amount;
            }
        }
        amount
    }
}

use rust_decimal::prelude::ToPrimitive;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lumpy_expense_trigger() {
        let config = ExpenseModelConfig {
            fixed_monthly: vec![Money::from(1000.0)],
            variable_rate_of_revenue: 0.1,
            lumpy: vec![LumpyExpense {
                day: 2,
                amount: Money::from(500.0),
            }],
            indexation_cpi_pa: 0.02,
        };
        let process = ExpenseProcess::new(config);
        let rev = Money::from(1000.0);
        assert!(process.next(2, rev) > Money::from(500.0));
    }
}
