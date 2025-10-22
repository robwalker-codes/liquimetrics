use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use arrow_array::{ArrayRef, BooleanArray, Int64Array, RecordBatch, StringArray};
use arrow_schema::{DataType, Field, Schema};
use clap::{Args, Parser, Subcommand};
use mc_finance::domain::config::{SimulationConfig, Threading};
use mc_finance::domain::money::Money;
use mc_finance::run_simulation;
use mc_finance::{PathMetrics, SummaryMetrics};
use num_traits::ToPrimitive;
use parquet::arrow::arrow_writer::ArrowWriter;
use parquet::file::properties::WriterProperties;
use serde::Serialize;
use tracing::info;

#[derive(Parser, Debug)]
#[command(author, version, about = "Monte Carlo CashFlow@Risk runner", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Run a simulation and emit detailed outputs.
    Simulate(RunArgs),
    /// Apply shocks to the configuration before running.
    Stress(StressArgs),
    /// Print documentation for the modelling stack.
    Explain,
}

#[derive(Args, Debug)]
struct RunArgs {
    #[arg(long)]
    config: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long)]
    seed: Option<u64>,
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Args, Debug)]
struct StressArgs {
    #[arg(long)]
    config: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long, value_parser = parse_shock, action = clap::ArgAction::Append)]
    shock: Vec<Shock>,
    #[arg(long)]
    seed: Option<u64>,
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Debug, Clone)]
struct Shock {
    factor: String,
    delta: f64,
}

fn parse_shock(input: &str) -> Result<Shock, String> {
    let parts: Vec<_> = input.splitn(2, '=').collect();
    if parts.len() != 2 {
        return Err("expected key=value".into());
    }
    let delta: f64 = parts[1]
        .parse()
        .map_err(|_| format!("invalid shock value: {}", parts[1]))?;
    Ok(Shock {
        factor: parts[0].to_string(),
        delta,
    })
}

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();
    match cli.command {
        Commands::Simulate(args) => {
            run_with_args(args.config, args.out, args.seed, args.threads, &[])
        }
        Commands::Stress(args) => {
            run_with_args(args.config, args.out, args.seed, args.threads, &args.shock)
        }
        Commands::Explain => {
            println!("CashFlow@Risk models cash receipts, expenses, credit drawdowns, and covenant monitoring.

Key components:
- Monte Carlo drivers with variance reduction and Sobol sampling
- Revenue models: jump-diffusion, Student-t AR(1), and block bootstrap
- Expense models with inflation, FX indexation, and lumpiness
- Credit line with utilisation, interest, and covenant checks
- Outputs include runway distribution, breach probability, CVaR, drawdowns, and buffer capital recommendations.");
            Ok(())
        }
    }
}

fn run_with_args(
    config_path: PathBuf,
    out_dir: PathBuf,
    seed_override: Option<u64>,
    threads_override: Option<usize>,
    shocks: &[Shock],
) -> Result<()> {
    let mut config = load_config(&config_path)?;
    if let Some(seed) = seed_override {
        config.seed = seed;
    }
    if let Some(threads) = threads_override {
        config.threads = Threading::Fixed(threads);
    }
    apply_shocks(&mut config, shocks);
    std::fs::create_dir_all(&out_dir).context("creating output directory")?;
    info!(
        paths = config.n_paths,
        horizon = config.horizon_days,
        "running simulation"
    );
    let result = run_simulation(config)?;
    write_csv(&out_dir.join("path_metrics.csv"), &result.path_metrics)?;
    write_summary_csv(&out_dir.join("summary.csv"), &result.summary)?;
    write_parquet(&out_dir.join("path_metrics.parquet"), &result.path_metrics)?;
    write_markdown_report(
        &out_dir.join("report.md"),
        &result.path_metrics,
        &result.summary,
    )?;
    Ok(())
}

fn load_config(path: &Path) -> Result<SimulationConfig> {
    let file = File::open(path).with_context(|| format!("failed to open config {:?}", path))?;
    let reader = BufReader::new(file);
    let config: SimulationConfig = serde_yaml::from_reader(reader).context("invalid YAML")?;
    Ok(config)
}

fn apply_shocks(config: &mut SimulationConfig, shocks: &[Shock]) {
    use mc_finance::models::revenue::RevenueModelConfig;
    for shock in shocks {
        match shock.factor.as_str() {
            "revenue" => match &mut config.revenue_model {
                RevenueModelConfig::SeasonalJumpGbm { seasonality, .. } => {
                    for factor in &mut seasonality.monthly_factors {
                        *factor *= 1.0 + shock.delta;
                    }
                }
                RevenueModelConfig::StudentTAr { seasonality, .. } => {
                    for factor in &mut seasonality.monthly_factors {
                        *factor *= 1.0 + shock.delta;
                    }
                }
                RevenueModelConfig::BlockBootstrap { receipts, .. } => {
                    for receipt in receipts {
                        let scaled =
                            receipt.amount().to_f64().unwrap_or_default() * (1.0 + shock.delta);
                        *receipt = Money::from(scaled);
                    }
                }
            },
            "fx" => {
                config.expense_model.variable_rate_of_revenue *= 1.0 + shock.delta;
            }
            _ => {}
        }
    }
}

fn write_csv(path: &Path, metrics: &[PathMetrics]) -> Result<()> {
    let mut writer = csv::Writer::from_path(path)?;
    for metric in metrics {
        writer.serialize(MetricRow::from(metric))?;
    }
    writer.flush()?;
    Ok(())
}

fn write_summary_csv(path: &Path, summary: &SummaryMetrics) -> Result<()> {
    let mut writer = csv::Writer::from_path(path)?;
    writer.serialize(summary)?;
    writer.flush()?;
    Ok(())
}

fn write_parquet(path: &Path, metrics: &[PathMetrics]) -> Result<()> {
    use std::sync::Arc;
    let schema = Arc::new(Schema::new(vec![
        Field::new("path_index", DataType::Int64, false),
        Field::new("runway_days", DataType::Int64, false),
        Field::new("breached", DataType::Boolean, false),
        Field::new("breach_day", DataType::Int64, true),
        Field::new("min_cash", DataType::Utf8, false),
        Field::new("terminal_cash", DataType::Utf8, false),
        Field::new("max_drawdown", DataType::Utf8, false),
        Field::new("time_underwater", DataType::Int64, false),
    ]));
    let path_index = Int64Array::from_iter_values(metrics.iter().map(|m| m.path_index as i64));
    let runway_days = Int64Array::from_iter_values(metrics.iter().map(|m| m.runway_days as i64));
    let breached = BooleanArray::from_iter(metrics.iter().map(|m| Some(m.breached)));
    let breach_day = Int64Array::from_iter(metrics.iter().map(|m| m.breach_day.map(|d| d as i64)));
    let min_cash = StringArray::from_iter_values(metrics.iter().map(|m| m.min_cash.to_string()));
    let terminal_cash =
        StringArray::from_iter_values(metrics.iter().map(|m| m.terminal_cash.to_string()));
    let max_drawdown =
        StringArray::from_iter_values(metrics.iter().map(|m| m.max_drawdown.to_string()));
    let time_underwater =
        Int64Array::from_iter_values(metrics.iter().map(|m| m.time_underwater as i64));
    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(path_index) as ArrayRef,
            Arc::new(runway_days),
            Arc::new(breached),
            Arc::new(breach_day),
            Arc::new(min_cash),
            Arc::new(terminal_cash),
            Arc::new(max_drawdown),
            Arc::new(time_underwater),
        ],
    )?;
    let file = std::fs::File::create(path)?;
    let props = WriterProperties::builder().build();
    let mut writer = ArrowWriter::try_new(file, schema, Some(props))?;
    writer.write(&batch)?;
    writer.close()?;
    Ok(())
}

fn write_markdown_report(
    path: &Path,
    metrics: &[PathMetrics],
    summary: &SummaryMetrics,
) -> Result<()> {
    let runway_series: Vec<usize> = metrics.iter().map(|m| m.runway_days).collect();
    let breach_rate = summary.breach_probability * 100.0;
    let spark = sparkline(&runway_series);
    let content = format!(
        "# CashFlow@Risk Report

## Key Metrics

- Covenant breach probability: {:.2}%
- Runway days (P5 / P50 / P95): {:.0} / {:.0} / {:.0}
- Cash shortfall CVaR (5%): {}
- Suggested buffer capital: {}

## Runway distribution

`{}`

## Notes

Simulation outputs are reproducible via seed control. CSV and Parquet files contain per-path statistics for further analysis.
",
        breach_rate,
        summary.runway_p5,
        summary.runway_p50,
        summary.runway_p95,
        summary.cash_cvar_5,
        summary.recommended_buffer,
        spark
    );
    std::fs::write(path, content)?;
    Ok(())
}

fn sparkline(values: &[usize]) -> String {
    const BARS: &[char] = &['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if values.is_empty() {
        return String::new();
    }
    let min = *values.iter().min().unwrap() as f64;
    let max = *values.iter().max().unwrap() as f64;
    let range = (max - min).max(1.0);
    values
        .iter()
        .map(|v| {
            let normalized = (*v as f64 - min) / range;
            let index = (normalized * (BARS.len() - 1) as f64).round() as usize;
            BARS[index]
        })
        .collect()
}

#[derive(Serialize)]
struct MetricRow {
    path_index: usize,
    runway_days: usize,
    breached: bool,
    breach_day: Option<usize>,
    min_cash: String,
    terminal_cash: String,
    max_drawdown: String,
    time_underwater: usize,
}

impl From<&PathMetrics> for MetricRow {
    fn from(metrics: &PathMetrics) -> Self {
        Self {
            path_index: metrics.path_index,
            runway_days: metrics.runway_days,
            breached: metrics.breached,
            breach_day: metrics.breach_day,
            min_cash: metrics.min_cash.to_string(),
            terminal_cash: metrics.terminal_cash.to_string(),
            max_drawdown: metrics.max_drawdown.to_string(),
            time_underwater: metrics.time_underwater,
        }
    }
}
