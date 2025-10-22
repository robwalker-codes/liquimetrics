use serde::{Deserialize, Serialize};

use super::money::Money;

/// Runtime context provided to covenant checks.
#[derive(Debug, Clone, Copy, Default)]
pub struct CovenantContext {
    pub cash: Money,
    pub interest_paid: Money,
    pub ebitda: Money,
    pub net_debt: Money,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum CovenantConfig {
    #[serde(rename = "min_cash")]
    MinCash { name: String, threshold: Money },
    #[serde(rename = "interest_cover")]
    InterestCover { name: String, min: f64 },
    #[serde(rename = "net_debt_ebitda")]
    NetDebtToEbitda { name: String, max: f64 },
    #[serde(rename = "custom")]
    Custom { name: String, description: String },
}

/// Covenant rule representation.
#[derive(Debug, Clone)]
pub struct CovenantRule {
    pub name: String,
    pub kind: CovenantRuleKind,
}

#[derive(Debug, Clone)]
pub enum CovenantRuleKind {
    MinCash { threshold: Money },
    InterestCover { min: f64 },
    NetDebtToEbitda { max: f64 },
    CustomAlwaysPass,
}

impl CovenantRule {
    pub fn from_config(config: &CovenantConfig) -> Self {
        match config {
            CovenantConfig::MinCash { name, threshold } => Self {
                name: name.clone(),
                kind: CovenantRuleKind::MinCash {
                    threshold: *threshold,
                },
            },
            CovenantConfig::InterestCover { name, min } => Self {
                name: name.clone(),
                kind: CovenantRuleKind::InterestCover { min: *min },
            },
            CovenantConfig::NetDebtToEbitda { name, max } => Self {
                name: name.clone(),
                kind: CovenantRuleKind::NetDebtToEbitda { max: *max },
            },
            CovenantConfig::Custom { name, .. } => Self {
                name: name.clone(),
                kind: CovenantRuleKind::CustomAlwaysPass,
            },
        }
    }

    pub fn check(&self, context: &CovenantContext) -> bool {
        match &self.kind {
            CovenantRuleKind::MinCash { threshold } => context.cash >= *threshold,
            CovenantRuleKind::InterestCover { min } => {
                if context.interest_paid == Money::zero() {
                    true
                } else {
                    let ratio = context.ebitda.amount() / context.interest_paid.amount();
                    ratio >= Decimal::from_f64(*min).unwrap_or_default()
                }
            }
            CovenantRuleKind::NetDebtToEbitda { max } => {
                if context.ebitda.amount().is_zero() {
                    true
                } else {
                    let ratio = context.net_debt.amount() / context.ebitda.amount();
                    ratio <= Decimal::from_f64(*max).unwrap_or_default()
                }
            }
            CovenantRuleKind::CustomAlwaysPass => true,
        }
    }
}

use rust_decimal::prelude::FromPrimitive;
use rust_decimal::Decimal;

#[derive(Debug, Clone, Default)]
pub struct CovenantState {
    pub breaches: Vec<CovenantBreach>,
}

#[derive(Debug, Clone)]
pub struct CovenantBreach {
    pub name: String,
    pub day: usize,
}

impl CovenantState {
    pub fn record(&mut self, name: &str, day: usize) {
        if !self.breaches.iter().any(|breach| breach.name == name) {
            self.breaches.push(CovenantBreach {
                name: name.to_string(),
                day,
            });
        }
    }

    pub fn earliest_breach(&self) -> Option<&CovenantBreach> {
        self.breaches.iter().min_by_key(|b| b.day)
    }

    pub fn breached(&self) -> bool {
        !self.breaches.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    #[test]
    fn min_cash_covenant() {
        let rule = CovenantRule::from_config(&CovenantConfig::MinCash {
            name: "min".into(),
            threshold: Money::from(Decimal::from(10)),
        });
        let context = CovenantContext {
            cash: Money::from(Decimal::from(11)),
            ..Default::default()
        };
        assert!(rule.check(&context));
    }
}
