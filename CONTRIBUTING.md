# Contributing

Thanks for taking the time to improve gpuhealth.

## Reporting a layout that is not understood

`nvidia-smi -q -x` output changes between driver branches. If gpuhealth
misses a value or misreads one, open an issue with:

1. the driver version and GPU model,
2. the relevant part of `nvidia-smi -q -x` (sanitise it first: replace
   `<serial>` and `<uuid>` values and anything else you consider private),
3. what you expected gpuhealth to report.

## Development

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs the same commands on Linux and Windows, cross-builds the macOS
binaries and scans the history with gitleaks. Pull requests need a green CI.

Guidelines:

1. Keep the binary dependency-light; new crates need a good reason.
2. Every new check gets an ID (`GHnnn`), an entry in `checks::ALL`, a
   README table row and unit tests for each severity it can produce.
3. Test fixtures are synthetic. Do not commit real captures; use obviously
   fake serials and UUIDs (`GPU-00000000-0000-...`) and documentation host
   names such as `example.com`.
4. Xid meanings must be traceable to NVIDIA's public Xid documentation.
5. Add a line to `CHANGELOG.md` under `Unreleased`.

By contributing you agree that your contributions are dual-licensed under
MIT OR Apache-2.0, like the rest of the project.
