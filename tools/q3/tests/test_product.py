import unittest

from harness.results import ALERT, FAIL, INFO, PASS, Check
from q3 import product
from q3.product import PassResult


def frames(n, dt_s, rate_years_per_s=1.0):
    t = [i * dt_s for i in range(n)]
    sim = [i * dt_s * rate_years_per_s * product.JULIAN_YEAR_S for i in range(n)]
    return {"t_wall_s": t, "sim_t_tdb_s": sim}


def run_json(**over):
    d = {"build": "release", "profiling": False, "gitCommit": "abc", "resolution": [1920, 1080], "testMassSet": "Full",
         "presentModeRequested": "fifo", "presentModeObtained": "fifo"}
    d.update(over)
    return d


def a_pass(label="passe 1", fps=165.0, p99=11.0, clamps=0, window=62.0, rate=1.0, long_frames=0, cpu=0.3, decades=None, **run):
    stats = {"fpsMedian": fps, "frameMsP99": p99, "clampCount": clamps, "windowS": window, "frames": 10000,
             "gpuTotalMsMedian": 3.9, "cpuActiveMsMedian": cpu, "cpuActiveMsP99": cpu * 2}
    return PassResult(label, run_json(**run), stats, rate, long_frames, decades or {}, Check("5.2", "cpu split", PASS))


def by_name(checks, fragment):
    return next(c for c in checks if fragment in c.name)


class ProductTest(unittest.TestCase):
    def test_years_per_s_is_sim_time_over_wall_time(self):
        self.assertAlmostEqual(product.years_per_s(frames(101, 0.1, 1.0)), 1.0)
        self.assertAlmostEqual(product.years_per_s(frames(101, 0.1, 0.25)), 0.25)

    def test_frames_over_counts_intervals_above_25_ms(self):
        f = {"t_wall_s": [0.0, 0.010, 0.040, 0.050, 0.0751, 0.1]}
        self.assertEqual(product.frames_over(f), 2)           # 30 ms et 25,1 ms ; 24,9 ms n'est pas > 25

    def test_a_clean_run_passes_ca80(self):
        cs = product.ca80_checks([a_pass("p1"), a_pass("p2"), a_pass("p3")])
        self.assertEqual({c.status for c in cs if c.status != INFO}, {PASS})

    def test_clock_clamping_fails_ca80_even_when_fps_is_fine(self):
        cs = product.ca80_checks([a_pass("p1", clamps=0), a_pass("p2", clamps=2528), a_pass("p3")])
        self.assertEqual(by_name(cs, "bornages").status, FAIL)
        self.assertEqual(by_name(cs, "fps médian").status, PASS)

    def test_a_missed_click_on_the_speed_preset_fails_the_rate_check(self):
        cs = product.ca80_checks([a_pass(rate=1.0 / 365.25)] * 3)   # 1 j/s au lieu de 1 an/s
        self.assertEqual(by_name(cs, "débit physique").status, FAIL)

    def test_median_of_passes_is_used_for_fps_and_p99(self):
        cs = product.ca80_checks([a_pass(fps=40), a_pass(fps=70), a_pass(fps=80)])
        self.assertEqual(by_name(cs, "fps médian").status, PASS)         # mediane 70
        cs = product.ca80_checks([a_pass(fps=40), a_pass(fps=50), a_pass(fps=80)])
        self.assertEqual(by_name(cs, "fps médian").status, FAIL)         # mediane 50
        cs = product.ca80_checks([a_pass(p99=30), a_pass(p99=20), a_pass(p99=20)])
        self.assertEqual(by_name(cs, "p99").status, PASS)

    def test_too_few_passes_or_too_short_a_window_fail(self):
        self.assertEqual(by_name(product.ca80_checks([a_pass()]), "nombre de passes").status, FAIL)
        cs = product.ca80_checks([a_pass(window=59.0)] * 3)
        self.assertEqual(by_name(cs, "fenêtre").status, FAIL)

    def test_long_frames_need_attribution_instead_of_silently_passing(self):
        self.assertEqual(product.long_frames_check("CA-80", [a_pass(long_frames=0)]).status, PASS)
        self.assertEqual(product.long_frames_check("CA-80", [a_pass(long_frames=0), a_pass(long_frames=3)]).status, ALERT)

    def test_wrong_presentation_mode_or_resolution_or_sample_set_fail(self):
        cs = product.ca80_checks([a_pass(presentModeRequested="immediate", presentModeObtained="immediate")] * 3)
        self.assertEqual(by_name(cs, "mode de présentation").status, FAIL)
        sc = product.stability_checks("CA-80", [a_pass(resolution=[1536, 864], testMassSet="Sample", gitCommit="x-dirty")], False)
        failed = {c.name.split("] ")[1] for c in sc if c.status == FAIL}
        self.assertTrue({"résolution", "jeu de masses-tests"} <= failed)
        self.assertTrue(any("dirty" in c.name and c.status == FAIL for c in sc))

    def test_ca84_product_threshold_is_2_ms_median(self):
        self.assertEqual(product.ca84_product_checks([a_pass(cpu=1.9)] * 3)[0].status, PASS)
        self.assertEqual(product.ca84_product_checks([a_pass(cpu=2.1)] * 3)[0].status, FAIL)

    def test_ca84_path_above_1_2_b_is_an_alert_not_a_fail(self):
        self.assertEqual(product.ca84_path_check([a_pass(cpu=0.18)]).status, PASS)    # 1,2 x 0,156 = 0,1872
        self.assertEqual(product.ca84_path_check([a_pass(cpu=0.20)]).status, ALERT)

    def test_decades_are_merged_by_median_and_a_missing_decade_fails(self):
        def row(ms, n=500):
            return {"frames": n, "planets": ms}
        full = {d: row(0.03) for d in range(8, 17)}
        passes = [a_pass(decades=full), a_pass(decades=full), a_pass(decades={**full, 12: row(0.2)})]
        self.assertEqual(product.merge_decades(passes)[12]["planets"], 0.03)           # mediane des 3 passes
        cs = product.ca85_checks(passes, 8, 16, "[produit]")
        self.assertTrue(all(c.status == PASS for c in cs if c.status != INFO))
        self.assertTrue(all(c.name.startswith("[produit]") for c in cs))
        partial = dict(full)
        del partial[16]
        cs = product.ca85_checks([a_pass(decades=full), a_pass(decades=partial)], 8, 16, "[produit]")
        miss = next(c for c in cs if "10^16" in c.name)
        self.assertEqual(miss.status, FAIL)
        self.assertIn("non parcourue", miss.measured)

    def test_a_decade_over_0_05_ms_fails(self):
        d = {k: {"frames": 100, "planets": 0.03} for k in range(8, 17)}
        d[9] = {"frames": 100, "planets": 0.051}
        cs = product.ca85_checks([a_pass(decades=d)], 8, 16, "[lab path]")
        self.assertEqual([c.status for c in cs if "10^9 " in c.name], [FAIL])


if __name__ == "__main__":
    unittest.main()
