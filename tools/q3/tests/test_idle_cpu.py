"""Sonde de repos CPU (GetSystemTimes) : calcul pur, et relevé réel sous Windows."""
import sys
import unittest

from q3 import envinfo


class CpuBusyTest(unittest.TestCase):
    def test_kernel_time_includes_idle(self):
        # 10 s sur 12 cœurs = 120e7 ; repos 114e7 ; noyau (repos compris) 117e7 ; utilisateur 3e7 -> 5 %
        self.assertAlmostEqual(envinfo.cpu_busy_pct((0, 0, 0), (114e7, 117e7, 3e7)), 5.0)

    def test_fully_idle_and_fully_busy(self):
        self.assertEqual(envinfo.cpu_busy_pct((0, 0, 0), (100, 100, 0)), 0.0)
        self.assertEqual(envinfo.cpu_busy_pct((0, 0, 0), (0, 50, 50)), 100.0)

    def test_no_elapsed_time_is_unreadable(self):
        self.assertIsNone(envinfo.cpu_busy_pct((5, 5, 5), (5, 5, 5)))
        self.assertIsNone(envinfo.cpu_busy_pct((9, 0, 0), (5, 10, 0)))

    @unittest.skipUnless(sys.platform == "win32", "GetSystemTimes : Windows seulement")
    def test_real_probe_reads_a_percentage(self):
        v = envinfo.idle_cpu_pct(samples=1)
        self.assertIsNotNone(v)
        self.assertTrue(0.0 <= v <= 100.0)


if __name__ == "__main__":
    unittest.main()
