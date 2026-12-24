"""Tests des outils de la campagne finale d'E2.1 : seuils, lecture des bancs, synthèse, cohérence avec les sources."""
import contextlib
import io
import os
import unittest
from pathlib import Path
from unittest import mock

from harness.results import ALERT, FAIL, INFO, PASS, Check
from q3 import run_q3

from e21 import checks as e21checks
from e21f import checks, run_final, steps, summary

ROOT = Path(__file__).resolve().parents[3]


def latency_rows(seconds="0.0200", trials=20, **by_class):
    return [{"class": key, "trial": str(k), "seconds": by_class.get(key, seconds)} for key, _ in checks.LATENCY_CLASSES
            for k in range(trials)]


def build_rows(n=10, warns="false"):
    return [{"body": f"b{k}", "estimated": "1.5", "warns": warns} for k in range(n)]


def rate_rows(tight=("0.4", "0.3"), moon=("0.2", "0.3")):
    return [{"scene": s, "estimated": e, "measured": m} for s, (e, m) in (("tight", tight), ("moon", moon))]


class LatencyTest(unittest.TestCase):
    def test_median_of_twenty_under_half_a_second_passes_each_class(self):
        self.assertEqual([c.status for c in checks.latency_checks(latency_rows(), 20)], [PASS] * 3)

    def test_the_threshold_is_inclusive_and_per_class(self):
        got = checks.latency_checks(latency_rows(star="0.5000", modify="0.5001"), 20)
        self.assertEqual([c.status for c in got], [PASS, PASS, FAIL])

    def test_a_trial_without_image_is_infinite(self):
        rows = latency_rows()
        for r in rows[:11]:
            r["seconds"] = "inf"
        self.assertEqual(checks.latency_checks(rows, 20)[0].status, FAIL)

    def test_nineteen_trials_or_a_duplicate_fail(self):
        self.assertEqual(checks.latency_checks(latency_rows(trials=19), 20)[0].status, FAIL)
        rows = latency_rows()
        rows[1]["trial"] = "0"
        self.assertEqual(checks.latency_checks(rows, 20)[0].status, FAIL)


class EstimateTest(unittest.TestCase):
    def test_within_a_factor_of_two_both_ways_passes(self):
        got = checks.estimate_checks(rate_rows(("0.6", "0.3"), ("0.15", "0.3")), build_rows())
        self.assertEqual([c.status for c in got], [PASS] * 3)

    def test_beyond_a_factor_of_two_fails(self):
        got = checks.estimate_checks(rate_rows(("0.61", "0.3"), ("0.14", "0.3")), build_rows())
        self.assertEqual([c.status for c in got], [FAIL, FAIL, PASS])

    def test_a_missing_scene_an_incomplete_build_or_a_warning_fails(self):
        self.assertEqual(checks.estimate_checks(rate_rows()[:1], build_rows())[1].status, FAIL)
        self.assertEqual(checks.estimate_checks(rate_rows(), build_rows(9))[2].status, FAIL)
        self.assertEqual(checks.estimate_checks(rate_rows(), build_rows(warns="true"))[2].status, FAIL)


class OtherChecksTest(unittest.TestCase):
    def test_render_thread_median_and_missing_passes(self):
        self.assertEqual(checks.render_thread_check("r", [1.9, 2.0, 2.1], 3).status, PASS)
        self.assertEqual(checks.render_thread_check("r", [1.9, 2.1, 2.2], 3).status, FAIL)
        self.assertEqual(checks.render_thread_check("r", [1.0], 3).status, FAIL)

    def test_pacing_needs_no_backward_step_and_no_stop_over_50_ms_on_every_tight_pass(self):
        def rows(back=0, stop=0.02, n=3):
            return [Check("x", "f", PASS, data={"scene": "tight", "backwardSteps": back, "longestStopS": stop}) for _ in range(n)]
        self.assertEqual(checks.pacing_checks(rows(), 3)[0].status, PASS)
        for bad in (rows(back=1), rows(stop=0.051), rows(n=2)):
            self.assertEqual(checks.pacing_checks(bad, 3)[0].status, FAIL)

    def test_secondary_lights_are_recorded_and_flagged_above_budget(self):
        row = {"base_ms": "3.0", "with_ms": "3.2", "delta_ms": "0.2"}
        self.assertEqual(checks.lights_checks([row])[0].status, INFO)
        self.assertEqual(checks.lights_checks([{**row, "delta_ms": "0.31"}])[0].status, ALERT)
        self.assertEqual(checks.lights_checks([])[0].status, FAIL)

    def test_phase_durations_of_the_archived_campaign(self):
        base = sorted(ROOT.joinpath(*steps.BASELINE).glob("pass-*/phase.log"))
        got = checks.median_phases(base)
        self.assertEqual(len(base), 3)
        self.assertGreater(got["source"], 2.0)
        self.assertAlmostEqual(sum(v for k, v in got.items() if k != "total"), got["total"], delta=0.3)
        self.assertEqual(checks.phase_durations("0.0 phase phase=startup"), {})

    def test_scene_checks_of_the_two_criteria_are_merged_once(self):
        image, rate = e21checks.REFERENCE.cas
        cs = [Check(image, "cran", PASS, "x"), Check(rate, "cran", PASS, "x"), Check(rate, "débit", FAIL, "0.9"),
              Check("CA-03", "stderr", PASS, "vide")]
        got = checks.relabel_scene(cs)
        self.assertEqual([(c.ca, c.name) for c in got], [("192-REF", "cran"), ("192-REF", "débit"), ("CA-03", "stderr")])


class SummaryAndSpecTest(unittest.TestCase):
    def test_a_missing_step_is_never_a_pass(self):
        cs = [Check(checks.RENDER_CA, "a", PASS)]
        v = {x.ca: x.verdict for x in summary.verdicts(cs, ["e21-reference"])}
        self.assertEqual(v[checks.RENDER_CA], "NON MESURÉ")

    def test_an_invalid_pass_stays_invalid_after_relabelling(self):
        bad = Check(e21checks.REFERENCE.image_ca, "cran", FAIL, data={"invalidates": True})
        v = {x.ca: x.verdict for x in summary.verdicts(checks.relabel_scene([bad]), ["probe", "e21-reference"])}
        self.assertEqual(v[checks.REFERENCE_CA], "INVALIDE")

    def test_every_step_has_a_function_and_every_required_step_exists(self):
        self.assertEqual(set(steps.STEP_FUNCS), set(run_final.STEP_ORDER))
        self.assertTrue(all(s in run_final.STEP_ORDER for need in summary.REQUIRED_STEPS.values() for s in need))
        self.assertEqual({c for c, _, _ in summary.SCOPE} - {"CA-03"}, set(summary.REQUIRED_STEPS))

    def test_output_folder_portable_and_official_values(self):
        parser = run_q3.parser(run_final.STEP_ORDER, "run_final", run_final.DEFAULT_PORTABLE)
        cfg = run_q3.build_config(parser.parse_args(["--root", str(ROOT)]), "m", "T", run_final.SPEC.campaign_dir)
        self.assertEqual(cfg.out, (ROOT / "measurements" / "e21-final" / "official").resolve())
        self.assertEqual((cfg.scene_passes, cfg.startup_reps, cfg.memory_passes), (3, 5, 2))

    def test_list_runs_nothing(self):
        buf = io.StringIO()
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), contextlib.redirect_stdout(buf):
            self.assertEqual(run_final.main(["--list"]), 0)
        for step in run_final.STEP_ORDER:
            self.assertIn(step, buf.getvalue())

    def test_the_official_benches_ignore_rehearsal_settings_left_in_the_environment(self):
        parser = run_q3.parser(run_final.STEP_ORDER, "run_final", run_final.DEFAULT_PORTABLE)
        cfg = run_q3.build_config(parser.parse_args(["--root", str(ROOT)]), "m", "T", run_final.SPEC.campaign_dir)
        with mock.patch.dict(os.environ, {"PANDORA_E21F_TRIALS": "1"}):
            self.assertNotIn("PANDORA_E21F_TRIALS", steps.bench_env(cfg))

    def test_the_benches_named_by_the_steps_exist_and_print_the_parsed_tags(self):
        world = (ROOT / "crates" / "world" / "tests" / f"{steps.WORLD_BENCH}.rs").read_text(encoding="utf-8")
        for name in ("ca193_latency", "ca194_throughput", "E21F-LATENCY", "E21F-RATE", "E21F-BUILD", *steps.REHEARSAL_BENCH):
            self.assertIn(name, world)
        render = (ROOT / "crates" / "render" / "tests" / f"{steps.LIGHTS_BENCH}.rs").read_text(encoding="utf-8")
        self.assertIn("E21F-LIGHTS base_ms=", render)


if __name__ == "__main__":
    unittest.main()
