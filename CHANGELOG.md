# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

[Unreleased]: https://github.com/thanhan92f1/gpuhealth/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/thanhan92f1/gpuhealth/releases/tag/v0.1.0
