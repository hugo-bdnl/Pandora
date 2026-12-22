import unittest
from pathlib import Path

from harness.results import ALERT, FAIL, INFO, PASS
from q3 import gestures, product, run_q3, steps
from q3.tests.test_product import a_pass, by_name, tdb_of_year

ROOT = Path(__file__).resolve().parents[3]
LOADED = {"massive": 300, "testMasses": 10_000, "publishedMassive": 300, "publishedTestMasses": 10_000}


def load_pass(rate=1.0, fps=70.0, load=LOADED, **over):
    extra = {} if load is None else {"loadScene": load}
    return a_pass(fps=fps, rate=rate, sim=(tdb_of_year(1980.5), tdb_of_year(1980.5 + 70.0 * rate)), **extra, **over)


class NoJumpScriptTest(unittest.TestCase):
    def test_the_load_scene_script_has_no_date_jump_but_keeps_the_speed_notch_and_the_manoeuvre(self):
        s = gestures.reference_scene_script(gestures.OFFICIAL, "C:\\x\\warmup.png", jump=False).split(";")
        self.assertNotIn("keys:^a", s)
        self.assertFalse(any(x.startswith("type:1980") for x in s))
        self.assertNotIn("click:860:1055", s)
        self.assertNotIn("click:973:1055", s)
        self.assertIn("click:690:1034", s)                    # le cran 1 an/s reste cliqué
        self.assertIn("wheel:10:120", s)
        self.assertIn("type:Saturne", s)
        self.assertTrue(all(x for x in s))

    def test_the_default_script_is_unchanged(self):
        self.assertEqual(gestures.reference_scene_script(gestures.OFFICIAL, None), gestures.reference_scene_script(gestures.OFFICIAL, None, True))
        self.assertIn("keys:^a", gestures.reference_scene_script(gestures.OFFICIAL).split(";"))

    def test_the_no_jump_duration_is_shorter_and_the_window_still_fits_the_range(self):
        official = gestures.OFFICIAL
        self.assertLess(gestures.expected_duration_s(official, jump=False), gestures.expected_duration_s(official))
        # 10 s de chauffe + 60 s de fenêtre, script lancé ~4 s après la première image
        self.assertGreaterEqual(gestures.expected_duration_s(official, jump=False) + 4.0, 10.0 + 60.0)
        # le produit part de 1980-01-01 (crates/app/src/load_scene.rs, T0_TDB_S) : à 1 an/s la scène reste sous la borne de 2076
        self.assertLess(gestures.START_YEAR + gestures.expected_duration_s(official, jump=False) + 10.0, 2076.9 - 5)

    def test_the_rust_start_date_is_the_start_year_of_the_scene(self):
        src = (ROOT / "crates/app/src/load_scene.rs").read_text(encoding="utf-8")
        self.assertIn("pub const T0_TDB_S: f64 = -631_195_200.0;", src)
        # (JD 2444239,5 - JD 2451545,0) x 86 400 s = 1980-01-01 00:00 TDB
        self.assertEqual((2_444_239.5 - 2_451_545.0) * 86_400.0, -631_195_200.0)
        self.assertEqual(gestures.START_YEAR, 1980)


class LoadSceneChecksTest(unittest.TestCase):
    def test_a_full_load_scene_run_is_proven_and_logged(self):
        checks = product.load_scene_checks("CA-83", [load_pass(), load_pass(), load_pass()])
        self.assertEqual(by_name(checks, "scène de charge chargée").status, PASS)
        self.assertEqual(by_name(checks, "fps médian").status, INFO)
        self.assertEqual(by_name(checks, "débit physique").status, INFO)
        self.assertNotIn(FAIL, [c.status for c in checks])

    def test_too_few_passes_or_too_short_a_window_fail_like_ca80(self):
        three = [load_pass(), load_pass(), load_pass()]
        self.assertEqual(by_name(product.load_scene_checks("CA-83", three), "nombre de passes").status, PASS)
        self.assertEqual(by_name(product.load_scene_checks("CA-83", three[:2]), "nombre de passes").status, FAIL)
        self.assertEqual(by_name(product.load_scene_checks("CA-83", three), "fenêtre mesurée").status, PASS)
        short = [load_pass(window=30.0)] + three[1:]
        self.assertEqual(by_name(product.load_scene_checks("CA-83", short), "fenêtre mesurée").status, FAIL)
        self.assertEqual(by_name(product.load_scene_checks("CA-83", short[:1], 1, 8.0), "fenêtre mesurée").status, PASS)

    def test_missing_or_wrong_counts_fail(self):
        for load in (None, {**LOADED, "testMasses": 9_999}, {**LOADED, "publishedMassive": 26}, {**LOADED, "massive": 26}):
            checks = product.load_scene_checks("CA-83", [load_pass(load=load)])
            self.assertEqual(by_name(checks, "scène de charge chargée").status, FAIL, load)

    def test_no_pass_fails_the_proof_instead_of_passing_silently(self):
        checks = product.load_scene_checks("CA-83", [])
        self.assertEqual(len(checks), 1)
        self.assertEqual(checks[0].status, FAIL)

    def test_the_objectives_are_alerts_never_failures(self):
        checks = product.load_scene_checks("CA-83", [load_pass(rate=0.45, fps=41.0)])
        self.assertEqual(by_name(checks, "fps médian").status, ALERT)
        self.assertEqual(by_name(checks, "débit physique").status, ALERT)
        self.assertEqual(by_name(checks, "scène de charge chargée").status, PASS)

    def test_the_stability_checks_skip_the_test_mass_set_for_the_load_scene_only(self):
        p = [a_pass(testMassSet=None)]
        self.assertTrue(any("jeu de masses-tests" in c.name for c in product.stability_checks("CA-83", p, False)))
        self.assertFalse(any("jeu de masses-tests" in c.name for c in product.stability_checks("CA-83", p, False, check_set=False)))

    def test_the_step_launches_the_portable_product_with_the_hook_and_no_jump(self):
        self.assertEqual(product.LOAD_SCENE_ARG, "--load-scene")
        self.assertIn("ca83-load", run_q3.PORTABLE_USERS)
        src = (ROOT / "tools/q3/steps.py").read_text(encoding="utf-8")
        self.assertIn('[product.LOAD_SCENE_ARG]', src)
        self.assertIn("jump=False", src)

    def test_the_hook_flag_exists_in_the_product_cli(self):
        cli = (ROOT / "crates/app/src/cli.rs").read_text(encoding="utf-8")
        self.assertIn("pub load_scene: bool", cli)       # `--load-scene`
        self.assertEqual(steps.product.LOAD_SCENE_ARG, "--load-scene")


if __name__ == "__main__":
    unittest.main()
