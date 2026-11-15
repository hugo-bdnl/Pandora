import contextlib
import io
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from harness import apprun, buildmeasure, campaign, cli, contracts, memcounters
from harness.errors import HarnessError
from harness.results import FAIL, PASS, Check

from .helpers import FAKE_APP, FIX, out_dir, rm


class AppRunTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(os.environ.pop, "PANDORA_FAKE_MODE", None)
        self.addCleanup(os.environ.pop, "PANDORA_FAKE_STARTUP", None)

    def test_ok_run_markers(self):
        r = apprun.launch(FAKE_APP, [], timeout_s=20)
        self.assertEqual([c.status for c in apprun.check_markers(r)], [PASS, PASS])
        self.assertGreaterEqual(r.startup_s, 0.05)

    def test_startup_measured_and_killed_after_first_frame(self):
        os.environ["PANDORA_FAKE_STARTUP"] = "0.3"
        r = apprun.launch(FAKE_APP, [], timeout_s=20, stop_after_first_frame=True)
        self.assertTrue(0.3 <= r.startup_s < 5.0, r.startup_s)

    def test_crash_detected(self):
        os.environ["PANDORA_FAKE_MODE"] = "crash"
        r = apprun.launch(FAKE_APP, [], timeout_s=20)
        self.assertTrue(r.crashed)
        self.assertEqual([c.status for c in apprun.check_markers(r)], [FAIL, FAIL])

    def test_missing_marker_fails(self):
        os.environ["PANDORA_FAKE_MODE"] = "nomarker"
        r = apprun.launch(FAKE_APP, [], timeout_s=20)
        self.assertEqual(apprun.check_markers(r)[0].status, FAIL)

    def test_hang_is_killed_and_reported(self):
        os.environ["PANDORA_FAKE_MODE"] = "hang"
        r = apprun.launch(FAKE_APP, [], timeout_s=1.5)
        self.assertTrue(r.timed_out and r.crashed)

    def test_series_keeps_logs_per_run(self):
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, d)
        checks = apprun.run_series(FAKE_APP, [], 3, d, timeout_s=20, expected_scenario="path", min_runs=3)
        self.assertEqual(len(checks), 3 * 5 + 2)
        self.assertTrue(all(c.status == PASS for c in checks), [c for c in checks if c.status != PASS])
        for i in (1, 2, 3):
            for f in ("stdout.txt", "stderr.txt", "run.json", "frames.csv"):
                self.assertTrue((d / f"run-{i:03d}" / f).exists(), f)

    def series(self, n=2, **kw):
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, d)
        return apprun.run_series(FAKE_APP, [], n, d, timeout_s=20, **kw)

    def summary(self, checks):
        return {c.name: c.status for c in checks if not c.name.startswith("[")}

    def test_series_needs_50_runs(self):   # M4
        self.assertEqual(self.summary(self.series(2, expected_scenario="path"))["nombre d'exécutions consécutives"], FAIL)
        self.assertEqual(self.summary(self.series(2, expected_scenario="path", min_runs=2))["nombre d'exécutions consécutives"], PASS)

    def test_series_counts_stops(self):   # M4
        os.environ["PANDORA_FAKE_MODE"] = "crash"
        sm = self.summary(self.series(2, expected_scenario="path", min_runs=2))
        self.assertEqual(sm["arrêts / exécutions"], FAIL)
        self.assertEqual(sm["nombre d'exécutions consécutives"], PASS)

    def test_series_requires_valid_run_json(self):   # M4 : le crash n'écrit pas run.json
        os.environ["PANDORA_FAKE_MODE"] = "crash"
        checks = self.series(1, expected_scenario="path", min_runs=1)
        self.assertEqual([c.status for c in checks if c.name.endswith("run.json valide")], [FAIL])

    def test_series_checks_scenario_and_build(self):   # M4 : la fixture est path / release
        checks = self.series(1, min_runs=1)    # scénario attendu par défaut : drawcalls
        self.assertEqual([c.status for c in checks if c.name.endswith("scénario")], [FAIL])
        checks = self.series(1, expected_scenario="path", expected_build="debug", min_runs=1)
        self.assertEqual([c.status for c in checks if c.name.endswith("build")], [FAIL])
        self.assertEqual(self.summary(checks)["arrêts / exécutions"], FAIL)

    def test_startup_and_memory_thresholds(self):
        self.assertEqual(apprun.check_startup([4.0, 4.5, 5.2, 4.8, 4.9]).status, PASS)      # médiane 4,8
        self.assertEqual(apprun.check_startup([5.1, 5.2, 4.0, 5.3, 5.4]).status, FAIL)
        gib = 2 ** 30
        ok = [{"vram": 1 * gib, "ram": 2 * gib}, {"vram": 3 * gib, "ram": 1 * gib}] * 30    # 60 échantillons
        self.assertEqual([c.status for c in apprun.check_memory(ok)], [PASS, PASS, PASS])
        over = [{"vram": 1 * gib, "ram": 4.5 * gib}] * 60
        self.assertEqual([c.status for c in apprun.check_memory(over)], [PASS, FAIL, PASS])
        nan = [{"vram": float("nan"), "ram": 1 * gib}] * 60
        self.assertEqual([c.status for c in apprun.check_memory(nan)], [PASS, PASS, FAIL])
        self.assertEqual(apprun.check_memory([])[0].status, FAIL)

    def test_memory_needs_60_samples_or_60_s(self):   # M6
        s = [{"vram": 1.0, "ram": 1.0}] * 59
        self.assertEqual(apprun.check_memory(s)[0].status, FAIL)
        self.assertEqual(apprun.check_memory(s, wall_s=59.0)[0].status, FAIL)
        self.assertEqual(apprun.check_memory(s, wall_s=60.0)[0].status, PASS)
        self.assertEqual(apprun.check_memory(s + s[:1])[0].status, PASS)

    def test_memory_sampled_during_run(self):
        os.environ["PANDORA_FAKE_STARTUP"] = "0.5"
        r = apprun.launch(FAKE_APP, [], timeout_s=20, sample_memory=True, sample_period_s=0.1,
                          sampler=lambda pid, name: {"vram": 1.0, "ram": float(pid)})
        self.assertGreaterEqual(len(r.memory), 1)

    def test_parse_typeperf(self):
        txt = ('"(PDH-CSV 4.0)","\\\\PC\\GPU Process Memory(pid_1_luid_0)\\Dedicated Usage","\\\\PC\\Process(x)\\Private Bytes"\n'
               '"10/21/2026 18:00:00.000","1000","2000"\n"The command completed successfully."\n')
        self.assertEqual(memcounters.parse_typeperf_csv(txt), [{"vram": 1000.0, "ram": 2000.0}])

    def test_typeperf_empty_cell_is_nan(self):   # m1
        txt = ('"(PDH-CSV 4.0)","GPU Process Memory(pid_1)","Process(x) Private Bytes"\n'
               '"10/21/2026 18:00:00.000"," ","2000"\n')
        row = memcounters.parse_typeperf_csv(txt)[0]
        self.assertNotEqual(row["vram"], row["vram"])
        self.assertEqual(row["ram"], 2000.0)
        self.assertEqual(memcounters.peaks([row, {"vram": 5.0, "ram": 1.0}]).vram_bytes, 5.0)


class BuildMeasureTest(unittest.TestCase):
    ANCHOR_SRC = b"fn step() {\n    // qa-touch\n    work();\n}\n"

    def git(self, *a):
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=self.root, capture_output=True,
                              check=True, text=True).stdout.strip()

    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, self.root)
        (self.root / "src").mkdir()
        self.f = self.root / "src" / "ias15.rs"
        self.f.write_bytes(self.ANCHOR_SRC)
        self.git("init")
        self.git("add", ".")
        self.git("commit", "-m", "x")
        self.head = self.git("rev-parse", "HEAD")

    def fake_run(self, seconds=1.0, rc=0, embed=lambda head: head.encode()):
        calls = []

        def run(cmd, cwd, env=None):
            calls.append((self.f.read_bytes(), list(cmd)))
            target = Path(cmd[cmd.index("--target-dir") + 1])    # M2 : le chemin vient de la commande
            exe = buildmeasure.exe_path(target)
            exe.parent.mkdir(parents=True, exist_ok=True)
            exe.write_bytes(b"MZ" + embed(self.head))
            return buildmeasure.Timed(seconds, rc, "tail")
        return run, calls

    def test_touches_change_anchor_and_are_distinct(self):   # M3
        a, b = buildmeasure.touch_comment(self.ANCHOR_SRC, 0), buildmeasure.touch_instruction(self.ANCHOR_SRC, 0)
        self.assertIn(b"    // qa-touch 0 ", a)
        self.assertIn(b"    std::hint::black_box(", b)
        self.assertNotIn(b"qa-touch", b)
        self.assertNotEqual(buildmeasure.touch_instruction(self.ANCHOR_SRC, 0), buildmeasure.touch_instruction(self.ANCHOR_SRC, 1))

    def test_missing_anchor_fails_clearly_and_leaves_file(self):   # M3
        self.f.write_bytes(b"fn a() {}\n")
        run, calls = self.fake_run()
        with self.assertRaisesRegex(HarnessError, "ancre `// qa-touch` absente"):
            buildmeasure.measure_incremental(self.root, "src/ias15.rs", buildmeasure.touch_comment, 3, cmd=["x"], run=run)
        self.assertEqual(self.f.read_bytes(), b"fn a() {}\n")
        self.assertEqual(calls, [])

    def test_file_restored_on_success_and_on_failure(self):
        run, _ = self.fake_run()
        cmd = buildmeasure.build_cmd(self.root / "target")
        buildmeasure.measure_incremental(self.root, "src/ias15.rs", buildmeasure.touch_comment, 3, cmd=cmd, run=run)
        self.assertEqual(self.f.read_bytes(), self.ANCHOR_SRC)
        bad, _ = self.fake_run(rc=1)
        with self.assertRaises(HarnessError):
            buildmeasure.measure_incremental(self.root, "src/ias15.rs", buildmeasure.touch_instruction, 3, cmd=cmd, run=bad)
        self.assertEqual(self.f.read_bytes(), self.ANCHOR_SRC)

    def test_ca12_final_rebuild_and_explicit_target_dir(self):
        run, calls = self.fake_run(seconds=2.0)
        checks, _ = buildmeasure.run_ca12(self.root, "src/ias15.rs", reps=2, run=run)
        self.assertEqual(len(calls), 1 + 2 + 2 + 1)                      # amorce, 2 x 2 mesures, reconstruction finale
        self.assertEqual(calls[-1][0], self.ANCHOR_SRC)                  # D5 : reconstruit sur le fichier d'origine
        self.assertNotEqual(calls[3][0], self.ANCHOR_SRC)
        self.assertTrue(all("--target-dir" in c[1] and "pandora-app" in c[1] for c in calls))   # M2
        self.assertEqual([c.status for c in checks], [PASS] * 4)

    def test_ca12_over_target_fails(self):
        run, _ = self.fake_run(seconds=16.0)
        checks, _ = buildmeasure.run_ca12(self.root, "src/ias15.rs", reps=1, run=run)
        self.assertEqual([c.status for c in checks][:2], [FAIL, FAIL])

    def test_binary_must_embed_head(self):   # M1 : contrôle positif
        run, _ = self.fake_run(embed=lambda head: b"no commit here")
        checks, _ = buildmeasure.run_ca12(self.root, "src/ias15.rs", reps=1, run=run)
        self.assertEqual(checks[-1].status, FAIL)
        self.assertIn("ABSENT", checks[-1].measured)

    def test_binary_dirty_fails_even_with_head(self):   # M1
        run, _ = self.fake_run(embed=lambda head: head.encode() + b"-dirty")
        checks, _ = buildmeasure.run_ca12(self.root, "src/ias15.rs", reps=1, run=run)
        self.assertEqual(checks[-1].status, FAIL)
        self.assertIn("PRÉSENT", checks[-1].measured)

    def test_not_a_git_repo_is_fail(self):   # m5
        other = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, other)
        (other / "src").mkdir()
        (other / "src" / "ias15.rs").write_bytes(self.ANCHOR_SRC)
        run, _ = self.fake_run()
        checks, _ = buildmeasure.run_ca12(other, "src/ias15.rs", reps=1, run=run)
        self.assertEqual([c.status for c in checks][-2:], [FAIL, FAIL])

    def test_tree_is_clean(self):
        self.assertTrue(buildmeasure.tree_is_clean(self.root))
        self.f.write_bytes(b"changed")
        self.assertFalse(buildmeasure.tree_is_clean(self.root))


class CampaignAndCliTest(unittest.TestCase):
    def setUp(self):
        out = contextlib.redirect_stdout(io.StringIO())   # le CLI imprime ses tableaux
        out.__enter__()
        self.addCleanup(out.__exit__, None, None, None)

    def test_h2_loads_steps_layout(self):
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, d)
        campaign.write_step(d, "build", [Check("CA-12", "x", PASS)], {"incrementalS": 9.0})
        campaign.write_step(d, "startup", [Check("CA-81", "y", PASS)], {"startupMedianS": 2.0})
        c = campaign.load_campaign(d)
        self.assertEqual(c["perf"], {"incrementalS": 9.0, "startupMedianS": 2.0})
        self.assertEqual([x.ca for x in c["checks"]], ["CA-12", "CA-81"])
        self.assertEqual(c["steps"], ["build", "startup"])

    def test_h2_loads_root_layout_and_rejects_empty(self):
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, d)
        with self.assertRaises(HarnessError):
            campaign.load_campaign(d)
        (d / "campaign.json").write_text(json.dumps({"perf": {"a": 1}}), encoding="utf-8")
        self.assertEqual(campaign.load_campaign(d)["perf"], {"a": 1})

    def test_cli_analyze_exit_codes(self):
        d = out_dir()
        self.addCleanup(rm, d)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca10,ca11,ca84,ca85"]), 0)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca80"]), 1)        # fixture de 2,5 s : < 60 s (M6)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca67"]), 1)        # build release, validation non demandée (M5)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca14", "--refresh-hz", "60"]), 1)   # scénario path (m6)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca11", "--base-b-ms", "0.1", "--profiling"]), 1)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "nope"]), 2)

    def test_cli_ca14_on_drawcalls_run(self):   # m6, M7
        d = out_dir(run_edit=lambda r: r.update(scenario="drawcalls"))
        self.addCleanup(rm, d)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca14", "--refresh-hz", "60"]), 0)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca14"]), 1)         # fréquence absente : non prouvé

    def _ca14_fps_check(self, argv_extra, **run_fields):
        d = out_dir(run_edit=lambda r: r.update(scenario="drawcalls", **run_fields))
        self.addCleanup(rm, d)
        ns = cli._parser().parse_args(["analyze", str(d), "--criteria", "ca14", *argv_extra])
        return [c for c in cli._analyze(ns) if c.ca == "CA-14" and c.name == "fps médian en immediate"][0]

    def test_ca14_refresh_hz_option_only(self):
        c = self._ca14_fps_check(["--refresh-hz", "60"])
        self.assertEqual(c.status, PASS)
        self.assertIn("--refresh-hz", c.detail)
        self.assertIn("60", c.detail)

    def test_ca14_refresh_hz_from_run_json_only(self):
        c = self._ca14_fps_check([], displayRefreshHz=60.0)
        self.assertEqual(c.status, PASS)
        self.assertIn("run.json", c.detail)
        self.assertIn("60", c.detail)

    def test_ca14_option_takes_precedence_over_run_json(self):
        c = self._ca14_fps_check(["--refresh-hz", "60"], displayRefreshHz=1000.0)   # 1000 Hz ferait échouer
        self.assertEqual(c.status, PASS)
        self.assertIn("--refresh-hz", c.detail)
        self.assertNotIn("run.json", c.detail)

    def test_ca14_neither_source_or_null_is_not_evaluable(self):
        for fields in ({}, {"displayRefreshHz": None}):
            c = self._ca14_fps_check([], **fields)
            self.assertEqual(c.status, FAIL)
            self.assertIn("absente", c.measured)

    def test_ca84_applies_to_path_only(self):   # m6
        d = out_dir(run_edit=lambda r: r.update(scenario="drawcalls"))
        self.addCleanup(rm, d)
        self.assertEqual(cli.main(["analyze", str(d), "--criteria", "ca84"]), 1)

    def test_default_analyze_has_no_ca67_check(self):   # M5
        d = out_dir()
        self.addCleanup(rm, d)
        ns = cli._parser().parse_args(["analyze", str(d), "--criteria", "ca10"])
        self.assertNotIn("CA-67", {c.ca for c in cli._analyze(ns)})

    def test_step_name_and_no_overwrite(self):   # M10
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, d)
        a, b = str(FIX / "state_a.json"), str(FIX / "state_b.json")
        base = ["compare", a, b, "--limit-m", "1", "--ca", "CA-X", "--tol", "TOL-X"]
        self.assertEqual(cli.main(["--out-campaign", str(d), "--step-name", "p1", *base]), 0)
        self.assertEqual(cli.main(["--out-campaign", str(d), "--step-name", "p1", *base]), 2)      # refus d'écraser
        self.assertEqual(cli.main(["--out-campaign", str(d), *base]), 0)                          # défaut : nom de la commande
        self.assertEqual(cli.main(["--out-campaign", str(d), *base]), 2)
        self.assertTrue((d / "steps" / "p1" / "measure.json").exists())

    def test_analyze_default_step_name_from_criteria(self):   # M10
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        o = out_dir()
        self.addCleanup(rm, d)
        self.addCleanup(rm, o)
        cli.main(["--out-campaign", str(d), "analyze", str(o), "--criteria", "ca10,ca11"])
        self.assertTrue((d / "steps" / "analyze-ca10-ca11" / "measure.md").exists())

    def test_malformed_results_raise_harness_error(self):   # m11
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, d)
        (d / "steps" / "x").mkdir(parents=True)
        (d / "steps" / "x" / "measure.json").write_text("{not json", encoding="utf-8")
        with self.assertRaises(HarnessError):
            campaign.load_campaign(d)
        (d / "steps" / "x" / "measure.json").write_text(json.dumps({"checks": [{"bogus": 1}]}), encoding="utf-8")
        with self.assertRaises(HarnessError):
            campaign.load_campaign(d)

    def test_ignored_entries_warn(self):   # m11
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, d)
        campaign.write_step(d, "good", [Check("CA-12", "x", PASS)], {})
        (d / "steps" / "stray.txt").write_text("x", encoding="utf-8")
        (d / "steps" / "empty").mkdir()
        w = campaign.load_campaign(d)["warnings"]
        self.assertEqual(len(w), 2)
        self.assertTrue(any("stray.txt" in x for x in w) and any("empty" in x for x in w))

    def test_cli_compare_and_campaign_output(self):
        d = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, d)
        a, b = str(FIX / "state_a.json"), str(FIX / "state_b.json")
        self.assertEqual(cli.main(["--out-campaign", str(d), "compare", a, b, "--limit-m", "1", "--ca", "CA-X", "--tol", "TOL-X"]), 0)
        self.assertEqual(cli.main(["compare", a, b, "--limit-m", "0.1", "--ca", "CA-X", "--tol", "TOL-X"]), 1)
        self.assertTrue((d / "steps" / "compare" / "measure.md").exists())

    def test_cli_startup_with_fake_app(self):
        # ENF-03 / ADR-0019 : sans run.json portant testMassSet = Full, le jeu n'est pas prouvé (voir test_test_mass_set.py)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(cli.main(["startup", "--exe", *FAKE_APP, "--reps", "2", "--timeout-s", "20"]), 1)
            rj = FIX / "run_ok.json"
            d = Path(tempfile.mkdtemp(prefix="harness-test-"))
            self.addCleanup(rm, d)
            (d / "run.json").write_text(json.dumps({**json.loads(rj.read_text(encoding="utf-8")), "testMassSet": "Full"}), encoding="utf-8")
            self.assertEqual(cli.main(["startup", "--exe", *FAKE_APP, "--reps", "2", "--timeout-s", "20",
                                       "--run-json", str(d / "run.json")]), 0)


if __name__ == "__main__":
    unittest.main()
