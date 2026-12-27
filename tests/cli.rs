//! Tests of the command-line binary.

use std::process::{Command, Output};

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn gpuhealth(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gpuhealth"))
        .args(args)
        .output()
        .expect("binary runs")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn healthy_input_exits_zero() {
    let input = fixture("a100_healthy.xml");
    let o = gpuhealth(&["--input", &input, "--expect-count", "2"]);
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
    assert!(stdout(&o).starts_with("gpuhealth OK: 2 GPU(s)"));
}

#[test]
fn faulty_input_exits_two_in_nagios_mode() {
    let input = fixture("h100_faults.xml");
    let o = gpuhealth(&["-i", &input, "--format", "nagios"]);
    assert_eq!(o.status.code(), Some(2));
    let out = stdout(&o);
    assert!(out.starts_with("GPUHEALTH CRITICAL - "));
    assert!(out.contains(" | "));
}

#[test]
fn warning_exit_code() {
    let input = fixture("rtx3090_desktop.xml");
    let o = gpuhealth(&["-i", &input, "--ignore", "GH070", "--min-driver", "550.0"]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
}

#[test]
fn ignore_accepts_comma_list() {
    let input = fixture("v100_legacy.xml");
    let ignore = "GH011,GH020,GH021,GH030,GH031,GH040,GH060";
    let o = gpuhealth(&["-i", &input, "--ignore", ignore]);
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
}

#[test]
fn xid_log_is_applied() {
    let input = fixture("a100_healthy.xml");
    let log = fixture("kern.log");
    let o = gpuhealth(&["-i", &input, "--xid-log", &log, "-f", "json"]);
    assert_eq!(o.status.code(), Some(2));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["xid_events"].as_array().unwrap().len(), 5);
}

#[test]
fn fallen_off_bus_text_is_critical() {
    let input = fixture("smi_fallen_off_bus.txt");
    let o = gpuhealth(&["-i", &input]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stdout(&o).contains("GH002"));
}

#[test]
fn missing_nvidia_smi_is_unknown() {
    let o = gpuhealth(&[
        "--nvidia-smi",
        "/nonexistent/nvidia-smi-for-test",
        "-f",
        "nagios",
    ]);
    assert_eq!(o.status.code(), Some(3));
    assert!(stdout(&o).starts_with("GPUHEALTH UNKNOWN - "));
}

#[test]
fn unreadable_input_is_unknown() {
    let o = gpuhealth(&["-i", "/nonexistent/gpuhealth-input.xml"]);
    assert_eq!(o.status.code(), Some(3));
}

#[test]
fn prometheus_output_file_is_written() {
    let dir = std::env::temp_dir().join(format!("gpuhealth-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("gpuhealth.prom");
    let input = fixture("a100_healthy.xml");
    let o = gpuhealth(&[
        "-i",
        &input,
        "-f",
        "prometheus",
        "-o",
        target.to_str().unwrap(),
    ]);
    assert_eq!(o.status.code(), Some(0));
    assert!(o.stdout.is_empty());
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.contains("gpuhealth_up 1\n"));
    assert!(text.contains("gpuhealth_gpus 2\n"));
    let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert_eq!(leftovers.len(), 1, "temporary file must be renamed away");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn list_checks() {
    let o = gpuhealth(&["--list-checks"]);
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    assert!(out.contains("GH001"));
    assert!(out.contains("GH120"));
}
