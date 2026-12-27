# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-28

### Changed

- Xid table checked against NVIDIA's current Xid catalog
  (https://docs.nvidia.com/deploy/xid-errors/analyzing-xid-catalog.html):
  names now follow the catalog (63/64 "GPU memory remapping event/failure",
  94/95 "Contained/Uncontained memory error", 119 "GSP RPC Timeout"), Xid 43
  is informational (catalog action IGNORE), Xid 61 is noted as unused on
  current products, and every finding now carries the catalog action key
  (for example `RESET_GPU`, `RESTART_APP`, `CONTACT_SUPPORT`).

### Added

- Xid 140 (ECC Unrecovered Error), 143 (GPU Initialization Error),
  144-150 (NVLink 5 errors) and 154 (GPU Recovery Action Changed).

## [0.1.0] - 2026-12-28

### Added

- Parser for `nvidia-smi -q -x` XML covering pre-R535 (`clocks_throttle_reasons`,
  `power_readings`, single/double-bit ECC), R535 and R550 layouts (SRAM/DRAM
  ECC counters, split SRAM parity/SEC-DED, instant power draw, reset status and
  recovery action). Live via `nvidia-smi` or offline via `--input` / stdin.
- NVRM Xid parser for `dmesg`, `journalctl -k` and kern.log text (`--xid-log`,
  `--journal`) with a table of 16 common Xid codes based on NVIDIA's public
  Xid documentation.
- 22 checks (GH001-GH120): ECC, retired pages, row remapping, temperatures vs
  card thresholds, clock event reasons, power, PCIe link, fan, persistence
  mode, MIG, reset/recovery, GPU count, driver version and Xid events.
- Output formats: text, JSON, Nagios plugin with performance data, Prometheus
  textfile (atomic `--output`). Nagios exit codes in every format.
- `--expect-count`, `--temp-margin`, `--power-tolerance`, `--max-retired-pages`,
  `--min-driver`, `--ignore`, `--explain`, `--list-checks`.
- Static musl builds for Linux amd64/arm64, Windows amd64 and macOS (offline
  analysis) with SHA256SUMS.

[Unreleased]: https://github.com/thanhan92f1/gpuhealth/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/thanhan92f1/gpuhealth/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/thanhan92f1/gpuhealth/releases/tag/v0.1.0
