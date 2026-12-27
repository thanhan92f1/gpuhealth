//! Finding severities and their mapping to plugin exit codes.

use serde::Serialize;

/// How serious a finding is. The order is significant: the overall status of
/// a report is the maximum severity of its findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Nothing to report.
    Ok,
    /// Informational only; never changes the exit code.
    Info,
    /// Needs attention but the GPU is still usable.
    Warning,
    /// The data needed to judge health could not be obtained.
    Unknown,
    /// The GPU is failing, lost or needs a reset.
    Critical,
}

impl Severity {
    /// Upper-case label as used by Nagios plugins.
    pub fn label(self) -> &'static str {
        match self {
            Severity::Ok => "OK",
            Severity::Info => "INFO",
            Severity::Warning => "WARNING",
            Severity::Unknown => "UNKNOWN",
            Severity::Critical => "CRITICAL",
        }
    }

    /// Exit code following the Nagios plugin convention
    /// (0 OK, 1 WARNING, 2 CRITICAL, 3 UNKNOWN).
    pub fn exit_code(self) -> u8 {
        match self {
            Severity::Ok | Severity::Info => 0,
            Severity::Warning => 1,
            Severity::Critical => 2,
            Severity::Unknown => 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordering_puts_critical_last() {
        let mut v = vec![
            Severity::Critical,
            Severity::Info,
            Severity::Unknown,
            Severity::Ok,
            Severity::Warning,
        ];
        v.sort();
        assert_eq!(
            v,
            vec![
                Severity::Ok,
                Severity::Info,
                Severity::Warning,
                Severity::Unknown,
                Severity::Critical
            ]
        );
    }

    #[test]
    fn exit_codes_follow_nagios() {
        assert_eq!(Severity::Ok.exit_code(), 0);
        assert_eq!(Severity::Info.exit_code(), 0);
        assert_eq!(Severity::Warning.exit_code(), 1);
        assert_eq!(Severity::Critical.exit_code(), 2);
        assert_eq!(Severity::Unknown.exit_code(), 3);
        assert_eq!(Severity::Warning.label(), "WARNING");
    }
}
