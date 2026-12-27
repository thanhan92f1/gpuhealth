//! The health checks, their identifiers and explanations.

use crate::severity::Severity;
use crate::summary::GpuSummary;
use crate::xid::{self, XidEvent};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Static description of one check.
#[derive(Debug)]
pub struct CheckDef {
    pub id: &'static str,
    pub title: &'static str,
    pub explanation: &'static str,
}

pub const SOURCE: CheckDef = CheckDef {
    id: "GH001",
    title: "data source unavailable",
    explanation: "nvidia-smi could not be run or its output could not be parsed, so GPU health \
                  is unknown. Check that the NVIDIA driver is loaded and nvidia-smi works.",
};
pub const GPU_LOST: CheckDef = CheckDef {
    id: "GH002",
    title: "GPU lost or unreachable",
    explanation: "The driver cannot talk to a GPU (fallen off the bus, device handle errors or \
                  error markers instead of identity fields). The node usually needs a reboot \
                  and a hardware inspection.",
};
pub const GPU_COUNT: CheckDef = CheckDef {
    id: "GH003",
    title: "GPU count mismatch",
    explanation: "Fewer GPUs are visible than expected (--expect-count). A missing GPU has \
                  usually fallen off the bus, lost power or failed to initialise.",
};
pub const ECC_VOLATILE: CheckDef = CheckDef {
    id: "GH010",
    title: "uncorrectable ECC errors since driver load",
    explanation: "Volatile uncorrectable (double-bit) ECC errors corrupt data in flight and \
                  usually terminate the affected applications. Drain the GPU and reset it.",
};
pub const ECC_AGGREGATE: CheckDef = CheckDef {
    id: "GH011",
    title: "uncorrectable ECC errors over lifetime",
    explanation: "The aggregate counter keeps uncorrectable ECC errors across reboots. A \
                  non-zero value means memory has failed before; watch for retired pages or \
                  remapped rows.",
};
pub const ECC_MODE: CheckDef = CheckDef {
    id: "GH012",
    title: "ECC mode",
    explanation: "A pending ECC mode that differs from the current one takes effect only after \
                  a GPU reset or reboot. ECC disabled on a card that supports it hides memory \
                  errors.",
};
pub const RETIRED_PENDING: CheckDef = CheckDef {
    id: "GH020",
    title: "page retirement pending",
    explanation: "Pages have been marked for retirement but are still in use until the GPU is \
                  reset (pre-Ampere GPUs).",
};
pub const RETIRED_COUNT: CheckDef = CheckDef {
    id: "GH021",
    title: "retired pages",
    explanation: "Retired framebuffer pages from double-bit errors or repeated single-bit errors. \
                  A high count (see --max-retired-pages) is grounds for an RMA.",
};
pub const REMAP_PENDING: CheckDef = CheckDef {
    id: "GH022",
    title: "row remapping pending",
    explanation: "A memory row is waiting to be remapped (A100/H100 and later). Reset the GPU so \
                  the remap is applied.",
};
pub const REMAP_FAILURE: CheckDef = CheckDef {
    id: "GH023",
    title: "row remapping failure",
    explanation: "The GPU ran out of spare rows or could not remap a row. NVIDIA recommends \
                  taking the GPU out of service and replacing it.",
};
pub const REMAP_UNCORRECTABLE: CheckDef = CheckDef {
    id: "GH024",
    title: "rows remapped after uncorrectable errors",
    explanation: "Rows already remapped because of uncorrectable errors. Informational; the \
                  GPU remains usable while spare rows are available.",
};
pub const TEMP_GPU: CheckDef = CheckDef {
    id: "GH030",
    title: "GPU temperature",
    explanation: "GPU core temperature compared with the slowdown and shutdown thresholds the \
                  card itself reports. Near the slowdown threshold clocks drop; at the shutdown \
                  threshold the GPU turns itself off.",
};
pub const TEMP_MEMORY: CheckDef = CheckDef {
    id: "GH031",
    title: "memory temperature",
    explanation: "HBM/GDDR temperature compared with the maximum memory temperature reported by \
                  the card.",
};
pub const THROTTLE: CheckDef = CheckDef {
    id: "GH040",
    title: "clock throttling",
    explanation: "Active clock event reasons that indicate a problem: hardware slowdown (often a \
                  power supply or thermal fault), hardware power brake (external signal, \
                  typically PSU) or thermal slowdown. Idle, application clocks and the software \
                  power cap are normal.",
};
pub const POWER: CheckDef = CheckDef {
    id: "GH050",
    title: "power draw above limit",
    explanation: "Power draw is above the enforced power limit plus --power-tolerance. The \
                  power controller should prevent this; sustained excess points to a sensor or \
                  regulation problem.",
};
pub const PCIE: CheckDef = CheckDef {
    id: "GH060",
    title: "PCIe link degraded",
    explanation: "The PCIe link runs narrower than its maximum width, or at a lower generation \
                  while the GPU is busy (links legitimately downshift at idle). Usually a \
                  seating, riser or slot problem.",
};
pub const FAN: CheckDef = CheckDef {
    id: "GH070",
    title: "fan failure",
    explanation: "The fan speed sensor reports an error. Actively cooled GPUs will overheat \
                  without a working fan.",
};
pub const PERSISTENCE: CheckDef = CheckDef {
    id: "GH080",
    title: "persistence mode off",
    explanation: "Without persistence mode (or nvidia-persistenced) the driver tears the GPU \
                  down when no client is attached, which adds start-up latency and resets \
                  volatile counters. Linux only.",
};
pub const MIG: CheckDef = CheckDef {
    id: "GH090",
    title: "MIG mode",
    explanation: "Multi-Instance GPU state. A pending MIG mode different from the current mode \
                  needs a GPU reset to take effect.",
};
pub const RESET: CheckDef = CheckDef {
    id: "GH100",
    title: "reset or recovery required",
    explanation: "The driver reports that the GPU needs a reset, a drain and reset, or another \
                  recovery action (R535+ drivers).",
};
pub const DRIVER: CheckDef = CheckDef {
    id: "GH110",
    title: "driver and CUDA version",
    explanation: "Driver and CUDA versions reported by nvidia-smi; a warning when older than \
                  --min-driver.",
};
pub const XID: CheckDef = CheckDef {
    id: "GH120",
    title: "Xid error in kernel log",
    explanation: "The NVIDIA kernel driver logged an Xid error. Severity and action come from \
                  NVIDIA's Xid catalog \
                  (https://docs.nvidia.com/deploy/xid-errors/analyzing-xid-catalog.html).",
};

/// Every check, in identifier order.
pub const ALL: &[&CheckDef] = &[
    &SOURCE,
    &GPU_LOST,
    &GPU_COUNT,
    &ECC_VOLATILE,
    &ECC_AGGREGATE,
    &ECC_MODE,
    &RETIRED_PENDING,
    &RETIRED_COUNT,
    &REMAP_PENDING,
    &REMAP_FAILURE,
    &REMAP_UNCORRECTABLE,
    &TEMP_GPU,
    &TEMP_MEMORY,
    &THROTTLE,
    &POWER,
    &PCIE,
    &FAN,
    &PERSISTENCE,
    &MIG,
    &RESET,
    &DRIVER,
    &XID,
];

/// Thresholds and switches for the checks.
#[derive(Debug, Clone)]
pub struct Config {
    /// Number of GPUs that must be visible.
    pub expect_count: Option<usize>,
    /// Warn when the GPU is within this many degrees of a threshold.
    pub temp_margin: f64,
    /// Allowed power draw above the enforced limit, in percent.
    pub power_tolerance_pct: f64,
    /// Retired pages at or above this count are critical (0 disables).
    pub max_retired_pages: u64,
    /// Warn when the driver is older than this version.
    pub min_driver: Option<String>,
    /// Check identifiers to drop from the report.
    pub ignore: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            expect_count: None,
            temp_margin: 5.0,
            power_tolerance_pct: 5.0,
            max_retired_pages: 60,
            min_driver: None,
            ignore: Vec::new(),
        }
    }
}

/// One result of a check.
#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub check: &'static str,
    pub title: &'static str,
    pub severity: Severity,
    pub gpu: Option<usize>,
    pub bus_id: Option<String>,
    pub message: String,
    pub explanation: &'static str,
}

impl Finding {
    /// A finding that is not tied to one GPU.
    pub fn global(def: &CheckDef, severity: Severity, message: impl Into<String>) -> Self {
        Finding {
            check: def.id,
            title: def.title,
            severity,
            gpu: None,
            bus_id: None,
            message: message.into(),
            explanation: def.explanation,
        }
    }

    /// A finding about one GPU.
    pub fn for_gpu(
        def: &CheckDef,
        severity: Severity,
        gpu: &GpuSummary,
        message: impl Into<String>,
    ) -> Self {
        Finding {
            gpu: Some(gpu.index),
            bus_id: Some(gpu.bus_id.clone()),
            ..Finding::global(def, severity, message)
        }
    }
}

/// Run every per-GPU check.
pub fn check_gpu(g: &GpuSummary, cfg: &Config, out: &mut Vec<Finding>) {
    use Severity::{Critical, Info, Warning};
    let mut add = |def: &CheckDef, sev: Severity, msg: String| {
        out.push(Finding::for_gpu(def, sev, g, msg));
    };

    if g.identity_error {
        add(
            &GPU_LOST,
            Critical,
            "GPU reports error markers instead of its name/UUID; it may have fallen off the bus \
             or need a reset"
                .to_string(),
        );
    }

    // ECC
    if let Some(n) = g.ecc_volatile_uncorrectable.filter(|n| *n > 0) {
        add(
            &ECC_VOLATILE,
            Critical,
            format!("{n} uncorrectable ECC error(s) since the driver was loaded"),
        );
    }
    if let Some(n) = g.ecc_aggregate_uncorrectable.filter(|n| *n > 0) {
        add(
            &ECC_AGGREGATE,
            Warning,
            format!("{n} uncorrectable ECC error(s) over the GPU's lifetime"),
        );
    }
    match (g.ecc_current, g.ecc_pending) {
        (Some(cur), Some(pending)) if cur != pending => add(
            &ECC_MODE,
            Warning,
            format!(
                "ECC mode change pending (current {}, pending {}); reset the GPU to apply",
                on_off(cur),
                on_off(pending)
            ),
        ),
        (Some(false), _) => add(&ECC_MODE, Info, "ECC is disabled".to_string()),
        _ => {}
    }

    // Page retirement (pre-Ampere)
    if g.retired_pages_pending == Some(true) {
        add(
            &RETIRED_PENDING,
            Warning,
            "retired pages are pending; reset the GPU to retire them".to_string(),
        );
    }
    if g.retired_pages_single_bit.is_some() || g.retired_pages_double_bit.is_some() {
        let sbe = g.retired_pages_single_bit.unwrap_or(0);
        let dbe = g.retired_pages_double_bit.unwrap_or(0);
        let total = sbe.saturating_add(dbe);
        let detail = format!("{total} retired page(s) ({sbe} single-bit, {dbe} double-bit)");
        if cfg.max_retired_pages > 0 && total >= cfg.max_retired_pages {
            add(
                &RETIRED_COUNT,
                Critical,
                format!(
                    "{detail}, at or above the limit of {}",
                    cfg.max_retired_pages
                ),
            );
        } else if dbe > 0 {
            add(&RETIRED_COUNT, Warning, detail);
        }
    }

    // Row remapping (Ampere and later)
    if g.remapped_rows_pending == Some(true) {
        add(
            &REMAP_PENDING,
            Warning,
            "a row remapping is pending; reset the GPU to apply it".to_string(),
        );
    }
    if g.remapped_rows_failure == Some(true) {
        add(
            &REMAP_FAILURE,
            Critical,
            "row remapping failed; the GPU should be replaced".to_string(),
        );
    }
    if let Some(n) = g.remapped_rows_uncorrectable.filter(|n| *n > 0) {
        add(
            &REMAP_UNCORRECTABLE,
            Info,
            format!("{n} row(s) remapped after uncorrectable errors"),
        );
    }

    // Temperatures
    if let Some(t) = g.temperature_c {
        if let Some(sd) = g.temp_shutdown_c.filter(|sd| t >= *sd) {
            add(
                &TEMP_GPU,
                Critical,
                format!("GPU at {t} C, at or above the shutdown threshold of {sd} C"),
            );
        } else if let Some(sl) = g.temp_slowdown_c.filter(|sl| t >= *sl) {
            add(
                &TEMP_GPU,
                Critical,
                format!("GPU at {t} C, at or above the slowdown threshold of {sl} C"),
            );
        } else if let Some(sl) = g.temp_slowdown_c.filter(|sl| t >= *sl - cfg.temp_margin) {
            add(
                &TEMP_GPU,
                Warning,
                format!(
                    "GPU at {t} C, within {} C of the slowdown threshold of {sl} C",
                    cfg.temp_margin
                ),
            );
        } else if let Some(mx) = g.temp_max_operating_c.filter(|mx| t >= *mx) {
            add(
                &TEMP_GPU,
                Warning,
                format!("GPU at {t} C, above the maximum operating temperature of {mx} C"),
            );
        }
    }
    if let (Some(t), Some(mx)) = (g.memory_temperature_c, g.memory_temp_max_c) {
        if t >= mx {
            add(
                &TEMP_MEMORY,
                Critical,
                format!("memory at {t} C, at or above the maximum of {mx} C"),
            );
        } else if t >= mx - cfg.temp_margin {
            add(
                &TEMP_MEMORY,
                Warning,
                format!(
                    "memory at {t} C, within {} C of the maximum of {mx} C",
                    cfg.temp_margin
                ),
            );
        }
    }

    // Clock event reasons
    const BAD_REASONS: [(&str, &str); 4] = [
        ("hw_slowdown", "HW slowdown"),
        ("hw_thermal_slowdown", "HW thermal slowdown"),
        ("hw_power_brake_slowdown", "HW power brake slowdown"),
        ("sw_thermal_slowdown", "SW thermal slowdown"),
    ];
    let active: Vec<&str> = BAD_REASONS
        .iter()
        .filter(|(key, _)| g.reason_active(key))
        .map(|(_, label)| *label)
        .collect();
    if !active.is_empty() {
        add(
            &THROTTLE,
            Warning,
            format!("clocks reduced by: {}", active.join(", ")),
        );
    }
    if g.reason_active("sw_power_cap") {
        add(
            &THROTTLE,
            Info,
            "clocks limited by the software power cap (normal under full load)".to_string(),
        );
    }

    // Power
    if let (Some(draw), Some(limit)) = (g.power_draw_w, g.power_limit_w) {
        if limit > 0.0 && draw > limit * (1.0 + cfg.power_tolerance_pct / 100.0) {
            add(
                &POWER,
                Warning,
                format!("drawing {draw} W, above the {limit} W power limit"),
            );
        }
    }

    // PCIe link
    if let (Some(cur), Some(max)) = (g.pcie_width_current, g.pcie_width_max) {
        if cur < max {
            add(
                &PCIE,
                Warning,
                format!("PCIe link width x{cur}, maximum is x{max}"),
            );
        }
    }
    if let (Some(cur), Some(max)) = (g.pcie_gen_current, g.pcie_gen_max) {
        if cur < max && g.is_busy() {
            add(
                &PCIE,
                Warning,
                format!("PCIe link at gen {cur} while busy, maximum is gen {max}"),
            );
        }
    }

    if g.fan_error {
        add(
            &FAN,
            Critical,
            "fan speed sensor reports an error".to_string(),
        );
    }

    if g.persistence_mode == Some(false) {
        add(
            &PERSISTENCE,
            Info,
            "persistence mode is disabled".to_string(),
        );
    }

    // MIG
    if let (Some(cur), Some(pending)) = (g.mig_current.as_deref(), g.mig_pending.as_deref()) {
        if cur != pending {
            add(
                &MIG,
                Warning,
                format!(
                    "MIG mode change pending (current {cur}, pending {pending}); \
                     reset the GPU to apply"
                ),
            );
        } else if cur == "Enabled" {
            add(&MIG, Info, "MIG mode is enabled".to_string());
        }
    }

    // Reset / recovery
    if g.reset_required == Some(true) {
        add(
            &RESET,
            Critical,
            "driver reports that a GPU reset is required".to_string(),
        );
    } else if g.drain_and_reset_recommended == Some(true) {
        add(
            &RESET,
            Warning,
            "driver recommends draining and resetting the GPU".to_string(),
        );
    }
    if let Some(action) = g.recovery_action.as_deref().filter(|a| *a != "None") {
        add(
            &RESET,
            Critical,
            format!("driver requests recovery action: {action}"),
        );
    }
}

fn on_off(v: bool) -> &'static str {
    if v {
        "enabled"
    } else {
        "disabled"
    }
}

fn version_parts(v: &str) -> Vec<u64> {
    v.trim()
        .split('.')
        .map(|p| {
            let digits: String = p.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().unwrap_or(0)
        })
        .collect()
}

/// Compare dotted versions numerically (`535.129.03` < `550.54.15`).
pub fn version_lt(a: &str, b: &str) -> bool {
    let (a, b) = (version_parts(a), version_parts(b));
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x < y;
        }
    }
    false
}

/// Checks about the whole host: GPU count and driver version.
pub fn check_fleet(
    gpus: &[GpuSummary],
    driver: Option<&str>,
    cuda: Option<&str>,
    cfg: &Config,
    out: &mut Vec<Finding>,
) {
    if let Some(expected) = cfg.expect_count {
        let found = gpus.len();
        if found < expected {
            out.push(Finding::global(
                &GPU_COUNT,
                Severity::Critical,
                format!("expected {expected} GPU(s), nvidia-smi reports {found}"),
            ));
        } else if found > expected {
            out.push(Finding::global(
                &GPU_COUNT,
                Severity::Warning,
                format!("expected {expected} GPU(s), nvidia-smi reports {found}"),
            ));
        }
    }

    let mut msg = format!(
        "driver {}, CUDA {}",
        driver.unwrap_or("unknown"),
        cuda.unwrap_or("unknown")
    );
    let mut severity = Severity::Info;
    if let (Some(d), Some(min)) = (driver, cfg.min_driver.as_deref()) {
        if version_lt(d, min) {
            severity = Severity::Warning;
            let _ = write!(msg, "; older than the required {min}");
        }
    }
    out.push(Finding::global(&DRIVER, severity, msg));
}

/// One finding per distinct (PCI address, Xid code) pair.
pub fn check_xids(gpus: &[GpuSummary], events: &[XidEvent], out: &mut Vec<Finding>) {
    let mut groups: BTreeMap<(&str, u32), (usize, &str)> = BTreeMap::new();
    for e in events {
        let entry = groups.entry((e.pci.as_str(), e.code)).or_insert((0, ""));
        entry.0 += 1;
        entry.1 = e.detail.as_str();
    }
    for ((pci, code), (n, detail)) in groups {
        let info = xid::lookup(code);
        let severity = info.map_or(Severity::Warning, |i| i.severity);
        let name = info.map_or("not in gpuhealth's table", |i| i.name);
        let mut msg = format!("Xid {code} ({name}) logged {n} time(s) for PCI {pci}");
        if let Some(i) = info {
            let _ = write!(
                msg,
                "; NVIDIA action {}: {}",
                i.catalog_action, i.action
            );
        }
        if !detail.is_empty() {
            let short: String = detail.chars().take(160).collect();
            let _ = write!(msg, "; last: {short}");
        }
        let gpu = gpus
            .iter()
            .find(|g| xid::short_pci(&g.bus_id).as_deref() == Some(pci));
        out.push(match gpu {
            Some(g) => Finding::for_gpu(&XID, severity, g, msg),
            None => Finding::global(&XID, severity, msg),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu() -> GpuSummary {
        GpuSummary {
            index: 0,
            bus_id: "00000000:3B:00.0".to_string(),
            pstate: Some("P0".to_string()),
            ..Default::default()
        }
    }

    fn run(g: &GpuSummary) -> Vec<Finding> {
        let mut out = Vec::new();
        check_gpu(g, &Config::default(), &mut out);
        out
    }

    fn only(findings: &[Finding], id: &str) -> Vec<Severity> {
        findings
            .iter()
            .filter(|f| f.check == id)
            .map(|f| f.severity)
            .collect()
    }

    #[test]
    fn healthy_gpu_has_no_findings() {
        let mut g = gpu();
        g.temperature_c = Some(40.0);
        g.temp_slowdown_c = Some(89.0);
        g.ecc_current = Some(true);
        g.ecc_pending = Some(true);
        g.ecc_volatile_uncorrectable = Some(0);
        g.persistence_mode = Some(true);
        g.pcie_gen_current = Some(4);
        g.pcie_gen_max = Some(4);
        assert!(run(&g).is_empty());
    }

    #[test]
    fn ecc_checks() {
        let mut g = gpu();
        g.ecc_volatile_uncorrectable = Some(2);
        g.ecc_aggregate_uncorrectable = Some(5);
        let f = run(&g);
        assert_eq!(only(&f, "GH010"), vec![Severity::Critical]);
        assert_eq!(only(&f, "GH011"), vec![Severity::Warning]);
        assert!(f[0].message.contains("2 uncorrectable"));
    }

    #[test]
    fn ecc_mode_checks() {
        let mut g = gpu();
        g.ecc_current = Some(false);
        g.ecc_pending = Some(true);
        assert_eq!(only(&run(&g), "GH012"), vec![Severity::Warning]);
        g.ecc_pending = Some(false);
        assert_eq!(only(&run(&g), "GH012"), vec![Severity::Info]);
    }

    #[test]
    fn retired_pages_checks() {
        let mut g = gpu();
        g.retired_pages_single_bit = Some(3);
        g.retired_pages_double_bit = Some(0);
        assert!(only(&run(&g), "GH021").is_empty());
        g.retired_pages_double_bit = Some(1);
        g.retired_pages_pending = Some(true);
        let f = run(&g);
        assert_eq!(only(&f, "GH021"), vec![Severity::Warning]);
        assert_eq!(only(&f, "GH020"), vec![Severity::Warning]);
        g.retired_pages_single_bit = Some(59);
        assert_eq!(only(&run(&g), "GH021"), vec![Severity::Critical]);
    }

    #[test]
    fn row_remap_checks() {
        let mut g = gpu();
        g.remapped_rows_pending = Some(true);
        g.remapped_rows_failure = Some(true);
        g.remapped_rows_uncorrectable = Some(1);
        let f = run(&g);
        assert_eq!(only(&f, "GH022"), vec![Severity::Warning]);
        assert_eq!(only(&f, "GH023"), vec![Severity::Critical]);
        assert_eq!(only(&f, "GH024"), vec![Severity::Info]);
    }

    #[test]
    fn temperature_levels() {
        let mut g = gpu();
        g.temp_slowdown_c = Some(87.0);
        g.temp_shutdown_c = Some(90.0);
        g.temp_max_operating_c = Some(83.0);
        for (t, expected) in [
            (60.0, vec![]),
            (81.0, vec![]),
            (82.0, vec![Severity::Warning]),
            (87.0, vec![Severity::Critical]),
            (95.0, vec![Severity::Critical]),
        ] {
            g.temperature_c = Some(t);
            assert_eq!(only(&run(&g), "GH030"), expected, "at {t} C");
        }
        g.temp_slowdown_c = None;
        g.temp_shutdown_c = None;
        g.temperature_c = Some(84.0);
        assert_eq!(only(&run(&g), "GH030"), vec![Severity::Warning]);
    }

    #[test]
    fn memory_temperature_levels() {
        let mut g = gpu();
        g.memory_temp_max_c = Some(95.0);
        g.memory_temperature_c = Some(89.0);
        assert!(only(&run(&g), "GH031").is_empty());
        g.memory_temperature_c = Some(91.0);
        assert_eq!(only(&run(&g), "GH031"), vec![Severity::Warning]);
        g.memory_temperature_c = Some(95.0);
        assert_eq!(only(&run(&g), "GH031"), vec![Severity::Critical]);
    }

    #[test]
    fn throttle_reasons() {
        let mut g = gpu();
        g.clock_event_reasons.insert("gpu_idle", true);
        g.clock_event_reasons
            .insert("applications_clocks_setting", true);
        assert!(only(&run(&g), "GH040").is_empty());
        g.clock_event_reasons.insert("sw_power_cap", true);
        assert_eq!(only(&run(&g), "GH040"), vec![Severity::Info]);
        g.clock_event_reasons
            .insert("hw_power_brake_slowdown", true);
        g.clock_event_reasons.insert("hw_slowdown", true);
        let f = run(&g);
        assert_eq!(only(&f, "GH040"), vec![Severity::Warning, Severity::Info]);
        let warn = f.iter().find(|f| f.severity == Severity::Warning).unwrap();
        assert_eq!(
            warn.message,
            "clocks reduced by: HW slowdown, HW power brake slowdown"
        );
    }

    #[test]
    fn power_over_limit() {
        let mut g = gpu();
        g.power_limit_w = Some(400.0);
        g.power_draw_w = Some(415.0);
        assert!(only(&run(&g), "GH050").is_empty());
        g.power_draw_w = Some(421.0);
        assert_eq!(only(&run(&g), "GH050"), vec![Severity::Warning]);
    }

    #[test]
    fn pcie_degradation() {
        let mut g = gpu();
        g.pcie_width_current = Some(8);
        g.pcie_width_max = Some(16);
        assert_eq!(only(&run(&g), "GH060"), vec![Severity::Warning]);
        g.pcie_width_current = Some(16);
        g.pcie_gen_current = Some(1);
        g.pcie_gen_max = Some(4);
        assert_eq!(only(&run(&g), "GH060"), vec![Severity::Warning]);
        g.pstate = Some("P8".to_string());
        assert!(
            only(&run(&g), "GH060").is_empty(),
            "idle link downshift is normal"
        );
    }

    #[test]
    fn misc_gpu_checks() {
        let mut g = gpu();
        g.fan_error = true;
        g.persistence_mode = Some(false);
        g.mig_current = Some("Disabled".to_string());
        g.mig_pending = Some("Enabled".to_string());
        g.drain_and_reset_recommended = Some(true);
        g.recovery_action = Some("None".to_string());
        g.identity_error = true;
        let f = run(&g);
        assert_eq!(only(&f, "GH070"), vec![Severity::Critical]);
        assert_eq!(only(&f, "GH080"), vec![Severity::Info]);
        assert_eq!(only(&f, "GH090"), vec![Severity::Warning]);
        assert_eq!(only(&f, "GH100"), vec![Severity::Warning]);
        assert_eq!(only(&f, "GH002"), vec![Severity::Critical]);

        g.mig_pending = Some("Enabled".to_string());
        g.mig_current = Some("Enabled".to_string());
        g.reset_required = Some(true);
        g.recovery_action = Some("Drain and Reset".to_string());
        let f = run(&g);
        assert_eq!(only(&f, "GH090"), vec![Severity::Info]);
        assert_eq!(
            only(&f, "GH100"),
            vec![Severity::Critical, Severity::Critical]
        );
    }

    #[test]
    fn fleet_checks() {
        let gpus = vec![gpu()];
        let cfg = Config {
            expect_count: Some(2),
            min_driver: Some("535.104.05".to_string()),
            ..Default::default()
        };
        let mut out = Vec::new();
        check_fleet(&gpus, Some("470.223.02"), Some("11.4"), &cfg, &mut out);
        assert_eq!(only(&out, "GH003"), vec![Severity::Critical]);
        assert_eq!(only(&out, "GH110"), vec![Severity::Warning]);

        let cfg = Config {
            expect_count: Some(1),
            ..Default::default()
        };
        let mut out = Vec::new();
        check_fleet(&gpus, Some("550.54.15"), None, &cfg, &mut out);
        assert!(only(&out, "GH003").is_empty());
        assert_eq!(out[0].message, "driver 550.54.15, CUDA unknown");
        assert_eq!(out[0].severity, Severity::Info);
    }

    #[test]
    fn version_comparison() {
        assert!(version_lt("470.223.02", "535.104.05"));
        assert!(version_lt("535.104.05", "535.129.03"));
        assert!(!version_lt("550.54.15", "550.54"));
        assert!(!version_lt("550.54", "550.54.0"));
        assert!(version_lt("550", "550.1"));
    }

    #[test]
    fn xid_grouping_and_mapping() {
        let gpus = vec![gpu()];
        let events = crate::xid::parse_log(
            "NVRM: Xid (PCI:0000:3b:00): 13, first\n\
             NVRM: Xid (PCI:0000:3b:00): 13, second\n\
             NVRM: Xid (PCI:0000:af:00): 79, GPU has fallen off the bus.\n\
             NVRM: Xid (PCI:0000:3b:00): 999, mystery\n",
        );
        let mut out = Vec::new();
        check_xids(&gpus, &events, &mut out);
        assert_eq!(out.len(), 3);
        let x13 = out
            .iter()
            .find(|f| f.message.starts_with("Xid 13 "))
            .unwrap();
        assert_eq!(x13.gpu, Some(0));
        assert_eq!(x13.severity, Severity::Warning);
        assert!(x13.message.contains("2 time(s)"));
        assert!(x13.message.ends_with("last: second"));
        let x79 = out
            .iter()
            .find(|f| f.message.starts_with("Xid 79 "))
            .unwrap();
        assert_eq!(x79.gpu, None);
        assert_eq!(x79.severity, Severity::Critical);
        let x999 = out
            .iter()
            .find(|f| f.message.starts_with("Xid 999 "))
            .unwrap();
        assert_eq!(x999.severity, Severity::Warning);
    }

    #[test]
    fn catalogue_ids_are_unique_and_sorted() {
        for pair in ALL.windows(2) {
            assert!(pair[0].id < pair[1].id, "{} vs {}", pair[0].id, pair[1].id);
        }
    }
}
