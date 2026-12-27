# Security policy

## Supported versions

Only the latest released version receives fixes.

## Reporting a vulnerability

Please do not open a public issue for security problems. Use GitHub's
private vulnerability reporting ("Report a vulnerability" on the Security
tab of this repository). You should get a reply within a week.

## Scope

gpuhealth only reads data: it runs `nvidia-smi -q -x` and optionally
`journalctl -k`, or reads files you pass to it, and writes a report to
stdout or to the `--output` path. Relevant issues include crashes or
excessive resource use on malformed XML or log input, and unsafe handling of
the `--output` path. It needs no privileges beyond those required to run
`nvidia-smi` and read the kernel log.
