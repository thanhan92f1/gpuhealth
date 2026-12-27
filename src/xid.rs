//! NVRM Xid error lines from the kernel log.
//!
//! The NVIDIA driver logs GPU errors as
//! `NVRM: Xid (PCI:0000:3b:00): 79, pid=..., name=..., <description>`.
//! Names, catalog actions and explanations below were checked on 2026-12-28
//! against NVIDIA's public Xid catalog
//! (<https://docs.nvidia.com/deploy/xid-errors/analyzing-xid-catalog.html>,
//! page dated 2026-12-22). gpuhealth's severity is its own mapping of the
//! catalog action: RESET_GPU / CONTACT_SUPPORT and the DBE / NVLink
//! workflows are critical, application-level actions are warnings and
//! IGNORE-type events are informational (except Xid 92, kept as a warning
//! because NVIDIA's investigatory action for it is to contact support).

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
    /// "In-operation" action key from NVIDIA's Xid catalog
    /// (for example `RESET_GPU`, `RESTART_APP`, `CONTACT_SUPPORT`).
    pub catalog_action: &'static str,
    /// Short explanation of the cause and what to do.
    pub action: &'static str,
}

/// Xid codes gpuhealth knows about. Unknown codes are reported as warnings.
pub const XID_TABLE: &[XidInfo] = &[
    XidInfo {
        code: 13,
        name: "Graphics Engine Exception",
        severity: Severity::Warning,
        catalog_action: "RESTART_APP",
        action: "logged for general user application faults; restart the application, and run \
                 diagnostics if it repeats across workloads",
    },
    XidInfo {
        code: 31,
        name: "GPU memory page fault",
        severity: Severity::Warning,
        catalog_action: "RESTART_APP",
        action: "MMU fault such as an illegal address access, usually by the application; restart \
                 the application",
    },
    XidInfo {
        code: 43,
        name: "GPU stopped processing",
        severity: Severity::Info,
        catalog_action: "IGNORE",
        action: "a user application hit a software-induced fault and had to terminate; no action \
                 needed for the GPU",
    },
    XidInfo {
        code: 45,
        name: "Preemptive cleanup, due to previous errors",
        severity: Severity::Info,
        catalog_action: "WORKFLOW_XID_45",
        action: "the driver tore down an aborted application; look at the Xids logged just before \
                 it",
    },
    XidInfo {
        code: 48,
        name: "Double Bit ECC Error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_XID_DBE",
        action: "uncorrectable error on the GPU; follow the DBE workflow (reset the GPU, treat \
                 repeats as hardware)",
    },
    XidInfo {
        code: 61,
        name: "Internal micro-controller breakpoint (PMU_BREAKPOINT)",
        severity: Severity::Warning,
        catalog_action: "UNEXPECTED_ERR_REPORT_ISSUE",
        action: "listed as unused in the current catalog; unexpected on current products, report \
                 it to NVIDIA",
    },
    XidInfo {
        code: 62,
        name: "Internal micro-controller halt",
        severity: Severity::Critical,
        catalog_action: "RESET_GPU",
        action: "reset the GPU; report the issue if it recurs",
    },
    XidInfo {
        code: 63,
        name: "GPU memory remapping event",
        severity: Severity::Warning,
        catalog_action: "RESET_GPU_DEFERRED",
        action: "an ECC page retirement / row remap was recorded; reset the GPU once the current \
                 workload completes",
    },
    XidInfo {
        code: 64,
        name: "GPU memory remapping failure",
        severity: Severity::Critical,
        catalog_action: "RESET_GPU",
        action: "the remapping could not be recorded; reset the GPU and contact support",
    },
    XidInfo {
        code: 74,
        name: "NVLink error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_NVLINK_ERR",
        action: "problem with an NVLink connection to another GPU or NVSwitch; follow the NVLink \
                 workflow",
    },
    XidInfo {
        code: 79,
        name: "GPU has fallen off the bus",
        severity: Severity::Critical,
        catalog_action: "CONTACT_SUPPORT",
        action: "the driver cannot reach the GPU over PCI Express; restart the node and contact \
                 support",
    },
    XidInfo {
        code: 92,
        name: "High single-bit ECC error rate",
        severity: Severity::Warning,
        catalog_action: "IGNORE",
        action: "correctable, but too many; no immediate action, contact support / return the GPU \
                 if it persists",
    },
    XidInfo {
        code: 94,
        name: "Contained memory error",
        severity: Severity::Warning,
        catalog_action: "RESTART_APP",
        action: "an uncorrectable memory error contained to one application; restart that \
                 application",
    },
    XidInfo {
        code: 95,
        name: "Uncontained memory error",
        severity: Severity::Critical,
        catalog_action: "RESET_GPU",
        action: "an uncorrectable memory error affecting multiple applications; reset the GPU",
    },
    XidInfo {
        code: 119,
        name: "GSP RPC Timeout",
        severity: Severity::Critical,
        catalog_action: "RESET_GPU",
        action: "error in code running on the GPU System Processor; reset the GPU (three in a row \
                 raise Xid 154)",
    },
    XidInfo {
        code: 120,
        name: "GSP Error",
        severity: Severity::Critical,
        catalog_action: "RESET_GPU",
        action: "error in code running on the GPU System Processor; reset the GPU",
    },
    XidInfo {
        code: 140,
        name: "ECC Unrecovered Error",
        severity: Severity::Critical,
        catalog_action: "RESET_GPU",
        action: "reset the GPU, and if the problem persists contact the hardware vendor",
    },
    XidInfo {
        code: 143,
        name: "GPU Initialization Error",
        severity: Severity::Critical,
        catalog_action: "RESET_GPU",
        action: "the GPU failed to initialise; reset it and contact support if it persists",
    },
    XidInfo {
        code: 144,
        name: "NVLINK: SAW Error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_NVLINK5_ERR",
        action: "NVLink 5 error; the required action (GPU reset or support) depends on NVIDIA's \
                 Xid 144-150 decode table",
    },
    XidInfo {
        code: 145,
        name: "NVLINK: RLW Error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_NVLINK5_ERR",
        action: "NVLink 5 error; the required action (GPU reset or support) depends on NVIDIA's \
                 Xid 144-150 decode table",
    },
    XidInfo {
        code: 146,
        name: "NVLINK: TLW Error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_NVLINK5_ERR",
        action: "NVLink 5 error; the required action (GPU reset or support) depends on NVIDIA's \
                 Xid 144-150 decode table",
    },
    XidInfo {
        code: 147,
        name: "NVLINK: TREX Error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_NVLINK5_ERR",
        action: "NVLink 5 error; the required action (GPU reset or support) depends on NVIDIA's \
                 Xid 144-150 decode table",
    },
    XidInfo {
        code: 148,
        name: "NVLINK: NVLPW_CTRL Error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_NVLINK5_ERR",
        action: "NVLink 5 error; the required action (GPU reset or support) depends on NVIDIA's \
                 Xid 144-150 decode table",
    },
    XidInfo {
        code: 149,
        name: "NVLINK: NETIR Error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_NVLINK5_ERR",
        action: "NVLink 5 error; the required action (GPU reset or support) depends on NVIDIA's \
                 Xid 144-150 decode table",
    },
    XidInfo {
        code: 150,
        name: "NVLINK: MSE Error",
        severity: Severity::Critical,
        catalog_action: "WORKFLOW_NVLINK5_ERR",
        action: "NVLink 5 error; the required action (GPU reset or support) depends on NVIDIA's \
                 Xid 144-150 decode table",
    },
    XidInfo {
        code: 154,
        name: "GPU Recovery Action Changed",
        severity: Severity::Warning,
        catalog_action: "XID_154",
        action: "summarises the recovery action for the other Xids in the same burst; follow the \
                 action in the message (it overrides them)",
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
        assert_eq!(lookup(43).unwrap().severity, Severity::Info);
        assert_eq!(lookup(95).unwrap().catalog_action, "RESET_GPU");
        assert_eq!(lookup(147).unwrap().name, "NVLINK: TREX Error");
        assert!(lookup(1).is_none());
    }
}
