import contextlib
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from harness import apprun
from harness.errors import HarnessError
from harness.results import ALERT, FAIL, PASS
from harness.tests.helpers import FAKE_APP
from q3 import config, envinfo, run_q3, steps

ROOT = Path(__file__).resolve().parents[3]


def cfg(official=True, **over):
    make = config.official_config if official else config.rehearsal_config
    tmp = Path(tempfile.mkdtemp(prefix="q3-test-"))
    portable = tmp / "portable"
    portable.mkdir()
    (portable / "pandora.exe").write_text("x")
    return make(ROOT, portable, tmp / "out", "machine de test", **over)


CLEAN = {"commit": "a" * 40, "branch": "b", "dirtyTracked": False, "dirtyFiles": [], "untrackedCount": 0}


class PreflightTest(unittest.TestCase):
    def test_a_quiet_clean_machine_is_accepted(self):
        refusals, _ = run_q3.preflight(cfg(), CLEAN, ["explorer.exe", "python.exe"], 2.0, "tracy-capture", [])
        self.assertEqual(refusals, [])

    def test_official_mode_refuses_each_deviation(self):
        c = cfg()
        dirty = {**CLEAN, "dirtyTracked": True, "dirtyFiles": [" M crates/app/src/shell.rs"]}
        self.assertTrue(any("arbre modifié" in r for r in run_q3.preflight(c, dirty, [], 1.0, "t", [])[0]))
        self.assertTrue(any("Discord" .lower() in r for r in run_q3.preflight(c, CLEAN, ["Discord.exe"], 1.0, "t", [])[0]))
        self.assertTrue(any("cargo" in r for r in run_q3.preflight(c, CLEAN, ["cargo.exe"], 1.0, "t", [])[0]))
        self.assertTrue(any("non au repos" in r for r in run_q3.preflight(c, CLEAN, [], 35.0, "t", [])[0]))
        self.assertTrue(any("illisible" in r for r in run_q3.preflight(c, CLEAN, [], None, "t", [])[0]))
        self.assertTrue(any("tracy-capture" in r for r in run_q3.preflight(c, CLEAN, [], 1.0, None, [])[0]))
        self.assertTrue(any("déjà présentes" in r for r in run_q3.preflight(c, CLEAN, [], 1.0, "t", ["ca80-scene"])[0]))

    def test_a_missing_portable_folder_is_always_a_refusal(self):
        for official in (True, False):
            c = cfg(official, skip=frozenset({"portable"}))
            c.portable_exe.unlink()
            self.assertTrue(any("dossier portable absent" in r for r in run_q3.preflight(c, CLEAN, [], 1.0, "t", [])[0]))

    def test_a_missing_portable_folder_is_fine_when_the_portable_step_builds_it(self):
        c = cfg()
        c.portable_exe.unlink()
        self.assertEqual(run_q3.preflight(c, CLEAN, [], 1.0, "t", [])[0], [])

    def test_portable_build_command_targets_the_parent_folder_and_the_version_of_the_folder_name(self):
        c = cfg()
        cmd = steps.portable_command(c)
        self.assertEqual(cmd[cmd.index("--out") + 1], str(c.portable.parent))
        self.assertEqual(cmd[cmd.index("--version") + 1], c.portable.name.removeprefix("Pandora-"))
        self.assertIn("--no-zip", cmd)
        self.assertEqual(run_q3.DEFAULT_PORTABLE.name, "Pandora-" + config.PORTABLE_VERSION)

    def test_a_dirty_or_stale_portable_is_a_fail_when_official_and_an_alert_otherwise(self):
        head = "h" * 40
        self.assertEqual(steps.commit_equivalence(ROOT, head + "-dirty", head, strict=True).status, FAIL)
        self.assertEqual(steps.commit_equivalence(ROOT, head + "-dirty", head, strict=False).status, ALERT)

    def test_rehearsal_tolerates_a_busy_machine_but_says_so(self):
        c = cfg(False)
        refusals, notes = run_q3.preflight(c, {**CLEAN, "dirtyTracked": True, "dirtyFiles": ["M x"]}, ["chrome.exe"], 50.0, None, [])
        self.assertEqual(refusals, [])
        self.assertTrue(any("chrome" in n for n in notes))

    def test_process_classification_is_case_and_extension_insensitive(self):
        blocking, warning = envinfo.classify_processes(["Discord.exe", "OneDrive.exe", "svchost.exe", "RUSTC.EXE"])
        self.assertEqual(blocking, ["discord", "rustc"])
        self.assertEqual(warning, ["onedrive"])


class EntryPointTest(unittest.TestCase):
    def test_refuses_to_run_without_pandora_machine(self):
        env = {k: v for k, v in os.environ.items() if k != "PANDORA_MACHINE"}
        err = io.StringIO()
        with mock.patch.dict(os.environ, env, clear=True), contextlib.redirect_stderr(err):
            code = run_q3.main(["--rehearsal"])
        self.assertEqual(code, 2)
        self.assertIn("PANDORA_MACHINE", err.getvalue())

    def test_blank_pandora_machine_is_refused_too(self):
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "   "}), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(run_q3.main(["--rehearsal"]), 2)

    def test_the_official_output_folder_is_official_and_never_the_rehearsal_one(self):
        ns = run_q3.parser().parse_args([])
        off = run_q3.build_config(ns, "m", "T")
        self.assertTrue(off.official and off.out.name == "official")
        rep = run_q3.build_config(run_q3.parser().parse_args(["--rehearsal"]), "m", "T")
        self.assertFalse(rep.official)
        self.assertNotEqual(rep.out.name, "official")
        self.assertIn("rehearsal", rep.out.parts)
        bypass = run_q3.build_config(run_q3.parser().parse_args(["--allow-dirty"]), "m", "T")
        self.assertFalse(bypass.official)
        self.assertNotEqual(bypass.out.name, "official")
        self.assertEqual(bypass.scene_passes, 3)           # durees officielles conservees

    def test_official_protocol_parameters(self):
        c = cfg()
        self.assertEqual((c.scene_passes, c.startup_reps, c.rest_s, c.idle_rest_s, c.warmup_s, c.min_window_s),
                         (3, 5, 30.0, 300.0, 10.0, 60.0))
        self.assertEqual(c.fuzz_seconds, 600)

    def test_estimate_lists_the_selected_steps_and_the_initial_rest(self):
        est = run_q3.estimate_s(cfg())
        self.assertIn("repos initial", est)
        self.assertEqual(set(est) - {"repos initial"}, set(config.STEP_ORDER))
        self.assertTrue(30 * 60 < sum(est.values()) < 3 * 3600)
        only = run_q3.estimate_s(cfg(only=frozenset({"ca81-startup"})))
        self.assertEqual(set(only), {"ca81-startup", "repos initial"})
        rehearsal = run_q3.estimate_s(cfg(False))
        self.assertLess(sum(v for k, v in rehearsal.items() if k not in config.COMPILE_STEPS), 0.3 * sum(v for k, v in est.items() if k not in config.COMPILE_STEPS))


class StepsTest(unittest.TestCase):
    def test_j12_summary_line_is_parsed(self):
        line = ("j12 : taille maximale 7939430 o (limite 32000000 ; seuil compression v2 16000000), "
                "chargement maximal (médiane) 0.098 s (limite 2 s)")
        self.assertEqual(steps.parse_j12("x\n" + line + "\n"), (7939430, 0.098))
        self.assertIsNone(steps.parse_j12("rien"))

    def test_fuzz_summary_is_parsed(self):
        md = ("- durée demandée : 600 s ; mesurée : 600.0 s\n- attente maximale du présentateur : 0.273 ms (limite 1000 ms)\n"
              "- violation (plantage) : aucune\n- durée maximale d'un chargement : 54.2 ms ; p99\n"
              "- durée maximale d'un chargement : 1428.4 ms ; p99\n")
        v = steps.parse_fuzz_summary(md)
        self.assertEqual((v["presenterMaxMs"], v["loadMaxMs"], v["violation"], v["measuredS"]), (0.273, 1428.4, "aucune", 600.0))

    def test_commit_equivalence_accepts_docs_only_changes_and_refuses_code_changes(self):
        head = "h" * 40
        with mock.patch.object(envinfo, "code_changed_between", return_value=[]):
            self.assertEqual(steps.commit_equivalence(ROOT, "e" * 40, head).status, PASS)
        with mock.patch.object(envinfo, "code_changed_between", return_value=["crates/app/src/shell.rs"]):
            self.assertEqual(steps.commit_equivalence(ROOT, "e" * 40, head).status, FAIL)
        with mock.patch.object(envinfo, "code_changed_between", return_value=None):
            self.assertEqual(steps.commit_equivalence(ROOT, "e" * 40, head).status, FAIL)
        self.assertEqual(steps.commit_equivalence(ROOT, head, head).status, PASS)
        self.assertEqual(steps.commit_equivalence(ROOT, head + "-dirty", head).status, FAIL)

    def test_build_commands_are_locked_release_and_isolate_the_profiling_target(self):
        c = cfg()
        cmds = dict(steps.build_commands(c))
        self.assertTrue(all("--locked" in v for v in cmds.values()))
        self.assertIn("--target-dir", cmds["profiling"])
        self.assertNotIn("profiling", dict(steps.build_commands(cfg(skip=frozenset({"ca80-tracy"})))))

    def test_bench_command_times_the_requested_thread_count(self):
        c = cfg()
        cmd = steps.bench_command(c, 6, Path("o.json"))
        self.assertEqual(cmd[cmd.index("--threads") + 1], "6")
        self.assertIn("bench-massive.json", " ".join(cmd))
        self.assertTrue((ROOT / config.BENCH_SCENE).is_file())

    def test_a_crashing_step_becomes_a_fail_check_and_keeps_its_traceback(self):
        c = cfg()
        with mock.patch.dict(run_q3.STEP_FUNCS, {"probe": mock.Mock(side_effect=RuntimeError("boom"))}):
            out = run_q3.execute("probe", c, steps.Context(), "h")
        self.assertEqual([x.status for x in out.checks], [FAIL])
        self.assertTrue((c.raw("probe") / "exception.txt").is_file())

    def test_steps_that_need_the_probe_fail_without_it(self):
        c = cfg()
        for fn in (steps.step_startup, steps.step_scene, steps.step_memory):
            out = fn(c, steps.Context())
            self.assertEqual([x.status for x in out.checks], [FAIL])


class DuringCallbackTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(os.environ.pop, "PANDORA_FAKE_STARTUP", None)

    def test_during_is_called_with_the_pid_after_the_first_frame(self):
        seen = []
        run = apprun.launch(FAKE_APP, [], timeout_s=30, during=seen.append)
        self.assertEqual(len(seen), 1)
        self.assertGreater(seen[0], 0)
        self.assertEqual(run.exit_code, 0)

    def test_a_failing_driver_raises_and_stops_the_application(self):
        os.environ["PANDORA_FAKE_MODE"] = "hang"
        self.addCleanup(os.environ.pop, "PANDORA_FAKE_MODE", None)

        def boom(_pid):
            raise RuntimeError("fenetre introuvable")

        with self.assertRaises(HarnessError):
            apprun.launch(FAKE_APP, [], timeout_s=30, during=boom)


if __name__ == "__main__":
    unittest.main()


class DriverGuardTest(unittest.TestCase):
    """Garde côté Python : pilote tué dès que l'application se termine, code 6 = échec."""

    PY = sys.executable

    def setUp(self):
        self.addCleanup(os.environ.pop, "PANDORA_FAKE_MODE", None)
        self.tmp = Path(tempfile.mkdtemp(prefix="q3-drv-"))

    def driver(self, code: str):
        from q3 import procs
        return procs.Driver(lambda pid: [self.PY, "-c", code], self.tmp / "drive.log", 60.0)

    def test_driver_is_killed_as_soon_as_the_application_has_exited(self):
        import time
        d = self.driver("import time; print('client=1920x1080', flush=True); time.sleep(120)")
        t0 = time.perf_counter()
        run = apprun.launch(FAKE_APP, [], timeout_s=30, during=d.during, on_exit=d.kill)    # l'application sort seule
        self.assertLess(time.perf_counter() - t0, 20.0)
        self.assertEqual(run.exit_code, 0)
        self.assertIsNotNone(d.proc)
        self.assertIsNotNone(d.proc.poll(), "le pilote tourne encore")

    def test_guard_exit_code_6_is_a_failure_and_stops_the_application(self):
        os.environ["PANDORA_FAKE_MODE"] = "hang"
        d = self.driver("import sys; print('client=1920x1080'); print('garde : fenetre non au premier plan'); sys.exit(6)")
        with self.assertRaises(HarnessError) as cm:
            apprun.launch(FAKE_APP, [], timeout_s=30, during=d.during, on_exit=d.kill)
        self.assertIn("garde", str(cm.exception))

    def test_any_other_nonzero_code_and_a_wrong_client_size_fail(self):
        os.environ["PANDORA_FAKE_MODE"] = "hang"
        for code in ("import sys; print('client=1920x1080'); sys.exit(3)", "print('client=1536x864')"):
            with self.assertRaises(HarnessError):
                d = self.driver(code)
                apprun.launch(FAKE_APP, [], timeout_s=30, during=d.during, on_exit=d.kill)

    def test_drive_script_checks_before_every_gesture(self):
        text = (Path(run_q3.__file__).parent / "drive.ps1").read_text(encoding="utf-8")
        for needle in ("HasExited", "GetForegroundWindow", "WindowFromPoint", "1920", "exit 6"):
            self.assertIn(needle, text)
        for gesture in ('"click"', '"move"', '"wheel"', '"drag"', '"type"', '"keys"', '"shot"', '"wait"'):
            line = next(ln for ln in text.splitlines() if ln.strip().startswith(gesture))
            self.assertIn("Guard", line, gesture) if gesture not in ('"click"', '"drag"') else None
        self.assertIn('function Refuse($why) { if ($script:dragging) { [W]::mouse_event(4', text)   # relache le bouton
        drag = next(ln for ln in text.splitlines() if ln.startswith('function Drag'))
        self.assertNotIn('% 10', drag)                                   # garde a chaque pas
        self.assertLess(drag.index('Guard "point" $x $y0'), drag.index('SetCursorPos([int]$x,'))
        between = drag[drag.index('Guard "point" $x0 $y0; $script:dragging'):drag.index('mouse_event(2')]
        self.assertNotIn('Sleep', between)                               # garde juste avant l'appui
        self.assertNotIn('SetCursorPos', between)
        click = next(ln for ln in text.splitlines() if ln.startswith('function Click'))
        self.assertLess(click.rindex('Guard'), click.index('mouse_event(2'))
        self.assertLess(text.index('Guard "none"\nfor'), text.index('keybd_event(0x12'))
        self.assertIn('Guard "none"\n  [W]::keybd_event', text)
        self.assertNotIn('--skip build', Path(run_q3.__file__).read_text(encoding='utf-8'))
        self.assertIn('function Click($x, $y) { Guard', text)
        self.assertIn('function Drag($x0, $y0, $dx, $steps) { Guard', text)


class OfficialRulesTest(unittest.TestCase):
    def parse(self, *a):
        return run_q3.build_config(run_q3.parser().parse_args(list(a)), "m", "T")

    def test_skip_makes_the_campaign_non_official_but_only_does_not(self):
        self.assertFalse(self.parse("--skip", "ca85-lab-path").official)
        self.assertTrue(self.parse("--only", "ca81-startup").official)

    def test_non_official_runs_never_write_under_official(self):
        env = {"PANDORA_MACHINE": "m"}
        for flags in (["--rehearsal"], ["--skip", "build"], ["--allow-dirty"]):
            with mock.patch.dict(os.environ, env), contextlib.redirect_stderr(io.StringIO()) as err:
                code = run_q3.main([*flags, "--out", str(ROOT / "measurements" / "q3" / "official")])
            self.assertEqual(code, 2, flags)
            self.assertIn("official", err.getvalue())

    def test_a_different_commit_in_the_existing_steps_is_refused(self):
        c = cfg()
        ok, _ = run_q3.preflight(c, CLEAN, [], 1.0, "t", [], frozenset({"a" * 40}))
        self.assertEqual(ok, [])
        bad, _ = run_q3.preflight(c, CLEAN, [], 1.0, "t", [], frozenset({"b" * 40}))
        self.assertTrue(any("commit des étapes" in r for r in bad))
        for official in (True, False):
            bad, _ = run_q3.preflight(cfg(official), CLEAN, [], 1.0, "t", [], frozenset({"b" * 40}))
            self.assertTrue(bad)       # refus même hors mode officiel

    def test_step_commits_are_read_from_the_recorded_steps(self):
        import json
        out = Path(tempfile.mkdtemp(prefix="q3-sc-"))
        for name, commit in (("a", "c1"), ("b", "c2")):
            (out / "steps" / name).mkdir(parents=True)
            (out / "steps" / name / "campaign.json").write_text(json.dumps({"perf": {"commit": commit}}))
        (out / "steps" / "old").mkdir()
        (out / "steps" / "old" / "campaign.json").write_text(json.dumps({"perf": {}}))
        self.assertEqual(run_q3.step_commits(out), frozenset({"c1", "c2", "inconnu"}))

    def test_missing_required_steps_make_a_ca_not_measured_never_pass(self):
        from harness.results import Check
        from q3 import summary
        checks = [Check(ca, "x", PASS) for ca in ("CA-80", "CA-84", "CA-85")]
        full = ["probe", "ca80-scene", "ca80-tracy", "ca85-lab-path"]
        v = {x.ca: x.verdict for x in summary.verdicts(checks, full)}
        self.assertEqual((v["CA-85"], v["CA-84"], v["CA-80"]), (summary.PASS_V,) * 3)
        v = {x.ca: x.verdict for x in summary.verdicts(checks, ["probe", "ca80-scene"])}
        self.assertEqual((v["CA-85"], v["CA-84"], v["CA-80"]), (summary.MISSING_V,) * 3)
        checks.append(Check("CA-85", "y", FAIL))
        v = {x.ca: x.verdict for x in summary.verdicts(checks, ["ca80-scene"])}
        self.assertEqual(v["CA-85"], summary.FAIL_V)         # un FAIL reste un FAIL


class FuzzSummaryTest(unittest.TestCase):
    def test_missing_lines_are_fails_and_the_measured_duration_must_reach_the_request(self):
        good = {"presenterMaxMs": 0.3, "loadMaxMs": 50.0, "violation": "aucune", "measuredS": 600.2}
        self.assertTrue(all(c.status == PASS for c in steps.fuzz_summary_checks("CA-72", good, 600)))
        self.assertEqual(sorted(c.status for c in steps.fuzz_summary_checks("CA-72", {**good, "presenterMaxMs": None}, 600))[0], FAIL)
        short = steps.fuzz_summary_checks("CA-72", {**good, "measuredS": 599.0}, 600)
        self.assertEqual([c.status for c in short if "durée mesurée" in c.name], [FAIL])
        none = steps.fuzz_summary_checks("CA-72", {**good, "measuredS": None, "loadMaxMs": None}, 600)
        self.assertEqual(sum(c.status == FAIL for c in none), 2)


class PackageEquivalenceTest(unittest.TestCase):
    def test_equivalence_covers_tools_package(self):
        with mock.patch("subprocess.run") as run:
            run.return_value = mock.Mock(returncode=0, stdout="")
            envinfo.code_changed_between(ROOT, "a", "b")
        self.assertIn("tools/package", run.call_args[0][0])
