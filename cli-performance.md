# CLI Performance

`.github/workflows/cli-performance.yml` measures the **published default Dotenvx
3.x binary** on Ubuntu 24.04 x64. Run it manually when refreshing the
homepage performance numbers; it has no scheduled, push, or pull-request
triggers. The older `scripts/performance.cjs` comparison is independent. This
workflow does not build source, change the website, or publish packages.

## Measurements

| Specification | Definition |
| --- | --- |
| Binary size | Uncompressed executable bytes / 1,000,000, in MB. |
| Cold start | `dotenvx --version` through output and exit, after verified executable-only cache eviction before every sample. Labeled **binary-cache cold**. |
| Warm start | The same command through output and exit, with the executable cached. |
| Load 30 secrets | Warm startup, local decryption of 30 encrypted variables, environment injection, and launching `/usr/bin/true`. |

Warm tests each use **20 warmups and 200 measured runs**, alternating execution
order. The cold phase follows them and uses **200 runs with no warmups**. Python
times successful subprocesses with a monotonic clock, capturing output and
waiting for exit. Version output is checked after timing. There is no overhead
subtraction or speed threshold; execution and correctness failures fail the job.

## Reproducibility and correctness

The harness reads the public installer channel once, including RCs, requires
major 3, and pins that exact version and default build. The installer verifies
the archive checksum; the harness checks the installed version and records the
executable's SHA-256 and archive URL. `--version` requires an exact matching 3.x
release. A channel pointing to another major fails instead of silently using it.

Before timing, it generates 30 values of 32 bytes, encrypts them in v3 format,
checks the ciphertext count, and verifies **every decrypted value** using
`dotenvx run ... -- /usr/bin/env`. Keys stay in an isolated `.env.keys`.
Telemetry, logging, and remote custody are disabled. Installation, encryption,
verification, hashing, and cache preparation are outside the timing intervals.

### Binary-cache cold

On Linux, the harness opens its own executable, flushes that file's dirty pages
with `fsync`, calls `posix_fadvise(fd, 0, 0, POSIX_FADV_DONTNEED)`, and verifies
**zero resident pages** with `mincore` on an untouched private mapping, including
the partial final page. Each check is recorded. The file must be owned by the
current user so Linux does not conceal residency. Advice errors, failed checks,
or even one resident page fail the job; advice alone is not proof of eviction.

This needs no root and never flushes global caches. Shared libraries, OS, and
storage/controller caches remain warm: **this is not a cold boot**. Residency is
a snapshot immediately before launch. A manual run on macOS reports cold start
as unmeasured, with null samples/median; CI runs only on Linux.

## Running and outputs

In GitHub Actions, select **CLI Performance → Run workflow**. Leave `version`
blank to measure the current published default 3.x binary, or enter an exact
3.x version. Copy the resulting table from the job summary or download the
artifact when updating the homepage.

To run locally, with Python 3 and curl:

```sh
python3 -m unittest discover -s scripts -p test_cli_performance.py
python3 scripts/cli_performance.py --smoke --output cli-performance-smoke-results
python3 scripts/cli_performance.py
python3 scripts/cli_performance.py --version 3.0.0-rc2
```

Smoke mode is a quick local check: one warmup per warm test and three samples
per supported metric, with no cold warmups. Its report is marked unsuitable
for publishing. CI runs the unit/integration tests and the full benchmark once.
The Linux integration test exercises actual unprivileged executable eviction.

`cli-performance-results/` (or `--output`) contains `summary.md`,
`cli_performance.json`, and `samples.json`. JSON schema version 2 exports all
medians, raw millisecond samples, per-run residency checks, sample counts,
commands, exact version/build and binary identity, plus OS/kernel, CPU,
architecture, Python, page size, and runner-image metadata. The Actions artifact
is `cli-performance-ubuntu-24.04`. Use a completed run's immutable URL as the
reference; shared runner hardware and images may vary.
