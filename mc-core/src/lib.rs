//! Core Monte Carlo utilities shared across the Liquimetrics workspace.

pub mod lhs;
pub mod rng;
pub mod sobol;
pub mod stats;
pub mod timegrid;
pub mod variance;

pub use lhs::LatinHypercube;
pub use rng::{DeterministicRng, RngFactory, Seed, StreamId};
pub use sobol::SobolSampler;
pub use stats::{DrawdownMetrics, QuantileEstimator, RunningStats};
pub use timegrid::{BusinessDayCalendar, DayInfo, TimeGrid};
pub use variance::{apply_control_variates, ControlVariate, VarianceReductionOptions};

/// Convenient result alias for the core crate.
pub type Result<T> = std::result::Result<T, crate::rng::RngError>;
