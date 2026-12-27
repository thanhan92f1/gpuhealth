use clap::{Parser, ValueEnum};
use gpuhealth::checks::Config;
use gpuhealth::{output, report, smi, xid, Finding, Severity};
use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitCode};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Format {
    Text,
    Json,
    Nagios,
    Prometheus,
}

/// NVIDIA GPU health checker built on `nvidia-smi -q -x` and NVRM Xid
/// kernel log lines.
///
/// Exit status follows the Nagios convention in every output format:
/// 0 OK, 1 WARNING, 2 CRITICAL, 3 UNKNOWN.
#[derive(Parser, Debug)]
#[command(name = "gpuhealth", version)]
struct Cli {
    /// Read `nvidia-smi -q -x` XML from FILE instead of running nvidia-smi ("-" = stdin)
    #[arg(short, long, value_name = "FILE")]
    input: Option<String>,

    /// nvidia-smi executable to run when --input is not given
    #[arg(long, value_name = "PATH", default_value = "nvidia-smi")]
    nvidia_smi: String,

    /// Kernel log text to scan for NVRM Xid errors (dmesg, journalctl -k, kern.log; "-" = stdin)
    #[arg(long, value_name = "FILE")]
    xid_log: Option<String>,

    /// Scan `journalctl -k` for Xid errors
    #[arg(long)]
    journal: bool,

    /// How far back --journal looks (passed to journalctl --since)
    #[arg(long, value_name = "WHEN", default_value = "1 hour ago")]
    since: String,

    /// Output format
    #[arg(short, long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// Write the output to FILE atomically (for the node_exporter textfile collector)
    #[arg(short, long, value_name = "FILE")]
    output: Option<String>,

    /// Number of GPUs that must be visible; fewer is critical
    #[arg(long, value_name = "N")]
    expect_count: Option<usize>,

    /// Warn when a temperature is within this many degrees C of its threshold
    #[arg(long, value_name = "CELSIUS", default_value_t = 5.0)]
    temp_margin: f64,

    /// Allowed power draw above the enforced limit, in percent
    #[arg(long, value_name = "PERCENT", default_value_t = 5.0)]
    power_tolerance: f64,

    /// Retired pages at or above this count are critical (0 disables)
    #[arg(long, value_name = "N", default_value_t = 60)]
    max_retired_pages: u64,

    /// Warn when the driver is older than this version (e.g. 535.104.05)
    #[arg(long, value_name = "VERSION")]
    min_driver: Option<String>,

    /// Drop findings of this check ID (repeatable or comma separated, e.g. GH080)
    #[arg(long, value_name = "CHECK_ID", value_delimiter = ',')]
    ignore: Vec<String>,

    /// Print explanations for informational findings too (text format)
    #[arg(long)]
    explain: bool,

    /// List all checks with their IDs and explanations, then exit
    #[arg(long)]
    list_checks: bool,
}

fn read_source(path: &str) -> std::io::Result<String> {
    let bytes = if path == "-" {
        let mut buf = Vec::new();
        std::io::stdin().read_to_end(&mut buf)?;
        buf
    } else {
        std::fs::read(path)?
    };
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn one_line(text: &str, max: usize) -> String {
    let joined = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" / ");
    joined.chars().take(max).collect()
}

/// Run nvidia-smi. Returns its stdout and, when it failed, a description
/// of the failure (it may still have printed XML for the healthy GPUs).
fn run_smi(bin: &str) -> Result<(String, Option<String>), String> {
    let out = Command::new(bin)
        .args(["-q", "-x"])
        .output()
        .map_err(|e| format!("cannot run {bin}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Ok((stdout, None));
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut detail = one_line(&stderr, 400);
    if !stdout.trim_start().starts_with('<') {
        detail = one_line(&format!("{stderr}\n{stdout}"), 400);
    }
    Ok((
        stdout,
        Some(format!("{bin} -q -x failed ({}): {detail}", out.status)),
    ))
}

/// Collect and parse nvidia-smi data. Problems become findings.
fn acquire(cli: &Cli) -> (Option<smi::SmiLog>, Vec<Finding>) {
    let mut findings = Vec::new();
    let (xml, failure) = match &cli.input {
        Some(path) => match read_source(path) {
            Ok(text) => (text, None),
            Err(e) => {
                findings.push(report::smi_failure(&format!("cannot read {path}: {e}")));
                return (None, findings);
            }
        },
        None => match run_smi(&cli.nvidia_smi) {
            Ok(pair) => pair,
            Err(e) => {
                findings.push(report::smi_failure(&e));
                return (None, findings);
            }
        },
    };
    match smi::parse(&xml) {
        Ok(log) => {
            if let Some(f) = failure {
                findings.push(report::smi_failure(&f));
            }
            (Some(log), findings)
        }
        Err(e) => {
            let msg = match failure {
                Some(f) => f,
                None => format!("{e}; input begins: {}", one_line(&xml, 200)),
            };
            findings.push(report::smi_failure(&msg));
            (None, findings)
        }
    }
}

fn run_journal(since: &str) -> Result<String, String> {
    let out = Command::new("journalctl")
        .args([
            "-k",
            "-q",
            "--no-pager",
            "-o",
            "short-iso",
            "--since",
            since,
        ])
        .output()
        .map_err(|e| format!("cannot run journalctl: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "journalctl failed ({}): {}",
            out.status,
            one_line(&stderr, 300)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn write_atomic(path: &str, content: &str) -> std::io::Result<()> {
    let target = Path::new(path);
    let mut tmp_name = target
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    tmp_name.push(format!(".tmp.{}", std::process::id()));
    let tmp = target.with_file_name(tmp_name);
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, target).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.list_checks {
        print!("{}", output::check_list());
        return ExitCode::SUCCESS;
    }
    if cli.input.as_deref() == Some("-") && cli.xid_log.as_deref() == Some("-") {
        eprintln!("gpuhealth: --input and --xid-log cannot both read from stdin");
        return ExitCode::from(Severity::Unknown.exit_code());
    }

    let cfg = Config {
        expect_count: cli.expect_count,
        temp_margin: cli.temp_margin,
        power_tolerance_pct: cli.power_tolerance,
        max_retired_pages: cli.max_retired_pages,
        min_driver: cli.min_driver.clone(),
        ignore: cli.ignore.iter().map(|s| s.trim().to_string()).collect(),
    };

    let (log, mut findings) = acquire(&cli);

    let mut xids = Vec::new();
    if let Some(path) = &cli.xid_log {
        match read_source(path) {
            Ok(text) => xids.extend(xid::parse_log(&text)),
            Err(e) => findings.push(report::source_warning(&format!(
                "cannot read kernel log {path}: {e}"
            ))),
        }
    }
    if cli.journal {
        match run_journal(&cli.since) {
            Ok(text) => xids.extend(xid::parse_log(&text)),
            Err(e) => findings.push(report::source_warning(&e)),
        }
    }

    let rep = report::build(log.as_ref(), findings, xids, &cfg);
    let rendered = match cli.format {
        Format::Text => output::text(&rep, cli.explain),
        Format::Json => output::json(&rep),
        Format::Nagios => output::nagios(&rep, &cfg),
        Format::Prometheus => output::prometheus(&rep),
    };

    match &cli.output {
        Some(path) => {
            if let Err(e) = write_atomic(path, &rendered) {
                eprintln!("gpuhealth: cannot write {path}: {e}");
                return ExitCode::from(Severity::Unknown.exit_code());
            }
        }
        None => print!("{rendered}"),
    }
    ExitCode::from(rep.status.exit_code())
}
