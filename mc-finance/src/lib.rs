//! Financial domain models and simulation engine for CashFlow@Risk.

pub mod domain;
pub mod models;
pub mod sim;

use thiserror::Error;

pub use domain::{config::SimulationConfig, money::Money};
pub use sim::engine::{SimulationEngine, SimulationOutput};
pub use sim::metrics::{PathMetrics, SummaryMetrics};

#[derive(Debug, Error)]
pub enum FinanceError {
    #[error("thread pool build failed: {0}")]
    ThreadPool(#[from] rayon::ThreadPoolBuildError),
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
}

/// Convenience helper for running a simulation directly from a configuration.
pub fn run_simulation(config: SimulationConfig) -> Result<SimulationOutput, FinanceError> {
    SimulationEngine::new(config).run()
}
