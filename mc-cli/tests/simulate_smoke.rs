use assert_cmd::Command;
use std::fs;

#[test]
fn simulate_creates_outputs() {
    let temp = tempfile::tempdir().unwrap();
    let mut cmd = Command::cargo_bin("mc-cli").unwrap();
    cmd.current_dir(env!("CARGO_MANIFEST_DIR"));
    cmd.arg("simulate")
        .arg("--config")
        .arg("configs/baseline.yml")
        .arg("--out")
        .arg(temp.path());
    cmd.assert().success();

    let report = temp.path().join("report.md");
    assert!(report.exists());
    let contents = fs::read_to_string(&report).unwrap();
    assert!(contents.contains("CashFlow@Risk Report"));
    assert!(temp.path().join("path_metrics.csv").exists());
    assert!(temp.path().join("path_metrics.parquet").exists());
}
