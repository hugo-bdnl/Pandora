"""Étapes de la campagne 4c d'E1.2. Réutilise les étapes de Q3 (`q3.steps`, avec leurs noms de dossier paramétrés) en relabellisant leurs
contrôles vers CA-150 à CA-159, et ajoute les mesures propres à E1.2 : captures Saturne / Jupiter, bancs de coût des ombres, CA-96,
CA-156, CA-157, CA-159. Une étape qui échoue rend un contrôle FAIL (voir `q3.run_q3.execute`)."""
from __future__ import annotations

import os
from dataclasses import replace
from pathlib import Path

from harness import apprun, contracts
from harness.errors import HarnessError
from harness.results import ALERT, FAIL, INFO, PASS, Check, verdict

from q3 import procs, product
from q3 import steps as q3steps
from q3.config import Config
from q3.steps import Context, StepOutput

from . import checks, parsers, shots

RENDER_PKG, WORLD_PKG, APP_PKG = "pandora-render", "pandora-world", "pandora-app"
NEXTEST = ["cargo", "nextest", "run", "--release", "--locked", "--ignore-default-filter", "--no-capture", "--no-fail-fast"]
LATENCY_FILTER = "binary(p6f_ca45_latency) & test(ca45_immediate_event_latency_at_one_year_per_second)"
NO_TESTS_EXIT = 4        # cargo nextest : « no tests to run » (filtre sans correspondance) : banc renommé ou supprimé

# CA de Q3 -> CA de 4c, par étape réutilisée
MAP_SCENE = {"CA-80": "CA-150", "CA-84": "CA-151", "CA-85": "CA-152"}
MAP_TRACY = {"CA-80": "CA-150"}
MAP_STARTUP = {"CA-81": "CA-153"}
MAP_MEMORY = {"CA-82": "CA-154"}
MAP_LAB = {"CA-85": "CA-152", "CA-84": "CA-151"}
MAP_LOAD = {"CA-83": "CA-158"}


def relabel(cs: list[Check], mapping: dict[str, str]) -> list[Check]:
    return [replace(c, ca=mapping.get(c.ca, c.ca)) for c in cs]


def relabeled(out: StepOutput, mapping: dict[str, str]) -> StepOutput:
    return StepOutput(relabel(out.checks, mapping), out.perf, out.abort)


# ---------------------------------------------------------------------------------------------------------------------
# construction
# ---------------------------------------------------------------------------------------------------------------------
def nextest_cmd(package: str, filter_expr: str, ignored: bool = True, test_threads: int | None = 1) -> list[str]:
    cmd = [*NEXTEST[:3], "-p", package, *NEXTEST[3:]]
    if ignored:
        cmd += ["--run-ignored", "ignored-only"]
    if test_threads:
        cmd += ["--test-threads", str(test_threads)]
    return [*cmd, "-E", filter_expr]


def build_commands(cfg: Config) -> list[tuple[str, list[str]]]:
    cmds = [("lab-sim", ["cargo", "build", "--release", "--locked", "-p", "pandora-lab", "-p", "pandora-sim-cli"]),
            ("bancs", ["cargo", "nextest", "run", "-p", RENDER_PKG, "-p", WORLD_PKG, "-p", APP_PKG, "--release", "--locked", "--no-run"])]
    if cfg.selected("ca150-tracy"):
        cmds.append(("profiling", ["cargo", "build", "--release", "--locked", "-p", "pandora-app", "--bin", "pandora", "--features", "profiling",
                                   "--target-dir", str(cfg.root / "target" / "q3-profiling")]))
    return cmds


def step_build(cfg: Config, ctx: Context) -> StepOutput:
    out = StepOutput()
    for name, cmd in build_commands(cfg):
        res = procs.run_logged(cmd, cfg.raw("build") / f"{name}.log", cfg.root, timeout_s=3600)
        ctx.build_ok[name] = res.returncode == 0
        out.checks.append(Check("Q3-build", f"cargo {name}", verdict(res.returncode == 0), f"code {res.returncode}, {res.elapsed_s:.0f} s",
                                "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:]))
        out.perf[f"build_{name}_s"] = round(res.elapsed_s, 1)
    return out


# ---------------------------------------------------------------------------------------------------------------------
# étapes réutilisées
# ---------------------------------------------------------------------------------------------------------------------
def step_probe(cfg: Config, ctx: Context, head: str) -> StepOutput:
    out = q3steps.step_probe(cfg, ctx, head)
    out.checks.append(checks.e12_content_check(cfg.portable / "data"))
    out.checks += checks.moon_texture_checks(cfg.root, cfg.portable / "assets" / "textures", procs.sha256_file)
    ctx.probe_ok = ctx.probe_ok and all(c.status != FAIL for c in out.checks)
    return out


def step_startup(cfg: Config, ctx: Context) -> StepOutput:
    return relabeled(q3steps.step_startup(cfg, ctx), MAP_STARTUP)


def step_scene(cfg: Config, ctx: Context) -> StepOutput:
    """CA-150 (ENF-01, 05, 20 simultanés), CA-151 (CPU actif, produit), décades du produit en INFO (CA-152), sur la scène d'E1.2."""
    out = relabeled(q3steps.step_scene(cfg, ctx, "ca150-scene"), MAP_SCENE)
    out.checks.append(checks.shadows_active_check(ctx.probe_run, "sonde"))
    out.checks += checks.pass_shadow_checks(cfg.raw("ca150-scene"))      # chacune des 3 passes mesurées, pas seulement la sonde
    return out


def step_memory(cfg: Config, ctx: Context) -> StepOutput:
    return relabeled(q3steps.step_memory(cfg, ctx, "ca154-memory"), MAP_MEMORY)


def step_tracy(cfg: Config, ctx: Context, head: str) -> StepOutput:
    out = relabeled(q3steps.step_tracy(cfg, ctx, head, "ca150-tracy", "ca150-scene"), MAP_TRACY)
    out.checks += checks.pass_shadow_checks(cfg.raw("ca150-tracy"), "tracy ")       # la passe du build `profiling`
    return out


LAB_E12_SCENE = "e12"       # `lab path --scene e12` : 26 corps dont 12 lunes, aplatissement, ombres actives (point I-5)


def run_lab_e12(cfg: Config, step: str, out: StepOutput) -> list[Path]:
    """Passes `lab path --scene e12` : mêmes durées, chauffe et repos que `q3.steps.run_lab` (trajet de caméra de `path` inchangé)."""
    dirs = []
    for k in range(1, cfg.lab_passes + 1):
        d = cfg.raw(step) / f"pass-{k}"
        d.mkdir(parents=True, exist_ok=True)
        print(f"  {step} passe {k}/{cfg.lab_passes}", flush=True)
        args = ["--scenario", "path", "--scene", LAB_E12_SCENE, "--out", str(d), "--duration-s", f"{cfg.path_duration_s:g}",
                "--warmup-s", f"{cfg.lab_warmup_s:g}"]
        run = apprun.launch([str(cfg.lab_exe)], args, timeout_s=cfg.path_duration_s + cfg.lab_warmup_s + 180)
        (d / "stdout.txt").write_text("\n".join(run.stdout), encoding="utf-8")
        (d / "stderr.txt").write_text(run.stderr, encoding="utf-8")
        out.checks += product.process_checks("CA-152", f"lab path e12 passe {k}", run)
        dirs.append(d)
        if k < cfg.lab_passes:
            procs.rest(cfg.rest_s)
    return dirs


def step_lab_path_e12(cfg: Config, head: str) -> StepOutput:
    """CA-152 : `path` avec le contenu d'E1.2, passe planètes <= 0,05 ms dans chaque décade >= 10^8 m ; CPU actif consigné."""
    out = StepOutput()
    if not cfg.lab_exe.is_file():
        return StepOutput([q3steps.fail("CA-152", "pandora-lab.exe", f"absent : {cfg.lab_exe} (étape build sautée ou en échec)")])
    dirs = run_lab_e12(cfg, "lab-path-e12", out)
    passes = q3steps.analyze_dirs(dirs, replace(cfg, warmup_s=cfg.lab_warmup_s), out, "CA-152")
    if not passes:
        out.checks.append(q3steps.fail("CA-152", "passes lab e12 analysables", "aucune passe exploitable"))
        return out
    out.checks += q3steps.lab_stability("CA-152", passes, head)
    out.checks += product.ca85_checks(passes, product.PRODUCT_DECADE_LOW, product.LAB_DECADE_HIGH, "[lab path e12]")
    for p, d in zip(passes, dirs):
        out.checks.append(checks.lab_scene_check(checks.read_scene_json(d), p.run, p.label))
    cpu = sorted(p.stats["cpuActiveMsMedian"] for p in passes)[len(passes) // 2]
    out.checks.append(Check("CA-151", "[lab path e12] CPU actif, médiane (consigné)", INFO, f"{cpu:.3f} ms", "consigné",
                            detail="la comparaison à 1,2 x B se fait sur `path` r1 (même scène que B) ; ici le contenu E1.2"))
    return out


def step_lab_path(cfg: Config, ctx: Context, head: str) -> StepOutput:
    """`path` r1 (E1.1) : seule scène comparable à B pour CA-151 ; ses décades sont consignées (INFO). `path` e12 : CA-152."""
    out = relabeled(q3steps.step_lab_path(cfg, ctx, head, "lab-path"), MAP_LAB)
    out.checks = [replace(c, name=f"[r1] {c.name}", status=INFO, detail=c.detail or "scène r1 d'E1.1 : consigné, CA-152 se juge sur e12")
                  if c.ca == "CA-152" and c.status in (PASS, ALERT, FAIL) and c.name.startswith("[lab path] ") else c for c in out.checks]
    e12 = step_lab_path_e12(cfg, head)
    return StepOutput(out.checks + e12.checks, {**out.perf, **e12.perf})


def step_load(cfg: Config, ctx: Context, head: str) -> StepOutput:
    return relabeled(q3steps.step_load(cfg, ctx, head, "ca158-load"), MAP_LOAD)


# ---------------------------------------------------------------------------------------------------------------------
# CA-152 : mesure produit plein écran sur Saturne et Jupiter, ombres actives
# ---------------------------------------------------------------------------------------------------------------------
def step_shots(cfg: Config, ctx: Context) -> StepOutput:
    if (c := q3steps.need_probe(ctx, "CA-152")) is not None:
        return StepOutput([c])
    timing = shots.REHEARSAL if cfg.rehearsal else shots.OFFICIAL
    out = StepOutput()
    for k, (planet, folder) in enumerate(shots.PLANETS):
        d = cfg.raw("ca152-shots") / folder
        d.mkdir(parents=True, exist_ok=True)
        capture = d / "capture.png"
        script = shots.shot_script(timing, planet, str(capture), shots.SHOT_START_UTC.get(planet))
        print(f"  ca152-shots {planet}", flush=True)
        stats, run = None, None
        try:
            res = procs.run_product_pass(cfg.portable_exe, [], d, script, timeout_s=shots.expected_duration_s(timing) + 150.0)
            out.checks += product.process_checks("CA-152", planet, res)
            p = product.analyze_pass(d, planet, timing.warmup_s)
            stats, run = p.stats, p.run
            out.checks += product.stability_checks("CA-152", [p], expect_profiling=False)
            out.perf[f"shot_{folder}"] = {**p.stats, "windowS": p.stats["windowS"]}
        except (HarnessError, contracts.ContractViolation) as exc:
            out.checks.append(q3steps.fail("CA-152", f"[{planet}] passe", str(exc)))
        out.checks += checks.shot_checks(planet, stats, capture, run)
        if k + 1 < len(shots.PLANETS):
            procs.rest(cfg.rest_s)
    out.checks.append(Check("CA-152", "captures à présenter à l'owner", INFO, "raw/ca152-shots/<planète>/capture.png", "consigné",
                            detail="la capture montre-t-elle les ombres (anneaux sur Saturne ; lunes sur Jupiter selon la date) ?"))
    return out


# ---------------------------------------------------------------------------------------------------------------------
# bancs lancés par cargo nextest
# ---------------------------------------------------------------------------------------------------------------------
def bench_env(**extra: str) -> dict[str, str]:
    return {**os.environ, **extra}


def step_shadows(cfg: Config, ctx: Context) -> StepOutput:
    """CA-127 / CA-155 : les trois bancs de coût des ombres du rendu, GPU exclusif (un test à la fois), machine au repos."""
    d = cfg.raw("ca127-shadows")
    d.mkdir(parents=True, exist_ok=True)
    seconds = "3" if cfg.rehearsal else "4"
    assets = str(cfg.root / "assets")
    runs = [("shadows_pass_cost", {"PANDORA_2A_PERF": str(d / "2a"), "PANDORA_2A_PERF_S": seconds, "PANDORA_2B_ASSETS": assets}),
            ("e12_2b_cost", {"PANDORA_2B_PERF": str(d / "2b"), "PANDORA_2B_PERF_S": seconds, "PANDORA_2B_ASSETS": assets}),
            ("e12_2c_cost", {"PANDORA_2C_PERF": str(d / "2c"), "PANDORA_2C_PERF_S": seconds})]
    out, costs = StepOutput(), []
    for name, env in runs:
        Path(env[next(k for k in env if k.endswith("_PERF"))]).mkdir(parents=True, exist_ok=True)
        res = procs.run_logged(nextest_cmd(RENDER_PKG, f"test({name})"), d / f"{name}.log", cfg.root, timeout_s=1800, env=bench_env(**env))
        out.checks.append(Check("CA-127", f"banc {name} (assertion du sous-budget comprise)", verdict(res.returncode == 0),
                                f"code {res.returncode}, {res.elapsed_s:.0f} s", "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:]))
        costs += parsers.parse_shadow_costs(res.text)
    out.checks += checks.shadow_checks(costs)
    out.perf["shadowCosts"] = [c.__dict__ for c in costs]
    return out


def step_render_suivis(cfg: Config, ctx: Context) -> StepOutput:
    """Suivis 20 (passe `atmosphere` au limbe, GPU exclusif) et 10 (coût CPU des libellés)."""
    d = cfg.raw("suivis-render")
    out = StepOutput()
    res = procs.run_logged(nextest_cmd(RENDER_PKG, "test(e12_3x_cost)"), d / "e12_3x_cost.log", cfg.root, timeout_s=1800,
                           env=bench_env(PANDORA_E12_3X_COST_S="3" if cfg.rehearsal else "6"))
    out.checks.append(Check("SUIVI-20", "banc e12_3x_cost", verdict(res.returncode == 0), f"code {res.returncode}", "code 0",
                            detail="" if res.returncode == 0 else res.text.strip()[-300:]))
    out.checks += checks.atmosphere_checks(parsers.parse_atmosphere_costs(res.text))
    res = procs.run_logged(nextest_cmd(APP_PKG, "test(indicative_cpu_cost_of_labels_and_grouping_per_frame)", ignored=False), d / "labels.log",
                           cfg.root, timeout_s=1800)
    out.checks.append(Check("SUIVI-10", "banc des libellés", verdict(res.returncode == 0), f"code {res.returncode}", "code 0",
                            detail="" if res.returncode == 0 else res.text.strip()[-300:]))
    out.checks += checks.label_checks(parsers.parse_label_cost(res.text))
    return out


def step_publish(cfg: Config, ctx: Context) -> StepOutput:
    d = cfg.raw("ca96-publish")
    res = procs.run_logged(nextest_cmd(WORLD_PKG, "test(ca96_view_publish_median_with_26_bodies)"), d / "ca96.log", cfg.root, timeout_s=1800)
    out = StepOutput([Check("CA-96", "banc ca96_view_publish_median_with_26_bodies (assertion comprise)", verdict(res.returncode == 0),
                            f"code {res.returncode}, {res.elapsed_s:.0f} s", "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:])])
    out.checks += checks.publish_checks(parsers.parse_publish(res.text))
    return out


def step_latency(cfg: Config, ctx: Context) -> StepOutput:
    """CA-159 : banc CA-45 (`p6f_ca45_latency`, monde du produit à 26 corps, classes `MasseTest`, `Massif` et `Lune`, 20 essais chacune), sorties
    dans le dossier de l'étape. Le filtre vise le seul test de mesure : le même binaire porte `decomposition_of_event_cost_and_world_throughput`
    (diagnostic, écrit ses propres fichiers dans le même dossier), qu'il ne faut pas lancer. Le banc joue un hôte neuf par classe (3 x 20 essais : monde reconstruit, 3 s de
    chauffe) : ~7 min ; si le monde ne tient pas 1 an/s chaque essai attend son délai de 10 s : jusqu'à ~12 min."""
    d = cfg.raw("ca159-latency")
    d.mkdir(parents=True, exist_ok=True)
    res = procs.run_logged(nextest_cmd(WORLD_PKG, LATENCY_FILTER), d / "ca45.log", cfg.root, timeout_s=3600,
                           env=bench_env(PANDORA_CA45_OUT_DIR=str(d), PANDORA_CA45_MACHINE=cfg.machine, PANDORA_CA45_T0_YEAR="1976"))
    out = StepOutput([Check("CA-159", "banc p6f_ca45_latency", verdict(res.returncode == 0), f"code {res.returncode}, {res.elapsed_s:.0f} s",
                            "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:])])
    csv_file = d / "ca45-latency.csv"
    by_class, operations = {}, {}
    if csv_file.is_file():
        try:
            trials = parsers.trials_by_class(csv_file.read_text(encoding="utf-8"))
            by_class = {c: [v for _, v in t] for c, t in trials.items()}
            operations = {c: [o for o, _ in t] for c, t in trials.items()}
        except ValueError as exc:
            out.checks.append(q3steps.fail("CA-159", "ca45-latency.csv", str(exc)))
    out.checks += checks.latency_checks(by_class, operations=operations)
    return out


def step_testmass(cfg: Config, ctx: Context) -> StepOutput:
    """CA-156 : banc du coût des masses-tests (`ca156_test_mass_cost_e11_against_product`, contrat `CA156`, point I-2). Sans ligne lisible : FAIL."""
    d = cfg.raw("ca156-testmass")
    res = procs.run_logged(nextest_cmd(WORLD_PKG, "test(ca156)", test_threads=1), d / "ca156.log", cfg.root, timeout_s=3600)
    hint = "nextest : aucun test `ca156` (banc renommé ou supprimé)" if res.returncode == NO_TESTS_EXIT else ""
    out = StepOutput()
    if res.returncode not in (0, NO_TESTS_EXIT):
        out.checks.append(Check("CA-156", "banc ca156", FAIL, f"code {res.returncode}", "code 0", detail=res.text.strip()[-300:]))
    out.checks += checks.testmass_cost_checks(parsers.parse_contract(res.text, "CA156"), hint)
    return out


def step_rate(cfg: Config, ctx: Context) -> StepOutput:
    """CA-157 : débit à 5 ans/s avec lunes, consigné. Mesure demandée : contrat `CA157` (bancs `ca157_rate_at_5_years_per_s_*`, point I-3) ;
    en complément, débit maximal du banc e12_1d_throughput (1 et 6 fils)."""
    d = cfg.raw("ca157-rate")
    out, proxy_text = StepOutput(), ""
    for test in ("e12_1d_throughput_one_thread", "e12_1d_throughput_six_threads"):
        res = procs.run_logged(nextest_cmd(WORLD_PKG, f"binary(e12_1d_throughput) & test({test})"), d / f"{test}.log", cfg.root, timeout_s=3600)
        out.checks.append(Check("CA-157", f"banc {test}", verdict(res.returncode == 0), f"code {res.returncode}, {res.elapsed_s:.0f} s", "code 0",
                                detail="" if res.returncode == 0 else res.text.strip()[-300:]))
        proxy_text += res.text
    res = procs.run_logged(nextest_cmd(WORLD_PKG, "test(ca157)", test_threads=1), d / "ca157.log", cfg.root, timeout_s=3600)
    if res.returncode not in (0, NO_TESTS_EXIT):
        out.checks.append(Check("CA-157", "banc ca157", FAIL, f"code {res.returncode}", "code 0", detail=res.text.strip()[-300:]))
    out.checks += checks.rate_checks(parsers.parse_contract(res.text, "CA157"), parsers.parse_throughput(proxy_text))
    return out


STEP_FUNCS = {
    "build": lambda cfg, ctx, head: step_build(cfg, ctx),
    "portable": lambda cfg, ctx, head: q3steps.step_portable(cfg, ctx),
    "probe": lambda cfg, ctx, head: step_probe(cfg, ctx, head),
    "ca153-startup": lambda cfg, ctx, head: step_startup(cfg, ctx),
    "ca150-scene": lambda cfg, ctx, head: step_scene(cfg, ctx),
    "ca154-memory": lambda cfg, ctx, head: step_memory(cfg, ctx),
    "ca150-tracy": lambda cfg, ctx, head: step_tracy(cfg, ctx, head),
    "lab-path": lambda cfg, ctx, head: step_lab_path(cfg, ctx, head),
    "ca152-shots": lambda cfg, ctx, head: step_shots(cfg, ctx),
    "ca158-load": lambda cfg, ctx, head: step_load(cfg, ctx, head),
    "ca127-shadows": lambda cfg, ctx, head: step_shadows(cfg, ctx),
    "suivis-render": lambda cfg, ctx, head: step_render_suivis(cfg, ctx),
    "ca96-publish": lambda cfg, ctx, head: step_publish(cfg, ctx),
    "ca159-latency": lambda cfg, ctx, head: step_latency(cfg, ctx),
    "ca157-rate": lambda cfg, ctx, head: step_rate(cfg, ctx),
    "ca156-testmass": lambda cfg, ctx, head: step_testmass(cfg, ctx),
}
