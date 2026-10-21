import json
import unittest

from harness import analysis, contracts, states
from harness.errors import ContractViolation
from harness.results import ALERT, FAIL, INFO, PASS

from .helpers import FIX, out_dir, rm, set_col


def statuses(checks):
    return [c.status for c in checks]


class ContractsTest(unittest.TestCase):
    def load(self, **kw):
        d = out_dir(**kw)
        self.addCleanup(rm, d)
        return contracts.load_outputs(d)

    def test_fixture_loads(self):
        run, fr = self.load()
        self.assertEqual(len(fr["frame"]), 300)
        self.assertIn("gpu_planets_ms", fr)
        self.assertEqual(run["scenario"], "path")

    def test_missing_cpu_active_column(self):
        drop = lambda ls: [",".join(c for i, c in enumerate(ln.split(",")) if i != 3) for ln in ls]
        with self.assertRaisesRegex(ContractViolation, "cpu_active_ms"):
            self.load(frames_edit=drop)

    def test_time_not_increasing(self):
        with self.assertRaisesRegex(ContractViolation, "croissant"):
            self.load(frames_edit=lambda ls: set_col(ls, "t_wall_s", lambda i, v: "0.5" if i == 10 else v))

    def test_negative_duration_rejected(self):
        with self.assertRaisesRegex(ContractViolation, "négatif"):
            self.load(frames_edit=lambda ls: set_col(ls, "cpu_active_ms", lambda i, v: "-1" if i == 3 else v))

    def test_fallback_needs_reason(self):
        with self.assertRaisesRegex(ContractViolation, "presentFallbackReason"):
            self.load(run_edit=lambda r: r.update(presentModeObtained="fifo"))

    def test_fallback_with_reason_ok(self):
        run, _ = self.load(run_edit=lambda r: r.update(presentModeObtained="fifo", presentFallbackReason="immediate indisponible"))
        self.assertEqual(run["presentModeObtained"], "fifo")

    def test_extra_fields_rejected(self):   # m12
        with self.assertRaisesRegex(ContractViolation, "en trop"):
            self.load(frames_edit=lambda ls: ls[:5] + [ls[5] + ",99"] + ls[6:])

    def test_non_integer_frame_number_rejected(self):   # m12
        with self.assertRaisesRegex(ContractViolation, "non entier"):
            self.load(frames_edit=lambda ls: set_col(ls, "frame", lambda i, v: "2.5" if i == 2 else v))

    def test_wrong_schema(self):
        with self.assertRaisesRegex(ContractViolation, "schema"):
            self.load(run_edit=lambda r: r.update(schema="pandora-run/1"))


class AnalysisTest(unittest.TestCase):
    def setUp(self):
        self.d = out_dir()
        self.addCleanup(rm, self.d)
        self.run, self.frames = contracts.load_outputs(self.d)
        self.win = analysis.select_window(self.frames, self.run["warmupS"])

    def test_window_drops_warmup(self):
        self.assertEqual(len(self.win["frame"]), 250)

    def test_stats(self):
        st = analysis.frame_stats(self.win)
        self.assertAlmostEqual(st["fpsMedian"], 100.0, places=6)
        self.assertAlmostEqual(st["frameMsP99"], 10.0, places=6)
        self.assertAlmostEqual(st["cpuActiveMsMedian"], 0.60, delta=0.04)
        self.assertEqual(st["clampCount"], 0)

    def test_decades_cover_7_to_26(self):
        dec = analysis.gpu_by_decade(self.win)
        self.assertTrue(all(d in dec for d in range(7, 27)))

    def test_ca10_pass_then_fail_on_one_decade(self):
        self.assertEqual(set(statuses(analysis.check_decades(analysis.gpu_by_decade(self.win)))) - {INFO}, {PASS})
        # planètes à 0,2 ms dans la décade 10^12 seulement
        d = out_dir(frames_edit=lambda ls: set_col(ls, "gpu_planets_ms",
                                                   lambda i, v: "0.2" if 1e12 <= float(ls[i + 1].split(",")[-1]) < 1e13 else v))
        self.addCleanup(rm, d)
        run, fr = contracts.load_outputs(d)
        res = analysis.check_decades(analysis.gpu_by_decade(analysis.select_window(fr, run["warmupS"])))
        self.assertEqual([c.name for c in res if c.status == FAIL], ["passe planets, décade 10^12 m"])

    def test_ca10_decade_not_visited_is_fail(self):
        d = out_dir(frames_edit=lambda ls: ls[:-30])   # le parcours s'arrête avant 1e26
        self.addCleanup(rm, d)
        run, fr = contracts.load_outputs(d)
        res = analysis.check_decades(analysis.gpu_by_decade(analysis.select_window(fr, run["warmupS"])))
        self.assertIn("passe planets, décade 10^26 m", [c.name for c in res if c.status == FAIL])

    def test_decade_with_single_frame_is_not_proof(self):   # m7
        dec = analysis.gpu_by_decade(self.win)
        dec[12] = dict(dec[12], frames=1)
        res = [c for c in analysis.check_decades(dec) if c.status == FAIL]
        self.assertEqual([c.name for c in res], ["passe planets, décade 10^12 m"])
        self.assertIn("frame", res[0].measured)

    def test_missing_column_message(self):   # m7
        dec = analysis.gpu_by_decade(self.win)
        dec[12] = {"frames": 10}
        res = [c for c in analysis.check_decades(dec) if c.status == FAIL]
        self.assertIn("gpu_planets_ms absente", res[0].measured)

    def test_ca85_starts_at_1e8(self):
        res = analysis.check_decades(analysis.gpu_by_decade(self.win), "CA-85", min_decade=8)
        self.assertNotIn("passe planets, décade 10^7 m", [c.name for c in res])

    def test_cpu_active_thresholds(self):
        st = analysis.frame_stats(self.win)
        self.assertEqual(set(statuses(analysis.check_cpu_active(st))), {PASS})
        self.assertEqual(analysis.check_cpu_active(st, median_max=0.5)[0].status, FAIL)
        self.assertEqual(analysis.check_cpu_active(st, p99_max=0.5)[1].status, FAIL)

    def test_regression_against_base_b(self):
        st = analysis.frame_stats(self.win)
        self.assertEqual(analysis.check_cpu_active(st, base_b_ms=0.45)[-1].status, ALERT)   # 0,6 > 1,2 x 0,45
        self.assertEqual(analysis.check_cpu_active(st, base_b_ms=0.55)[-1].status, INFO)

    def test_cpu_split_violation(self):
        self.assertEqual(analysis.check_cpu_split(self.win).status, PASS)
        w = dict(self.win, cpu_wait_ms=[9.0] * len(self.win["frame"]))
        self.assertEqual(analysis.check_cpu_split(w).status, FAIL)

    def test_fps_ca80(self):
        st = analysis.frame_stats(self.win)
        long_run = dict(self.run, durationS=60.0)
        self.assertEqual(statuses(analysis.check_fps(dict(st, windowS=60.0), run=long_run)), [PASS] * 5 + [INFO])
        slow = dict(st, windowS=60.0, fpsMedian=59.0, frameMsP99=26.0, clampCount=1)
        self.assertEqual(statuses(analysis.check_fps(slow, run=long_run)), [PASS, PASS, FAIL, FAIL, FAIL, INFO])

    def test_ca80_needs_60_s(self):   # M6
        st = analysis.frame_stats(self.win)                       # fenêtre de 2,5 s
        self.assertEqual(statuses(analysis.check_fps(st, run=self.run))[:2], [FAIL, FAIL])
        self.assertEqual(statuses(analysis.check_fps(dict(st, windowS=61.0), run=dict(self.run, durationS=30.0)))[:2], [PASS, FAIL])
        self.assertEqual(statuses(analysis.check_fps(dict(st, windowS=61.0)))[:2], [PASS, FAIL])       # run.json absent

    def test_presentation_ca14(self):
        st = analysis.frame_stats(self.win)
        self.assertEqual(analysis.check_presentation(self.run, st, refresh_hz=60.0)[-1].status, PASS)    # 100 > 66
        self.assertEqual(analysis.check_presentation(self.run, st, refresh_hz=144.0)[-1].status, FAIL)   # 100 < 158,4

    def test_presentation_immediate_needs_refresh_rate(self):   # M7
        st = analysis.frame_stats(self.win)
        for hz in (None, 0, -1):
            last = analysis.check_presentation(self.run, st, refresh_hz=hz)[-1]
            self.assertEqual(last.status, FAIL)
            self.assertIn("non prouvé", last.detail)
        fifo = dict(self.run, presentModeObtained="fifo", presentFallbackReason="x")
        self.assertEqual(len(analysis.check_presentation(fifo, st, refresh_hz=None)), 1)

    def test_dirty_and_profiling_flagged(self):
        r = dict(self.run, gitCommit="abc123-dirty", profiling=True)
        self.assertEqual(statuses(analysis.check_run_clean(r)), [FAIL, FAIL])
        self.assertEqual(statuses(analysis.check_run_clean(self.run)), [PASS, PASS])

    def dbg(self, **v):
        return dict(self.run, build="debug", validation=dict(self.run["validation"], **v))

    def test_validation_inactive_layer_is_fail(self):
        self.assertEqual(statuses(analysis.check_validation(self.dbg(requested=True, layerActive=False))), [FAIL])
        self.assertEqual(statuses(analysis.check_validation(self.dbg(requested=True, layerActive=True, errors=2, firstMessages=["x"]))), [FAIL])
        self.assertEqual(statuses(analysis.check_validation(self.dbg(requested=True, layerActive=True))), [PASS])

    def test_validation_not_requested_is_skip_or_fail(self):   # M5
        self.assertEqual(statuses(analysis.check_validation(self.dbg())), ["SKIP"])
        self.assertEqual(statuses(analysis.check_validation(self.dbg(), explicit=True)), [FAIL])

    def test_validation_requires_debug_build(self):   # M5
        r = dict(self.run, validation=dict(self.run["validation"], requested=True, layerActive=True))
        self.assertEqual(statuses(analysis.check_validation(r)), [FAIL])          # build release

    def test_run_kind(self):   # m6
        self.assertEqual(statuses(analysis.check_run_kind(self.run, "CA-10", "release", ("path",))), [PASS, PASS])
        self.assertEqual(statuses(analysis.check_run_kind(self.run, "CA-14", "release", ("drawcalls",))), [PASS, FAIL])
        self.assertEqual(statuses(analysis.check_run_kind(self.run, "CA-67", "debug", None)), [FAIL])
        self.assertEqual(statuses(analysis.check_run_kind(dict(self.run, scenario=None), "CA-80", "release", None)), [PASS])


class StatesTest(unittest.TestCase):
    A = json.loads((FIX / "state_a.json").read_text(encoding="utf-8"))
    B = json.loads((FIX / "state_b.json").read_text(encoding="utf-8"))
    GM = [("sun", 1.32712440041279419e20), ("earth", 3.986004418e14)]

    def test_position_error(self):
        errs = states.position_errors_m(self.A, self.B)
        self.assertEqual(errs["sun"], 0.0)
        self.assertAlmostEqual(errs["earth"], 0.5, places=3)

    def test_limit(self):
        self.assertEqual(states.check_positions(self.A, self.B, 1.0, "CA-X", "TOL-X").status, PASS)
        self.assertEqual(states.check_positions(self.A, self.B, 0.1, "CA-X", "TOL-X").status, FAIL)

    def test_different_instants_or_bodies_fail(self):
        self.assertEqual(states.check_positions(self.A, dict(self.B, tTdbS=1.0), 1e9, "CA-X", "TOL-X").status, FAIL)
        self.assertEqual(states.check_positions(self.A, dict(self.B, bodies=self.B["bodies"][:1]), 1e9, "CA-X", "TOL-X").status, FAIL)

    def test_hash_consistency(self):
        self.assertEqual(states.check_hashes([self.A, self.B], self.GM).status, PASS)
        bad = dict(self.B, stateSha256="0" * 64)
        self.assertEqual(states.check_hashes([self.A, bad], self.GM).status, FAIL)

    def test_invalid_states_rejected(self):   # m2
        e = self.B["bodies"][1]
        cases = {
            "aucun corps": dict(self.B, bodies=[]),
            "id en double": dict(self.B, bodies=[e, e]),
            "2 composantes": dict(self.B, bodies=[dict(e, positionM=[1.0, 2.0])]),
            "NaN": dict(self.B, bodies=[dict(e, velocityMPerS=[0.0, float("nan"), 0.0])]),
            "inf": dict(self.B, bodies=[dict(e, positionM=[float("inf"), 0.0, 0.0])]),
        }
        for name, bad in cases.items():
            with self.subTest(name):
                self.assertEqual(states.check_positions(self.A, bad, 1e9, "CA-X", "TOL-X").status, FAIL)
                self.assertEqual(states.check_positions(bad, self.A, 1e9, "CA-X", "TOL-X").status, FAIL)

    def test_empty_hash_series_fail(self):   # m3
        self.assertFalse(states.compare_hash_series([], [])[0])
        self.assertEqual(states.check_hashes([], self.GM).status, FAIL)

    def test_known_answer_from_prototype_rust_test(self):   # m4 : t = 0.5, x..vz = 1..6, GM = 7
        body = {"id": "b", "positionM": [1.0, 2.0, 3.0], "velocityMPerS": [4.0, 5.0, 6.0]}
        self.assertEqual(states.state_hash(0.5, [body], [("b", 7.0)]),
                         "bf96c202f1505605e42968b2edb75f5813067e467e0ef693297ed82b135afd36")

    def test_hash_series(self):
        self.assertTrue(states.compare_hash_series([self.A, self.B], [self.A, self.B])[0])
        ok, why = states.compare_hash_series([self.A, self.B], [self.A, self.A])
        self.assertFalse(ok)
        self.assertIn("état 1", why)


if __name__ == "__main__":
    unittest.main()
