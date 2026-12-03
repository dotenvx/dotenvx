import ctypes
import errno
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch

from cli_performance import (LinuxBinaryCache, benchmark, installer_version,
                             measure, median_ms, render_report, validate_version,
                             verify_values)


class CliPerformanceTests(unittest.TestCase):
    def test_channel_accepts_rc_and_stable_but_never_other_majors(self):
        for version in ['3.0.0-rc2', '3.1.0', '3.2.1-beta.10']:
            self.assertEqual(installer_version(f'#!/bin/sh\nVERSION="{version}"\n'), version)
        for version in ['2.38.2', '4.0.0', '3.0.0-01', '3.0.0;echo oops', '3.01.0', '']:
            with self.assertRaises(ValueError):
                validate_version(version)
        with self.assertRaises(ValueError):
            installer_version('# no declared version')

    def test_median_and_invalid_samples(self):
        self.assertEqual(median_ms([1, 4, 3, 2]), 2.5)
        for samples in [[], [0], [-1], [float('nan')], [float('inf')]]:
            with self.assertRaises(ValueError):
                median_ms(samples)

    def test_version_timing_waits_for_output_and_exit_before_validation(self):
        events = []

        def clock():
            events.append('clock')
            return 100 if len(events) == 1 else 2_000_100

        def execute(command, **kwargs):
            self.assertEqual(kwargs, {'stdout': subprocess.PIPE, 'stderr': subprocess.PIPE})
            events.append('output and exit')
            return subprocess.CompletedProcess(command, 0, '3.0.0-rc2\n', '')

        with patch('cli_performance.time.perf_counter_ns', side_effect=clock):
            self.assertEqual(measure(['dotenvx', '--version'], execute, '3.0.0-rc2'), 2)
        self.assertEqual(events, ['clock', 'output and exit', 'clock'])
        with self.assertRaises(ValueError):
            measure(['dotenvx', '--version'], execute, '3.0.0')

    def test_failed_command_cannot_become_a_sample(self):
        execute = Mock(side_effect=subprocess.CalledProcessError(1, ['dotenvx']))
        with self.assertRaises(subprocess.CalledProcessError):
            measure(['dotenvx'], execute)

    def test_cold_preparation_is_outside_each_timer_and_has_no_warmups(self):
        events = []
        cache = Mock()
        cache.prepare.side_effect = lambda: events.append('prepare') or {'resident_pages': 0, 'total_pages': 3}

        def execute(command, **kwargs):
            events.append(command[0])
            return subprocess.CompletedProcess(command, 0, '3.0.0\n', '')

        def clock():
            events.append('clock')
            return len(events) * 1_000_000

        commands = {'warm_start': ['version'], 'load_30_secrets': ['load'], 'cold_start': ['cold']}
        with patch('cli_performance.time.perf_counter_ns', side_effect=clock):
            samples, checks = benchmark(commands, '3.0.0', execute, runs=3, warmups=2, cold_cache=cache)
        self.assertEqual({key: len(value) for key, value in samples.items()},
                         {'warm_start': 3, 'load_30_secrets': 3, 'cold_start': 3})
        self.assertEqual(events.count('version'), 5)
        self.assertEqual(events.count('load'), 5)
        self.assertEqual(events.count('cold'), 3)
        self.assertEqual(events[-12:], ['prepare', 'clock', 'cold', 'clock'] * 3)
        self.assertEqual(len(checks), 3)

    def test_unsupported_cold_is_null_and_does_not_run(self):
        execute = Mock(return_value=subprocess.CompletedProcess([], 0, '3.0.0', ''))
        commands = {'warm_start': ['version'], 'load_30_secrets': ['load'], 'cold_start': ['cold']}
        samples, checks = benchmark(commands, '3.0.0', execute, runs=3, warmups=1)
        self.assertIsNone(samples['cold_start'])
        self.assertEqual(checks, [])
        self.assertFalse(any(call.args[0] == ['cold'] for call in execute.call_args_list))

    def test_cold_eviction_failure_aborts_before_launch(self):
        execute = Mock(return_value=subprocess.CompletedProcess([], 0, '3.0.0', ''))
        cache = Mock()
        cache.prepare.side_effect = RuntimeError('pages still resident')
        commands = {'warm_start': ['version'], 'load_30_secrets': ['load'], 'cold_start': ['cold']}
        with self.assertRaisesRegex(RuntimeError, 'still resident'):
            benchmark(commands, '3.0.0', execute, runs=1, warmups=0, cold_cache=cache)
        self.assertFalse(any(call.args[0] == ['cold'] for call in execute.call_args_list))

    def test_every_decrypted_value_is_verified(self):
        expected = {f'SPEC_{i:03d}': 'x' * 32 for i in range(30)}
        output = '\n'.join(f'{key}={value}' for key, value in expected.items())
        verify_values(output, expected)
        for bad in [output.replace('SPEC_029=', 'OTHER='), output.replace('SPEC_017=x', 'SPEC_017=y')]:
            with self.assertRaisesRegex(ValueError, 'all 30'):
                verify_values(bad, expected)

    def test_compact_table_has_only_requested_metrics(self):
        data = {'smoke': False, 'binary_bytes': 9_480_000, 'platform': 'Linux x86_64',
                'release': '3.0.0-rc2', 'warm_start_median_ms': 1.25,
                'cold_start_median_ms': 3.5, 'load_30_secrets_median_ms': 7.3,
                'measured_at': '2026-12-03T00:00:00+00:00', 'os': 'Ubuntu 24.04',
                'cpu': 'test CPU', 'runner_image': 'ubuntu24', 'runner_image_version': 'test',
                'runs': 200, 'warmups': 20, 'binary_sha256': 'abc',
                'download_url': 'https://example.com/binary.tar.gz', 'artifact_name': 'test',
                'cold_start': {'runs': 200, 'description': 'binary-cache cold; checked by mincore.'}}
        report = render_report(data)
        table = [line for line in report.splitlines() if line.startswith('|')][2:]
        self.assertEqual([line.split('|')[1].strip() for line in table],
                         ['Binary size', 'Cold start', 'Warm start', 'Load 30 secrets'])
        self.assertIn('9.48 MB', report)
        self.assertIn('binary-cache cold', report)
        self.assertNotIn('Overhead', report)
        self.assertNotIn('Added startup', report)
        data.update(smoke=True, cold_start_median_ms=None)
        report = render_report(data)
        self.assertIn('Unmeasured (unsupported platform)', report)
        self.assertIn('SMOKE RUN', report)


class CacheTests(unittest.TestCase):
    def fake_cache(self):
        cache = LinuxBinaryCache.__new__(LinuxBinaryCache)
        cache.fd, cache.pages, cache.size, cache.address = 123, 3, 9000, 4096
        return cache

    def test_eviction_targets_only_binary_and_verifies_after_advice(self):
        cache = self.fake_cache()
        events = []
        cache.resident_pages = Mock(side_effect=lambda: events.append('mincore') or 0)
        with patch('cli_performance.os.fsync', side_effect=lambda fd: events.append(('fsync', fd))), \
                patch('cli_performance.os.POSIX_FADV_DONTNEED', 4, create=True), \
                patch('cli_performance.os.posix_fadvise', create=True,
                      side_effect=lambda *args: events.append(('fadvise', args))):
            self.assertEqual(cache.prepare(), {'resident_pages': 0, 'total_pages': 3})
        self.assertEqual(events, [('fsync', 123), ('fadvise', (123, 0, 0, 4)), 'mincore'])

    def test_failed_advice_or_resident_page_is_fatal(self):
        cache = self.fake_cache()
        cache.resident_pages = Mock(return_value=1)
        with patch('cli_performance.os.fsync'), patch('cli_performance.os.POSIX_FADV_DONTNEED', 4, create=True), \
                patch('cli_performance.os.posix_fadvise', create=True) as advice:
            with self.assertRaisesRegex(RuntimeError, '1/3 pages resident'):
                cache.prepare()
            advice.side_effect = OSError(errno.EINVAL, 'advice failed')
            with self.assertRaises(OSError):
                cache.prepare()

    def test_mincore_checks_only_residency_bit_and_propagates_errno(self):
        cache = self.fake_cache()

        def mincore(address, size, vector):
            self.assertEqual((address, size), (4096, 9000))
            vector[0], vector[1], vector[2] = 0, 2, 255
            return 0

        cache.mincore = mincore
        self.assertEqual(cache.resident_pages(), 1)
        cache.mincore = Mock(return_value=-1)
        ctypes.set_errno(errno.ENOMEM)
        with self.assertRaises(OSError) as error:
            cache.resident_pages()
        self.assertEqual(error.exception.errno, errno.ENOMEM)

    @unittest.skipUnless(platform.system() == 'Linux', 'Linux-only cache integration')
    def test_real_unprivileged_eviction_including_partial_last_page(self):
        with tempfile.TemporaryDirectory() as directory:
            binary = Path(directory) / 'true'
            shutil.copyfile('/usr/bin/true', binary)
            # Cover a non-page-aligned final page without changing execution.
            with binary.open('ab') as handle:
                handle.write(b'\0' * (os.sysconf('SC_PAGE_SIZE') + 17))
            binary.chmod(0o755)
            with LinuxBinaryCache(binary) as cache:
                for _ in range(3):
                    binary.read_bytes()
                    self.assertGreater(cache.resident_pages(), 0)
                    self.assertEqual(cache.prepare()['resident_pages'], 0)
                    subprocess.run([str(binary)], check=True)


if __name__ == '__main__':
    unittest.main()
