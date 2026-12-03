# Technical specifications reference

`.github/workflows/techspecs.yml` is independent of `performance.yml` and its
stable-versus-RC benchmark. It measures only the published default 3.x CLI on a
native ARM64 Mac (`macos-15`), weekly on Mondays at 16:23 UTC, manually, and when
the report's own files change. It does not update or publish the website.

The default version comes from the public `install.dotenvx.com/install.sh`
channel, including RCs. The job reads that version once, requires major 3, and
pins installation to it. It never falls back to 2.x or silently measures 4.x.
If that channel moves to another major, use the workflow's exact `version`
input to keep measuring a 3.x release until a dedicated 3.x channel is available.
CLI releases are published outside this repository, so a release event here
would not reliably track them; the weekly run picks up channel changes.

On an ARM64 Mac with Python 3 and curl:

```sh
python3 scripts/techspecs.py
python3 scripts/techspecs.py --version 3.0.0-rc2
python3 scripts/techspecs.py --smoke
python3 -m unittest discover -s scripts -p test_techspecs.py
```

The isolated installer verifies the published archive's checksum. An untimed
check verifies all 100 decrypted values using `/usr/bin/env`. The CLI runs with
only system directories on PATH; Node and Python are not child commands.
Python is required by the measurement harness, not by the standalone CLI.

The method follows the website's original `scripts/benchmark-cli-specs.py`:
100 generated values of 32 bytes, v3 encryption, a local `.env.keys`, 20 warmups
and 200 measured runs for each command. Python times successful subprocesses
with a monotonic clock; baseline and encrypted command order alternates each
round. Load time includes the CLI and child launch. Added startup time is the
encrypted median minus the direct `/usr/bin/true` median. This is a warm-cache
reference, not a pure decryption benchmark or a speed threshold.

Every successful run writes an Actions summary table and uploads
`techspecs-macos-arm64`, containing `summary.md`, `technical_specs.json`, and
`samples.json`. JSON preserves the website's existing measurement field names
and adds version, build, archive URL, executable hash, machine and runner-image
metadata. The report labels OS support, encryption, and key curve as documented
product facts rather than measured claims. It omits the SDK count. Smoke runs
use only one warmup and three measurements and are prominently marked as
unsuitable for publishing.

Use a completed full run's immutable Actions URL as the website reference.
Mac results must be labeled macOS ARM64; do not reuse the Linux label or compare
the timing directly with old Linux results. Shared Mac runners vary; metadata
records their image and CPU but does not guarantee identical hardware over time.
