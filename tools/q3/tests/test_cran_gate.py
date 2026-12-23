"""Contrôle de validité « cran 1 an/s actif » et arrêt anticipé de la campagne (campagne 4c n° 1 : geste raté, passes sans valeur).

Les fixtures sont des réductions des vrais `frames.csv` de la campagne n° 1 (`fixtures/campagne-4c-n1/LISEZMOI.md`) :
`ca150-scene-pass-1` (cran non actif) et `ca158-load-scene-pass-1` (cran actif, monde en retard)."""
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from harness.results import FAIL, INFO, PASS, Check
from q3 import config, gestures, procs, product, steps, summary
from q3.tests.test_jump_window import trace, write_pass

FIXTURES = Path(__file__).resolve().parent / "fixtures" / "campagne-4c-n1"
Y = product.JULIAN_YEAR_S


def real(name, cran_warmup_s=10.0):
    return product.analyze_pass(FIXTURES / name, "passe 1", 10.0, cran_warmup_s)


def by_name(cs, frag):
    return next(c for c in cs if frag in c.name)


class RealCampaignOutputsTest(unittest.TestCase):
    def test_the_inactive_notch_of_campaign_1_is_detected(self):
        p = real("ca150-scene-pass-1")
        self.assertIsNone(p.cran_wall_s)                                  # aucun changement de vitesse après le saut de date
        self.assertAlmostEqual(p.years_per_s * Y, 1.0, delta=0.01)        # l'horloge cible court à 1 s/s
        self.assertFalse(product.cran_active(p))

    def test_the_gate_fails_for_every_ca_the_pass_serves_and_marks_the_pass_invalid(self):
        cs = product.cran_checks(["CA-80", "CA-84"], [real("ca150-scene-pass-1")])
        self.assertEqual([(c.ca, c.status) for c in cs], [("CA-80", FAIL), ("CA-84", FAIL)])
        self.assertTrue(all(c.data.get(product.INVALIDATES) for c in cs))
        self.assertIn("PASSE INVALIDE", cs[0].detail)

    def test_a_late_world_with_the_notch_active_is_not_an_invalid_pass(self):
        # scène de charge : cran pris vers 2 s, horloge à 5,6e6 s/s (0,18 an/s) : le monde est en retard, le geste a réussi
        p = real("ca158-load-scene-pass-1")
        self.assertIsNotNone(p.cran_wall_s)
        self.assertAlmostEqual(p.cran_wall_s, 2.1, delta=0.6)
        self.assertTrue(product.cran_active(p))
        self.assertLess(p.years_per_s, product.RATE_MIN_YEARS_PER_S)
        c = product.cran_checks(["CA-83"], [p])[0]
        self.assertEqual(c.status, PASS)
        self.assertIn("monde en retard", c.measured)

    def test_inactive_notch_and_late_world_are_told_apart_by_ca80_checks(self):
        # même contrôle de débit (ENF-05) : FAIL dans les deux cas ; seule la validité de la passe les distingue
        for name, valid in (("ca150-scene-pass-1", False), ("ca158-load-scene-pass-1", True)):
            p = real(name)
            cs = product.ca80_checks([p], min_passes=1, min_window_s=60.0) + product.cran_checks(["CA-80"], [p])
            self.assertEqual(by_name(cs, "débit physique").status, FAIL, name)
            self.assertEqual(by_name(cs, "cran 1 an/s actif").status, PASS if valid else FAIL, name)

    def test_verdicts_of_the_inactive_pass_are_invalid_not_pass(self):
        # c'est le défaut de la campagne n° 1 : CA-151 (CPU actif) et CA-154 (mémoire) sortaient PASS sur une passe ratée
        p = real("ca150-scene-pass-1")
        checks = ([Check("CA-84", "[produit] temps CPU actif, médiane", PASS), Check("CA-82", "pic RAM", PASS),
                   Check("CA-80", "fps médian", PASS)]
                  + product.cran_checks(["CA-80", "CA-84", "CA-82"], [p]))
        v = {x.ca: x for x in summary.verdicts(checks)}
        self.assertEqual([v[c].verdict for c in ("CA-80", "CA-84", "CA-82")], [summary.INVALID_V] * 3)
        self.assertEqual(summary.exit_code(list(v.values())), 1)

    def test_the_four_gesture_steps_each_gate_their_cas(self):
        # lecture du code des étapes : chaque étape pilotée émet le contrôle pour les CA qu'elle sert
        import inspect
        src = inspect.getsource(steps)
        for ca in ('["CA-80", "CA-84"]', '["CA-82"]', '["CA-80"]', "[ca]"):
            self.assertIn(f"cran_checks({ca}", src)


class SpeedStepDetectionTest(unittest.TestCase):
    def rows(self, **kw):
        r = trace(**kw)
        return [x[0] for x in r], [x[1] for x in r]

    def test_the_step_is_found_just_before_the_click(self):
        t, sim = self.rows(jump_at=4.6, notch_at=9.2, end=40.0)
        i = product.speed_step_index(t, sim, start=next(k for k, x in enumerate(t) if x > 4.7))
        self.assertGreaterEqual(t[i], 9.2 - product.CRAN_PROBE_S - 0.02)
        self.assertLessEqual(t[i], 9.2)

    def test_a_clock_at_one_second_per_second_has_no_step(self):
        n = 6000
        t = [k * 0.0075 for k in range(n)]
        self.assertIsNone(product.speed_step_index(t, [820_497_600.0 + x for x in t]))

    def test_one_stale_frame_far_from_the_clock_is_not_a_step(self):
        n = 6000
        t = [k * 0.0075 for k in range(n)]
        sim = [820_497_600.0 + x for x in t]
        sim[3000] += 2.6e6                      # image périmée / décalée (jusqu'à 2,6e6 s, D93) : une seule image
        self.assertIsNone(product.speed_step_index(t, sim))

    def test_a_late_world_still_shows_a_step(self):
        n = 8000
        t = [k * 0.0075 for k in range(n)]
        sim = [x if x < 10.0 else 10.0 + (x - 10.0) * 5.6e6 for x in t]
        i = product.speed_step_index(t, sim)
        self.assertIsNotNone(i)
        self.assertAlmostEqual(t[i], 10.0, delta=0.6)


class WindowAfterTheNotchTest(unittest.TestCase):
    def test_the_window_starts_after_the_notch_and_its_warmup(self):
        # calendrier du nouveau geste : saut 4,6 s (fini à 7,2 s), cran 4 s après « Go », soit ~9,2 s ; fenêtre de chauffe de 10 s depuis la première image
        d = write_pass(trace(jump_at=7.2, notch_at=9.2, end=88.0))
        plain = product.analyze_pass(d, "passe 1", 10.0)
        cut = product.analyze_pass(d, "passe 1", 10.0, cran_warmup_s=10.0)
        self.assertAlmostEqual(cut.cran_wall_s, 9.2, delta=0.6)
        self.assertGreater(cut.stats["windowS"], 60.0)                    # 88 - 19,2 s
        self.assertLess(cut.stats["windowS"], plain.stats["windowS"])
        self.assertAlmostEqual(cut.years_per_s, 1.0, delta=0.002)
        self.assertGreater(cut.sim_start_tdb_s, plain.sim_start_tdb_s)    # la fenêtre sans coupe commençait 0,8 s après le cran, en pleine chauffe
        self.assertTrue(product.cran_active(cut))

    def test_a_missed_notch_leaves_the_window_alone_and_the_pass_invalid(self):
        d = write_pass(trace(jump_at=7.2, notch_rate=0.0, end=88.0))
        p = product.analyze_pass(d, "passe 1", 10.0, cran_warmup_s=10.0)
        self.assertIsNone(p.cran_wall_s)
        self.assertFalse(product.cran_active(p))

    def test_an_active_notch_is_a_valid_pass_even_below_one_year_per_second(self):
        d = write_pass(trace(jump_at=7.2, notch_at=9.2, end=88.0, notch_rate=0.8))
        p = product.analyze_pass(d, "passe 1", 10.0, cran_warmup_s=10.0)
        self.assertTrue(product.cran_active(p))
        self.assertLess(p.years_per_s, product.RATE_MIN_YEARS_PER_S)
        self.assertEqual(by_name(product.ca80_checks([p], 1, 60.0), "débit physique").status, FAIL)   # FAIL réel d'ENF-05
        self.assertEqual(product.cran_checks(["CA-80"], [p])[0].status, PASS)


class GestureTimingTest(unittest.TestCase):
    JUMP_MEASURED_S = 2.65          # pire durée mesurée entre « Go » et la nouvelle date (campagne n° 1, 7 passes)

    def test_the_notch_click_falls_after_the_end_of_the_jump_with_margin(self):
        s = gestures.reference_scene_script(gestures.OFFICIAL).split(";")
        go, notch = s.index("click:973:1055"), s.index("click:690:1034")
        wait_s = sum(int(x[5:]) for x in s[go:notch] if x.startswith("wait:")) / 1000.0
        go_to_notch = 0.06 + 0.40 + wait_s + 0.15                         # appui « Go » -> appui sur le cran (drive.ps1, Click)
        self.assertGreaterEqual(go_to_notch, 1.5 * self.JUMP_MEASURED_S)
        self.assertEqual(wait_s * 1000, gestures.SCENE_JUMP_WAIT_MS)

    def test_the_old_one_second_wait_would_have_clicked_during_the_jump(self):
        self.assertLess(0.06 + 0.40 + 1.0 + 0.15, self.JUMP_MEASURED_S)   # le défaut de la campagne n° 1

    def test_the_search_after_a_jump_keeps_its_own_short_wait(self):
        self.assertEqual(gestures.JUMP_WAIT_MS, 1_000)                    # Jupiter (q4c.shots) : la saisie dans la boîte de recherche n'est pas perdue

    def test_the_scene_still_leaves_a_window_of_at_least_60_s_after_the_notch_warmup(self):
        o = config.official_config(Path("."), Path("."), Path("."), "m")
        # première image -> début du script ~2,6 s (démarrage du pilote), saut à 4,6 s ; fin = début + durée du script + ~2 s de fermeture
        end = 2.6 + gestures.expected_duration_s(gestures.OFFICIAL) + 2.0
        notch = 2.6 + gestures.seconds_before_notch()
        self.assertGreaterEqual(end - (notch + o.cran_warmup_s), o.min_window_s)

    def test_the_whole_scene_after_the_notch_stays_inside_the_simulation_range(self):
        years_at_one_year_per_s = gestures.expected_duration_s(gestures.OFFICIAL) - gestures.seconds_before_notch() + 10.0
        self.assertLess(gestures.START_YEAR + years_at_one_year_per_s, 2076.9 - 5)


class EarlyStopTest(unittest.TestCase):
    """`run_passes` ne rejoue pas les passes suivantes quand la première a le cran non actif."""

    def setUp(self):
        tmp = Path(tempfile.mkdtemp(prefix="q3-stop-"))
        self.cfg = config.official_config(Path("."), tmp / "portable", tmp / "out", "m")

    def play(self, fixture, n=3):
        calls = []

        def fake(exe, extra, out_dir, script, **kw):
            calls.append(out_dir)
            for f in ("frames.csv", "run.json"):
                shutil.copy(FIXTURES / fixture / f, out_dir / f)
            return mock.Mock(memory=None)

        out, stop = [], []
        with mock.patch.object(procs, "run_product_pass", side_effect=fake), mock.patch.object(procs, "rest") as rest, \
                mock.patch.object(steps.product, "process_checks", return_value=[]):
            dirs = steps.run_passes(self.cfg, "ca150-scene", Path("pandora.exe"), n, [], False, False, out, "CA-80", abort=stop)
        return dirs, stop, calls, rest

    def test_a_first_pass_with_an_inactive_notch_stops_the_step_and_asks_the_campaign_to_stop(self):
        dirs, stop, calls, rest = self.play("ca150-scene-pass-1")
        self.assertEqual(len(calls), 1)                                   # 1 passe jouée, pas 3 (1 h 20 pour rien)
        self.assertEqual(len(dirs), 1)                                    # la passe jouée reste analysée (FAIL / INVALIDE dans le rapport)
        rest.assert_not_called()
        self.assertEqual(len(stop), 1)
        self.assertIn("ca150-scene passe 1/3", stop[0])
        self.assertIn("cran 1 an/s non actif", stop[0])

    def test_active_notch_plays_all_the_passes(self):
        dirs, stop, calls, rest = self.play("ca158-load-scene-pass-1")    # cran actif, monde en retard : pas un arrêt
        self.assertEqual((len(calls), len(dirs), stop), (3, 3, []))
        self.assertEqual(rest.call_count, 2)

    def test_without_abort_list_nothing_changes(self):
        out = []
        with mock.patch.object(procs, "run_product_pass", side_effect=lambda exe, extra, d, s, **k: (
                [shutil.copy(FIXTURES / "ca150-scene-pass-1" / f, d / f) for f in ("frames.csv", "run.json")], mock.Mock(memory=None))[1]), \
                mock.patch.object(procs, "rest"), mock.patch.object(steps.product, "process_checks", return_value=[]):
            dirs = steps.run_passes(self.cfg, "x", Path("p.exe"), 2, [], False, False, out, "CA-80")
        self.assertEqual(len(dirs), 2)

    def test_an_unreadable_pass_is_not_a_stop(self):
        d = Path(tempfile.mkdtemp(prefix="q3-unreadable-"))
        self.assertEqual(steps.pass_not_valid(self.cfg, d, "passe 1"), "")


class SummaryTest(unittest.TestCase):
    def test_invalid_takes_precedence_over_fail_and_pass_and_over_a_missing_step(self):
        gate = Check("CA-80", "cran 1 an/s actif", FAIL, data={"invalidates": True})
        for others in ([], [Check("CA-80", "x", PASS)], [Check("CA-80", "y", FAIL)]):
            self.assertEqual(summary.verdict_for(others + [gate])[0], summary.INVALID_V)
        v = summary.verdicts([gate], ["probe"])
        self.assertEqual(next(x for x in v if x.ca == "CA-80").verdict, summary.INVALID_V)    # étape requise absente : reste INVALIDE

    def test_a_plain_fail_is_still_a_fail_and_an_informative_ca_can_be_invalid(self):
        self.assertEqual(summary.verdict_for([Check("CA-80", "x", FAIL)])[0], summary.FAIL_V)
        self.assertEqual(summary.verdict_for([Check("CA-83", "g", FAIL, data={"invalidates": True}), Check("CA-83", "i", INFO)], True)[0],
                         summary.INVALID_V)

    def test_the_marker_survives_the_json_round_trip_of_the_step_files(self):
        from harness import report
        d = Path(tempfile.mkdtemp(prefix="q3-json-"))
        report.write_results(d, "measure", product.cran_checks(["CA-80"], [real("ca150-scene-pass-1")]), {})
        back = report.read_checks(d / "measure.json")
        self.assertEqual(summary.verdict_for(back)[0], summary.INVALID_V)


if __name__ == "__main__":
    unittest.main()
