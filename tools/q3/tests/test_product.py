import tempfile
import unittest
from pathlib import Path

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


def a_pass(label="passe 1", fps=165.0, p99=11.0, clamps=0, window=62.0, rate=1.0, long_frames=0, cpu=0.3, decades=None,
           sim=None, stale=None, **run):
    stats = {"fpsMedian": fps, "frameMsP99": p99, "clampCount": clamps, "windowS": window, "frames": 10000,
             "gpuTotalMsMedian": 3.9, "cpuActiveMsMedian": cpu, "cpuActiveMsP99": cpu * 2}
    a, b = sim if sim is not None else (None, None)
    return PassResult(label, run_json(**run), stats, rate, long_frames, decades or {}, Check("5.2", "cpu split", PASS), a, b, stale)


def tdb_of_year(year):
    return (year - 2000.0) * product.JULIAN_YEAR_S


def write_frames_csv(rows, with_stale=True):
    d = Path(tempfile.mkdtemp(prefix="q3-frames-"))
    head = "frame,t_wall_s,sim_clamped" + (",sim_stale" if with_stale else "")
    lines = [head] + [f"{i},{t},0" + (f",{st}" if with_stale else "") for i, (t, st) in enumerate(rows)]
    (d / "frames.csv").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return d / "frames.csv"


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
        self.assertEqual(product.ca84_path_check([a_pass(cpu=0.44)]).status, PASS)    # 1,2 x 0,369 = 0,4428
        self.assertEqual(product.ca84_path_check([a_pass(cpu=0.45)]).status, ALERT)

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


class SimStaleTest(unittest.TestCase):
    """CA-80 : part des images en retard (`sim_stale`), consignée sans seuil ; colonne absente tolérée."""

    def test_stale_frames_are_counted_in_the_measured_window_only(self):
        rows = [(0.0, 1), (5.0, 1), (10.0, 0), (11.0, 1), (12.0, 0), (13.0, 1)]    # chauffe de 10 s : les 2 premieres sont exclues
        self.assertEqual(product.stale_in_window(write_frames_csv(rows), 10.0), 2)

    def test_an_old_output_without_the_column_is_tolerated(self):
        self.assertIsNone(product.stale_in_window(write_frames_csv([(0.0, 0), (11.0, 0)], with_stale=False), 10.0))

    def test_an_invalid_value_is_a_contract_violation(self):
        from harness import contracts
        with self.assertRaises(contracts.ContractViolation):
            product.stale_in_window(write_frames_csv([(0.0, 0), (11.0, "x")]), 10.0)

    def test_the_share_is_logged_as_info_with_no_threshold(self):
        c = product.stale_frames_check("CA-80", [a_pass(stale=250), a_pass(stale=0)])     # 10 000 frames par passe
        self.assertEqual(c.status, INFO)
        self.assertIn("250 / 10000 (2.50 %)", c.measured)
        self.assertIn("0 / 10000 (0.00 %)", c.measured)
        huge = product.stale_frames_check("CA-80", [a_pass(stale=10000)] * 3)
        self.assertEqual(huge.status, INFO)                                                # jamais un FAIL : l'owner decidera du seuil

    def test_a_missing_column_says_so(self):
        c = product.stale_frames_check("CA-80", [a_pass(stale=None), a_pass(stale=3)])
        self.assertEqual(c.status, INFO)
        self.assertIn("colonne absente", c.measured)
        self.assertIn("3 / 10000", c.measured)

    def test_ca80_carries_the_check_and_its_verdict_ignores_it(self):
        cs = product.ca80_checks([a_pass(stale=9000)] * 3)
        self.assertEqual(by_name(cs, "sim_stale").status, INFO)
        self.assertEqual({c.status for c in cs if c.status != INFO}, {PASS})
        self.assertEqual(by_name(product.ca80_checks([a_pass()] * 3), "sim_stale").measured.count("colonne absente"), 3)


class RangeWindowTest(unittest.TestCase):
    def test_a_window_inside_1976_2076_passes(self):
        cs = product.ca80_checks([a_pass(sim=(tdb_of_year(1980.2), tdb_of_year(2066.0)))] * 3)
        self.assertEqual(by_name(cs, "plage de simulation").status, PASS)

    def test_the_window_of_campaign_one_fails(self):
        # depart 2026, borne 2076-12-31 : la fenetre se termine a la borne (horloge figee)
        cs = product.ca80_checks([a_pass(sim=(tdb_of_year(2026.2), product.RANGE_MAX_TDB_S))] * 3)
        self.assertEqual(by_name(cs, "plage de simulation").status, FAIL)

    def test_a_window_before_1976_fails_and_unknown_instants_skip_the_check(self):
        cs = product.ca80_checks([a_pass(sim=(product.RANGE_MIN_TDB_S - 1.0, tdb_of_year(1990.0)))] * 3)
        self.assertEqual(by_name(cs, "plage de simulation").status, FAIL)
        self.assertFalse(any("plage" in c.name for c in product.ca80_checks([a_pass()] * 3)))

    def test_range_constants_are_the_d42_bounds(self):
        self.assertAlmostEqual(2000.0 + product.RANGE_MIN_TDB_S / product.JULIAN_YEAR_S, 1976.0, delta=0.01)
        self.assertAlmostEqual(2000.0 + product.RANGE_MAX_TDB_S / product.JULIAN_YEAR_S, 2077.0, delta=0.01)


class Ca85ProductInfoTest(unittest.TestCase):
    ROW = {"frames": 500, "planets": 0.02}

    def passes(self, planets=0.02, decades=range(8, 17)):
        return [a_pass(decades={d: {"frames": 500, "planets": planets} for d in decades})] * 3

    def test_product_decades_are_info_even_above_the_threshold_or_missing(self):
        for passes in (self.passes(), self.passes(planets=0.9), self.passes(decades=range(8, 12))):
            cs = product.ca85_product_info(passes, 8, 16)
            self.assertEqual(len(cs), 9)
            self.assertEqual({c.status for c in cs}, {INFO})
            self.assertTrue(all(c.ca == "CA-85" and "[produit]" in c.name and "consigné" in c.name for c in cs))

    def test_the_note_points_to_the_spec_and_the_real_measurement(self):
        c = product.ca85_product_info(self.passes(), 8, 16)[0]
        self.assertIn("spec 003", c.detail)
        self.assertIn("`path` seul", c.detail)
        self.assertIn("Saturne", c.detail)

    def test_the_measured_value_still_shows_what_the_threshold_would_say(self):
        bad = product.ca85_product_info(self.passes(planets=0.9), 8, 16)[0]
        self.assertIn("FAIL", bad.measured)
        gap = product.ca85_product_info(self.passes(decades=range(8, 10)), 8, 16)[-1]
        self.assertIn("non parcourue", gap.measured)

    def test_the_path_checks_still_decide(self):
        cs = product.ca85_checks(self.passes(planets=0.9), 8, 25, "[lab path]")
        self.assertTrue(any(c.status == FAIL for c in cs))


if __name__ == "__main__":
    unittest.main()
