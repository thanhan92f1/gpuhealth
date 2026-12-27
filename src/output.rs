//! Renderers: human text, JSON, Nagios plugin output and Prometheus
//! textfile format.

use crate::checks::{self, Config, Finding};
use crate::report::Report;
use crate::severity::Severity;
use crate::summary::GpuSummary;
use std::collections::BTreeMap;
use std::fmt::Write as _;

fn opt_num(v: Option<f64>, unit: &str) -> String {
    v.map_or_else(|| "n/a".to_string(), |n| format!("{n}{unit}"))
}

fn location(f: &Finding) -> String {
    match (f.gpu, f.bus_id.as_deref()) {
        (Some(i), Some(bus)) => format!("gpu{i} ({bus}): "),
        (Some(i), None) => format!("gpu{i}: "),
        _ => String::new(),
    }
}

/// Human-readable report. Explanations are printed for problems, and for
/// informational findings too when `explain` is set.
pub fn text(r: &Report, explain: bool) -> String {
    let mut s = String::new();
    let _ = write!(s, "gpuhealth {}: {} GPU(s)", r.status.label(), r.gpus.len());
    if let Some(d) = &r.driver_version {
        let _ = write!(s, ", driver {d}");
    }
    if let Some(c) = &r.cuda_version {
        let _ = write!(s, ", CUDA {c}");
    }
    let _ = writeln!(
        s,
        "; {} critical, {} warning, {} unknown, {} info",
        r.count(Severity::Critical),
        r.count(Severity::Warning),
        r.count(Severity::Unknown),
        r.count(Severity::Info)
    );
    for g in &r.gpus {
        let power = match (g.power_draw_w, g.power_limit_w) {
            (Some(d), Some(l)) => format!("{d}/{l} W"),
            (d, _) => opt_num(d, " W"),
        };
        let link = match (g.pcie_gen_current, g.pcie_width_current) {
            (Some(lg), Some(w)) => format!("gen{lg} x{w}"),
            _ => "n/a".to_string(),
        };
        let _ = writeln!(
            s,
            "  gpu{} {} {}: temp {}, power {}, pcie {}",
            g.index,
            g.bus_id,
            g.name.as_deref().unwrap_or("unknown GPU"),
            opt_num(g.temperature_c, " C"),
            power,
            link
        );
    }
    if r.findings.is_empty() {
        let _ = writeln!(s, "no findings");
    }
    for f in &r.findings {
        let _ = writeln!(
            s,
            "[{}] {} {}{}",
            f.severity.label(),
            f.check,
            location(f),
            f.message
        );
        if explain || f.severity >= Severity::Warning {
            let _ = writeln!(s, "    {}: {}", f.title, f.explanation);
        }
    }
    s
}

/// Pretty-printed JSON document of the whole report.
pub fn json(r: &Report) -> String {
    match serde_json::to_string_pretty(r) {
        Ok(s) => s + "\n",
        Err(e) => format!("{{\"error\": \"{e}\"}}\n"),
    }
}

fn nagios_safe(s: &str) -> String {
    s.replace('|', "/").replace('\n', " ")
}

fn short_message(f: &Finding) -> String {
    let msg = match f.gpu {
        Some(i) => format!("gpu{i}: {}", f.message),
        None => f.message.clone(),
    };
    nagios_safe(&msg)
}

/// Nagios / Icinga plugin output: status line with performance data,
/// followed by one line per finding. Use [`Severity::exit_code`] of
/// `r.status` as the process exit code.
pub fn nagios(r: &Report, cfg: &Config) -> String {
    let problems: Vec<&Finding> = r
        .findings
        .iter()
        .filter(|f| f.severity >= Severity::Warning)
        .collect();
    let summary = if problems.is_empty() {
        let mut s = format!("{} GPU(s) healthy", r.gpus.len());
        if let Some(d) = &r.driver_version {
            let _ = write!(s, ", driver {d}");
        }
        s
    } else {
        let mut s = problems
            .iter()
            .take(3)
            .copied()
            .map(short_message)
            .collect::<Vec<_>>()
            .join("; ");
        if problems.len() > 3 {
            let _ = write!(s, " (+{} more)", problems.len() - 3);
        }
        s
    };

    let mut perf: Vec<String> = Vec::new();
    for g in &r.gpus {
        let i = g.index;
        if let Some(t) = g.temperature_c {
            let (warn, crit) = match g.temp_slowdown_c {
                Some(sl) => ((sl - cfg.temp_margin).to_string(), sl.to_string()),
                None => (String::new(), String::new()),
            };
            perf.push(format!("gpu{i}_temp={t};{warn};{crit};;"));
        }
        if let Some(d) = g.power_draw_w {
            let max = g.power_limit_w.map(|l| l.to_string()).unwrap_or_default();
            perf.push(format!("gpu{i}_power={d};;;0;{max}"));
        }
        if let Some(n) = g.ecc_volatile_uncorrectable {
            perf.push(format!("gpu{i}_ecc_unc={n};;0;0;"));
        }
        let retired = [g.retired_pages_single_bit, g.retired_pages_double_bit];
        if retired.iter().any(Option::is_some) {
            let total: u64 = retired.iter().flatten().sum();
            perf.push(format!("gpu{i}_retired_pages={total};;;0;"));
        }
        if let Some(n) = g.remapped_rows_uncorrectable {
            perf.push(format!("gpu{i}_remapped_rows_unc={n};;;0;"));
        }
    }
    perf.push(format!("gpus={};;;0;", r.gpus.len()));
    perf.push(format!("xid_events={};;;0;", r.xid_events.len()));

    let mut out = format!(
        "GPUHEALTH {} - {} | {}\n",
        r.status.label(),
        summary,
        perf.join(" ")
    );
    for f in &r.findings {
        let _ = writeln!(
            out,
            "[{}] {} {}",
            f.severity.label(),
            f.check,
            short_message(f)
        );
    }
    out
}

fn escape_label(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn labels(pairs: &[(&str, &str)]) -> String {
    if pairs.is_empty() {
        return String::new();
    }
    let inner: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{k}=\"{}\"", escape_label(v)))
        .collect();
    format!("{{{}}}", inner.join(","))
}

fn gpu_labels(g: &GpuSummary, extra: &[(&str, &str)]) -> String {
    let index = g.index.to_string();
    let mut pairs: Vec<(&str, &str)> = vec![("gpu", index.as_str()), ("bus_id", g.bus_id.as_str())];
    pairs.extend_from_slice(extra);
    labels(&pairs)
}

fn flag(v: bool) -> f64 {
    f64::from(u8::from(v))
}

struct Prom {
    out: String,
}

impl Prom {
    fn family(&mut self, name: &str, help: &str, samples: Vec<(String, f64)>) {
        if samples.is_empty() {
            return;
        }
        let _ = writeln!(self.out, "# HELP {name} {help}");
        let _ = writeln!(self.out, "# TYPE {name} gauge");
        for (l, v) in samples {
            let _ = writeln!(self.out, "{name}{l} {v}");
        }
    }

    fn per_gpu(
        &mut self,
        gpus: &[GpuSummary],
        name: &str,
        help: &str,
        value: impl Fn(&GpuSummary) -> Option<f64>,
    ) {
        let samples = gpus
            .iter()
            .filter_map(|g| value(g).map(|v| (gpu_labels(g, &[]), v)))
            .collect();
        self.family(name, help, samples);
    }
}

fn as_f64(v: Option<u64>) -> Option<f64> {
    v.map(|n| n as f64)
}

/// Prometheus text exposition format, suitable for the node_exporter
/// textfile collector.
pub fn prometheus(r: &Report) -> String {
    let mut p = Prom { out: String::new() };
    let gpus = &r.gpus;

    p.family(
        "gpuhealth_up",
        "1 if nvidia-smi data could be collected.",
        vec![(String::new(), flag(r.source_ok))],
    );
    p.family(
        "gpuhealth_status",
        "Overall status as a Nagios code: 0 ok, 1 warning, 2 critical, 3 unknown.",
        vec![(String::new(), f64::from(r.status.exit_code()))],
    );
    p.family(
        "gpuhealth_gpus",
        "Number of GPUs reported by nvidia-smi.",
        vec![(String::new(), gpus.len() as f64)],
    );
    if r.driver_version.is_some() || r.cuda_version.is_some() {
        let l = labels(&[
            ("driver", r.driver_version.as_deref().unwrap_or("")),
            ("cuda", r.cuda_version.as_deref().unwrap_or("")),
        ]);
        p.family(
            "gpuhealth_driver_info",
            "NVIDIA driver and CUDA version.",
            vec![(l, 1.0)],
        );
    }
    let info = gpus
        .iter()
        .map(|g| {
            let extra = [
                ("name", g.name.as_deref().unwrap_or("")),
                ("architecture", g.architecture.as_deref().unwrap_or("")),
            ];
            (gpu_labels(g, &extra), 1.0)
        })
        .collect();
    p.family("gpuhealth_gpu_info", "GPU identity.", info);

    p.per_gpu(
        gpus,
        "gpuhealth_gpu_temperature_celsius",
        "GPU core temperature.",
        |g| g.temperature_c,
    );
    p.per_gpu(
        gpus,
        "gpuhealth_gpu_temperature_slowdown_celsius",
        "Slowdown temperature threshold reported by the GPU.",
        |g| g.temp_slowdown_c,
    );
    p.per_gpu(
        gpus,
        "gpuhealth_gpu_temperature_shutdown_celsius",
        "Shutdown temperature threshold reported by the GPU.",
        |g| g.temp_shutdown_c,
    );
    p.per_gpu(
        gpus,
        "gpuhealth_gpu_memory_temperature_celsius",
        "GPU memory temperature.",
        |g| g.memory_temperature_c,
    );
    p.per_gpu(gpus, "gpuhealth_gpu_power_draw_watts", "Power draw.", |g| {
        g.power_draw_w
    });
    p.per_gpu(
        gpus,
        "gpuhealth_gpu_power_limit_watts",
        "Enforced power limit.",
        |g| g.power_limit_w,
    );
    p.per_gpu(gpus, "gpuhealth_gpu_fan_speed_percent", "Fan speed.", |g| {
        g.fan_speed_pct
    });
    p.per_gpu(
        gpus,
        "gpuhealth_gpu_persistence_mode",
        "1 if persistence mode is enabled.",
        |g| g.persistence_mode.map(flag),
    );

    // Multi-series families, filled in one pass over the GPUs.
    let mut series: [Vec<(String, f64)>; 6] = Default::default();
    let mut reasons = Vec::new();
    for g in gpus {
        let values = [
            (0, "scope", "volatile", g.ecc_volatile_uncorrectable),
            (0, "scope", "aggregate", g.ecc_aggregate_uncorrectable),
            (1, "scope", "volatile", g.ecc_volatile_correctable),
            (1, "scope", "aggregate", g.ecc_aggregate_correctable),
            (2, "cause", "single_bit", g.retired_pages_single_bit),
            (2, "cause", "double_bit", g.retired_pages_double_bit),
            (3, "cause", "correctable", g.remapped_rows_correctable),
            (3, "cause", "uncorrectable", g.remapped_rows_uncorrectable),
            (4, "kind", "current", g.pcie_gen_current),
            (4, "kind", "max", g.pcie_gen_max),
            (5, "kind", "current", g.pcie_width_current),
            (5, "kind", "max", g.pcie_width_max),
        ];
        for (target, key, value, n) in values {
            if let Some(v) = as_f64(n) {
                series[target].push((gpu_labels(g, &[(key, value)]), v));
            }
        }
        for (reason, on) in &g.clock_event_reasons {
            reasons.push((gpu_labels(g, &[("reason", *reason)]), flag(*on)));
        }
    }
    let [ecc_unc, ecc_corr, retired, remapped, link_gen, link_width] = series;
    p.family(
        "gpuhealth_gpu_ecc_uncorrectable_errors",
        "Uncorrectable ECC errors (volatile: since driver load, aggregate: lifetime).",
        ecc_unc,
    );
    p.family(
        "gpuhealth_gpu_ecc_correctable_errors",
        "Correctable ECC errors (volatile: since driver load, aggregate: lifetime).",
        ecc_corr,
    );
    p.family(
        "gpuhealth_gpu_retired_pages",
        "Retired memory pages.",
        retired,
    );
    p.per_gpu(
        gpus,
        "gpuhealth_gpu_retired_pages_pending",
        "1 if page retirement is pending a reset.",
        |g| g.retired_pages_pending.map(flag),
    );
    p.family(
        "gpuhealth_gpu_remapped_rows",
        "Remapped memory rows.",
        remapped,
    );
    p.per_gpu(
        gpus,
        "gpuhealth_gpu_remapped_rows_pending",
        "1 if a row remapping is pending a reset.",
        |g| g.remapped_rows_pending.map(flag),
    );
    p.per_gpu(
        gpus,
        "gpuhealth_gpu_remapped_rows_failure",
        "1 if row remapping failed.",
        |g| g.remapped_rows_failure.map(flag),
    );
    p.family(
        "gpuhealth_gpu_pcie_link_gen",
        "PCIe link generation.",
        link_gen,
    );
    p.family(
        "gpuhealth_gpu_pcie_link_width",
        "PCIe link width (lanes).",
        link_width,
    );
    p.family(
        "gpuhealth_gpu_clock_event_reason_active",
        "1 if the clock event (throttle) reason is active.",
        reasons,
    );

    let severities = [
        Severity::Info,
        Severity::Warning,
        Severity::Unknown,
        Severity::Critical,
    ];
    let counts = severities
        .iter()
        .map(|s| {
            let name = format!("{s:?}").to_ascii_lowercase();
            (labels(&[("severity", name.as_str())]), r.count(*s) as f64)
        })
        .collect();
    p.family(
        "gpuhealth_findings",
        "Number of findings by severity.",
        counts,
    );

    // One series per (check, gpu): the most severe finding wins.
    let mut per_check: BTreeMap<(&str, String), Severity> = BTreeMap::new();
    for f in &r.findings {
        let gpu = f.gpu.map(|i| i.to_string()).unwrap_or_default();
        let entry = per_check.entry((f.check, gpu)).or_insert(f.severity);
        *entry = (*entry).max(f.severity);
    }
    let checks = per_check
        .into_iter()
        .map(|((check, gpu), sev)| {
            (
                labels(&[("check", check), ("gpu", gpu.as_str())]),
                f64::from(sev.exit_code()),
            )
        })
        .collect();
    p.family(
        "gpuhealth_check_status",
        "Status of each check with a finding, as a Nagios code (info findings are 0).",
        checks,
    );

    let mut xids: BTreeMap<(&str, u32), usize> = BTreeMap::new();
    for e in &r.xid_events {
        *xids.entry((e.pci.as_str(), e.code)).or_insert(0) += 1;
    }
    let xid_samples = xids
        .into_iter()
        .map(|((pci, code), n)| {
            let code = code.to_string();
            (labels(&[("pci", pci), ("xid", code.as_str())]), n as f64)
        })
        .collect();
    p.family(
        "gpuhealth_xid_events",
        "Xid events found in the kernel log input.",
        xid_samples,
    );

    p.out
}

/// Catalogue of checks for `--list-checks`.
pub fn check_list() -> String {
    let mut s = String::new();
    for c in checks::ALL {
        let _ = writeln!(s, "{}  {}", c.id, c.title);
        let _ = writeln!(s, "       {}", c.explanation);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_escaping() {
        assert_eq!(escape_label(r#"a"b\c"#), r#"a\"b\\c"#);
        assert_eq!(labels(&[]), "");
        assert_eq!(
            labels(&[("a", "1"), ("b", "x\ny")]),
            "{a=\"1\",b=\"x\\ny\"}"
        );
    }

    #[test]
    fn nagios_text_has_no_pipes() {
        assert_eq!(nagios_safe("a|b\nc"), "a/b c");
    }

    #[test]
    fn check_list_mentions_every_check() {
        let list = check_list();
        for c in checks::ALL {
            assert!(list.contains(c.id));
        }
    }
}
