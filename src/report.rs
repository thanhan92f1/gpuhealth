//! Assemble findings into a report.

use crate::checks::{self, Config, Finding};
use crate::severity::Severity;
use crate::smi::SmiLog;
use crate::summary::{summarize, GpuSummary};
use crate::values::clean;
use crate::xid::XidEvent;
use serde::Serialize;

/// The complete result of one run.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub tool_version: &'static str,
    /// Overall status: the most severe finding (informational findings
    /// count as OK).
    pub status: Severity,
    /// True when nvidia-smi data was available.
    pub source_ok: bool,
    pub timestamp: Option<String>,
    pub driver_version: Option<String>,
    pub cuda_version: Option<String>,
    pub gpus: Vec<GpuSummary>,
    pub findings: Vec<Finding>,
    pub xid_events: Vec<XidEvent>,
}

impl Report {
    /// Number of findings with the given severity.
    pub fn count(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }
}

/// Classify an nvidia-smi failure message (non-zero exit, error text instead
/// of XML) into a finding.
pub fn smi_failure(message: &str) -> Finding {
    let lower = message.to_ascii_lowercase();
    const LOST: [&str; 5] = [
        "fallen off the bus",
        "unable to determine the device handle",
        "gpu is lost",
        "requires reset",
        "unknown error",
    ];
    if LOST.iter().any(|p| lower.contains(p)) {
        Finding::global(&checks::GPU_LOST, Severity::Critical, message)
    } else if lower.contains("no devices were found") {
        Finding::global(&checks::GPU_COUNT, Severity::Critical, message)
    } else {
        Finding::global(&checks::SOURCE, Severity::Unknown, message)
    }
}

/// A secondary data source (kernel log) could not be read.
pub fn source_warning(message: &str) -> Finding {
    Finding::global(&checks::SOURCE, Severity::Warning, message)
}

/// Run all checks. `log` is `None` when nvidia-smi data is unavailable;
/// `findings` carries findings produced while collecting data.
pub fn build(
    log: Option<&SmiLog>,
    mut findings: Vec<Finding>,
    xids: Vec<XidEvent>,
    cfg: &Config,
) -> Report {
    let gpus: Vec<GpuSummary> = log
        .map(|l| {
            l.gpus
                .iter()
                .enumerate()
                .map(|(i, g)| summarize(i, g))
                .collect()
        })
        .unwrap_or_default();

    if let Some(l) = log {
        for g in &gpus {
            checks::check_gpu(g, cfg, &mut findings);
        }
        checks::check_fleet(
            &gpus,
            clean(&l.driver_version),
            clean(&l.cuda_version),
            cfg,
            &mut findings,
        );
    }
    checks::check_xids(&gpus, &xids, &mut findings);

    findings.retain(|f| !cfg.ignore.iter().any(|id| id.eq_ignore_ascii_case(f.check)));
    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then(a.gpu.cmp(&b.gpu))
            .then(a.check.cmp(b.check))
    });

    let mut status = findings
        .iter()
        .map(|f| f.severity)
        .max()
        .unwrap_or(Severity::Ok);
    if status == Severity::Info {
        status = Severity::Ok;
    }

    Report {
        tool_version: env!("CARGO_PKG_VERSION"),
        status,
        source_ok: log.is_some(),
        timestamp: log.and_then(|l| clean(&l.timestamp).map(str::to_string)),
        driver_version: log.and_then(|l| clean(&l.driver_version).map(str::to_string)),
        cuda_version: log.and_then(|l| clean(&l.cuda_version).map(str::to_string)),
        gpus,
        findings,
        xid_events: xids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_smi_failures() {
        let msg = "Unable to determine the device handle for GPU0000:3B:00.0: Unknown Error";
        let f = smi_failure(msg);
        assert_eq!((f.check, f.severity), ("GH002", Severity::Critical));
        let f = smi_failure("No devices were found");
        assert_eq!((f.check, f.severity), ("GH003", Severity::Critical));
        let f = smi_failure("cannot run nvidia-smi: No such file or directory (os error 2)");
        assert_eq!((f.check, f.severity), ("GH001", Severity::Unknown));
    }

    #[test]
    fn failure_only_report() {
        let cfg = Config::default();
        let r = build(
            None,
            vec![smi_failure("nvidia-smi not found")],
            vec![],
            &cfg,
        );
        assert_eq!(r.status, Severity::Unknown);
        assert!(!r.source_ok);
        assert!(r.gpus.is_empty());
    }

    #[test]
    fn ignore_and_sort() {
        let cfg = Config {
            ignore: vec!["gh001".to_string()],
            ..Default::default()
        };
        let findings = vec![
            source_warning("kernel log unreadable"),
            Finding::global(&checks::GPU_COUNT, Severity::Critical, "x"),
            Finding::global(&checks::DRIVER, Severity::Info, "y"),
        ];
        let r = build(None, findings, vec![], &cfg);
        assert_eq!(r.findings.len(), 2);
        assert_eq!(r.findings[0].check, "GH003");
        assert_eq!(r.status, Severity::Critical);
        assert_eq!(r.count(Severity::Info), 1);
    }

    #[test]
    fn info_only_is_ok() {
        let cfg = Config::default();
        let findings = vec![Finding::global(&checks::DRIVER, Severity::Info, "y")];
        assert_eq!(build(None, findings, vec![], &cfg).status, Severity::Ok);
    }
}
