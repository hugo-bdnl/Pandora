"""P-runs et comparaisons d'états sur des sorties factices conformes et non conformes."""
import copy
import unittest

from harness import compare, physics_checks
from harness.errors import ContractViolation
from harness.results import ALERT, FAIL, INFO, PASS, SKIP
from harness.simcli import SimCli
from harness.statehash import load_json

from .helpers import FAKE_SIM, REF, SCENES, fake_env, set_env

R1, BENCH = SCENES / "r1-massive.json", SCENES / "bench-massive.json"


def by_name(checks, ca, fragment):
    out = [c for c in checks if c.ca == ca and fragment in c.name]
    assert out, (ca, fragment, [c.name for c in checks])
    return out


class SimRunBase(unittest.TestCase):
    mode = "ok"

    def setUp(self):
        self._old = fake_env(self.mode)
        self.cli = SimCli(tuple(FAKE_SIM), "rs", timeout_s=120)
        self.scene = load_json(R1)
        self.ts = load_json(REF / "r1-100y.json")

    def tearDown(self):
        set_env(**self._old)


NEXTEST = """    Starting 3 tests across 2 binaries
        PASS [   0.012s] sim runner::tests::runner_matches_run
        PASS [   0.020s] sim other::tests::foo
"""


class RunnerTests(unittest.TestCase):
    def test_runner_results_from_test_output(self):
        self.assertEqual(physics_checks.check_runner_tests(NEXTEST).status, PASS)
        bad = NEXTEST + "        FAIL [   0.5s] sim runner::tests::runner_clock_driven\n"
        c = physics_checks.check_runner_tests(bad)
        self.assertEqual(c.status, FAIL)
        self.assertIn("runner_clock_driven", c.detail)
        ctest = "1/3 Test #1: sim_runner_clock ...........   Passed    0.1 sec\n"
        self.assertEqual(physics_checks.check_runner_tests(ctest).status, PASS)
        none = physics_checks.check_runner_tests("PASS [ 0.1s] sim foo\n")
        self.assertEqual(none.status, SKIP)
        self.assertIn("manuellement", none.detail)


class ConformantTests(SimRunBase):
    def test_ca11_ca12_and_horizons_pass(self):
        checks = physics_checks.check_ca11_ca12(self.cli, R1, self.scene, self.ts)
        self.assertTrue(all(c.status in (PASS, INFO) for c in checks), [(c.name, c.status, c.measured) for c in checks])
        self.assertEqual(by_name(checks, "CA-11", "+1 an")[0].tol, "TOL-20")
        self.assertTrue(by_name(checks, "CA-10", "Horizons"))
        self.assertEqual({c.tol for c in checks if c.ca == "CA-10"}, {f"TOL-0{i}" for i in range(1, 7)})

    def test_cli_error_codes(self):
        self.assertTrue(all(c.status == PASS for c in physics_checks.check_cli_errors(self.cli, R1)))

    def test_ca15_all_but_runner_pass(self):
        checks = physics_checks.check_ca15(self.cli, R1, BENCH, r1_years=3, bench_years=2, slice_years=4)
        self.assertEqual([c.status for c in checks], [PASS, PASS, PASS, PASS])

    def test_ca16_matches_oracle(self):
        checks = physics_checks.check_ca16(self.cli, regions=2, per_region=50)
        self.assertTrue(all(c.status == PASS for c in checks), [(c.name, c.measured) for c in checks])

    def test_ca13_ratio_against_ts_file(self):
        ts = REF / "throughput-2026-10-15.json"
        set_env(PANDORA_FAKE_SPEED="100")  # r1 TS 32.8 an/s -> 3.05x ; bench TS 0.287 -> 348x
        checks = physics_checks.check_ca13(self.cli, R1, BENCH, ts, reps=3, years=2)
        self.assertTrue(all(c.status == PASS for c in checks))
        self.assertAlmostEqual(checks[0].data["ratio"], 100 / 32.83266870291782, places=6)

    def test_ca14_deterministic_and_speedup(self):
        checks = physics_checks.check_ca14(self.cli, BENCH, reps=2, years=2)
        self.assertEqual([c.status for c in checks], [PASS, PASS])  # 6 x 0.85 = 5.1 >= 3

    def test_debug_vs_release_is_info(self):
        self.assertEqual(physics_checks.check_debug_vs_release(self.cli, self.cli, R1, years=2).status, INFO)

    def test_missing_sample_year_is_contract_violation(self):
        run = self.cli.run(R1, 3.0)  # un seul échantillon final (an 3), pas d'an 1
        with self.assertRaises(ContractViolation):
            compare.sample_at_year(run["samples"], self.scene["epochTdbS"], 1.0)
        checks = compare.check_vs_ts(run, self.ts, self.scene["epochTdbS"])
        self.assertIn(FAIL, [c.status for c in checks])


class TsDriftTests(SimRunBase):
    mode = "ts-drift"

    def test_5km_at_100y_fails_ca11_and_hash_inconsistency_is_not_hidden(self):
        checks = physics_checks.check_ca11_ca12(self.cli, R1, self.scene, self.ts)
        c100 = by_name(checks, "CA-11", "+100 ans")[0]
        self.assertEqual(c100.status, FAIL)
        self.assertIn("5000", c100.measured)
        self.assertEqual(by_name(checks, "CA-11", "+1 an")[0].status, PASS)


class AlertTests(SimRunBase):
    def test_between_1m_and_1km_at_100y_raises_alert(self):
        run = self.cli.run(R1, 100.0, sample_years=1.0)
        run = copy.deepcopy(run)
        run["samples"][-1]["bodies"][1]["positionM"][0] += 10.0
        checks = compare.check_vs_ts(run, self.ts, self.scene["epochTdbS"])
        self.assertEqual(by_name(checks, "CA-11", "+100 ans")[0].status, PASS)
        self.assertIn(ALERT, [c.status for c in checks])

    def test_cost_outside_5_percent(self):
        run = self.cli.run(R1, 10.0)
        run = dict(run, meanIterations=run["meanIterations"] * 1.10)
        c = compare.check_cost_vs_ts(run, self.ts, 10.0)
        self.assertEqual([x.status for x in c], [INFO, ALERT])

    def test_tampered_hash_detected(self):
        run = copy.deepcopy(self.cli.run(R1, 2.0, sample_years=1.0))
        self.assertEqual(compare.check_hashes(run, self.scene).status, PASS)
        run["samples"][0]["bodies"][3]["positionM"][1] += 1.0
        self.assertEqual(compare.check_hashes(run, self.scene).status, FAIL)

    def test_horizons_error_over_tolerance_fails(self):
        run = self.cli.run(R1, 1.0, sample_years=1.0)
        s = copy.deepcopy(run["samples"][0])
        for b in s["bodies"]:
            if b["id"] == "earth":
                b["positionM"][0] += 2000.0  # 2 km > TOL-01 (+1 an) = 1 km
        fixture = load_json(SCENES.parent / "fixtures" / "horizons" / "t0-plus-365.25d.json")
        checks = compare.check_vs_horizons(s, fixture, "1y")
        bad = [c for c in checks if c.status == FAIL]
        self.assertEqual([c.tol for c in bad], ["TOL-01"])


class NondeterministicTests(SimRunBase):
    mode = "nondet"

    def test_ca15_fails_on_nondeterminism(self):
        checks = physics_checks.check_ca15(self.cli, R1, BENCH, r1_years=2, bench_years=2, slice_years=2)
        self.assertEqual([c.status for c in checks[:4]], [FAIL, FAIL, FAIL, FAIL])


class ThreadDependentTests(SimRunBase):
    mode = "threads-diff"

    def test_ca14_fails_when_hash_depends_on_threads(self):
        checks = physics_checks.check_ca14(self.cli, BENCH, reps=1, years=2)
        self.assertEqual(checks[0].status, FAIL)
        self.assertIn("4 hachage", checks[0].measured)


class ProcgenOrderTests(SimRunBase):
    mode = "procgen-order"

    def test_order_dependent_hash_fails(self):
        checks = physics_checks.check_ca16(self.cli, regions=2, per_region=10)
        self.assertEqual(checks[0].status, FAIL)


class SlowTests(SimRunBase):
    mode = "slow"

    def test_ca13_fails_below_1_5x_ts(self):
        checks = physics_checks.check_ca13(self.cli, R1, BENCH, REF / "throughput-2026-10-15.json", reps=1, years=2)
        self.assertEqual(checks[0].status, FAIL)  # 1 an/s < 1.5 x 32.8


class BadOutputTests(SimRunBase):
    mode = "bad-schema"

    def test_nonconformant_schema_is_contract_violation(self):
        with self.assertRaisesRegex(ContractViolation, "schema"):
            self.cli.run(R1, 1.0)


class WrongCodesTests(SimRunBase):
    mode = "wrong-codes"

    def test_wrong_exit_codes_flagged(self):
        checks = physics_checks.check_cli_errors(self.cli, R1)
        self.assertIn(FAIL, [c.status for c in checks])
        self.assertEqual(sum(c.status == FAIL for c in checks), 7)  # 7 cas attendant le code 2 reçoivent 1


if __name__ == "__main__":
    unittest.main()
