# Liquimetrics CashFlow@Risk

Liquimetrics is a library-first Monte Carlo engine for analysing small and medium enterprise liquidity runway and covenant resilience. It delivers deterministic reproducibility, explicit seed control, and variance-reduction techniques while keeping clean Rust APIs at its core.

## Installation

This repository is a Cargo workspace. Once published, the CLI can be installed with:

```bash
cargo install mcrun
```

For local development clone the repo and run the commands below from the workspace root.

## Quick start

Run the baseline simulation with the provided YAML configuration:

```bash
cargo run -p mc-cli -- simulate --config mc-cli/configs/baseline.yml --out target/sim-baseline
```

The command produces:

- `path_metrics.csv` – per-path statistics
- `path_metrics.parquet` – Arrow-compatible parquet export
- `summary.csv` – aggregate percentile table
- `report.md` – human-readable Markdown report with key metrics and ASCII sparkline

### Example YAML

```yaml
horizon_days: 120
n_paths: 1024
seed: 42
calendar:
  start: 2024-01-01
  weekends_are_business_days: false
  holidays: []
initial_cash: "750000.00"
credit_line:
  limit: "500000.00"
  rate_pa: 0.11
  commitment_fee_pa: 0.01
  repay_policy: surplus_sweep
# … see mc-cli/configs/baseline.yml for the full example
```

### Reproducibility

All random draws derive from explicit seeds with deterministic stream splitting. Re-running the same configuration (or WebAssembly demo) with the same seed reproduces identical Monte Carlo paths and statistics.

### Interpreting outputs

- **Runway days distribution**: percentile estimates (P5/P50/P95) for the date when cash plus credit capacity is exhausted.
- **Covenant breach probability**: likelihood of any configured covenant being tripped during the horizon.
- **Cash shortfall CVaR(5%)**: expected shortfall conditional on the worst 5% cash outcomes.
- **Suggested buffer capital**: additional liquidity required to push breach probability below 5%.

## Workspace layout

- `mc-core` – core Monte Carlo utilities (Sobol sequences, Latin Hypercube, variance reduction, stats).
- `mc-finance` – domain models for cash-flow simulation, credit lines, covenants, and regime switching.
- `mc-cli` – the `mcrun` command line application for YAML-driven batch simulations.
- `mc-web` – WebAssembly bindings with a Svelte demo for interactive exploration.
- `docs/` – mdBook-ready mathematical notes (scaffold).

## Testing and quality gates

```bash
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
```

Benchmarks live under `mc-core/benches` and `mc-finance/benches`. Property tests use `proptest` and snapshot assertions via `insta` for golden coverage.

## Documentation

An mdBook scaffold is provided in `docs/` to extend with model assumptions and calibration methodology.

