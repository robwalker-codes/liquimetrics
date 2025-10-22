use rust_decimal::prelude::FromPrimitive;
use serde::{Deserialize, Serialize};

use super::money::Money;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditLineConfig {
    pub limit: Money,
    pub rate_pa: f64,
    pub commitment_fee_pa: f64,
    #[serde(default = "default_repay_policy")]
    pub repay_policy: RepayPolicy,
}

fn default_repay_policy() -> RepayPolicy {
    RepayPolicy::SurplusSweep
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RepayPolicy {
    #[default]
    SurplusSweep,
    Fixed,
}

#[derive(Debug, Clone)]
pub struct CreditLineState {
    pub config: CreditLineConfig,
    pub utilisation: Money,
}

impl CreditLineState {
    pub fn new(config: CreditLineConfig) -> Self {
        Self {
            config,
            utilisation: Money::zero(),
        }
    }

    pub fn available(&self) -> Money {
        if self.utilisation >= self.config.limit {
            Money::zero()
        } else {
            self.config.limit - self.utilisation
        }
    }

    pub fn draw(&mut self, amount: Money) -> Money {
        let available = self.available();
        let draw_amount = amount.min(available);
        self.utilisation += draw_amount;
        draw_amount
    }

    pub fn repay(&mut self, amount: Money) -> Money {
        let repay_amount = amount.min(self.utilisation);
        self.utilisation -= repay_amount;
        repay_amount
    }

    pub fn daily_interest(&self) -> Money {
        let rate = self.config.rate_pa / 365.0;
        let factor = rust_decimal::Decimal::from_f64(rate).unwrap_or_default();
        Money::from(self.utilisation.amount() * factor)
    }
}
