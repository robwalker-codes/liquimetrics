use mc_finance::domain::config::{CalendarConfig, SimulationConfig, Threading};
use mc_finance::domain::covenant::CovenantConfig;
use mc_finance::domain::credit::{CreditLineConfig, RepayPolicy};
use mc_finance::domain::money::Money;
use mc_finance::models::expenses::{ExpenseModelConfig, LumpyExpense};
use mc_finance::models::revenue::{DriftVol, JumpConfig, RevenueModelConfig, Seasonality};
use mc_finance::run_simulation;

fn baseline_config(initial_cash: Money) -> SimulationConfig {
    SimulationConfig {
        horizon_days: 30,
        n_paths: 256,
        seed: 42,
        calendar: CalendarConfig {
            start: chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            weekends_are_business_days: false,
            holidays: vec![],
        },
        initial_cash,
        credit_line: CreditLineConfig {
            limit: Money::from(200_000.0),
            rate_pa: 0.08,
            commitment_fee_pa: 0.01,
            repay_policy: RepayPolicy::SurplusSweep,
        },
        covenants: vec![CovenantConfig::MinCash {
            name: "min_cash".into(),
            threshold: Money::from(10_000.0),
        }],
        revenue_model: RevenueModelConfig::SeasonalJumpGbm {
            base: DriftVol {
                mu_pa: 0.05,
                sigma_pa: 0.1,
            },
            jumps: JumpConfig {
                lambda_pa: 0.5,
                mean: -0.1,
                std: 0.05,
            },
            seasonality: Seasonality {
                monthly_factors: vec![1.0; 12],
            },
        },
        expense_model: ExpenseModelConfig {
            fixed_monthly: vec![Money::from(50_000.0)],
            variable_rate_of_revenue: 0.4,
            lumpy: vec![LumpyExpense {
                day: 10,
                amount: Money::from(5_000.0),
            }],
            indexation_cpi_pa: 0.02,
        },
        dependencies: None,
        regime_switching: None,
        variance_reduction: None,
        threads: Threading::Auto,
    }
}

#[test]
fn seed_reproducibility() {
    let config = baseline_config(Money::from(100_000.0));
    let result_a = run_simulation(config.clone()).unwrap();
    let result_b = run_simulation(config).unwrap();
    assert!(
        (result_a.summary.breach_probability - result_b.summary.breach_probability).abs() < 1e-9
    );
}

#[test]
fn more_initial_cash_is_better() {
    let config_low = baseline_config(Money::from(50_000.0));
    let config_high = baseline_config(Money::from(150_000.0));
    let result_low = run_simulation(config_low).unwrap();
    let result_high = run_simulation(config_high).unwrap();
    assert!(result_high.summary.breach_probability <= result_low.summary.breach_probability);
}
