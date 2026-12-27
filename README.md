# gpuhealth

[![CI](https://github.com/thanhan92f1/gpuhealth/actions/workflows/ci.yml/badge.svg)](https://github.com/thanhan92f1/gpuhealth/actions/workflows/ci.yml)

A small, single-binary health checker for NVIDIA GPU servers and GPU VPS
hosts that do not run a full DCGM stack. It reads `nvidia-smi -q -x` (live or
from a saved file) and, optionally, NVRM Xid lines from the kernel log, runs a
set of hardware health checks and prints the result as text, JSON, a Nagios
plugin line with performance data, or a Prometheus textfile.

Why: on a fleet of GPU nodes, the failures that matter (uncorrectable ECC
errors, pending row remaps, a GPU that fell off the bus, hardware slowdown
from a failing PSU, a PCIe link that trained at x8) are all visible in
`nvidia-smi -q` output and the kernel log, but nobody reads 300 lines of XML
per GPU. `gpuhealth` turns that into a handful of findings with an ID, a
severity, a short explanation and an exit code your monitoring already
understands.

## Install

Download a binary from the
[releases page](https://github.com/thanhan92f1/gpuhealth/releases). Linux
builds are static (musl) for amd64 and arm64, so they run on any distribution.
Windows amd64 is included because `nvidia-smi` exists there too. macOS builds
are provided for offline analysis of saved XML files only.

```sh
sha256sum -c SHA256SUMS --ignore-missing
tar -xzf gpuhealth-v0.1.0-x86_64-unknown-linux-musl.tar.gz
sudo install gpuhealth-v0.1.0-x86_64-unknown-linux-musl/gpuhealth /usr/local/bin/
```

Or build from source with a recent stable Rust toolchain:

```sh
cargo install --git https://github.com/thanhan92f1/gpuhealth
```

## Usage

```sh
gpuhealth                                 # run nvidia-smi -q -x, text report
gpuhealth --expect-count 8 --journal      # also require 8 GPUs and scan journalctl -k
gpuhealth --input saved.xml               # offline: analyse a saved nvidia-smi -q -x
nvidia-smi -q -x | gpuhealth --input -    # XML from stdin
dmesg | gpuhealth --xid-log -             # Xid lines from stdin
gpuhealth --format json                   # machine-readable report
gpuhealth --format nagios                 # Nagios/Icinga plugin
gpuhealth --format prometheus -o /var/lib/node_exporter/textfile/gpuhealth.prom
gpuhealth --list-checks                   # every check with its explanation
```

The exit status follows the Nagios plugin convention in every output format:
`0` OK, `1` WARNING, `2` CRITICAL, `3` UNKNOWN (nvidia-smi missing or its
output unreadable). Informational findings never change the exit code.

### Options

| Option | Default | Meaning |
| --- | --- | --- |
| `-i, --input FILE` | run nvidia-smi | Read `nvidia-smi -q -x` XML from a file (`-` = stdin) |
| `--nvidia-smi PATH` | `nvidia-smi` | Executable to run when `--input` is not given |
| `--xid-log FILE` | | Kernel log text to scan for Xid errors (`-` = stdin) |
| `--journal` | off | Run `journalctl -k --since <WHEN>` and scan it |
| `--since WHEN` | `1 hour ago` | Look-back window for `--journal` |
| `-f, --format` | `text` | `text`, `json`, `nagios` or `prometheus` |
| `-o, --output FILE` | stdout | Write atomically (temporary file, then rename) |
| `--expect-count N` | | Fewer visible GPUs is critical, more is a warning |
| `--temp-margin C` | `5` | Warn this close to a temperature threshold |
| `--power-tolerance PCT` | `5` | Allowed draw above the enforced power limit |
| `--max-retired-pages N` | `60` | Retired pages at or above N are critical (`0` disables) |
| `--min-driver VER` | | Warn when the driver is older |
| `--ignore ID[,ID]` | | Drop findings for these check IDs |
| `--explain` | off | Also print explanations for informational findings |

### Example: text

```text
$ gpuhealth --input h100.xml
gpuhealth CRITICAL: 2 GPU(s), driver 550.54.15, CUDA 12.4; 3 critical, 7 warning, 0 unknown, 3 info
  gpu0 00000000:18:00.0 NVIDIA H100 80GB HBM3: temp 61 C, power 402.37/700 W, pcie gen5 x16
  gpu1 00000000:2A:00.0 NVIDIA H100 80GB HBM3: temp 85 C, power 760.12/700 W, pcie gen5 x16
[CRITICAL] GH010 gpu1 (00000000:2A:00.0): 2 uncorrectable ECC error(s) since the driver was loaded
    uncorrectable ECC errors since driver load: Volatile uncorrectable (double-bit) ECC errors ...
[CRITICAL] GH100 gpu1 (00000000:2A:00.0): driver reports that a GPU reset is required
...
```

### Example: Nagios / Icinga

```text
$ gpuhealth --format nagios
GPUHEALTH WARNING - gpu1: GPU at 85 C, within 5 C of the slowdown threshold of 89 C | gpu0_temp=61;84;89;; gpu0_power=402.37;;;0;700 gpu0_ecc_unc=0;;0;0; ...
[WARNING] GH030 gpu1: GPU at 85 C, within 5 C of the slowdown threshold of 89 C
```

Icinga 2 command definition:

```text
object CheckCommand "gpuhealth" {
  command = [ "/usr/local/bin/gpuhealth", "--format", "nagios" ]
  arguments = {
    "--expect-count" = "$gpuhealth_expect_count$"
    "--xid-log" = "$gpuhealth_xid_log$"
  }
}
```

### Example: Prometheus textfile collector

Run from cron or a systemd timer. The file is replaced atomically, so
node_exporter never reads a half-written file:

```sh
*/2 * * * * root /usr/local/bin/gpuhealth --journal --since "3 min ago" --format prometheus -o /var/lib/node_exporter/textfile/gpuhealth.prom
```

Metrics (all gauges): `gpuhealth_up`, `gpuhealth_status`, `gpuhealth_gpus`,
`gpuhealth_driver_info`, `gpuhealth_gpu_info`,
`gpuhealth_gpu_temperature_celsius`, `..._temperature_slowdown_celsius`,
`..._temperature_shutdown_celsius`, `..._memory_temperature_celsius`,
`gpuhealth_gpu_power_draw_watts`, `gpuhealth_gpu_power_limit_watts`,
`gpuhealth_gpu_fan_speed_percent`, `gpuhealth_gpu_persistence_mode`,
`gpuhealth_gpu_ecc_uncorrectable_errors{scope}`,
`gpuhealth_gpu_ecc_correctable_errors{scope}`,
`gpuhealth_gpu_retired_pages{cause}`, `gpuhealth_gpu_retired_pages_pending`,
`gpuhealth_gpu_remapped_rows{cause}`, `gpuhealth_gpu_remapped_rows_pending`,
`gpuhealth_gpu_remapped_rows_failure`, `gpuhealth_gpu_pcie_link_gen{kind}`,
`gpuhealth_gpu_pcie_link_width{kind}`,
`gpuhealth_gpu_clock_event_reason_active{reason}`,
`gpuhealth_findings{severity}`, `gpuhealth_check_status{check,gpu}` and
`gpuhealth_xid_events{pci,xid}`. Per-GPU series carry `gpu` (index) and
`bus_id` labels. A simple alert:

```yaml
- alert: GPUHealthCritical
  expr: gpuhealth_status == 2 or gpuhealth_up == 0
  for: 5m
```

## Checks

| ID | Check | Severity |
| --- | --- | --- |
| GH001 | nvidia-smi missing, failing or unparsable; kernel log unreadable | unknown / warning |
| GH002 | GPU lost: fallen off the bus, device handle errors, error markers instead of name/UUID | critical |
| GH003 | Fewer GPUs than `--expect-count` (more is a warning), "No devices were found" | critical |
| GH010 | Volatile uncorrectable ECC errors (since driver load) | critical |
| GH011 | Aggregate (lifetime) uncorrectable ECC errors | warning |
| GH012 | ECC mode change pending / ECC disabled on a capable card | warning / info |
| GH020 | Page retirement pending a reset (pre-Ampere) | warning |
| GH021 | Retired pages: any double-bit retirement / total at `--max-retired-pages` | warning / critical |
| GH022 | Row remapping pending a reset (A100, H100 and later) | warning |
| GH023 | Row remapping failure | critical |
| GH024 | Rows remapped after uncorrectable errors | info |
| GH030 | GPU temperature vs the card's own slowdown / shutdown / max operating thresholds | warning / critical |
| GH031 | Memory temperature vs the card's maximum memory temperature | warning / critical |
| GH040 | Active HW slowdown, HW thermal slowdown, HW power brake or SW thermal slowdown (idle, application clocks and sync boost are ignored; SW power cap is info) | warning |
| GH050 | Power draw above the enforced limit plus tolerance | warning |
| GH060 | PCIe link narrower than maximum, or lower generation while busy | warning |
| GH070 | Fan speed sensor reports an error | critical |
| GH080 | Persistence mode disabled (Linux) | info |
| GH090 | MIG mode change pending / MIG enabled | warning / info |
| GH100 | Driver reports reset required, drain-and-reset recommended or a recovery action (R535+) | critical / warning |
| GH110 | Driver and CUDA version (warning when older than `--min-driver`) | info / warning |
| GH120 | Xid error in the kernel log, one finding per GPU and Xid code | from the Xid table below |

A lower PCIe generation at idle is not reported: GPUs legitimately downshift
the link in low power states (P8 and similar).

### Xid codes

Names and actions were checked on 2026-12-28 against NVIDIA's public
[Xid catalog](https://docs.nvidia.com/deploy/xid-errors/analyzing-xid-catalog.html)
(page dated 2026-12-22). The "NVIDIA action" column is the catalog's
in-operation action key; the severity is gpuhealth's mapping of it
(reset / contact support / DBE and NVLink workflows are critical,
application restarts are warnings, IGNORE-type events are info; Xid 92 stays
a warning because the catalog's investigatory action is to contact support).
Codes not in the table are reported as warnings. When Xid 154 appears, the
recovery action in its message overrides the others, as the catalog says.

| Xid | Name | NVIDIA action | Severity |
| --- | --- | --- | --- |
| 13 | Graphics Engine Exception | `RESTART_APP` | warning |
| 31 | GPU memory page fault | `RESTART_APP` | warning |
| 43 | GPU stopped processing | `IGNORE` | info |
| 45 | Preemptive cleanup, due to previous errors | `WORKFLOW_XID_45` | info |
| 48 | Double Bit ECC Error | `WORKFLOW_XID_DBE` | critical |
| 61 | Internal micro-controller breakpoint (PMU_BREAKPOINT) | `UNEXPECTED_ERR_REPORT_ISSUE` | warning |
| 62 | Internal micro-controller halt | `RESET_GPU` | critical |
| 63 | GPU memory remapping event | `RESET_GPU_DEFERRED` | warning |
| 64 | GPU memory remapping failure | `RESET_GPU` | critical |
| 74 | NVLink error | `WORKFLOW_NVLINK_ERR` | critical |
| 79 | GPU has fallen off the bus | `CONTACT_SUPPORT` | critical |
| 92 | High single-bit ECC error rate | `IGNORE` | warning |
| 94 | Contained memory error | `RESTART_APP` | warning |
| 95 | Uncontained memory error | `RESET_GPU` | critical |
| 119 | GSP RPC Timeout | `RESET_GPU` | critical |
| 120 | GSP Error | `RESET_GPU` | critical |
| 140 | ECC Unrecovered Error | `RESET_GPU` | critical |
| 143 | GPU Initialization Error | `RESET_GPU` | critical |
| 144 | NVLINK: SAW Error | `WORKFLOW_NVLINK5_ERR` | critical |
| 145 | NVLINK: RLW Error | `WORKFLOW_NVLINK5_ERR` | critical |
| 146 | NVLINK: TLW Error | `WORKFLOW_NVLINK5_ERR` | critical |
| 147 | NVLINK: TREX Error | `WORKFLOW_NVLINK5_ERR` | critical |
| 148 | NVLINK: NVLPW_CTRL Error | `WORKFLOW_NVLINK5_ERR` | critical |
| 149 | NVLINK: NETIR Error | `WORKFLOW_NVLINK5_ERR` | critical |
| 150 | NVLINK: MSE Error | `WORKFLOW_NVLINK5_ERR` | critical |
| 154 | GPU Recovery Action Changed | `XID_154` | warning |

Kernel log lines are matched on `NVRM: Xid (PCI:dddd:bb:dd): <code>, ...`,
which covers `dmesg`, `journalctl -k` and `/var/log/kern.log` formats. The
PCI address is matched against the GPUs reported by nvidia-smi; an Xid for a
GPU that is no longer visible (typically Xid 79) is still reported.

## Limitations

1. `gpuhealth` depends on the fields `nvidia-smi -q -x` prints, and those
   vary by GPU generation and driver branch (for example
   `clocks_throttle_reasons` became `clocks_event_reasons` in R535, SRAM ECC
   counters were split in R550, `gpu_reset_status` and `gpu_recovery_action`
   exist only on newer drivers). Fields a driver does not report are skipped,
   so an old driver simply gets fewer checks. Please open an issue with a
   sanitised XML sample if a layout is not understood.
2. It is not a replacement for DCGM diagnostics (`dcgmi diag`), NVIDIA's
   field diagnostics or burn-in tests. It only reports what the driver
   already knows; it does not stress the GPU, test memory or validate NVLink
   bandwidth.
3. Xid checks only see the log text you give it. Use `--journal --since`
   matching your check interval, or rotate the input, so old events do not
   keep alerting forever.
4. Thresholds come from the card itself (slowdown/shutdown temperatures,
   enforced power limit); there are no per-model built-in limits.
5. The test fixtures are synthetic XML written to mirror real layouts of
   several generations (V100/R470, A100/R535, H100/R550, GeForce/Windows);
   they are not captures from real machines.
6. The tool only reads; it never resets GPUs or changes settings.

## License

Licensed under either of

1. Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
2. MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

NVIDIA, CUDA and DCGM are trademarks of NVIDIA Corporation. This project is
not affiliated with or endorsed by NVIDIA.
