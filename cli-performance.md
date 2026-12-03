# CLI Performance

`.github/workflows/cli-performance.yml` measures the **published default Dotenvx 3.x
binary**, independently of `performance.yml` / `scripts/performance.cjs` and
their stable-versus-RC comparison. It runs only on Ubuntu 24.04 x64,
weekly on Mondays at 16:23 UTC, manually, and when this report's own files change.
It does not build repository source, update the website, or publish a package.

## Version and correctness

The default version comes from `https://install.dotenvx.com/install.sh?build=default`,
including RCs. The harness reads the channel once, requires major 3, and pins the
isolated installation to that exact version and default build. It verifies the
installed binary's version. The public installer verifies the archive checksum;
the report also records the uncompressed executable's SHA-256 and exact archive
URL. An explicit `--version` (or workflow `version` input) requires the installer
and binary to match. A channel that moves to 2.x or 4.x fails instead of silently
measuring a different major.

Before timing, the harness creates 30 test values of 32 bytes each, encrypts them
in v3 format, and checks that all 30 are ciphertext. It then uses an untimed
`dotenvx run ... -- /usr/bin/env` to verify **every decrypted value**. Keys stay
in an isolated local `.env.keys`; the temporary directory is removed on exit.
Telemetry, logging, and remote custody are disabled.

## Measurements

The compact Markdown table contains exactly these four labels:

| Specification | Definition |
| --- | --- |
| Binary size | Uncompressed executable bytes / 1,000,000, displayed in MB. |
| Cold start | `dotenvx --version` from process launch through output and exit, after verified executable-only eviction before **every** sample. Linux only; labeled **binary-cache cold**. |
| Warm start | The same `dotenvx --version` command, including output and exit, with a warm executable cache. |
| Load 30 secrets | Warm CLI startup, local decryption of 30 encrypted variables, environment injection, and launching `/usr/bin/true`. |

Warm start and secret loading each use **20 warmups and 200 measured runs**.
Their execution order alternates each round. Cold start uses **200 measured
runs with no warmups**. The cold phase runs after the warm phase so shared
libraries and the surrounding system have already been exercised.

Python times successful subprocesses with a monotonic nanosecond clock. Output is
captured and the process must exit before the timer stops; startup's version
output is checked after timing. Encryption, correctness checks, hashing, and
cache preparation are outside the measured intervals. There is no baseline
subtraction or displayed Overhead metric. These are process-level measurements,
not in-process parsing or isolated cryptography measurements.

### Linux binary-cache cold

The unprivileged harness opens only its own downloaded executable. It flushes
that file's dirty pages with `fsync`, calls `posix_fadvise(fd, 0, 0,
POSIX_FADV_DONTNEED)`, and uses `mincore` on an untouched private mapping to
verify **zero resident pages** before each launch, including the partial final
page. It records each residency check. The file must be owned by the current
user so Linux does not conceal its cache residency.

`POSIX_FADV_DONTNEED` is advisory, so a successful advice call alone is not
enough. An advice error, a failed `mincore` call, or even one remaining resident
page fails the job. There is no silent fallback to a warm measurement. The
Linux integration test also exercises actual eviction of a copied executable
with a non-page-aligned final page, without root.

**Binary-cache cold is not a cold boot.** Shared libraries, OS caches, and
storage/controller caches remain warm. Nothing flushes global caches or needs
root. `mincore` is a residency snapshot immediately before launch, not a promise
that another process cannot touch the file afterward. On macOS, cold startup is
**Unmeasured (unsupported platform)**, with null cold samples/median and an
explicit reason in the metadata.

## Running and outputs

On Linux or macOS with Python 3 and curl:

```sh
python3 -m unittest discover -s scripts -p test_cli_performance.py
python3 scripts/cli_performance.py --smoke --output cli-performance-smoke-results
python3 scripts/cli_performance.py
python3 scripts/cli_performance.py --version 3.0.0-rc2
```

Smoke runs use one warmup per warm test and three measurements per supported
metric; cold still has no warmups. They are marked unsuitable for publishing.
CI runs both smoke and full benchmarks on Ubuntu 24.04 x64 only. There is no
macOS benchmark job.

Every successful run writes `summary.md`, `cli_performance.json`, and
`samples.json` under `cli-performance-results/` (or `--output`). JSON schema version 2
exports binary size/hash, all medians, raw millisecond samples, sample counts,
commands, version/build, platform/architecture, CPU, OS/kernel, Python and page
size, runner-image metadata, and cold-cache residency checks. Unsupported cold
samples and medians are null. The new fields are `warm_start_median_ms`,
`cold_start_median_ms`, and `load_30_secrets_median_ms`; the former 100-variable
and overhead fields have been removed.

The Actions artifact is named `cli-performance-ubuntu-24.04` and includes both smoke
and full result directories. The full-run Actions summary is
the reference table; smoke summaries are prominently marked. Use a completed
full run's immutable URL as evidence. Shared runners can vary even within this
Linux image. Timings have no speed threshold;
installation, correctness, command, and Linux eviction failures fail the job.
