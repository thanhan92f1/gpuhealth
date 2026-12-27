//! NVRM Xid error lines from the kernel log.
//!
//! The NVIDIA driver logs GPU errors as
//! `NVRM: Xid (PCI:0000:3b:00): 79, pid=..., name=..., <description>`.
//! Meanings and recommended actions below are summarised from NVIDIA's
//! public Xid documentation: <https://docs.nvidia.com/deploy/xid-errors/>.

use crate::severity::Severity;
use serde::Serialize;

/// One Xid line found in a kernel log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct XidEvent {
    /// 1-based line number in the input.
    pub line: usize,
    /// Normalised PCI address `dddd:bb:dd` (lower case), or the raw text
    /// when it cannot be normalised.
    pub pci: String,
    pub code: u32,
    /// Free text after the code (pid, process name, description).
    pub detail: String,
}

/// Static description of a known Xid code.
#[derive(Debug, Clone, Copy)]
pub struct XidInfo {
    pub code: u32,
    pub name: &'static str,
    pub severity: Severity,
    pub action: &'static str,
}

/// Xid codes gpuhealth knows about. Unknown codes are reported as warnings.
pub const XID_TABLE: &[XidInfo] = &[
    XidInfo {
        code: 13,
        name: "Graphics Engine Exception",
        severity: Severity::Warning,
        action: "usually an application fault (e.g. out-of-range access); if it repeats across \
                 different workloads, run GPU diagnostics",
    },
    XidInfo {
        code: 31,
        name: "GPU memory page fault",
        severity: Severity::Warning,
        action: "usually an illegal memory access by the application; investigate the workload",
    },
    XidInfo {
        code: 43,
        name: "GPU stopped processing",
        severity: Severity::Warning,
        action: "the application hit a software-induced fault; the GPU remains healthy",
    },
    XidInfo {
        code: 45,
        name: "Preemptive cleanup, due to previous errors",
        severity: Severity::Info,
        action: "follows other Xids or a killed process; look at the preceding errors",
    },
    XidInfo {
        code: 48,
        name: "Double Bit ECC Error",
        severity: Severity::Critical,
        action: "uncorrectable memory error; reset the GPU, and if it recurs treat as hardware",
    },
    XidInfo {
        code: 61,
        name: "Internal micro-controller breakpoint/warning",
        severity: Severity::Warning,
        action: "reset the GPU if workloads are affected; report repeated events to NVIDIA",
    },
    XidInfo {
        code: 62,
        name: "Internal micro-controller halt",
        severity: Severity::Critical,
        action: "reset the GPU; persistent occurrences indicate hardware or driver failure",
    },
    XidInfo {
        code: 63,
        name: "ECC page retirement or row remapping recording event",
        severity: Severity::Warning,
        action: "a page retirement / row remap was recorded; reset the GPU to apply it",
    },
    XidInfo {
        code: 64,
        name: "ECC page retirement or row remapper recording failure",
        severity: Severity::Critical,
        action: "the retirement could not be recorded; drain and reset, replace if it recurs",
    },
    XidInfo {
        code: 74,
        name: "NVLink Error",
        severity: Severity::Critical,
        action: "check NVLink/NVSwitch connections; reset the GPU, replace if persistent",
    },
    XidInfo {
        code: 79,
        name: "GPU has fallen off the bus",
        severity: Severity::Critical,
        action: "the GPU is unreachable; reboot the node and check power, cooling and seating",
    },
    XidInfo {
        code: 92,
        name: "High single-bit ECC error rate",
        severity: Severity::Warning,
        action: "watch retired pages / remapped rows; plan a reset and diagnostics",
    },
    XidInfo {
        code: 94,
        name: "Contained ECC error",
        severity: Severity::Warning,
        action: "only the affected application was terminated; reset the GPU when convenient",
    },
    XidInfo {
        code: 95,
        name: "Uncontained ECC error",
        severity: Severity::Critical,
        action: "all applications on the GPU are affected; reset the GPU",
    },
    XidInfo {
        code: 119,
        name: "GSP RPC timeout",
        severity: Severity::Critical,
        action: "the GPU System Processor stopped responding; reset the GPU or reboot",
    },
    XidInfo {
        code: 120,
        name: "GSP error",
        severity: Severity::Critical,
        action: "the GPU System Processor reported an error; reset the GPU or reboot",
    },
];

/// Look up a code in [`XID_TABLE`].
pub fn lookup(code: u32) -> Option<&'static XidInfo> {
    XID_TABLE.iter().find(|x| x.code == code)
}

/// Normalise a PCI address to `dddd:bb:dd`.
///
/// Accepts the kernel form (`PCI:0000:3b:00`, `0000:3b:00`) and the
/// nvidia-smi form (`00000000:3B:00.0`).
pub fn short_pci(id: &str) -> Option<String> {
    let id = id.trim();
    let id = id.strip_prefix("PCI:").unwrap_or(id);
    let id = id.split('.').next()?;
    let parts: Vec<&str> = id.split(':').collect();
    let hex = |s: &str| u32::from_str_radix(s.trim(), 16).ok();
    let (domain, bus, device) = match parts.as_slice() {
        [d, b, v] => (hex(d)?, hex(b)?, hex(v)?),
        [b, v] => (0, hex(b)?, hex(v)?),
        _ => return None,
    };
    Some(format!("{domain:04x}:{bus:02x}:{device:02x}"))
}

/// Parse one line; returns `(pci, code, detail)` for Xid lines.
pub fn parse_line(line: &str) -> Option<(String, u32, String)> {
    const MARKER: &str = "NVRM: Xid (";
    let start = line.find(MARKER)? + MARKER.len();
    let rest = &line[start..];
    let close = rest.find("):")?;
    let raw_pci = rest[..close].trim();
    let pci = short_pci(raw_pci).unwrap_or_else(|| raw_pci.to_ascii_lowercase());
    let after = rest[close + 2..].trim_start();
    let digits = after.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let code = after[..digits].parse().ok()?;
    let detail = after[digits..].trim_start_matches(',').trim().to_string();
    Some((pci, code, detail))
}

/// Extract every Xid event from kernel log text (`dmesg`, `journalctl -k`,
/// `/var/log/kern.log`, ...).
pub fn parse_log(text: &str) -> Vec<XidEvent> {
    text.lines()
        .enumerate()
        .filter_map(|(i, line)| {
            parse_line(line).map(|(pci, code, detail)| XidEvent {
                line: i + 1,
                pci,
                code,
                detail,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_pci_addresses() {
        assert_eq!(short_pci("PCI:0000:3b:00").as_deref(), Some("0000:3b:00"));
        assert_eq!(short_pci("00000000:3B:00.0").as_deref(), Some("0000:3b:00"));
        assert_eq!(short_pci("0001:AF:01.0").as_deref(), Some("0001:af:01"));
        assert_eq!(short_pci("3b:00").as_deref(), Some("0000:3b:00"));
        assert_eq!(short_pci("garbage"), None);
        assert_eq!(short_pci("zz:00:00"), None);
    }

    #[test]
    fn parses_dmesg_line() {
        let line = "[ 9123.456789] NVRM: Xid (PCI:0000:3b:00): 48, pid='<unknown>', \
                    name=<unknown>, An uncorrectable double bit error (DBE) has been detected";
        let (pci, code, detail) = parse_line(line).unwrap();
        assert_eq!(pci, "0000:3b:00");
        assert_eq!(code, 48);
        assert!(detail.starts_with("pid='<unknown>'"));
    }

    #[test]
    fn parses_journal_line_with_crlf() {
        let line = "Dec 01 03:12:44 node kernel: NVRM: Xid (PCI:0000:AF:00): 79, \
                    pid=1234, name=python3, GPU has fallen off the bus.\r";
        let (pci, code, detail) = parse_line(line).unwrap();
        assert_eq!(pci, "0000:af:00");
        assert_eq!(code, 79);
        assert!(detail.ends_with("bus."));
    }

    #[test]
    fn parses_old_format_without_pci_prefix() {
        let (pci, code, _) = parse_line("NVRM: Xid (0000:01:00): 31, Ch 00000010").unwrap();
        assert_eq!(pci, "0000:01:00");
        assert_eq!(code, 31);
    }

    #[test]
    fn ignores_other_lines() {
        assert!(parse_line("NVRM: GPU at PCI:0000:3b:00: GPU-00000000").is_none());
        assert!(parse_line("NVRM: Xid (PCI:0000:3b:00): abc").is_none());
        assert!(parse_line("").is_none());
    }

    #[test]
    fn parse_log_keeps_line_numbers() {
        let log = "boot\nNVRM: Xid (PCI:0000:3b:00): 13, a\nnoise\n\
                   NVRM: Xid (PCI:0000:3b:00): 63, b\n";
        let events = parse_log(log);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].line, 2);
        assert_eq!(events[1].line, 4);
        assert_eq!(events[1].code, 63);
        assert_eq!(events[1].detail, "b");
    }

    #[test]
    fn table_is_sorted_and_unique() {
        for pair in XID_TABLE.windows(2) {
            assert!(pair[0].code < pair[1].code);
        }
        assert_eq!(lookup(79).unwrap().severity, Severity::Critical);
        assert_eq!(lookup(45).unwrap().severity, Severity::Info);
        assert!(lookup(1).is_none());
    }
}
