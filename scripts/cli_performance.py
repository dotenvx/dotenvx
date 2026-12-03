#!/usr/bin/env python3
"""Measure startup and local secret loading for the published default 3.x CLI."""
import argparse
import ctypes
import datetime
import hashlib
import json
import math
import mmap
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
VARIABLES = 30
VALUE_BYTES = 32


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


def median_ms(samples):
    if not samples or any(not math.isfinite(x) or x <= 0 for x in samples):
        raise ValueError('Expected positive finite timing samples')
    return statistics.median(samples)


class LinuxBinaryCache:
    """Evict this owned executable only, verifying the advisory call with mincore.

    The private mapping is never read or written. Taking its address does not
    fault file pages in. Keep the descriptor and mapping alive across samples.
    """

    def __init__(self, binary):
        if platform.system() != 'Linux':
            raise RuntimeError('Executable cache eviction is supported only on Linux')
        if not hasattr(os, 'posix_fadvise') or not hasattr(os, 'POSIX_FADV_DONTNEED'):
            raise RuntimeError('Linux cold tests require POSIX_FADV_DONTNEED')
        self.fd = None
        self.mapping = None
        self.libc = ctypes.CDLL(None, use_errno=True)
        self.mincore = self.libc.mincore
        self.mincore.argtypes = [ctypes.c_void_p, ctypes.c_size_t,
                                ctypes.POINTER(ctypes.c_ubyte)]
        self.mincore.restype = ctypes.c_int
        try:
            self.fd = os.open(binary, os.O_RDONLY)
            stat = os.fstat(self.fd)
            # Linux can conceal residency for files the caller does not own.
            if stat.st_uid != os.geteuid():
                raise RuntimeError('Cold test executable must be owned by the current user')
            self.size = stat.st_size
            if self.size <= 0:
                raise ValueError('Cannot evict an empty executable')
            self.page_size = os.sysconf('SC_PAGE_SIZE')
            self.pages = (self.size + self.page_size - 1) // self.page_size
            self.mapping = mmap.mmap(self.fd, self.size, access=mmap.ACCESS_COPY)
            self.address = ctypes.addressof(ctypes.c_char.from_buffer(self.mapping))
        except BaseException:
            self.close()
            raise

    def resident_pages(self):
        vector = (ctypes.c_ubyte * self.pages)()
        if self.mincore(self.address, self.size, vector) != 0:
            error = ctypes.get_errno()
            raise OSError(error, os.strerror(error))
        return sum(value & 1 for value in vector)

    def prepare(self):
        # Flush this file's dirty extraction pages, never global caches.
        os.fsync(self.fd)
        os.posix_fadvise(self.fd, 0, 0, os.POSIX_FADV_DONTNEED)
        resident = self.resident_pages()
        if resident:
            raise RuntimeError(f'Executable cache eviction failed: {resident}/{self.pages} pages resident')
        return {'resident_pages': resident, 'total_pages': self.pages}

    def close(self):
        if self.mapping is not None:
            self.mapping.close()
            self.mapping = None
        if self.fd is not None:
            os.close(self.fd)
            self.fd = None

    def __enter__(self):
        return self

    def __exit__(self, *unused):
        self.close()


def measure(command, execute, expected_output=None):
    # subprocess.run drains output and waits for process exit before returning.
    start = time.perf_counter_ns()
    result = execute(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    elapsed = (time.perf_counter_ns() - start) / 1_000_000
    if expected_output is not None and result.stdout.strip() != expected_output:
        raise ValueError('Timed command returned an unexpected version')
    return elapsed


def benchmark(commands, version, execute, runs, warmups, cold_cache=None):
    for _ in range(warmups):
        measure(commands['warm_start'], execute, version)
        measure(commands['load_30_secrets'], execute)
    samples = {'warm_start': [], 'load_30_secrets': [], 'cold_start': None}
    for index in range(runs):
        order = ['warm_start', 'load_30_secrets']
        if index % 2 == 0:
            order.reverse()
        for name in order:
            expected = version if name == 'warm_start' else None
            samples[name].append(measure(commands[name], execute, expected))
    checks = []
    if cold_cache is not None:
        samples['cold_start'] = []
        for _ in range(runs):
            # Both eviction and residency verification are outside the timer.
            check = cold_cache.prepare()
            elapsed = measure(commands['cold_start'], execute, version)
            checks.append(check)
            samples['cold_start'].append(elapsed)
    return samples, checks


def verify_values(output, expected):
    values = dict(line.split('=', 1) for line in output.splitlines() if '=' in line)
    if any(values.get(key) != value for key, value in expected.items()):
        raise ValueError(f'Decrypted values did not match all {len(expected)} expected values')


def render_report(data):
    smoke = '**SMOKE RUN — do not publish these timings.**\n\n' if data['smoke'] else ''
    cold = data['cold_start_median_ms']
    cold_value = f'{cold:.1f} ms · binary-cache cold' if cold is not None else 'Unmeasured (unsupported platform)'
    return f'''## CLI Performance

{smoke}| Specification | Value |
| --- | ---: |
| Binary size | {data['binary_bytes'] / 1_000_000:.2f} MB |
| Cold start | {cold_value} |
| Warm start | {data['warm_start_median_ms']:.1f} ms |
| Load 30 secrets | {data['load_30_secrets_median_ms']:.1f} ms |

CLI {data['release']} · default build · {data['platform']}. MB = 1,000,000 bytes.
Timings are medians; shared CI hardware and runner images can vary.

<details>
<summary>Measurement details</summary>

- Measured {data['measured_at']} (UTC).
- {data['os']}; {data['cpu']}. Runner image: {data['runner_image']} {data['runner_image_version']}.
- Warm start and secret loading: {data['runs']} measured runs after {data['warmups']} warmups each, alternating execution order.
- Startup commands: `dotenvx --version`, from process launch through captured output and exit.
- Cold start: {data['cold_start']['runs']} runs, no warmups. {data['cold_start']['description']}
- Binary-cache cold means only the test executable's filesystem pages are evicted. Shared libraries, OS, and storage caches remain warm; it is not a cold boot.
- 30 generated test variables with 32-byte values; v3 encryption; local `.env.keys`; telemetry, remote custody, and logging disabled.
- Load 30 secrets includes CLI startup, local decryption, environment injection, and launching `/usr/bin/true`.
- Encryption and verification of every decrypted value happen outside timing. Python is the harness, not the timed child command.
- Binary size is the uncompressed executable; SHA-256: `{data['binary_sha256']}`.
- [Exact binary archive]({data['download_url']}). Artifact: `{data['artifact_name']}` (summary, machine metadata, raw samples, and cold-cache checks).

</details>
'''


def download(url, target):
    subprocess.run(['curl', '--fail', '--silent', '--show-error', '--location',
                    '--proto', '=https', '--retry', '3', '--max-time', '120',
                    url, '--output', str(target)], check=True)


def machine_info():
    system, arch = platform.system(), platform.machine()
    if system == 'Darwin':
        cpu = subprocess.check_output(['/usr/sbin/sysctl', '-n', 'machdep.cpu.brand_string'], text=True).strip()
        os_name = 'macOS ' + platform.mac_ver()[0]
        target_os = 'darwin'
    elif system == 'Linux':
        cpu = next((line.split(':', 1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines()
                    if line.startswith(('model name', 'Hardware'))), platform.processor() or arch)
        os_name = platform.freedesktop_os_release().get('PRETTY_NAME', 'Linux')
        target_os = 'linux'
    else:
        raise RuntimeError('This /usr/bin/true reference benchmark requires Linux or macOS')
    if arch not in {'arm64', 'aarch64', 'x86_64', 'amd64'}:
        raise RuntimeError(f'Unsupported reference architecture: {arch}')
    return {'platform': f'{system if system != "Darwin" else "macOS"} {arch}',
            'os': os_name, 'cpu': cpu, 'arch': arch, 'kernel': platform.release(),
            'logical_cpus': os.cpu_count(), 'python': platform.python_version(),
            'page_size': os.sysconf('SC_PAGE_SIZE'), 'target': f'{target_os}-{arch}'}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', default=os.environ.get('CLI_PERFORMANCE_VERSION', ''))
    parser.add_argument('--smoke', action='store_true')
    parser.add_argument('--output', type=Path, default=ROOT / 'cli-performance-results')
    args = parser.parse_args()
    machine = machine_info()
    requested = validate_version(args.version) if args.version else None
    runs, warmups = (3, 1) if args.smoke else (200, 20)
    args.output.mkdir(parents=True, exist_ok=True)
    # A failed rerun must not leave an old successful report to upload.
    for name in ['cli_performance.json', 'samples.json', 'summary.md']:
        (args.output / name).unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(prefix='dotenvx-cli-performance-') as directory:
        work = Path(directory)
        installer = work / 'install.sh'
        installer_url = INSTALLER + (f'?version={requested}&build=default' if requested else '?build=default')
        download(installer_url, installer)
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
            return subprocess.run(command, cwd=work, env=env, check=True, text=True, **kwargs)

        # The public installer verifies the archive checksum. Pin the version
        # read above, even if the channel changes while this job is running.
        execute(['sh', str(installer), f'--version={version}', '--build=default',
                 f'--directory={work / "bin"}'])
        binary = work / 'bin/dotenvx'
        actual = execute([str(binary), '--version'], capture_output=True).stdout.strip()
        if actual != version:
            raise ValueError('Installed binary version does not match resolved release')
        binary_bytes = binary.stat().st_size
        binary_sha256 = hashlib.sha256(binary.read_bytes()).hexdigest()
        expected = {f'SPEC_{i:03d}': 'x' * VALUE_BYTES for i in range(VARIABLES)}
        fixture = work / '.env'
        fixture.write_text(''.join(f'{key}="{value}"\n' for key, value in expected.items()))
        execute([str(binary), 'encrypt', '--format', '3'], input='', stdout=subprocess.DEVNULL)
        if sum('DOTENV-CIPHERTEXT' in line for line in fixture.read_text().splitlines()) != VARIABLES:
            raise ValueError(f'Expected exactly {VARIABLES} v3 encrypted variables')
        (work / '.env.keys').chmod(0o600)
        prefix = [str(binary), 'run', '--strict', '--log-level', 'error', '--']
        verify_values(execute(prefix + ['/usr/bin/env'], capture_output=True).stdout, expected)
        commands = {'warm_start': [str(binary), '--version'],
                    'cold_start': [str(binary), '--version'],
                    'load_30_secrets': prefix + ['/usr/bin/true']}
        if platform.system() == 'Linux':
            # Failure to prepare or verify the Linux cache is fatal, not a skip.
            with LinuxBinaryCache(binary) as cache:
                samples, checks = benchmark(commands, version, execute, runs, warmups, cache)
            cold_info = {'measured': True, 'runs': runs, 'warmups': 0,
                         'description': 'binary-cache cold: POSIX_FADV_DONTNEED on this executable only; mincore verifies zero resident pages before every run. Cache preparation is outside timing.',
                         'checks': checks}
        else:
            samples, checks = benchmark(commands, version, execute, runs, warmups)
            cold_info = {'measured': False, 'runs': 0, 'warmups': 0,
                         'description': 'Unmeasured: executable-only eviction with residency verification is implemented only on Linux.',
                         'checks': []}
        now = datetime.datetime.now(datetime.timezone.utc)
        data = {
            'schema_version': 2, 'release': version, 'build': 'default',
            'binary_bytes': binary_bytes, 'binary_sha256': binary_sha256,
            'warm_start_median_ms': median_ms(samples['warm_start']),
            'cold_start_median_ms': median_ms(samples['cold_start']) if samples['cold_start'] is not None else None,
            'load_30_secrets_median_ms': median_ms(samples['load_30_secrets']),
            'runs': runs, 'warmups': warmups, 'variables': VARIABLES, 'value_bytes': VALUE_BYTES,
            **machine, 'cold_start': cold_info,
            'runner_image': os.environ.get('ImageOS', 'local'),
            'runner_image_version': os.environ.get('ImageVersion', 'local'),
            'runner_name': os.environ.get('RUNNER_NAME', 'local'),
            'measured_on': now.date().isoformat(), 'measured_at': now.isoformat(),
            'download_url': f'{ORIGIN}/install/releases/download/v{version}/dotenvx-{version}-{machine["target"]}.tar.gz',
            'installer_url': installer_url, 'smoke': args.smoke,
            'artifact_name': os.environ.get('CLI_PERFORMANCE_ARTIFACT', 'cli-performance-' + machine['target']),
            'commands': {name: ['dotenvx', *command[1:]] for name, command in commands.items()},
            'sample_unit': 'milliseconds',
        }
        for name, content in [('cli_performance.json', data), ('samples.json', samples)]:
            (args.output / name).write_text(json.dumps(content, indent=2) + '\n')
        summary = render_report(data)
        (args.output / 'summary.md').write_text(summary)
        print(summary)
        if os.environ.get('GITHUB_STEP_SUMMARY'):
            with open(os.environ['GITHUB_STEP_SUMMARY'], 'a') as handle:
                handle.write(summary)


if __name__ == '__main__':
    main()
