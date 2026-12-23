import contextlib
import dataclasses
import io
import json
import os
import subprocess
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from harness import apprun, contracts
from harness.results import FAIL, INFO, PASS
from q3 import config, envinfo, power, procs, run_q3
from q3 import steps as q3steps
from q3.steps import StepOutput

from e21 import checks, run_e21, steps, summary

ROOT = Path(__file__).resolve().parents[3]
CLEAN = {"commit": "a" * 40, "branch": "b", "dirtyTracked": False, "dirtyFiles": [], "untrackedCount": 0}
YEAR = 31_557_600.0
T0 = -631_195_200.0


def run_json(scene=None, **over):
    d = {"schema": contracts.RUN_SCHEMA, "build": "release", "profiling": False, "gitCommit": "a" * 40, "adapter": {"name": "g"},
         "driver": {"info": "d"}, "presentModeRequested": "fifo", "presentModeObtained": "fifo", "resolution": [1920, 1080],
         "validation": {"requested": False, "layerActive": False, "errors": 0, "warnings": 0, "firstMessages": []}, "warmupS": 0,
         "durationS": 0, "scenario": None, "testMassSet": "Full", "shadows": {"enabled": True, "participants": 9}}
    if scene is not None:
        d["e21Scene"] = {"scene": scene.name, "massive": scene.massive, "testMasses": 10_000, "publishedMassive": scene.massive,
                         "publishedTestMasses": 10_000, "created": scene.created, "journalEvents": scene.created}
    d.update(over)
    return d


# Trajet de caméra relevé (répétition) : départ 3e7 m, approche à 3e6 m, 1,49e16 m, 400 km, vol vers Saturne (2,48e8 m).
TRAJECTORY = ((0.0, 3.0e7), (12.0, 3.0e7), (15.0, 3.0e6), (30.0, 1.49e16), (45.0, 4.0e5), (52.0, 4.0e5), (55.0, 1.0e12), (58.0, 2.48e8))


def altitude(t: float, trajectory) -> float:
    """Interpolation logarithmique entre les jalons (la molette multiplie l'altitude)."""
    for (t0, a0), (t1, a1) in zip(trajectory, trajectory[1:]):
        if t <= t1:
            return a0 * (a1 / a0) ** ((t - t0) / (t1 - t0))
    return trajectory[-1][1]


def write_pass(d: Path, run: dict, fps=100.0, rate=1.0, cran=True, slow_every=0, slow_ms=40.0, seconds=75.0, trajectory=TRAJECTORY,
               backwards_every=0, stale_every=0):
    """run.json et frames.csv synthétiques : horloge à 1 s/s puis, au cran (1,5 s), à `rate` an/s ; `slow_every` : une image sur n longue."""
    d.mkdir(parents=True, exist_ok=True)
    (d / "run.json").write_text(json.dumps(run), encoding="utf-8")
    cols = contracts.FRAMES_REQUIRED
    lines = [",".join([*cols, "sim_stale"])]
    t, sim, i = 0.0, T0, 0
    while t <= seconds:
        values = {c: 1.0 for c in cols}
        back = 3 * 86_400.0 if backwards_every and i % backwards_every == 0 and t > 20.0 else 0.0
        stale = int(bool(stale_every) and i % stale_every == 0)
        values.update(frame=i, t_wall_s=t, sim_t_tdb_s=sim - back, sim_clamped=0, cam_altitude_m=altitude(t, trajectory))
        lines.append(",".join([*(repr(values[c]) if c not in ("frame", "sim_clamped") else str(int(values[c])) for c in cols), str(stale)]))
        dt = slow_ms / 1000.0 if slow_every and i % slow_every == 0 else 1.0 / fps
        sim += dt * (rate * YEAR if cran and t >= 1.5 else 1.0)
        t += dt
        i += 1
    (d / "frames.csv").write_text("\n".join(lines) + "\n", encoding="utf-8")


def cfg(official=True, **over):
    make = config.official_config if official else config.rehearsal_config
    tmp = Path(tempfile.mkdtemp(prefix="e21-test-"))
    portable = tmp / "Pandora-0.0.0-e21"
    portable.mkdir()
    (portable / "pandora.exe").write_text("x")
    return make(ROOT, portable, tmp / "out", "machine de test", **over)


def play(scene, c=None, runs=None, **kinds):
    """Contrôles d'une scène jouée sur 3 passes synthétiques ; `kinds` : paramètres de `write_pass`, listes = un par passe."""
    c = c or cfg()
    passes, traces = [], {}
    for k in range(3):
        d = c.raw("e21-x") / f"pass-{k + 1}"
        pick = {name: (v[k] if isinstance(v, list) else v) for name, v in kinds.items()}
        write_pass(d, runs[k] if runs else run_json(scene), **pick)
        passes.append(steps.product.analyze_pass(d, f"passe {k + 1}", c.warmup_s, c.cran_warmup_s))
        traces[passes[-1].label] = checks.load_trace(d)
    return checks.scene_checks(scene, passes, 3, 60.0, traces)


def verdicts(cs, present=("probe", "e21-reference", "e21-tight", "e21-cost")):
    return {v.ca: v.verdict for v in summary.verdicts(cs, list(present))}


class ThresholdTest(unittest.TestCase):
    def test_the_thresholds_of_d151(self):
        self.assertEqual((checks.FPS_MIN, checks.P99_MAX_MS), (60.0, 25.0))
        self.assertEqual((checks.REFERENCE.min_rate_years_per_s, checks.TIGHT.min_rate_years_per_s), (0.999, 0.1))
        self.assertEqual((checks.REFERENCE.massive, checks.TIGHT.massive), (36, 37))

    def test_a_good_scene_passes_both_criteria(self):
        for scene in checks.SCENES:
            v = verdicts(play(scene))
            self.assertEqual((v[scene.image_ca], v[scene.rate_ca]), ("PASS", "PASS"), scene.name)

    def test_one_slow_pass_out_of_three_fails_the_median_fps_and_only_the_image_criterion(self):
        v = verdicts(play(checks.REFERENCE, fps=[100.0, 55.0, 100.0]))
        self.assertEqual((v["169-REF-IMG"], v["169-REF-DEBIT"]), ("FAIL", "PASS"))

    def test_p99_above_25_ms_in_one_pass_fails_even_with_a_high_median(self):
        cs = play(checks.REFERENCE, slow_every=[0, 0, 50])       # 2 % d'images à 40 ms
        self.assertEqual(verdicts(cs)["169-REF-IMG"], "FAIL")
        bad = [c.name for c in cs if c.status == FAIL]
        self.assertEqual(bad, ["[passe 3] temps d'image, 99e centile"])

    def test_a_late_world_with_an_active_notch_is_a_real_fail_of_the_rate(self):
        v = verdicts(play(checks.REFERENCE, rate=0.9))
        self.assertEqual((v["169-REF-IMG"], v["169-REF-DEBIT"]), ("PASS", "FAIL"))
        self.assertEqual(verdicts(play(checks.TIGHT, rate=0.12))["169-SER-DEBIT"], "PASS")
        self.assertEqual(verdicts(play(checks.TIGHT, rate=0.08))["169-SER-DEBIT"], "FAIL")

    def test_an_inactive_notch_is_invalid_never_pass_for_both_criteria(self):
        for scene in checks.SCENES:
            v = verdicts(play(scene, cran=[True, False, True]))
            self.assertEqual((v[scene.image_ca], v[scene.rate_ca]), ("INVALIDE", "INVALIDE"), scene.name)

    def test_wrong_counts_missing_proof_or_unpublished_bodies_fail_both(self):
        good = run_json(checks.TIGHT)
        for key, value in (("massive", 36), ("publishedMassive", 36), ("testMasses", 0), ("publishedTestMasses", 9999), ("created", 10),
                           ("scene", "reference")):
            bad = run_json(checks.TIGHT)
            bad["e21Scene"][key] = value
            v = verdicts(play(checks.TIGHT, runs=[good, bad, good]))
            self.assertEqual((v["169-SER-IMG"], v["169-SER-DEBIT"]), ("FAIL", "FAIL"), key)
        v = verdicts(play(checks.REFERENCE, runs=[run_json()] * 3))       # produit normal : aucune preuve de la scène
        self.assertEqual((v["169-REF-IMG"], v["169-REF-DEBIT"]), ("FAIL", "FAIL"))

    def test_a_parasite_event_fails_both(self):
        bad = run_json(checks.REFERENCE)
        bad["e21Scene"]["journalEvents"] = 11
        v = verdicts(play(checks.REFERENCE, runs=[bad] * 3))
        self.assertEqual((v["169-REF-IMG"], v["169-REF-DEBIT"]), ("FAIL", "FAIL"))

    def test_two_passes_or_a_short_window_are_not_enough(self):
        short = tuple((t / 2.0, a) for t, a in TRAJECTORY)       # trajet complet, fenêtre trop courte
        self.assertEqual(verdicts(play(checks.REFERENCE, seconds=40.0, trajectory=short))["169-REF-IMG"], "FAIL")
        self.assertEqual(verdicts(checks.scene_checks(checks.REFERENCE, [], 3, 60.0, {}))["169-REF-DEBIT"], "FAIL")

    def test_a_dirty_or_sample_build_fails(self):
        for over in ({"gitCommit": "abc-dirty"}, {"testMassSet": "Sample"}, {"resolution": [1280, 720]}):
            v = verdicts(play(checks.REFERENCE, runs=[run_json(checks.REFERENCE, **over)] * 3))
            self.assertEqual(v["169-REF-IMG"], "FAIL", over)

    def test_a_criterion_without_its_step_is_not_measured(self):
        cs = play(checks.REFERENCE)
        self.assertEqual(verdicts(cs, ["e21-reference"])["169-REF-IMG"], "NON MESURÉ")
        self.assertEqual(verdicts(cs)["169-SER-IMG"], "NON MESURÉ")


class TrajectoryTest(unittest.TestCase):
    def test_a_pass_without_the_protocol_trajectory_is_invalid_never_pass(self):
        still = ((0.0, 3.0e7), (75.0, 3.0e7))
        no_far = tuple((t, min(a, 1.0e12)) for t, a in TRAJECTORY)
        no_return = (*TRAJECTORY[:4], (58.0, 2.48e8))
        unfinished = (*TRAJECTORY[:7], (75.0, 9.0e11))
        no_search = TRAJECTORY[:6]
        for name, bad in (("immobile", still), ("pas loin", no_far), ("pas de retour", no_return), ("vol non fini", unfinished),
                          ("pas de recherche", no_search)):
            v = verdicts(play(checks.REFERENCE, trajectory=[TRAJECTORY, bad, TRAJECTORY]))
            self.assertEqual((v["169-REF-IMG"], v["169-REF-DEBIT"]), ("INVALIDE", "INVALIDE"), name)

    def test_a_missing_trace_is_invalid(self):
        c = checks.trajectory_check("169-REF-IMG", "passe 1", None)
        self.assertEqual((c.status, c.data), (FAIL, {"invalidates": True}))


class FluidityTest(unittest.TestCase):
    def test_the_measures_on_a_hand_written_trace(self):
        day = 86_400.0
        trace = checks.Trace([0.0, 0.1, 0.2, 0.3, 0.4, 0.5], [0.0, 10 * day, 10 * day, 10 * day, 7 * day, 12 * day],
                             [1.0] * 6, [False, True, True, True, False, False])
        f = checks.fluidity_of(trace, 0.5)
        self.assertEqual((f.backward_steps, round(f.largest_backward_days, 6), round(f.stale_share, 6)), (1, 3.0, 0.5))
        self.assertAlmostEqual(f.changes_per_s, 3 / 0.5)
        self.assertAlmostEqual(f.longest_stop_s, 0.3)

    def test_backward_dates_or_stale_images_are_to_decide_without_failing_d151(self):
        for kind in ({"backwards_every": 200}, {"stale_every": 2}):
            v = verdicts([*play(checks.REFERENCE), *play(checks.TIGHT, rate=0.3, **kind)])
            self.assertEqual((v["169-FLUIDITE"], v["169-SER-IMG"], v["169-SER-DEBIT"]), ("À TRANCHER", "PASS", "PASS"), kind)
        smooth = [*play(checks.REFERENCE), *play(checks.TIGHT, rate=0.3)]
        self.assertEqual(verdicts(smooth)["169-FLUIDITE"], "PASS")
        text = summary.render_summary(summary.verdicts(smooth), {}, smooth, True, [])
        self.assertIn("## Fluidité de la date affichée", text)
        self.assertEqual(text.count("| tight | passe "), 3)


class UntrackedTest(unittest.TestCase):
    def test_an_untracked_source_file_refuses_an_official_campaign(self):
        root = Path(tempfile.mkdtemp(prefix="e21-git-"))
        subprocess.run(["git", "init", "-q", str(root)], check=True)
        c = dataclasses.replace(cfg(), root=root)
        for folder in ("crates", "docs"):
            (root / folder).mkdir()
        (root / "docs" / "note.md").write_text("x")
        self.assertEqual(run_e21.untracked_refusals(c), [])
        (root / "crates" / "oubli.rs").write_text("x")
        (refusal,) = run_e21.untracked_refusals(c)
        self.assertIn("crates/oubli.rs", refusal)
        self.assertIs(run_e21.SPEC.extra_refusals, run_e21.untracked_refusals)
        self.assertIsNone(run_q3.Spec().extra_refusals, "Q3 et 4c inchangés")

    def test_the_engine_refuses_before_any_step_and_creates_nothing(self):
        c = cfg()
        out = Path(tempfile.mkdtemp(prefix="e21-ref-")) / "out"
        spec = run_q3.Spec(**{**run_e21.SPEC.__dict__, "extra_refusals": lambda cf: ["fichier non suivi : x"],
                              "funcs": {s: None for s in run_e21.STEP_ORDER}})
        err = io.StringIO()
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), contextlib.redirect_stdout(io.StringIO()), \
                contextlib.redirect_stderr(err), mock.patch.object(envinfo, "git_state", return_value=CLEAN), \
                mock.patch.object(envinfo, "idle_cpu_pct", return_value=1.0), mock.patch.object(envinfo, "list_process_names", return_value=[]), \
                mock.patch.object(power, "run_awake", side_effect=lambda f: f()):
            code = run_q3.main(["--out", str(out), "--portable", str(c.portable), "--root", str(ROOT)], spec)
        self.assertEqual(code, 2)
        self.assertIn("non suivi", err.getvalue())
        self.assertFalse(out.exists())


BENCH = "".join(f"E21COST-BLOCK scene={s} bodies={n} steps=10 span_years=10.0000 steps_per_year=1.0 us_per_step=2.000\n"
                for s, _, n in checks.BENCH_SCENES) + "".join(
    f"E21COST-WORLD scene={s} threads=12 massive={m} test_masses={tm} rounds=3 years=3 s_per_year=0.5000 years_per_s=2.0000 "
    "min_s_per_year=0.4 max_s_per_year=0.6\n" for tm in (10000, 0) for s, m, _ in checks.BENCH_SCENES)


def tight_bench() -> str:
    """Les valeurs de la première répétition pour la référence et la serrée."""
    measured = {("reference", "10000"): "0.6593", ("tight", "10000"): "2.5396", ("reference", "0"): "0.3857", ("tight", "0"): "0.9973"}
    lines = []
    for line in BENCH.splitlines():
        kv = dict(x.split("=", 1) for x in line.split()[1:])
        if "us_per_step" in kv:
            line = line.replace("steps_per_year=1.0", "steps_per_year=" + {"tight": "3337.7"}.get(kv["scene"], "286.6"))
        else:
            line = line.replace("s_per_year=0.5000 years", f"s_per_year={measured.get((kv['scene'], kv['test_masses']), '0.5000')} years")
        lines.append(line)
    return "\n".join(lines) + "\n"


TIGHT_BENCH = tight_bench()


class CostTest(unittest.TestCase):
    def parse(self, text):
        return checks.cost_checks(checks.parse_lines(text, checks.BLOCK_TAG), checks.parse_lines(text, checks.WORLD_TAG))

    def test_nine_lines_and_two_marginal_costs_are_recorded_without_threshold(self):
        cs = self.parse(TIGHT_BENCH)
        self.assertEqual([c.status for c in cs], [INFO] * 11)
        self.assertTrue(all("noyau seul" in c.measured for c in cs[:9] if "pas/an" in c.measured))

    def test_the_marginal_cost_is_the_world_difference_over_the_extra_steps(self):
        with_tm, without = self.parse(TIGHT_BENCH)[-2:]
        self.assertTrue(with_tm.measured.startswith("616 us/pas"), with_tm.measured)
        self.assertTrue(without.measured.startswith("200 us/pas"), without.measured)
        self.assertIn("même nombre de pas", with_tm.detail)

    def test_a_missing_line_or_a_wrong_body_count_fails(self):
        self.assertEqual(sum(c.status == FAIL for c in self.parse("")), 11)
        self.assertEqual(sum(c.status == FAIL for c in self.parse(TIGHT_BENCH.replace("massive=37", "massive=36"))), 2)


class SpecTest(unittest.TestCase):
    def test_steps_portable_and_output_folders(self):
        self.assertEqual(set(steps.STEP_FUNCS), set(run_e21.STEP_ORDER))
        self.assertEqual(run_e21.DEFAULT_PORTABLE.name, "Pandora-0.0.0-e21")
        parser = run_q3.parser(run_e21.STEP_ORDER, "run_e21", run_e21.DEFAULT_PORTABLE)
        off = run_q3.build_config(parser.parse_args(["--root", str(ROOT)]), "m", "T", run_e21.SPEC.campaign_dir)
        self.assertEqual(off.out, (ROOT / "measurements" / "e21-entree" / "official").resolve())
        self.assertEqual((off.scene_passes, off.min_window_s), (3, 60.0))

    def test_list_runs_nothing(self):
        buf = io.StringIO()
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), contextlib.redirect_stdout(buf):
            self.assertEqual(run_e21.main(["--list"]), 0)
        for step in run_e21.STEP_ORDER:
            self.assertIn(step, buf.getvalue())

    def test_the_bench_named_by_the_step_exists(self):
        self.assertTrue((ROOT / "crates" / "app" / "tests" / "e21_step_cost.rs").is_file())
        source = (ROOT / "crates" / "app" / "tests" / "e21_step_cost.rs").read_text(encoding="utf-8")
        for name in ("PANDORA_E21_COST_ROUNDS", "PANDORA_E21_COST_YEARS", checks.BLOCK_TAG, checks.WORLD_TAG):
            self.assertIn(name, source)


class CampaignTest(unittest.TestCase):
    """Campagne officielle simulée de bout en bout par `main` : les vraies étapes, seuls la compilation, la sonde et les processus du
    produit sont factices."""

    def run_campaign(self, rates, cran=True, crash=None):
        out = Path(tempfile.mkdtemp(prefix="e21-camp-")) / "out"
        c = cfg()
        played = []

        def fake_pass(exe, extra, d, script, *, timeout_s, sample_memory=False):
            scene = {s.name: s for s in checks.SCENES}[extra[extra.index("--e21-scene") + 1]]
            played.append((scene.name, script))
            write_pass(d, run_json(scene), rate=rates[scene.name], cran=cran)
            code = 1 if crash == (scene.name, d.name) else 0      # plantage à la fermeture, sorties écrites
            return apprun.AppRun(code, 1.0, 1, 1, [contracts.MARK_FIRST, contracts.MARK_DONE], "", 76.0)

        def fake_logged(cmd, log, cwd, timeout_s, env=None):
            return procs.Logged(0, 1.0, TIGHT_BENCH)

        def fake_probe(cf, ctx, head):
            ctx.probe_ok, ctx.probe_run = True, run_json()
            return StepOutput()

        funcs = {**steps.STEP_FUNCS, "portable": lambda cf, x, h: StepOutput(), "probe": fake_probe}
        spec = run_q3.Spec(**{**run_e21.SPEC.__dict__, "funcs": funcs})
        sleep = power.SleepCheck(datetime.now(timezone.utc), datetime.now(timezone.utc))
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), contextlib.redirect_stdout(io.StringIO()), \
                contextlib.redirect_stderr(io.StringIO()), mock.patch.object(envinfo, "git_state", return_value=CLEAN), \
                mock.patch.object(envinfo, "idle_cpu_pct", return_value=1.0), mock.patch.object(envinfo, "list_process_names", return_value=[]), \
                mock.patch.object(envinfo, "machine_info", return_value={}), mock.patch.object(power, "run_awake", side_effect=lambda f: f()), \
                mock.patch.object(power, "check_sleeps", return_value=sleep), mock.patch.object(procs, "rest"), \
                mock.patch.object(procs, "run_logged", side_effect=fake_logged), mock.patch.object(procs, "run_product_pass", side_effect=fake_pass):
            spec = run_q3.Spec(**{**spec.__dict__, "extra_refusals": None})     # l'arbre réel peut avoir des fichiers non suivis
            code = run_q3.main(["--out", str(out), "--portable", str(c.portable), "--root", str(ROOT)], spec)
        got = json.loads((out / "summary.json").read_text(encoding="utf-8"))
        return code, got, played

    def test_a_campaign_that_holds_every_threshold_returns_zero(self):
        code, got, played = self.run_campaign({"reference": 1.0, "tight": 0.3})
        self.assertEqual(code, 0, got)
        self.assertTrue(got["official"])
        self.assertEqual([p[0] for p in played], ["reference"] * 3 + ["tight"] * 3)
        self.assertNotIn("1980-01-01", played[0][1], "pas de saut de date : il perdrait les astres")
        self.assertEqual({v["ca"]: v["verdict"] for v in got["verdicts"]},
                         {"169-REF-IMG": "PASS", "169-REF-DEBIT": "PASS", "169-SER-IMG": "PASS", "169-SER-DEBIT": "PASS",
                          "169-FLUIDITE": "PASS", "169-COUT": "CONSIGNÉ", "CA-03": "PASS"})

    def test_a_reference_scene_too_slow_returns_one_and_names_the_criterion(self):
        code, got, _ = self.run_campaign({"reference": 0.7, "tight": 0.3})
        v = {v["ca"]: v["verdict"] for v in got["verdicts"]}
        self.assertEqual((code, v["169-REF-DEBIT"], v["169-REF-IMG"], v["169-SER-DEBIT"]), (1, "FAIL", "PASS", "PASS"))

    def test_a_crash_at_the_end_of_a_pass_fails_the_images_and_the_rate(self):
        _, got, _ = self.run_campaign({"reference": 1.0, "tight": 0.3}, crash=("tight", "pass-2"))
        v = {v["ca"]: v["verdict"] for v in got["verdicts"]}
        self.assertEqual((v["169-SER-IMG"], v["169-SER-DEBIT"], v["169-REF-DEBIT"]), ("FAIL", "FAIL", "PASS"))

    def test_an_inactive_notch_stops_the_campaign_after_the_first_pass(self):
        code, got, played = self.run_campaign({"reference": 1.0, "tight": 0.3}, cran=False)
        v = {v["ca"]: v["verdict"] for v in got["verdicts"]}
        self.assertEqual((code, len(played), v["169-REF-IMG"], v["169-SER-IMG"]), (1, 1, "INVALIDE", "NON MESURÉ"))


if __name__ == "__main__":
    unittest.main()
