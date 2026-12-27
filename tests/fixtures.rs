//! End-to-end checks of the library against synthetic nvidia-smi fixtures
//! for several GPU generations and driver layouts.

use gpuhealth::checks::Config;
use gpuhealth::{output, report, smi, xid, Report, Severity};

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn run(name: &str, cfg: &Config) -> Report {
    let log = smi::parse(&fixture(name)).expect("fixture parses");
    report::build(Some(&log), Vec::new(), Vec::new(), cfg)
}

/// (check, gpu index, severity) triples, sorted for stable comparison.
fn triples(r: &Report) -> Vec<(&'static str, Option<usize>, Severity)> {
    let mut v: Vec<_> = r
        .findings
        .iter()
        .map(|f| (f.check, f.gpu, f.severity))
        .collect();
    v.sort();
    v
}

#[test]
fn a100_healthy() {
    let cfg = Config {
        expect_count: Some(2),
        ..Default::default()
    };
    let r = run("a100_healthy.xml", &cfg);
    assert_eq!(r.status, Severity::Ok);
    assert_eq!(r.driver_version.as_deref(), Some("535.129.03"));
    assert_eq!(r.cuda_version.as_deref(), Some("12.2"));
    assert_eq!(r.gpus.len(), 2);
    assert_eq!(triples(&r), vec![("GH110", None, Severity::Info)]);

    let g = &r.gpus[0];
    assert_eq!(g.bus_id, "00000000:07:00.0");
    assert_eq!(g.name.as_deref(), Some("NVIDIA A100-SXM4-80GB"));
    assert_eq!(g.temperature_c, Some(34.0));
    assert_eq!(g.temp_slowdown_c, Some(89.0));
    assert_eq!(g.temp_shutdown_c, Some(92.0));
    assert_eq!(g.power_draw_w, Some(61.52));
    assert_eq!(g.power_limit_w, Some(400.0));
    assert_eq!(g.ecc_volatile_uncorrectable, Some(0));
    assert_eq!(g.ecc_aggregate_correctable, Some(3));
    assert_eq!(g.retired_pages_double_bit, None);
    assert_eq!(g.retired_pages_pending, None);
    assert_eq!(g.remapped_rows_pending, Some(false));
    assert_eq!(g.pcie_gen_max, Some(4));
    assert_eq!(g.pcie_width_current, Some(16));
    assert_eq!(g.persistence_mode, Some(true));
    assert!(g.reason_active("gpu_idle"));
    assert_eq!(g.clock_event_reasons.len(), 9);
    assert!(!r.gpus[1].reason_active("gpu_idle"));
}

#[test]
fn a100_missing_gpu_is_critical() {
    let cfg = Config {
        expect_count: Some(8),
        ..Default::default()
    };
    let r = run("a100_healthy.xml", &cfg);
    assert_eq!(r.status, Severity::Critical);
    assert_eq!(r.findings[0].check, "GH003");
    assert!(r.findings[0].message.contains("expected 8"));
}

#[test]
fn h100_faults() {
    let r = run("h100_faults.xml", &Config::default());
    assert_eq!(r.status, Severity::Critical);
    assert_eq!(r.gpus.len(), 2);
    let expected = vec![
        ("GH010", Some(1), Severity::Critical),
        ("GH011", Some(1), Severity::Warning),
        ("GH022", Some(1), Severity::Warning),
        ("GH024", Some(1), Severity::Info),
        ("GH030", Some(1), Severity::Warning),
        ("GH031", Some(1), Severity::Warning),
        ("GH040", Some(1), Severity::Warning),
        ("GH050", Some(1), Severity::Warning),
        ("GH090", Some(0), Severity::Info),
        ("GH090", Some(1), Severity::Warning),
        ("GH100", Some(1), Severity::Critical),
        ("GH100", Some(1), Severity::Critical),
        ("GH110", None, Severity::Info),
    ];
    assert_eq!(triples(&r), expected);

    let g = &r.gpus[1];
    assert_eq!(g.bus_id, "00000000:2A:00.0");
    assert_eq!(g.power_draw_w, Some(760.12), "instant power is preferred");
    assert_eq!(g.power_limit_w, Some(700.0));
    assert_eq!(g.ecc_volatile_uncorrectable, Some(2));
    assert_eq!(g.ecc_aggregate_correctable, Some(17));
    assert_eq!(g.retired_pages_single_bit, None);
    assert_eq!(g.recovery_action.as_deref(), Some("Reset"));
    assert_eq!(g.architecture.as_deref(), Some("Hopper"));
}

#[test]
fn v100_legacy_layout_with_xids() {
    let log = smi::parse(&fixture("v100_legacy.xml")).unwrap();
    let xids = xid::parse_log(&fixture("kern.log"));
    assert_eq!(xids.len(), 5);
    let r = report::build(Some(&log), Vec::new(), xids, &Config::default());
    assert_eq!(r.status, Severity::Critical);
    let expected = vec![
        ("GH011", Some(0), Severity::Warning),
        ("GH020", Some(0), Severity::Warning),
        ("GH021", Some(0), Severity::Warning),
        ("GH030", Some(0), Severity::Critical),
        ("GH031", Some(0), Severity::Warning),
        ("GH040", Some(0), Severity::Warning),
        ("GH060", Some(0), Severity::Warning),
        ("GH080", Some(0), Severity::Info),
        ("GH110", None, Severity::Info),
        ("GH120", None, Severity::Critical),
        ("GH120", Some(0), Severity::Warning),
        ("GH120", Some(0), Severity::Warning),
        ("GH120", Some(0), Severity::Critical),
    ];
    assert_eq!(triples(&r), expected);

    let g = &r.gpus[0];
    assert_eq!(g.ecc_aggregate_correctable, Some(12));
    assert_eq!(g.ecc_aggregate_uncorrectable, Some(1));
    assert_eq!(g.retired_pages_double_bit, Some(1));
    assert_eq!(g.retired_pages_pending, Some(true));
    assert_eq!(g.power_draw_w, Some(245.1));
    assert_eq!(g.power_limit_w, Some(250.0));
    assert_eq!(g.remapped_rows_pending, None);
    assert_eq!(g.mig_current, None);
    let throttle = r.findings.iter().find(|f| f.check == "GH040").unwrap();
    assert_eq!(
        throttle.message,
        "clocks reduced by: HW slowdown, HW thermal slowdown"
    );
}

#[test]
fn rtx_desktop_fan_error_and_idle_link() {
    let r = run("rtx3090_desktop.xml", &Config::default());
    assert_eq!(r.status, Severity::Critical);
    assert_eq!(
        triples(&r),
        vec![
            ("GH070", Some(0), Severity::Critical),
            ("GH110", None, Severity::Info),
        ]
    );
    let g = &r.gpus[0];
    assert_eq!(g.fan_speed_pct, None);
    assert!(g.fan_error);
    assert_eq!(g.persistence_mode, None);
    assert_eq!(g.ecc_current, None);
    assert_eq!(g.ecc_volatile_uncorrectable, None);
    assert_eq!(g.pcie_gen_current, Some(1));
}

#[test]
fn ignore_list_and_min_driver() {
    let cfg = Config {
        ignore: vec!["GH070".to_string()],
        min_driver: Some("550.54.15".to_string()),
        ..Default::default()
    };
    let r = run("rtx3090_desktop.xml", &cfg);
    assert_eq!(r.status, Severity::Warning);
    assert_eq!(triples(&r), vec![("GH110", None, Severity::Warning)]);
}

#[test]
fn renderers_on_faulty_fixture() {
    let cfg = Config::default();
    let r = run("h100_faults.xml", &cfg);

    let text = output::text(&r, false);
    let head = "gpuhealth CRITICAL: 2 GPU(s), driver 550.54.15, CUDA 12.4";
    assert!(text.starts_with(head));
    let line = "[CRITICAL] GH010 gpu1 (00000000:2A:00.0): 2 uncorrectable ECC error(s)";
    assert!(text.contains(line));

    let json: serde_json::Value = serde_json::from_str(&output::json(&r)).unwrap();
    assert_eq!(json["status"], "critical");
    assert_eq!(json["gpus"][1]["ecc_volatile_uncorrectable"], 2);
    assert_eq!(json["findings"][0]["severity"], "critical");

    let nagios = output::nagios(&r, &cfg);
    let first = nagios.lines().next().unwrap();
    assert!(first.starts_with("GPUHEALTH CRITICAL - "));
    let (_, perf) = first.split_once(" | ").unwrap();
    assert!(perf.contains("gpu1_temp=85;84;89;;"));
    assert!(perf.contains("gpu1_power=760.12;;;0;700"));
    assert!(perf.contains("gpu1_ecc_unc=2;;0;0;"));
    assert!(perf.contains("gpus=2;;;0;"));

    let prom = output::prometheus(&r);
    assert!(prom.contains("gpuhealth_up 1\n"));
    assert!(prom.contains("gpuhealth_status 2\n"));
    let ecc = "gpuhealth_gpu_ecc_uncorrectable_errors\
               {gpu=\"1\",bus_id=\"00000000:2A:00.0\",scope=\"volatile\"} 2\n";
    assert!(prom.contains(ecc));
    let brake = "gpuhealth_gpu_clock_event_reason_active\
                 {gpu=\"1\",bus_id=\"00000000:2A:00.0\",reason=\"hw_power_brake_slowdown\"} 1\n";
    assert!(prom.contains(brake));
    assert!(prom.contains("gpuhealth_check_status{check=\"GH100\",gpu=\"1\"} 2\n"));
    assert!(prom.contains("gpuhealth_findings{severity=\"critical\"} 3\n"));
}

#[test]
fn prometheus_series_are_unique() {
    let log = smi::parse(&fixture("v100_legacy.xml")).unwrap();
    let xids = xid::parse_log(&fixture("kern.log"));
    let r = report::build(Some(&log), Vec::new(), xids, &Config::default());
    let prom = output::prometheus(&r);
    let mut seen = std::collections::HashSet::new();
    for line in prom.lines().filter(|l| !l.starts_with('#')) {
        let (series, value) = line.rsplit_once(' ').unwrap();
        assert!(value.parse::<f64>().is_ok(), "bad value in {line}");
        assert!(seen.insert(series.to_string()), "duplicate series {series}");
    }
    assert!(prom.contains("gpuhealth_xid_events{pci=\"0000:3b:00\",xid=\"13\"} 2\n"));
    assert!(prom.contains("gpuhealth_xid_events{pci=\"0000:af:00\",xid=\"79\"} 1\n"));
}

#[test]
fn every_fixture_round_trips_through_json() {
    for name in [
        "a100_healthy.xml",
        "h100_faults.xml",
        "v100_legacy.xml",
        "rtx3090_desktop.xml",
    ] {
        let r = run(name, &Config::default());
        let v: serde_json::Value = serde_json::from_str(&output::json(&r)).unwrap();
        assert_eq!(v["gpus"].as_array().unwrap().len(), r.gpus.len(), "{name}");
    }
}
