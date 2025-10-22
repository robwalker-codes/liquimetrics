<script lang="ts">
  import { onMount } from 'svelte';

  let config = `{
  "horizon_days": 30,
  "n_paths": 512,
  "seed": 7,
  "calendar": {"start": "2024-01-01", "weekends_are_business_days": true, "holidays": []},
  "initial_cash": "150000.00",
  "credit_line": {"limit": "50000.00", "rate_pa": 0.08, "commitment_fee_pa": 0.01, "repay_policy": "surplus_sweep"},
  "covenants": [],
  "revenue_model": {"type": "seasonal_jump_gbm", "base": {"mu_pa": 0.05, "sigma_pa": 0.2}, "jumps": {"lambda_pa": 0.2, "mean": -0.05, "std": 0.05}, "seasonality": {"monthly_factors": [1.0,1.02,1.05,1.03,0.98,0.95,0.94,0.96,0.99,1.01,1.04,1.08]}},
  "expense_model": {"fixed_monthly": ["40000.00"], "variable_rate_of_revenue": 0.4, "lumpy": [], "indexation_cpi_pa": 0.02},
  "dependencies": null,
  "regime_switching": null,
  "variance_reduction": null,
  "threads": "auto"
}`;
  let output: string = '';

  async function run() {
    const wasm = await import('../pkg/mc_web');
    const result = wasm.run_simulation_wasm(config);
    output = JSON.stringify(result, null, 2);
  }

  onMount(run);
</script>

<style>
  textarea {
    width: 100%;
    height: 200px;
    font-family: monospace;
  }
  pre {
    background: #111;
    color: #0f0;
    padding: 1rem;
  }
</style>

<h1>CashFlow@Risk Web Demo</h1>
<p>Edit the JSON config and rerun the simulation in your browser.</p>
<textarea bind:value={config}></textarea>
<button on:click={run}>Run Simulation</button>
<pre>{output}</pre>
