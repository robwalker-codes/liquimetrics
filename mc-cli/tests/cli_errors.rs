use assert_cmd::Command;
use std::fs;

#[test]
fn invalid_yaml_fails() {
    let temp = tempfile::tempdir().unwrap();
    let bad_config = temp.path().join("bad.yml");
    fs::write(&bad_config, "not: valid: yaml").unwrap();
    let mut cmd = Command::cargo_bin("mc-cli").unwrap();
    cmd.current_dir(env!("CARGO_MANIFEST_DIR"));
    cmd.arg("simulate")
        .arg("--config")
        .arg(&bad_config)
        .arg("--out")
        .arg(temp.path());
    cmd.assert().failure();
}
