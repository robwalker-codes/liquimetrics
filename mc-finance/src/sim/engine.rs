use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::domain::{
    config::SimulationConfig,
    covenant::CovenantRule,
    credit::{CreditLineConfig, CreditLineState, RepayPolicy},
    money::Money,
};
use crate::models::{
    copula::{CopulaSampler, DependencyConfig},
    expenses::{ExpenseModelConfig, ExpenseProcess},
    regime::{RegimeChain, RegimeSwitchingConfig},
    revenue::{build_revenue_process, RevenueModelConfig},
};
use crate::sim::{
    metrics::{PathMetrics, SummaryMetrics},
    path::PathState,
};
use crate::FinanceError;
use mc_core::{
    rng::{RngFactory, Seed, StreamId},
    timegrid::TimeGrid,
};
use rust_decimal::prelude::ToPrimitive;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationOutput {
    pub path_metrics: Vec<PathMetrics>,
    pub summary: SummaryMetrics,
}

pub struct SimulationEngine {
    config: SimulationConfig,
}

impl SimulationEngine {
    pub fn new(config: SimulationConfig) -> Self {
        Self { config }
    }

    pub fn run(&self) -> Result<SimulationOutput, FinanceError> {
        let calendar = self.config.calendar.build_calendar();
        let time_grid = TimeGrid::new(
            self.config.calendar.start,
            self.config.horizon_days,
            calendar,
        );
        let base_seed = Seed::new(self.config.seed);
        let revenue_config = self.config.revenue_model.clone();
        let expense_config = self.config.expense_model.clone();
        let credit_config = self.config.credit_line.clone();
        let covenants: Vec<CovenantRule> = self
            .config
            .covenants
            .iter()
            .map(CovenantRule::from_config)
            .collect();
        let dependency = self.config.dependencies.clone();
        let regime_config = self.config.regime_switching.clone();

        let inputs = PathInputs {
            time_grid: &time_grid,
            seed: base_seed,
            revenue_config: &revenue_config,
            expense_config: &expense_config,
            credit_config: &credit_config,
            covenants: &covenants,
            dependency: dependency.as_ref(),
            regime_config: regime_config.as_ref(),
            initial_cash: self.config.initial_cash,
        };

        let path_runner = || -> Vec<PathMetrics> {
            (0..self.config.n_paths)
                .into_par_iter()
                .map(|path_index| simulate_path(path_index, &inputs))
                .collect()
        };

        let path_metrics = match self.config.threads.threads() {
            Some(n) => {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(n).build()?;
                pool.install(path_runner)
            }
            None => path_runner(),
        };

        let summary = SummaryMetrics::from_paths(&path_metrics);
        Ok(SimulationOutput {
            path_metrics,
            summary,
        })
    }
}

#[derive(Clone, Copy)]
struct PathInputs<'a> {
    time_grid: &'a TimeGrid,
    seed: Seed,
    revenue_config: &'a RevenueModelConfig,
    expense_config: &'a ExpenseModelConfig,
    credit_config: &'a CreditLineConfig,
    covenants: &'a [CovenantRule],
    dependency: Option<&'a DependencyConfig>,
    regime_config: Option<&'a RegimeSwitchingConfig>,
    initial_cash: Money,
}

fn simulate_path(path_index: usize, inputs: &PathInputs<'_>) -> PathMetrics {
    let mut revenue_process = build_revenue_process(
        inputs.revenue_config,
        inputs.seed.derive(StreamId(10)),
        path_index as u64,
    );
    let expense_process = ExpenseProcess::new(inputs.expense_config.clone());
    let mut path_state = PathState::new(
        inputs.initial_cash,
        CreditLineState::new(inputs.credit_config.clone()),
        inputs.covenants.to_vec(),
    );
    let horizon = inputs.time_grid.iter().count();
    let mut runway = horizon;
    let mut revenue_rng = RngFactory::chacha(inputs.seed.derive(StreamId(11)))
        .stream(StreamId(path_index as u64))
        .into_chacha();
    let copula_sampler = inputs
        .dependency
        .map(|cfg| CopulaSampler::new(cfg.clone(), inputs.seed.derive(StreamId(20))));
    let mut regime_chain = inputs.regime_config.map(|cfg| {
        RegimeChain::new(
            cfg.clone(),
            inputs.seed.derive(StreamId(30)),
            path_index as u64,
        )
    });

    for day in inputs.time_grid.iter() {
        if let Some(chain) = &mut regime_chain {
            chain.advance(day.index);
        }
        let mut revenue = revenue_process.next_amount(day.index, &mut revenue_rng);
        if let Some(sampler) = &copula_sampler {
            let draws = sampler.sample(path_index as u64, day.index);
            if let Some(first) = draws.first() {
                let factor = 1.0 + *first * 0.05;
                revenue = Money::from(revenue.amount().to_f64().unwrap_or_default() * factor);
            }
        }
        if let Some(chain) = &regime_chain {
            if let Some(effect) = chain.effect() {
                if let Some(scale) = effect.volatility_scale {
                    revenue = Money::from(revenue.amount().to_f64().unwrap_or_default() * scale);
                }
            }
        }
        let expenses = expense_process.next(day.index, revenue);
        let net = revenue - expenses;
        path_state.ebitda += net;
        path_state.apply_cash_flow(net);
        path_state.ensure_liquidity();
        path_state.accrue_interest();
        if inputs.credit_config.repay_policy == RepayPolicy::SurplusSweep {
            path_state.sweep_surplus();
        }
        path_state.update_covenants(day.index);
        let available = path_state.credit.available();
        if runway == horizon && path_state.cash + available <= Money::zero() {
            runway = day.index;
        }
    }

    path_state.metrics(path_index, runway)
}
