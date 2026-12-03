import unittest

from techspecs import installer_version, timing_summary, validate_version


class TechspecsTests(unittest.TestCase):
    def test_channel_accepts_rc_and_stable_but_never_other_majors(self):
        for version in ['3.0.0-rc2', '3.1.0', '3.2.1-beta.10']:
            self.assertEqual(installer_version(f'#!/bin/sh\nVERSION="{version}"\n'), version)
        for version in ['2.38.2', '4.0.0', '3.0.0-01', '3.0.0;echo oops', '3.01.0', '']:
            with self.assertRaises(ValueError):
                validate_version(version)
        with self.assertRaises(ValueError):
            installer_version('# no declared version')

    def test_overhead_is_difference_of_medians_and_p95_uses_nearest_rank(self):
        result = timing_summary([1, 2, 3, 4], [11, 14, 13, 12])
        self.assertEqual(result['baseline_median_ms'], 2.5)
        self.assertEqual(result['encrypted_run_median_ms'], 12.5)
        self.assertEqual(result['added_median_ms'], 10)
        self.assertEqual(result['encrypted_run_p95_ms'], 14)

    def test_invalid_or_inconclusive_measurements_fail(self):
        for plain, wrapped in [([], []), ([1], [float('nan')]), ([1], [0]),
                               ([1, 2], [3]), ([3], [2])]:
            with self.assertRaises(ValueError):
                timing_summary(plain, wrapped)


if __name__ == '__main__':
    unittest.main()
