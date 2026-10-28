"""ADR-0019 point 4 : les mesures officielles (ENF-01 = CA-80, ENF-03 = CA-81) consignent le jeu de masses-tests et
refusent `Sample` ; `testMassSet` absent de run.json = non prouvé = FAIL."""
import contextlib
import io
import json
import unittest
from pathlib import Path

from harness import analysis, cli
from harness.results import FAIL, PASS

from .helpers import FAKE_APP, FIX, out_dir, rm


def run_json(**extra) -> dict:
    return {**json.loads((FIX / "run_ok.json").read_text(encoding="utf-8")), **extra}


class CheckTest(unittest.TestCase):
    def test_full_passes(self):
        c = analysis.check_test_mass_set(run_json(testMassSet="Full"), "CA-80", "ENF-01")
        self.assertEqual((c.status, c.measured, c.tol), (PASS, "Full", "ENF-01"))

    def test_sample_is_refused(self):
        c = analysis.check_test_mass_set(run_json(testMassSet="Sample"), "CA-80", "ENF-01")
        self.assertEqual((c.status, c.measured), (FAIL, "Sample"))
        self.assertIn("ADR-0019", c.detail)

    def test_absent_field_is_not_proven(self):
        self.assertNotIn("testMassSet", run_json())   # la fixture reflète le run.json actuel de l'app
        c = analysis.check_test_mass_set(run_json(), "CA-80", "ENF-01")
        self.assertEqual(c.status, FAIL)
        self.assertIn("non prouvé", c.detail)

    def test_no_run_json_is_not_proven(self):
        self.assertEqual(analysis.check_test_mass_set(None, "CA-81", "ENF-03").status, FAIL)

    def test_unknown_or_malformed_values_fail(self):
        for bad in ("full", "FULL", "", None, 1, True, ["Full"], "Partial"):
            c = analysis.check_test_mass_set(run_json(testMassSet=bad), "CA-80")
            self.assertEqual(c.status, FAIL, repr(bad))


class CliTest(unittest.TestCase):
    def _analyze(self, **extra) -> tuple[int, str]:
        d = out_dir(run_edit=lambda r: r.update(extra))
        self.addCleanup(rm, d)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rc = cli.main(["analyze", str(d), "--criteria", "ca80"])
        return rc, chr(10).join(ln for ln in buf.getvalue().splitlines() if "jeu de masses-tests" in ln)

    def test_analyze_ca80_reports_the_set_row_for_each_case(self):
        # le code de sortie reste 1 (fixture de 2,5 s < 60 s) : on lit donc la ligne du jeu, pas le code
        rc, row = self._analyze(testMassSet="Full")
        self.assertIn("| PASS |", row)
        rc, row = self._analyze(testMassSet="Sample")
        self.assertIn("| FAIL |", row)
        rc, row = self._analyze()
        self.assertIn("| FAIL |", row)
        self.assertIn("absent", row)

    def test_ca80_with_full_but_sample_row_alone_decides_the_exit_code(self):
        def long_enough(r):
            r["durationS"] = 60.0
        for value, expected_row in (("Sample", "FAIL"), (None, "FAIL"), ("Full", "PASS")):
            d = out_dir(run_edit=lambda r, v=value: (long_enough(r), r.update({} if v is None else {"testMassSet": v})))
            self.addCleanup(rm, d)
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                cli.main(["analyze", str(d), "--criteria", "ca80"])
            row = [ln for ln in buf.getvalue().splitlines() if "jeu de masses-tests" in ln]
            self.assertEqual(len(row), 1)
            self.assertIn(f"| {expected_row} |", row[0])

    def test_non_official_criteria_do_not_require_the_field(self):
        d = out_dir()
        self.addCleanup(rm, d)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca10,ca11,ca84,ca85"]), 0)

    def test_startup_requires_run_json_with_full(self):
        args = ["startup", "--exe", *FAKE_APP, "--reps", "1", "--timeout-s", "20"]
        for value, code in (("Full", 0), ("Sample", 1), (None, 1)):
            d = out_dir()
            self.addCleanup(rm, d)
            rj = run_json(**({} if value is None else {"testMassSet": value}))
            (d / "run.json").write_text(json.dumps(rj), encoding="utf-8")
            with contextlib.redirect_stdout(io.StringIO()) as out:
                rc = cli.main([*args, "--run-json", str(d / "run.json")])
            self.assertEqual(rc, code, value)
            self.assertIn("jeu de masses-tests", out.getvalue())

    def test_startup_with_unreadable_run_json_is_a_harness_error(self):
        with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            rc = cli.main(["startup", "--exe", *FAKE_APP, "--reps", "1", "--run-json", str(Path("nope") / "run.json")])
        self.assertEqual(rc, 2)


if __name__ == "__main__":
    unittest.main()
