use mc_finance::domain::config::{CalendarConfig, SimulationConfig, Threading};
use mc_finance::domain::credit::{CreditLineConfig, RepayPolicy};
use mc_finance::domain::money::Money;
use mc_finance::models::expenses::ExpenseModelConfig;
use mc_finance::models::revenue::{DriftVol, JumpConfig, RevenueModelConfig, Seasonality};
use mc_finance::run_simulation;

fn small_config() -> SimulationConfig {
    SimulationConfig {
        horizon_days: 10,
        n_paths: 32,
        seed: 7,
        calendar: CalendarConfig {
            start: chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            weekends_are_business_days: true,
            holidays: vec![],
        },
        initial_cash: Money::from(20_000.0),
        credit_line: CreditLineConfig {
            limit: Money::from(50_000.0),
            rate_pa: 0.1,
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
                lambda_pa: 0.2,
                mean: -0.05,
                std: 0.05,
            },
            seasonality: Seasonality {
                monthly_factors: vec![1.0; 12],
            },
        },
        expense_model: ExpenseModelConfig {
            fixed_monthly: vec![Money::from(10_000.0)],
            variable_rate_of_revenue: 0.3,
            lumpy: vec![],
            indexation_cpi_pa: 0.0,
        },
        dependencies: None,
        regime_switching: None,
        variance_reduction: None,
        threads: Threading::Auto,
    }
}

#[test]
fn golden_summary() {
    let result = run_simulation(small_config()).unwrap();
    let payload = serde_json::json!({
        "breach_probability": result.summary.breach_probability,
        "runway_p50": result.summary.runway_p50,
        "cash_cvar_5": result.summary.cash_cvar_5.to_string(),
    });
    insta::assert_json_snapshot!("small_summary", payload);
}
