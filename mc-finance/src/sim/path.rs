use mc_core::stats::DrawdownMetrics;
use rust_decimal::prelude::ToPrimitive;

use crate::domain::{
    covenant::{CovenantContext, CovenantRule},
    credit::CreditLineState,
    money::Money,
    CovenantState,
};

#[derive(Debug, Clone)]
pub struct PathState {
    pub cash: Money,
    pub credit: CreditLineState,
    pub covenant_rules: Vec<CovenantRule>,
    pub covenant_state: CovenantState,
    pub cash_history: Vec<f64>,
    pub min_cash: Money,
    pub ebitda: Money,
    pub interest_paid: Money,
}

impl PathState {
    pub fn new(
        initial_cash: Money,
        credit: CreditLineState,
        covenant_rules: Vec<CovenantRule>,
    ) -> Self {
        Self {
            cash: initial_cash,
            credit,
            covenant_rules,
            covenant_state: CovenantState::default(),
            cash_history: vec![initial_cash.amount().to_f64().unwrap_or_default()],
            min_cash: initial_cash,
            ebitda: Money::zero(),
            interest_paid: Money::zero(),
        }
    }

    pub fn apply_cash_flow(&mut self, net_flow: Money) {
        self.cash += net_flow;
        if self.cash < self.min_cash {
            self.min_cash = self.cash;
        }
        self.cash_history
            .push(self.cash.amount().to_f64().unwrap_or_default());
    }

    pub fn accrue_interest(&mut self) -> Money {
        let interest = self.credit.daily_interest();
        self.cash -= interest;
        self.interest_paid += interest;
        if self.cash < self.min_cash {
            self.min_cash = self.cash;
        }
        self.cash_history
            .push(self.cash.amount().to_f64().unwrap_or_default());
        interest
    }

    pub fn ensure_liquidity(&mut self) {
        if self.cash < Money::zero() {
            let needed = -self.cash;
            let drawn = self.credit.draw(needed);
            self.cash += drawn;
            self.cash_history
                .push(self.cash.amount().to_f64().unwrap_or_default());
        }
    }

    pub fn sweep_surplus(&mut self) {
        if self.cash > Money::zero() {
            let repaid = self.credit.repay(self.cash);
            self.cash -= repaid;
        }
    }

    pub fn update_covenants(&mut self, day: usize) {
        let context = CovenantContext {
            cash: self.cash,
            interest_paid: self.interest_paid,
            ebitda: self.ebitda,
            net_debt: self.credit.utilisation - self.cash,
        };
        for rule in &self.covenant_rules {
            if !rule.check(&context) {
                self.covenant_state.record(&rule.name, day);
            }
        }
    }

    pub fn metrics(&self, path_index: usize, runway: usize) -> crate::sim::metrics::PathMetrics {
        let drawdown = DrawdownMetrics::update_from_series(&self.cash_history);
        let terminal_value = self.cash_history.last().copied().unwrap_or_default();
        crate::sim::metrics::PathMetrics {
            path_index,
            runway_days: runway,
            breached: self.covenant_state.breached(),
            breach_day: self.covenant_state.earliest_breach().map(|b| b.day),
            min_cash: self.min_cash,
            terminal_cash: Money::from(terminal_value),
            max_drawdown: Money::from(drawdown.max_drawdown),
            time_underwater: drawdown.time_underwater as usize,
        }
    }
}
