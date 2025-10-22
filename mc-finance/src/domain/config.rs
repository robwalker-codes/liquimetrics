use chrono::NaiveDate;
use mc_core::{timegrid::BusinessDayCalendar, variance::VarianceReductionOptions};
use serde::{Deserialize, Serialize};

use super::{covenant::CovenantConfig, credit::CreditLineConfig, money::Money};
use crate::models::{
    copula::DependencyConfig, expenses::ExpenseModelConfig, regime::RegimeSwitchingConfig,
    revenue::RevenueModelConfig,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationConfig {
    pub horizon_days: usize,
    pub n_paths: usize,
    pub seed: u64,
    pub calendar: CalendarConfig,
    pub initial_cash: Money,
    pub credit_line: CreditLineConfig,
    #[serde(default)]
    pub covenants: Vec<CovenantConfig>,
    pub revenue_model: RevenueModelConfig,
    pub expense_model: ExpenseModelConfig,
    #[serde(default)]
    pub dependencies: Option<DependencyConfig>,
    #[serde(default)]
    pub regime_switching: Option<RegimeSwitchingConfig>,
    #[serde(default)]
    pub variance_reduction: Option<VarianceReductionOptions>,
    #[serde(default)]
    pub threads: Threading,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarConfig {
    pub start: NaiveDate,
    #[serde(default)]
    pub weekends_are_business_days: bool,
    #[serde(default)]
    pub holidays: Vec<NaiveDate>,
}

impl CalendarConfig {
    pub fn build_calendar(&self) -> BusinessDayCalendar {
        BusinessDayCalendar {
            weekends_are_business_days: self.weekends_are_business_days,
            holidays: self.holidays.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Threading {
    #[default]
    Auto,
    Fixed(usize),
}

impl Threading {
    pub fn threads(&self) -> Option<usize> {
        match self {
            Threading::Auto => None,
            Threading::Fixed(n) => Some(*n),
        }
    }
}
