"""Tests des outils de la campagne finale d'E2.2a : fenêtre d'avance, seuils, synthèse, cohérence avec les sources."""
import re
import unittest
from pathlib import Path

from harness.results import ALERT, FAIL, INFO, PASS, Check

from e22f import checks, run_final, steps, summary

ROOT = Path(__file__).resolve().parents[3]
YEAR = checks.JULIAN_YEAR_S


def trace(frames_in=1000, dt=0.006, long=(), jump_years=10_000.0):
    """20 images avant (date qui court), `frames_in` à date figée, le saut, puis 5 images."""
    t, sim = [0.0], [0.0]
    for k in range(20):
        t.append(t[-1] + dt)
        sim.append(sim[-1] + 1.0)
    for k in range(frames_in):
        t.append(t[-1] + (0.040 if k in long else dt))
        sim.append(sim[-1] if k else sim[-1] + 1.0)
    t.append(t[-1] + dt)
    sim.append(sim[-1] + jump_years * YEAR)
    for _ in range(5):
        t.append(t[-1] + dt)
        sim.append(sim[-1])
    return t, sim


class AdvanceTest(unittest.TestCase):
    def test_the_window_is_the_frozen_date_before_the_jump(self):
        t, sim = trace()
        start, end, years = checks.advance_window(t, sim)
        self.assertEqual((start, end), (21, 1021))
        self.assertAlmostEqual(years, 10_000.0, places=3)

    def test_a_smooth_advance_passes(self):
        got = checks.advance_checks("p", *trace(), min_window_s=5.0)
        self.assertEqual([c.status for c in got], [PASS] * 4)

    def test_a_long_frame_is_to_be_attributed_never_passed(self):
        got = checks.advance_checks("p", *trace(long=(500,)), min_window_s=5.0)
        self.assertEqual(got[-1].status, ALERT)

    def test_slow_frames_short_window_and_wrong_date_fail(self):
        self.assertEqual(checks.advance_checks("p", *trace(dt=0.020), min_window_s=5.0)[2].status, FAIL)
        self.assertEqual(checks.advance_checks("p", *trace(frames_in=100), min_window_s=5.0)[1].status, FAIL)
        self.assertEqual(checks.advance_checks("p", *trace(jump_years=8_000.0), min_window_s=5.0)[0].status, FAIL)

    def test_no_jump_is_a_failed_gesture(self):
        got = checks.advance_checks("p", *trace(jump_years=1.0), min_window_s=5.0)
        self.assertEqual([c.status for c in got], [FAIL])


class RestTest(unittest.TestCase):
    def test_each_case_is_recorded_once(self):
        rows = [{"case": c, "measured": "1.5", "bodies": "40"} for c in checks.REST_CASES]
        self.assertEqual([c.status for c in checks.rest_checks(rows)], [INFO] * 4)
        self.assertEqual(checks.rest_checks(rows[:3])[-1].status, FAIL)
        self.assertEqual(checks.rest_checks(rows + rows[:1])[0].status, FAIL)


class CoherenceTest(unittest.TestCase):
    def test_every_step_has_a_function_and_an_estimate_order(self):
        self.assertEqual(set(run_final.STEP_ORDER), set(steps.STEP_FUNCS))

    def test_the_cases_and_the_tag_are_those_of_the_bench(self):
        text = (ROOT / "crates/world/tests" / f"{steps.REST_BENCH}.rs").read_text(encoding="utf-8")
        cases = re.search(r"const CASES: \[&str; 4\] = \[([^\]]*)\];", text).group(1)
        self.assertEqual(tuple(re.findall(r'"([^"]+)"', cases)), checks.REST_CASES)
        self.assertIn(f"fn {steps.REST_TEST}()", text)
        self.assertIn(steps.REST_TAG, text)

    def test_the_gestures_are_calibrated(self):
        for point in (steps.SPEED_1Y_CLICK, steps.ADVANCE_CLICK, steps.SPAN_10000_CLICK, steps.SUBMIT_CLICK):
            x, y = point
            self.assertTrue(0 < x < 1920 and 0 < y < 1080, point)

    def test_a_missing_step_is_never_a_pass(self):
        check = Check(checks.ADVANCE_CA, "x", PASS)
        got = {v.ca: v.verdict for v in summary.verdicts([check], ["probe"])}
        self.assertNotEqual(got[checks.ADVANCE_CA], PASS)


if __name__ == "__main__":
    unittest.main()
