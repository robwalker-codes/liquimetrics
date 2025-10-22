use criterion::{criterion_group, criterion_main, Criterion};
use mc_finance::domain::config::{CalendarConfig, SimulationConfig, Threading};
use mc_finance::domain::credit::{CreditLineConfig, RepayPolicy};
use mc_finance::domain::money::Money;
use mc_finance::models::expenses::ExpenseModelConfig;
use mc_finance::models::revenue::{DriftVol, JumpConfig, RevenueModelConfig, Seasonality};
use mc_finance::SimulationEngine;

fn bench_engine(c: &mut Criterion) {
    c.bench_function("engine_small", |b| {
        let config = SimulationConfig {
            horizon_days: 30,
            n_paths: 512,
            seed: 99,
            calendar: CalendarConfig {
                start: chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
                weekends_are_business_days: false,
                holidays: vec![],
            },
            initial_cash: Money::from(100_000.0),
            credit_line: CreditLineConfig {
                limit: Money::from(200_000.0),
                rate_pa: 0.08,
                commitment_fee_pa: 0.01,
                repay_policy: RepayPolicy::SurplusSweep,
            },
            covenants: vec![],
            revenue_model: RevenueModelConfig::SeasonalJumpGbm {
                base: DriftVol {
                    mu_pa: 0.05,
                    sigma_pa: 0.2,
                },
                jumps: JumpConfig {
                    lambda_pa: 0.3,
                    mean: -0.05,
                    std: 0.05,
                },
                seasonality: Seasonality {
                    monthly_factors: vec![1.0; 12],
                },
            },
            expense_model: ExpenseModelConfig {
                fixed_monthly: vec![Money::from(60_000.0)],
                variable_rate_of_revenue: 0.4,
                lumpy: vec![],
                indexation_cpi_pa: 0.02,
            },
            dependencies: None,
            regime_switching: None,
            variance_reduction: None,
            threads: Threading::Auto,
        };
        b.iter(|| {
            let engine = SimulationEngine::new(config.clone());
            engine.run().unwrap();
        });
    });
}

criterion_group!(benches, bench_engine);
criterion_main!(benches);
