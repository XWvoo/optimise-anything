//! End-to-end tests: run the real binary against a temporary project.
#![cfg(unix)]

use std::path::Path;

use assert_cmd::Command;
use predicates::str::contains;

fn optguard(dir: &Path) -> Command {
    let mut cmd = Command::cargo_bin("optguard").expect("binary builds");
    cmd.current_dir(dir).env("NO_COLOR", "1");
    cmd
}

/// A tiny "project": a shell script whose behaviour we can change.
fn project(script: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join("src")).expect("mkdir");
    std::fs::write(dir.path().join("src/app.sh"), script).expect("write");
    std::fs::write(
        dir.path().join("optguard.toml"),
        r#"
paths = ["src"]
runs = 1

[[check]]
name = "app output"
run = "sh src/app.sh"

[[check]]
name = "with timing"
run = "echo took 0.$$s"
ignore = ['\d+\.\d+s']
"#,
    )
    .expect("write config");
    dir
}

const ORIGINAL: &str = "# sums 1..3 the long way\ntotal=0\nfor i in 1 2 3; do\n  total=$((total + i))\ndone\necho \"total: $total\"\n";

#[test]
fn unchanged_behaviour_passes() {
    let dir = project(ORIGINAL);
    optguard(dir.path()).arg("baseline").assert().success();

    // "Optimise": same output, shorter code.
    std::fs::write(dir.path().join("src/app.sh"), "echo \"total: 6\"\n").expect("write");

    optguard(dir.path())
        .arg("verify")
        .assert()
        .success()
        .stderr(contains("BEHAVIOUR UNCHANGED"))
        .stderr(contains("5 → 1 code lines"));
}

#[test]
fn changed_output_fails_and_shows_the_line() {
    let dir = project(ORIGINAL);
    optguard(dir.path()).arg("baseline").assert().success();

    std::fs::write(dir.path().join("src/app.sh"), "echo \"total: 7\"\n").expect("write");

    optguard(dir.path())
        .arg("verify")
        .assert()
        .code(1)
        .stderr(contains("CHANGED"))
        .stderr(contains("expected: \"total: 6\""))
        .stderr(contains("actual:   \"total: 7\""));
}

#[test]
fn changed_exit_code_fails() {
    let dir = project(ORIGINAL);
    optguard(dir.path()).arg("baseline").assert().success();

    std::fs::write(dir.path().join("src/app.sh"), "echo \"total: 6\"\nexit 3\n").expect("write");

    optguard(dir.path())
        .arg("verify")
        .assert()
        .code(1)
        .stderr(contains("exit code changed: 0 → 3"));
}

#[test]
fn json_output_is_machine_readable() {
    let dir = project(ORIGINAL);
    optguard(dir.path()).arg("baseline").assert().success();

    let out = optguard(dir.path())
        .args(["verify", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).expect("valid json");
    assert_eq!(v["checks"][0]["status"], "same");
    assert_eq!(v["checks"].as_array().map(Vec::len), Some(2));
}

#[test]
fn nondeterministic_command_is_rejected_at_baseline() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("optguard.toml"),
        "runs = 2\n[[check]]\nname = 'random'\nrun = 'echo $$'\n",
    )
    .expect("write");
    optguard(dir.path())
        .arg("baseline")
        .assert()
        .code(2)
        .stderr(contains("add `ignore` patterns"));
}

#[test]
fn verify_without_baseline_explains_what_to_do() {
    let dir = project(ORIGINAL);
    optguard(dir.path())
        .arg("verify")
        .assert()
        .code(2)
        .stderr(contains("run `optguard baseline` first"));
}

#[test]
fn init_creates_config_and_refuses_to_overwrite() {
    let dir = tempfile::tempdir().expect("tempdir");
    optguard(dir.path()).arg("init").assert().success();
    assert!(dir.path().join("optguard.toml").exists());
    optguard(dir.path())
        .arg("init")
        .assert()
        .code(2)
        .stderr(contains("already exists"));
}

#[test]
fn timeout_is_reported() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("optguard.toml"),
        "runs = 1\n[[check]]\nname = 'slow'\nrun = 'sleep 5'\ntimeout_secs = 1\n",
    )
    .expect("write");
    optguard(dir.path())
        .arg("baseline")
        .assert()
        .code(2)
        .stderr(contains("timed out"));
}

#[test]
fn background_process_holding_output_cannot_hang_optguard() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("optguard.toml"),
        "runs = 1\n[[check]]\nname = 'bg'\nrun = '(sleep 30 &) ; echo hi'\ntimeout_secs = 1\n",
    )
    .expect("write");
    let start = std::time::Instant::now();
    optguard(dir.path())
        .arg("baseline")
        .timeout(std::time::Duration::from_secs(10))
        .assert()
        .code(2)
        .stderr(contains("kept its output open"));
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn timeout_stops_child_processes_too() {
    let dir = tempfile::tempdir().expect("tempdir");
    let marker = dir.path().join("still-running");
    std::fs::write(
        dir.path().join("optguard.toml"),
        format!(
            "runs = 1\n[[check]]\nname = 'tree'\nrun = 'sh -c \"sleep 2; touch {}\" & wait'\ntimeout_secs = 1\n",
            marker.display()
        ),
    )
    .expect("write");
    optguard(dir.path())
        .arg("baseline")
        .assert()
        .code(2)
        .stderr(contains("timed out"));
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(
        !marker.exists(),
        "the grandchild process should have been killed"
    );
}

#[test]
fn baseline_flags_checks_that_already_fail() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("optguard.toml"),
        "runs = 1\n[[check]]\nname = 'tests'\nrun = 'exit 1'\ncompare = 'exit'\n",
    )
    .expect("write");
    optguard(dir.path())
        .arg("baseline")
        .assert()
        .success()
        .stderr(contains("1 check exited non-zero"));
}
