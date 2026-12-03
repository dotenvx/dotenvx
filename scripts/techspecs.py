#!/usr/bin/env python3
"""Generate a macOS technical-specification reference for a published 3.x CLI."""
import argparse
import datetime
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import tempfile
import time


ORIGIN = 'https://install.dotenvx.com'
INSTALLER = ORIGIN + '/install.sh'
ROOT = Path(__file__).resolve().parent.parent


def validate_version(version):
    number = r'(?:0|[1-9][0-9]*)'
    identifier = rf'(?:{number}|[0-9]*[A-Za-z-][0-9A-Za-z-]*)'
    pattern = rf'3\.{number}\.{number}(?:-{identifier}(?:\.{identifier})*)?'
    if not re.fullmatch(pattern, version):
        raise ValueError('Expected an exact published 3.x version, e.g. 3.0.0-rc2')
    return version


def installer_version(script):
    match = re.search(r'^VERSION="([^"]+)"\s*$', script, re.MULTILINE)
    if not match:
        raise ValueError('Public installer did not declare an exact version')
    return validate_version(match[1])


def timing_summary(baseline, encrypted):
    for samples in (baseline, encrypted):
        if not samples or any(not math.isfinite(x) or x <= 0 for x in samples):
            raise ValueError('Expected positive finite timing samples')
    if len(baseline) != len(encrypted):
        raise ValueError('Expected equally sized baseline and encrypted samples')
    plain = statistics.median(baseline)
    wrapped = statistics.median(encrypted)
    if wrapped <= plain:
        raise ValueError('Wrapped median did not exceed baseline; rerun the measurement')
    return {
        'baseline_median_ms': plain,
        'encrypted_run_median_ms': wrapped,
        'added_median_ms': wrapped - plain,
        'encrypted_run_p95_ms': sorted(encrypted)[math.ceil(len(encrypted) * .95) - 1],
    }


def render_report(data):
    smoke = '**SMOKE RUN — do not publish these timings.**\n\n' if data['smoke'] else ''
    return f'''## Technical Specs

{smoke}| Specification | Value |
| --- | ---: |
| Binary · {data['platform']} | {data['binary_bytes'] / 1_000_000:.2f} MB |
| Load 100 encrypted variables | {data['encrypted_run_median_ms']:.1f} ms |
| Added startup time | {data['added_median_ms']:.1f} ms |
| Operating systems¹ | 3 · Linux, macOS, Windows |
| Node.js / Python required by CLI² | 0 |
| Encryption¹ | AES-256-GCM |
| Key curve¹ | secp256k1 · 256 bits |

CLI {data['release']} · default build · {data['platform']}. MB = 1,000,000 bytes.
Timings are medians from this machine; shared CI hardware and runner images can vary.

<details>
<summary>Measurement details</summary>

- Measured {data['measured_on']} ({data['measured_at']}).
- {data['os']}; {data['cpu']}. Runner image: {data['runner_image']} {data['runner_image_version']}.
- {data['runs']} runs after {data['warmups']} warmups for each command, alternating execution order.
- 100 generated test variables with 32-byte values; v3 encryption; local `.env.keys`; telemetry, remote custody, and logging disabled.
- Load time includes CLI startup, local decryption, environment injection, and executing `/usr/bin/true`.
- Added startup time subtracts the median for `/usr/bin/true` alone ({data['baseline_median_ms']:.3f} ms).
- Warm-cache measurements. Encryption and verification of every decrypted value happen outside the timing.
- Binary size is the uncompressed executable; SHA-256: `{data['binary_sha256']}`.
- ²The installed CLI and its child run with `/usr/bin:/bin:/usr/sbin:/sbin` on PATH. The Python harness is outside the measured command.
- ¹Documented product facts, not cross-platform or cryptographic tests in this job: [platforms](https://dotenvx.com/docs/install), [encryption](https://dotenvx.com/docs/encrypted-env-file).
- SDK language counts are omitted because this CLI measurement does not verify SDK availability.
- [Exact binary archive]({data['download_url']}). Raw samples and JSON metadata are in the `techspecs-macos-arm64` artifact.

</details>
'''


def download(url, target):
    subprocess.run(['curl', '--fail', '--silent', '--show-error', '--location',
                    '--proto', '=https', '--retry', '3', '--max-time', '120',
                    url, '--output', str(target)], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', default=os.environ.get('TECHSPECS_VERSION', ''))
    parser.add_argument('--smoke', action='store_true')
    parser.add_argument('--output', type=Path, default=ROOT / 'techspecs-results')
    args = parser.parse_args()
    if platform.system() != 'Darwin' or platform.machine() != 'arm64':
        raise RuntimeError('Run this reference job on a native ARM64 Mac')
    requested = validate_version(args.version) if args.version else None
    runs, warmups = (3, 1) if args.smoke else (200, 20)
    with tempfile.TemporaryDirectory(prefix='dotenvx-techspecs-') as directory:
        work = Path(directory)
        installer = work / 'install.sh'
        installer_url = INSTALLER + (f'?version={requested}&build=default' if requested else '?build=default')
        download(installer_url, installer)
        # Read the channel once and pin installation to that exact release.
        version = installer_version(installer.read_text())
        if requested and version != requested:
            raise ValueError('Installer version does not match requested version')
        env = {
            'PATH': '/usr/bin:/bin:/usr/sbin:/sbin', 'HOME': directory,
            'CI': 'true', 'DO_NOT_TRACK': '1', 'DOTENVX_NO_TELEMETRY': 'true',
            'DOTENVX_NO_ARMOR': 'true', 'DOTENVX_NO_NATIVE': 'true',
            'DOTENVX_NO_1PASSWORD': 'true', 'DOTENVX_NO_BITWARDEN': 'true',
            'DOTENVX_CONFIG': str(work / 'config'),
        }

        def execute(command, **kwargs):
            return subprocess.run(command, cwd=work, env=env, check=True, **kwargs)

        execute(['sh', str(installer), f'--version={version}', '--build=default',
                 f'--directory={work / "bin"}'])
        binary = work / 'bin/dotenvx'
        actual = execute([str(binary), '--version'], capture_output=True, text=True).stdout.strip()
        if actual != version:
            raise ValueError('Installed binary version does not match resolved release')
        expected = {f'SPEC_{i:03d}': 'x' * 32 for i in range(100)}
        fixture = work / '.env'
        fixture.write_text(''.join(f'{key}="{value}"\n' for key, value in expected.items()))
        execute([str(binary), 'encrypt', '--format', '3'], input='', text=True,
                stdout=subprocess.DEVNULL)
        if sum('DOTENV-CIPHERTEXT' in line for line in fixture.read_text().splitlines()) != 100:
            raise ValueError('Expected exactly 100 v3 encrypted variables')
        keys = work / '.env.keys'
        keys.chmod(0o600)
        prefix = [str(binary), 'run', '--strict', '--log-level', 'error', '--']
        loaded = execute(prefix + ['/usr/bin/env'], capture_output=True, text=True).stdout
        values = dict(line.split('=', 1) for line in loaded.splitlines() if '=' in line)
        if any(values.get(key) != value for key, value in expected.items()):
            raise ValueError('Decrypted values did not match all 100 expected values')
        commands = {'baseline': ['/usr/bin/true'], 'encrypted': prefix + ['/usr/bin/true']}

        def measure(command):
            start = time.perf_counter_ns()
            execute(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            return (time.perf_counter_ns() - start) / 1_000_000

        for _ in range(warmups):
            for command in commands.values():
                measure(command)
        samples = {'baseline': [], 'encrypted': []}
        for index in range(runs):
            order = list(commands) if index % 2 else list(reversed(commands))
            for name in order:
                samples[name].append(measure(commands[name]))
        now = datetime.datetime.now(datetime.timezone.utc)
        data = {
            'release': version, 'build': 'default', 'binary_bytes': binary.stat().st_size,
            'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
            **timing_summary(samples['baseline'], samples['encrypted']),
            'runs': runs, 'warmups': warmups, 'variables': 100, 'value_bytes': 32,
            'platform': 'macOS ARM64', 'os': 'macOS ' + platform.mac_ver()[0],
            'cpu': subprocess.check_output(['/usr/sbin/sysctl', '-n', 'machdep.cpu.brand_string'], text=True).strip(),
            'runner_image': os.environ.get('ImageOS', 'local'),
            'runner_image_version': os.environ.get('ImageVersion', 'local'),
            'measured_on': now.date().isoformat(), 'measured_at': now.isoformat(),
            'download_url': f'{ORIGIN}/install/releases/download/v{version}/dotenvx-{version}-darwin-arm64.tar.gz',
            'installer_url': installer_url, 'smoke': args.smoke,
            'commands': commands, 'sample_unit': 'milliseconds',
        }
        args.output.mkdir(parents=True, exist_ok=True)
        for name, content in [('technical_specs.json', data), ('samples.json', samples)]:
            (args.output / name).write_text(json.dumps(content, indent=2) + '\n')
        summary = render_report(data)
        (args.output / 'summary.md').write_text(summary)
        print(summary)
        if os.environ.get('GITHUB_STEP_SUMMARY'):
            with open(os.environ['GITHUB_STEP_SUMMARY'], 'a') as handle:
                handle.write(summary)


if __name__ == '__main__':
    main()
