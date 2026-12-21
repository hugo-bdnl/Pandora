import contextlib
import io
import os
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from harness.errors import HarnessError
from harness.results import ALERT, FAIL, INFO, PASS, Check
from q3 import config, envinfo, power, procs, run_q3
from q3 import steps as q3steps
from q3.steps import Context, StepOutput
from q4c import run_q4c, steps, summary

ROOT = Path(__file__).resolve().parents[3]
CLEAN = {"commit": "a" * 40, "branch": "b", "dirtyTracked": False, "dirtyFiles": [], "untrackedCount": 0}


def cfg(official=True, **over):
    make = config.official_config if official else config.rehearsal_config
    tmp = Path(tempfile.mkdtemp(prefix="q4c-test-"))
    portable = tmp / "Pandora-0.0.0-4c"
    portable.mkdir()
    (portable / "pandora.exe").write_text("x")
    return make(ROOT, portable, tmp / "out", "machine de test", **over)


def logged(code=0, text="", s=1.0):
    return procs.Logged(code, s, text)


class SpecTest(unittest.TestCase):
    def test_every_step_has_a_function_and_the_estimate_lists_each_selected_step(self):
        self.assertEqual(set(steps.STEP_FUNCS), set(run_q4c.STEP_ORDER))
        self.assertEqual(len(run_q4c.STEP_ORDER), len(set(run_q4c.STEP_ORDER)))
        est = run_q4c.estimate_s(cfg())
        self.assertEqual(set(est) - {"repos initial"}, set(run_q4c.STEP_ORDER))
        self.assertAlmostEqual(est["repos initial"], 315.0)
        only = run_q4c.estimate_s(cfg(only=frozenset({"ca96-publish"})))
        self.assertEqual(set(only), {"ca96-publish", "repos initial"})

    def test_scope_covers_ca150_to_ca159_ca127_and_ca96_with_known_required_steps(self):
        ids = [c for c, _, _ in summary.SCOPE]
        for ca in [f"CA-{n}" for n in range(150, 160)] + ["CA-127", "CA-96"]:
            self.assertIn(ca, ids)
        for ca, req in summary.REQUIRED_STEPS.items():
            self.assertIn(ca, ids)
            self.assertTrue(set(req) <= set(run_q4c.STEP_ORDER), (ca, req))

    def test_the_total_duration_announced_is_the_sum_of_the_steps(self):
        est = run_q4c.estimate_s(cfg())
        self.assertGreater(sum(est.values()) / 60, 60)
        self.assertLess(sum(est.values()) / 60, 120)

    def test_the_campaign_writes_under_measurements_4c_and_never_official_in_rehearsal(self):
        ns = run_q3.parser(run_q4c.STEP_ORDER, "run_q4c", run_q4c.DEFAULT_PORTABLE).parse_args(["--root", str(ROOT)])
        off = run_q3.build_config(ns, "m", "T", run_q4c.SPEC.campaign_dir)
        self.assertEqual(off.out, (ROOT / "measurements" / "4c" / "official").resolve())
        rep = run_q3.build_config(run_q3.parser(run_q4c.STEP_ORDER).parse_args(["--rehearsal", "--root", str(ROOT)]), "m", "T", run_q4c.SPEC.campaign_dir)
        self.assertIn("rehearsal", rep.out.parts)
        self.assertEqual(run_q4c.DEFAULT_PORTABLE.name, "Pandora-0.0.0-4c")


class RefusalTest(unittest.TestCase):
    def pre(self, c, processes=(), idle=1.0, tracy="t", existing=(), **kw):
        return run_q3.preflight(c, CLEAN, list(processes), idle, tracy, list(existing), portable_users=run_q4c.PORTABLE_USERS,
                                tracy_step="ca150-tracy", **kw)[0]

    def test_a_busy_machine_is_refused_in_official_mode(self):
        self.assertTrue(any("non au repos" in r for r in self.pre(cfg(), idle=35.0)))
        self.assertTrue(any("illisible" in r for r in self.pre(cfg(), idle=None)))
        self.assertTrue(any("discord" in r.lower() for r in self.pre(cfg(), processes=["Discord.exe"])))
        self.assertTrue(any("cargo" in r for r in self.pre(cfg(), processes=["cargo.exe"])))

    def test_a_quiet_machine_is_accepted_and_the_threshold_is_ten_percent(self):
        self.assertEqual(self.pre(cfg()), [])
        self.assertEqual(self.pre(cfg(), idle=10.0), [])
        self.assertTrue(self.pre(cfg(), idle=10.1))

    def test_the_tracy_step_name_of_4c_is_the_one_named_in_the_refusal(self):
        (r,) = self.pre(cfg(), tracy=None)
        self.assertIn("ca150-tracy", r)
        self.assertEqual(self.pre(cfg(skip=frozenset({"ca150-tracy"})), tracy=None), [])

    def test_existing_steps_and_a_missing_portable_are_refused(self):
        self.assertTrue(any("déjà présentes" in r for r in self.pre(cfg(), existing=["ca150-scene"])))
        c = cfg(skip=frozenset({"portable"}))
        (c.portable / "pandora.exe").unlink()
        self.assertTrue(any("dossier portable absent" in r for r in self.pre(c)))
        self.assertEqual(self.pre(cfg(only=frozenset({"ca96-publish"}))), [])      # un banc cargo n'a pas besoin du portable

    def test_main_refuses_without_the_machine_variable(self):
        env = {k: v for k, v in os.environ.items() if k != "PANDORA_MACHINE"}
        err = io.StringIO()
        with mock.patch.dict(os.environ, env, clear=True), contextlib.redirect_stderr(err):
            self.assertEqual(run_q4c.main(["--only", "ca96-publish"]), 2)
        self.assertIn("PANDORA_MACHINE", err.getvalue())

    def test_main_refuses_a_busy_machine_before_any_measure_and_creates_nothing(self):
        out = Path(tempfile.mkdtemp(prefix="q4c-out-")) / "official-test"
        err = io.StringIO()
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()), \
                mock.patch.object(envinfo, "git_state", return_value=CLEAN), mock.patch.object(envinfo, "idle_cpu_pct", return_value=42.0), \
                mock.patch.object(envinfo, "list_process_names", return_value=[]), mock.patch.object(envinfo, "find_tool", return_value="t"), \
                mock.patch.object(power, "run_awake", side_effect=lambda f: f()), \
                mock.patch.object(steps.procs, "run_logged", side_effect=AssertionError("aucune mesure")):
            code = run_q4c.main(["--only", "ca96-publish", "--out", str(out)])
        self.assertEqual(code, 2)
        self.assertIn("non au repos", err.getvalue())
        self.assertFalse(out.exists())

    def test_list_runs_nothing(self):
        buf = io.StringIO()
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), contextlib.redirect_stdout(buf):
            self.assertEqual(run_q4c.main(["--list"]), 0)
        text = buf.getvalue()
        for step in run_q4c.STEP_ORDER:
            self.assertIn(step, text)
        self.assertIn("total", text)


class VerdictTest(unittest.TestCase):
    def verdict(self, ca, checks, present):
        return {v.ca: v.verdict for v in summary.verdicts(checks, present)}[ca]

    def test_a_missing_instrumentation_is_to_decide_even_for_informative_ca(self):
        a = [Check("CA-157", "x", ALERT, "", "")]
        self.assertEqual(self.verdict("CA-157", a, ["ca157-rate"]), "À TRANCHER")
        self.assertEqual(self.verdict("CA-157", [Check("CA-157", "x", INFO)], ["ca157-rate"]), "CONSIGNÉ")

    def test_a_ca_without_checks_or_without_its_step_is_not_measured(self):
        self.assertEqual(self.verdict("CA-156", [], ["ca156-testmass"]), "NON MESURÉ")
        self.assertEqual(self.verdict("CA-159", [Check("CA-159", "x", PASS)], ["probe"]), "NON MESURÉ")

    def test_a_fail_wins_and_a_pass_needs_every_required_step(self):
        self.assertEqual(self.verdict("CA-127", [Check("CA-127", "a", PASS), Check("CA-127", "b", FAIL)], ["ca127-shadows"]), "FAIL")
        self.assertEqual(self.verdict("CA-127", [Check("CA-127", "a", PASS)], ["ca127-shadows"]), "PASS")
        self.assertEqual(self.verdict("CA-150", [Check("CA-150", "a", PASS)], ["probe", "ca150-scene"]), "NON MESURÉ")   # sans Tracy

    def test_ca152_stays_to_decide_while_lab_path_has_no_scene_proof(self):
        c = [Check("CA-152", "a", PASS), q4c_alert()]
        self.assertEqual(self.verdict("CA-152", c, ["lab-path", "ca152-shots"]), "À TRANCHER")


def q4c_alert():
    from q4c import checks
    return checks.lab_scene_check(None, {"shadows": {"enabled": True}}, "p1")


class StepTest(unittest.TestCase):
    """Étapes jouées avec `run_logged` simulé : la chaîne de commande, de lecture et de contrôle, sans cargo ni GPU."""

    def run_step(self, name, c, replies, ctx=None):
        calls = []

        def fake(cmd, log, cwd, timeout_s, env=None):
            calls.append((cmd, env))
            code, text = replies.pop(0)
            log.parent.mkdir(parents=True, exist_ok=True)
            log.write_text(text, encoding="utf-8")
            return logged(code, text)
        with mock.patch.object(steps.procs, "run_logged", side_effect=fake):
            out = steps.STEP_FUNCS[name](c, ctx or Context(), "a" * 40)
        return out, calls

    def test_nextest_commands_are_serial_locked_release_and_ignore_the_default_filter(self):
        cmd = steps.nextest_cmd("pandora-render", "test(x)")
        for part in ("--release", "--locked", "--ignore-default-filter", "--no-capture"):
            self.assertIn(part, cmd)
        self.assertEqual(cmd[cmd.index("--test-threads") + 1], "1")
        self.assertEqual(cmd[cmd.index("--run-ignored") + 1], "ignored-only")
        self.assertNotIn("--run-ignored", steps.nextest_cmd("p", "e", ignored=False))
        self.assertEqual(cmd[-2:], ["-E", "test(x)"])

    def test_the_build_compiles_the_benches_and_the_profiling_build_only_when_tracy_is_selected(self):
        names = [n for n, _ in steps.build_commands(cfg())]
        self.assertEqual(names, ["lab-sim", "bancs", "profiling"])
        self.assertEqual([n for n, _ in steps.build_commands(cfg(skip=frozenset({"ca150-tracy"})))], ["lab-sim", "bancs"])
        cmd = dict(steps.build_commands(cfg()))["bancs"]
        for pkg in ("pandora-render", "pandora-world", "pandora-app"):
            self.assertIn(pkg, cmd)

    def test_shadow_step_runs_the_three_benches_in_order_with_their_env_and_decides_ca127(self):
        text = "a : surcoût médian des 3 passes +2.0874 ms (min +2.0824, max +2.0894)\n"
        out, calls = self.run_step("ca127-shadows", cfg(False), [(0, text), (0, text.replace("a :", "b :")), (0, text.replace("a :", "c :"))])
        self.assertEqual([c[0][c[0].index("-E") + 1] for c in calls], ["test(shadows_pass_cost)", "test(e12_2b_cost)", "test(e12_2c_cost)"])
        self.assertIn("PANDORA_2A_PERF", calls[0][1])
        self.assertIn("PANDORA_2C_PERF", calls[2][1])
        verdicts = {c.name: c.status for c in out.checks if c.ca == "CA-127"}
        self.assertEqual(verdicts["sous-budget GPU « ombres » : pire scène, médiane des passes"], PASS)

    def test_shadow_step_fails_when_a_bench_fails_or_prints_nothing(self):
        out, _ = self.run_step("ca127-shadows", cfg(False), [(101, "boom"), (0, ""), (0, "")])
        self.assertEqual(sum(1 for c in out.checks if c.status == FAIL and c.ca == "CA-127"), 2)   # le banc en échec + « aucune ligne lue »
        self.assertEqual(sum(1 for c in out.checks if c.status == FAIL and c.ca == "CA-155"), 1)

    def test_publish_step_reads_the_median_and_enforces_the_threshold(self):
        line = "CA96 (NON OFFICIELLE) objets=26 masses_tests=10000 publish médiane=0.5 ms p99=0.9 ms min=0.4 ms (seuil 0,45 ms)"
        out, _ = self.run_step("ca96-publish", cfg(False), [(0, line)])
        self.assertEqual([c.status for c in out.checks if "médiane" in c.name or "banc" in c.name], [PASS, FAIL])

    def test_testmass_step_without_a_line_is_a_fail_and_a_real_failure_is_a_fail(self):
        out, calls = self.run_step("ca156-testmass", cfg(False), [(4, "error: no tests to run")])
        self.assertEqual([c.status for c in out.checks], [FAIL])
        self.assertEqual(calls[0][0][calls[0][0].index("-E") + 1], "test(ca156)")
        out, _ = self.run_step("ca156-testmass", cfg(False), [(101, "panic")])
        self.assertEqual(out.checks[0].status, FAIL)

    def test_testmass_step_reads_the_contract_lines(self):
        lines = ("CA156 threads=1 e11_s_per_year=0.461 e12_s_per_year=0.497 j2_earth=true test_masses=10000 rounds=5 ratio_min=1.05 ratio_max=1.12 invalid_rounds=0\n"
                 "CA156 threads=6 e11_s_per_year=0.112 e12_s_per_year=0.140 j2_earth=true test_masses=10000 rounds=5 ratio_min=1.22 ratio_max=1.31 invalid_rounds=0\n")
        out, _ = self.run_step("ca156-testmass", cfg(False), [(0, lines)])
        self.assertEqual(sorted(c.status for c in out.checks if "coût des masses-tests" in c.name), [FAIL, PASS])     # 6 fils : toutes les rondes au-dessus de 1,2

    def test_rate_step_records_the_proxy_and_fails_without_a_five_years_per_second_line(self):
        thr = "THROUGHPUT threads=6 bloc=2.1 an/s (rondes [2.1]) sous-systèmes=3.18 an/s (rondes [3.1])"
        out, calls = self.run_step("ca157-rate", cfg(False), [(0, ""), (0, thr), (4, "")])
        self.assertEqual(len(calls), 3)
        self.assertIn(FAIL, [c.status for c in out.checks])
        self.assertTrue(any(c.status == INFO and "6 fil" in c.name for c in out.checks))

    def test_latency_step_runs_only_the_measure_test_and_not_the_decomposition(self):
        seen = []

        def fake(cmd, log, cwd, timeout_s, env=None):
            seen.append(cmd)
            return logged(0, "ok")
        with mock.patch.object(steps.procs, "run_logged", side_effect=fake):
            steps.step_latency(cfg(False), Context())
        expr = seen[0][seen[0].index("-E") + 1]
        self.assertIn("test(ca45_immediate_event_latency_at_one_year_per_second)", expr)
        self.assertNotIn("decomposition", expr)

    def test_latency_step_reads_the_csv_written_by_the_bench_and_fails_without_the_moon_class(self):
        c = cfg(False)
        rows = "essai,classe,operation,t_e,latence_exacte_s\n" + "".join(f"{i},{k},spawn-body,0,0.1\n" for i in range(20) for k in ("MasseTest", "Massif"))

        def fake(cmd, log, cwd, timeout_s, env=None):
            (Path(env["PANDORA_CA45_OUT_DIR"]) / "ca45-latency.csv").write_text(rows, encoding="utf-8")
            return logged(0, "ok")
        with mock.patch.object(steps.procs, "run_logged", side_effect=fake):
            out = steps.step_latency(c, Context())
        st = {x.name: x.status for x in out.checks}
        self.assertEqual(st["[Massif] latence (image exacte), médiane"], PASS)
        self.assertEqual(st["événement sur une lune (coupe du sous-système)"], FAIL)

    def test_latency_step_without_a_csv_fails(self):
        out, _ = self.run_step("ca159-latency", cfg(False), [(0, "")])
        self.assertIn(FAIL, [c.status for c in out.checks])

    def test_suivis_step_reads_the_atmosphere_and_label_lines(self):
        atm = "atmosphère GPU, limbe 400 km : médiane 2.6300 ms, p5 2.5, p95 2.9 (800 images)"
        lab = "coût des libellés : 26 marqueurs, 18 libellés, médiane 41.2 us, p99 80.1 us par image"
        out, calls = self.run_step("suivis-render", cfg(False), [(0, atm), (0, lab)])
        self.assertEqual({c.ca for c in out.checks}, {"SUIVI-10", "SUIVI-20"})
        self.assertNotIn("--run-ignored", calls[1][0])
        self.assertFalse(any(c.status == FAIL for c in out.checks))

    def test_the_probe_adds_the_e12_content_check_and_a_missing_data_folder_fails_it(self):
        c = cfg(False)
        ctx = Context()
        with mock.patch.object(q3steps, "step_probe", return_value=StepOutput([Check("Q3-portable", "sonde", PASS)])):
            ctx.probe_ok = True
            out = steps.step_probe(c, ctx, "h")
        self.assertEqual(out.checks[-3].ca, "CA-150")
        self.assertEqual(out.checks[-3].status, FAIL)     # le dossier portable factice n'a pas de data/
        self.assertFalse(ctx.probe_ok)

    def test_the_probe_checks_the_moon_textures_of_the_portable_and_fails_when_one_is_missing(self):
        c = cfg(False)
        ctx = Context()
        with mock.patch.object(q3steps, "step_probe", return_value=StepOutput([Check("Q3-portable", "sonde", PASS)])):
            ctx.probe_ok = True
            out = steps.step_probe(c, ctx, "h")
        tex = [x for x in out.checks if "textures des lunes" in x.name]
        self.assertEqual(tex[0].status, FAIL)             # le dossier portable factice n'a pas assets/textures
        self.assertIn("absentes", tex[0].measured)
        full = c.portable / "assets" / "textures"
        full.mkdir(parents=True)
        from q4c import checks as q4checks
        for k in q4checks.moon_texture_keys(ROOT):
            (full / f"{k}.ktx2").write_bytes(b"k")
        with mock.patch.object(q3steps, "step_probe", return_value=StepOutput([Check("Q3-portable", "sonde", PASS)])):
            out = steps.step_probe(c, Context(), "h")
        tex = [x for x in out.checks if "textures des lunes" in x.name]
        self.assertEqual([x.status for x in tex], [PASS, INFO])

    def test_the_scene_step_proves_the_shadows_on_each_of_the_three_passes(self):
        c = cfg(False)
        for k, run in ((1, {"shadows": {"enabled": True, "participants": 5}}), (2, {"shadows": {"enabled": True, "participants": 0}}),
                       (3, {"shadows": {"enabled": True, "participants": 5}})):
            d = c.raw("ca150-scene") / f"pass-{k}"
            d.mkdir(parents=True)
            (d / "run.json").write_text(__import__("json").dumps(run), encoding="utf-8")
        with mock.patch.object(q3steps, "step_scene", return_value=StepOutput([])):
            out = steps.step_scene(c, Context(probe_run={"shadows": {"enabled": True, "participants": 5}}))
        got = {x.name.split("]")[0].lstrip("["): x.status for x in out.checks if "ombres actives" in x.name}
        self.assertEqual(got, {"sonde": PASS, "pass-1": PASS, "pass-2": FAIL, "pass-3": PASS})

    def test_the_tracy_step_proves_the_shadows_on_its_pass(self):
        c = cfg(False)
        d = c.raw("ca150-tracy") / "pass-1"
        d.mkdir(parents=True)
        (d / "run.json").write_text('{"shadows": {"enabled": false, "participants": 0}}', encoding="utf-8")
        with mock.patch.object(q3steps, "step_tracy", return_value=StepOutput([])):
            out = steps.step_tracy(c, Context(), "h")
        (check,) = out.checks
        self.assertEqual((check.ca, check.status), ("CA-150", FAIL))
        self.assertIn("tracy pass-1", check.name)

    def test_reused_steps_are_relabeled_to_the_4c_criteria_and_keep_ca03(self):
        base = StepOutput([Check("CA-80", "a", PASS), Check("CA-84", "b", PASS), Check("CA-85", "c", INFO), Check("CA-03", "d", PASS)], {"k": 1})
        with mock.patch.object(q3steps, "step_scene", return_value=base):
            out = steps.step_scene(cfg(False), Context())
        self.assertEqual([c.ca for c in out.checks[:4]], ["CA-150", "CA-151", "CA-152", "CA-03"])
        self.assertEqual(out.checks[-1].status, ALERT)      # preuve des ombres absente de run.json
        r1 = StepOutput([Check("CA-85", "[lab path] décade 8", PASS), Check("CA-84", "b", PASS)])
        with mock.patch.object(q3steps, "step_lab_path", return_value=r1), \
                mock.patch.object(steps, "step_lab_path_e12", return_value=StepOutput([Check("CA-152", "e12", PASS)])):
            lab = steps.step_lab_path(cfg(False), Context(), "h")
        self.assertEqual([c.ca for c in lab.checks], ["CA-152", "CA-151", "CA-152"])
        self.assertEqual([c.status for c in lab.checks], [INFO, PASS, PASS])      # décades r1 consignées ; CA-152 se juge sur e12
        with mock.patch.object(q3steps, "step_load", return_value=StepOutput([Check("CA-83", "a", INFO)])):
            self.assertEqual(steps.step_load(cfg(False), Context(), "h").checks[0].ca, "CA-158")

    def test_scene_steps_use_their_own_raw_folders(self):
        seen = {}
        for name, fn in (("step_scene", "ca150-scene"), ("step_memory", "ca154-memory"), ("step_lab_path", "lab-path"), ("step_load", "ca158-load")):
            def spy(*a, _n=name, **k):
                seen[_n] = a[-1]
                return StepOutput([])
            with mock.patch.object(q3steps, name, side_effect=spy):
                args = (cfg(False), Context(), "h") if name in ("step_lab_path", "step_load") else (cfg(False), Context())
                getattr(steps, name)(*args)
            self.assertEqual(seen[name], fn)


class ShotStepTest(unittest.TestCase):
    def play(self, c, analyze, product_pass=None):
        ctx = Context(probe_ok=True)

        def fake_pass(exe, extra, d, script, timeout_s, **kw):
            (d / "capture.png").write_bytes(b"png")
            return SimpleNamespace(stdout=[], stderr="", wall_s=1.0)
        with mock.patch.object(steps.procs, "run_product_pass", side_effect=product_pass or fake_pass), \
                mock.patch.object(steps.product, "analyze_pass", side_effect=analyze), \
                mock.patch.object(steps.product, "process_checks", return_value=[]), \
                mock.patch.object(steps.product, "stability_checks", return_value=[]), \
                mock.patch.object(steps.procs, "rest"):
            return steps.step_shots(c, ctx)

    stats = {"gpuPassMsMedian": {"planets": 0.2}, "gpuTotalMsMedian": 4.0, "fpsMedian": 120.0, "frameMsP99": 9.0, "windowS": 20.0,
             "altitudeMinM": 2.4e8, "altitudeMaxM": 2.6e8}

    def test_both_planets_are_played_captured_and_recorded(self):
        calls = []

        def analyze(d, label, warmup):
            calls.append(Path(d).name)
            return SimpleNamespace(stats=self.stats, run={"shadows": {"enabled": True}})
        out = self.play(cfg(False), analyze)
        self.assertEqual(calls, ["saturne", "jupiter"])
        self.assertEqual(sum(1 for c in out.checks if "capture plein écran" in c.name and c.status == PASS), 2)
        self.assertFalse(any(c.status == FAIL for c in out.checks))

    def test_a_failed_pass_is_a_fail_and_does_not_stop_the_next_planet(self):
        def analyze(d, label, warmup):
            if Path(d).name == "saturne":
                raise HarnessError("frames.csv vide")
            return SimpleNamespace(stats=self.stats, run={})
        out = self.play(cfg(False), analyze)
        fails = [c for c in out.checks if c.status == FAIL]
        self.assertTrue(any("Saturne" in c.name for c in fails))
        self.assertTrue(any("[Jupiter] fps" in c.name for c in out.checks))

    def test_without_the_probe_nothing_is_played(self):
        with mock.patch.object(steps.procs, "run_product_pass", side_effect=AssertionError):
            out = steps.step_shots(cfg(False), Context(probe_ok=False))
        self.assertEqual([c.status for c in out.checks], [FAIL])


class AbortTest(unittest.TestCase):
    """Un geste raté (cran 1 an/s non actif, `StepOutput.abort`) arrête la campagne au lieu de jouer 1 h 20 pour rien."""

    def play(self, official):
        from datetime import datetime, timezone
        from q3 import product
        root = Path(tempfile.mkdtemp(prefix="q4c-abort-"))
        out = root / ("official" if official else "rehearsal")
        invalid = product.cran_checks(["CA-80", "CA-84"], [product.analyze_pass(
            ROOT / "tools" / "q3" / "tests" / "fixtures" / "campagne-4c-n1" / "ca150-scene-pass-1", "passe 1", 10.0, 10.0)])
        later = mock.Mock(return_value=StepOutput([Check("CA-96", "m", PASS)]))
        funcs = {"ca150-scene": lambda c, x, h: StepOutput(steps.relabel(invalid, steps.MAP_SCENE), abort="ca150-scene passe 1/3 : cran 1 an/s non actif"),
                 "ca154-memory": later, "ca96-publish": later}
        spec = run_q3.Spec(**{**run_q4c.SPEC.__dict__, "funcs": funcs})
        sleep = power.SleepCheck(datetime.now(timezone.utc), datetime.now(timezone.utc))
        err = io.StringIO()
        args = ["--out", str(out), "--only", "ca150-scene", "ca154-memory", "ca96-publish", "--root", str(ROOT)] + ([] if official else ["--rehearsal"])
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err), \
                mock.patch.object(envinfo, "git_state", return_value=CLEAN), mock.patch.object(envinfo, "idle_cpu_pct", return_value=1.0), \
                mock.patch.object(envinfo, "list_process_names", return_value=[]), mock.patch.object(envinfo, "find_tool", return_value="t"), \
                mock.patch.object(envinfo, "machine_info", return_value={}), mock.patch.object(power, "run_awake", side_effect=lambda f: f()), \
                mock.patch.object(power, "check_sleeps", return_value=sleep), mock.patch.object(procs, "rest"):
            code = run_q3.main(args, spec)
        return code, out, later, err.getvalue()

    def test_the_following_steps_are_not_played_and_the_verdicts_are_invalid(self):
        code, out, later, err = self.play(official=False)
        later.assert_not_called()
        self.assertEqual(code, 1)
        self.assertIn("ARRÊT", err)
        text = (out / "summary.md").read_text(encoding="utf-8")
        self.assertRegex(text, r"\| CA-150 \|.*\*\*INVALIDE\*\*")
        self.assertRegex(text, r"\| CA-151 \|.*\*\*INVALIDE\*\*")
        self.assertRegex(text, r"\| CA-154 \|.*\*\*NON MESURÉ\*\*")
        self.assertFalse((out / "steps" / "ca154-memory").exists())

    def test_an_official_campaign_that_stops_is_marked_unofficial_so_that_the_folder_must_be_moved(self):
        code, out, _, _ = self.play(official=True)
        marker = (out / run_q3.INVALID_MARKER).read_text(encoding="utf-8")
        self.assertIn("arrêt anticipé", marker)
        self.assertIn("cran 1 an/s non actif", marker)
        self.assertIn("NON OFFICIELLE", (out / "summary.md").read_text(encoding="utf-8"))
        self.assertEqual(code, 1)

    def test_relabeling_keeps_the_stop_request_and_the_invalidating_marker(self):
        out = steps.relabeled(StepOutput([Check("CA-80", "cran", FAIL, data={"invalidates": True})], abort="raison"), steps.MAP_SCENE)
        self.assertEqual((out.abort, out.checks[0].ca, out.checks[0].data), ("raison", "CA-150", {"invalidates": True}))

    def test_the_gate_reaches_the_four_gesture_steps_of_the_4c_campaign(self):
        # CA-150 et CA-151 (scène), CA-150 (Tracy), CA-154 (mémoire), CA-158 (scène de charge) : mêmes CA que les contrôles émis par q3.steps
        import inspect
        self.assertEqual(steps.MAP_SCENE["CA-80"], "CA-150")
        self.assertEqual(steps.MAP_SCENE["CA-84"], "CA-151")
        self.assertEqual(steps.MAP_MEMORY["CA-82"], "CA-154")
        self.assertEqual(steps.MAP_LOAD["CA-83"], "CA-158")
        self.assertEqual(steps.MAP_TRACY["CA-80"], "CA-150")
        self.assertIn("relabeled(q3steps.step_memory", inspect.getsource(steps.step_memory))


if __name__ == "__main__":
    unittest.main()


class CampaignTest(unittest.TestCase):
    """Une campagne complète simulée (étapes factices) : écrit steps/, summary.md et summary.json de 4c, code de sortie 1 s'il reste un
    critère non mesuré ou en échec."""

    def run_campaign(self, funcs, only):
        from datetime import datetime, timezone
        out = Path(tempfile.mkdtemp(prefix="q4c-camp-")) / "rehearsal"
        spec = run_q3.Spec(**{**run_q4c.SPEC.__dict__, "funcs": funcs})
        sleep = power.SleepCheck(datetime.now(timezone.utc), datetime.now(timezone.utc))
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()), \
                mock.patch.object(envinfo, "git_state", return_value=CLEAN), mock.patch.object(envinfo, "idle_cpu_pct", return_value=1.0), \
                mock.patch.object(envinfo, "list_process_names", return_value=[]), mock.patch.object(envinfo, "find_tool", return_value="t"), \
                mock.patch.object(envinfo, "machine_info", return_value={}), mock.patch.object(power, "run_awake", side_effect=lambda f: f()), \
                mock.patch.object(power, "check_sleeps", return_value=sleep), mock.patch.object(procs, "rest"):
            code = run_q3.main(["--rehearsal", "--out", str(out), "--only", *only, "--root", str(ROOT)], spec)
        return code, out

    def test_a_simulated_campaign_writes_the_4c_summary_with_one_verdict_per_criterion(self):
        funcs = {"ca96-publish": lambda c, x, h: StepOutput([Check("CA-96", "m", PASS)]),
                 "ca156-testmass": lambda c, x, h: StepOutput([Check("CA-156", "banc absent", ALERT)])}
        code, out = self.run_campaign(funcs, ["ca96-publish", "ca156-testmass"])
        text = (out / "summary.md").read_text(encoding="utf-8")
        self.assertIn("Campagne de performance 4c d'E1.2", text)
        self.assertRegex(text, r"\| CA-96 \|.*\*\*PASS\*\*")
        self.assertRegex(text, r"\| CA-156 \|.*\*\*À TRANCHER\*\*")
        self.assertRegex(text, r"\| CA-150 \|.*\*\*NON MESURÉ\*\*")
        self.assertEqual(code, 1)                                  # critères non mesurés : code 1, comme Q3
        self.assertTrue((out / "steps" / "ca96-publish" / "measure.json").is_file())

    def test_a_crashing_step_becomes_a_fail_and_the_next_step_still_runs(self):
        def boom(c, x, h):
            raise RuntimeError("boom")
        funcs = {"ca96-publish": boom, "ca156-testmass": lambda c, x, h: StepOutput([Check("CA-156", "m", PASS)])}
        _, out = self.run_campaign(funcs, ["ca96-publish", "ca156-testmass"])
        text = (out / "summary.md").read_text(encoding="utf-8")
        self.assertRegex(text, r"Q3-ca96-publish.*étape interrompue")
        self.assertTrue((out / "raw" / "ca96-publish" / "exception.txt").is_file())
        self.assertRegex(text, r"\| CA-156 \|.*\*\*PASS\*\*")
