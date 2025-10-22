use wasm_bindgen::prelude::*;

use mc_finance::domain::config::SimulationConfig;
use mc_finance::run_simulation;
use serde_json::json;

#[wasm_bindgen]
pub fn run_simulation_wasm(config_json: &str) -> Result<JsValue, JsValue> {
    let config: SimulationConfig =
        serde_json::from_str(config_json).map_err(|err| JsValue::from_str(&err.to_string()))?;
    let result = run_simulation(config).map_err(|err| JsValue::from_str(&err.to_string()))?;
    let payload = json!({
        "summary": {
            "breach_probability": result.summary.breach_probability,
            "runway_p50": result.summary.runway_p50,
            "cash_cvar_5": result.summary.cash_cvar_5.to_string(),
            "recommended_buffer": result.summary.recommended_buffer.to_string(),
        },
        "samples": result
            .path_metrics
            .iter()
            .take(8)
            .map(|path| serde_json::json!({
                "path_index": path.path_index,
                "runway_days": path.runway_days,
                "breached": path.breached,
                "terminal_cash": path.terminal_cash.to_string(),
            }))
            .collect::<Vec<_>>(),
    });
    let serialized =
        serde_json::to_string(&payload).map_err(|err| JsValue::from_str(&err.to_string()))?;
    Ok(JsValue::from_str(&serialized))
}
