"""Étapes de la campagne finale d'E2.1. Moteur de Q3 (portable, sonde, passes pilotées), scènes du banc d'entrée (`e21`),
ombres de 4c ; bancs propres : `crates/world/tests/e21_final_bench.rs` et `crates/render/tests/e21_final_lights_cost.rs`."""
from __future__ import annotations

import os
from dataclasses import replace
from pathlib import Path

from harness.errors import HarnessError
from harness.results import FAIL, INFO, Check, verdict

from q3 import procs, product
from q3 import steps as q3steps
from q3.config import Config
from q3.steps import Context, StepOutput
from q4c import steps as q4steps
from e21 import checks as e21checks
from e21 import steps as e21steps

from . import checks

BASELINE = ("measurements", "4c", "official-n3-56056d4", "raw", "ca150-scene")   # campagne 4c n° 3, même machine
WORLD_BENCH, LIGHTS_BENCH = "e21_final_bench", "e21_final_lights_cost"
PHASE_RUNS = 3
REHEARSAL_BENCH = {"PANDORA_E21F_TRIALS": "3", "PANDORA_E21F_ROUNDS": "1", "PANDORA_E21F_YEARS": "0.5"}
OFFICIAL_TRIALS = 20


def cargo_cmd(package: str, binary: str, test: str = "", no_run: bool = False) -> list[str]:
    cmd = ["cargo", "nextest", "run", "-p", package, "--release", "--locked", "--test", binary]
    if no_run:
        return [*cmd, "--no-run"]
    tail = ["--run-ignored", "ignored-only", "--test-threads", "1", "--no-capture"]
    return [*cmd, *tail, *(["-E", f"test(={test})"] if test else [])]


def step_build(cfg: Config, ctx: Context) -> StepOutput:
    """Bancs compilés AVANT le repos (le produit l'est par l'étape `portable`)."""
    out = StepOutput()
    wanted = [(checks.LATENCY_CA, "pandora-world", WORLD_BENCH, ("ca193-delai", "ca194-debit")),
              (checks.LIGHTS_CA, "pandora-render", LIGHTS_BENCH, ("sources",))]
    for ca, package, binary, users in wanted:
        if not any(cfg.selected(s) for s in users):
            continue
        res = procs.run_logged(cargo_cmd(package, binary, no_run=True), cfg.raw("build") / f"{binary}.log", cfg.root, timeout_s=3600)
        out.checks.append(Check("Q3-build", f"cargo {binary} ({ca})", verdict(res.returncode == 0), f"code {res.returncode}, {res.elapsed_s:.0f} s",
                                "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:]))
    return out


def step_startup(cfg: Config, ctx: Context) -> StepOutput:
    """CA-192 démarrage : 5 lancements jusqu'à `PANDORA_FIRST_FRAME` (mesure de 4c), puis `PHASE_RUNS` lancements avec
    `--metrics` pour le découpage par phase, comparé à la campagne 4c n° 3."""
    out = q3steps.step_startup(cfg, ctx)
    out.checks = checks.relabel(out.checks, checks.STARTUP_CA)
    if not ctx.probe_ok:
        return out
    logs = []
    for k in range(1, PHASE_RUNS + 1):
        d = cfg.raw("demarrage") / f"phases-{k}"
        try:
            procs.run_product_pass(cfg.portable_exe, [], d, "wait:500", timeout_s=120)
        except HarnessError as exc:
            out.checks.append(Check(checks.STARTUP_CA, f"découpage, lancement {k}", FAIL, detail=str(exc)))
        logs.append(d / "phase.log")
        procs.rest(cfg.rest_s)
    base = sorted(cfg.root.joinpath(*BASELINE).glob("pass-*/phase.log"))
    now, before = checks.median_phases(logs), checks.median_phases(base)
    out.checks += checks.phase_checks(now, before)
    out.perf["phases"] = {"now": now, "c4cN3": before}
    return out


def step_home(cfg: Config, ctx: Context) -> StepOutput:
    """Capture de l'écran d'accueil en 1080p, sans valeur de mesure : elle donne les coordonnées de la barre du haut (le bouton
    « Rapports » a décalé « Fichier » (démo) et « Événements »)."""
    if not ctx.probe_ok:
        return StepOutput([Check("CA-03", "capture d'accueil", FAIL, detail="sonde absente ou en échec")])
    d = cfg.raw("accueil")
    d.mkdir(parents=True, exist_ok=True)
    shot = d / "accueil.png"
    run = procs.run_product_pass(cfg.portable_exe, [], d, f"move:960:540;wait:1500;shot:{shot}", timeout_s=120)
    out = StepOutput(product.process_checks("CA-03", "accueil", run))
    out.checks.append(Check("CA-03", "capture d'accueil (barre du haut)", verdict(shot.is_file()), str(shot.name), "écrite"))
    return out


def step_scene(cfg: Config, ctx: Context, scene: e21checks.Scene) -> StepOutput:
    """CA-192 images et débit : la scène du banc d'entrée sur le produit gelé, plus le seuil du fil de rendu (mêmes images)."""
    out = e21steps.step_scene(cfg, ctx, scene)
    pacing = checks.pacing_checks(out.checks, cfg.scene_passes) if scene == e21checks.TIGHT else []
    out.checks = checks.relabel_scene(out.checks)
    medians = [p["cpuActiveMsMedian"] for p in out.perf.get("passes", [])]
    out.checks += [checks.render_thread_check(scene.label, medians, cfg.scene_passes), *pacing]
    return out


def step_memory(cfg: Config, ctx: Context) -> StepOutput:
    """CA-192 mémoire : passes séparées avec échantillonnage (`typeperf` fausserait la fluidité), sur les deux scènes."""
    if not ctx.probe_ok:
        return StepOutput([Check(checks.MEMORY_CA, "sonde du dossier portable", FAIL, detail="étape non jouée")])
    if cfg.rehearsal:
        cfg = replace(cfg, warmup_s=e21steps.REHEARSAL_WARMUP_S, timing=replace(cfg.timing, tail_wait_ms=e21steps.REHEARSAL_TAIL_MS))
    out = StepOutput()
    for scene in e21checks.SCENES:
        found: list[Check] = []
        stop: list[str] = []
        step = f"memoire-{scene.name}"
        dirs = q3steps.run_passes(cfg, step, cfg.portable_exe, cfg.memory_passes, [e21steps.SCENE_ARG, scene.name], True, False,
                                  found, checks.MEMORY_CA, jump=False, abort=stop)
        inner = StepOutput(found)
        passes = q3steps.analyze_dirs(dirs, cfg, inner, checks.MEMORY_CA, scene=True)
        if passes:
            inner.checks += product.cran_checks([checks.MEMORY_CA], passes)
            inner.checks += [e21checks.scene_counts_check(checks.MEMORY_CA, scene, p) for p in passes]
        if len(passes) < cfg.memory_passes:
            inner.checks.append(Check(checks.MEMORY_CA, f"[{scene.label}] passes mémoire", FAIL, str(len(passes)), f">= {cfg.memory_passes}"))
        out.checks += [replace(c, name=f"[{scene.label}] {c.name}") for c in checks.relabel(inner.checks, checks.MEMORY_CA)]
        if stop:
            out.abort = "; ".join(stop)
            break
    return out


def step_shadows(cfg: Config, ctx: Context) -> StepOutput:
    """CA-192 ombres : les trois bancs de coût de 4c (D117), sous `raw/ca127-shadows/`."""
    out = q4steps.step_shadows(cfg, ctx)
    out.checks = checks.relabel(out.checks, checks.SHADOW_CA)
    return out


def step_lights(cfg: Config, ctx: Context) -> StepOutput:
    res = procs.run_logged(cargo_cmd("pandora-render", LIGHTS_BENCH), cfg.raw("sources") / "banc.log", cfg.root, timeout_s=1800)
    out = StepOutput([Check(checks.LIGHTS_CA, "banc e21_final_lights_cost", verdict(res.returncode == 0), f"code {res.returncode}", "code 0",
                            detail="" if res.returncode == 0 else res.text.strip()[-300:])])
    rows = e21checks.parse_lines(res.text, "E21F-LIGHTS")
    out.checks += checks.lights_checks(rows)
    out.perf["lights"] = rows
    return out


def bench_env(cfg: Config) -> dict[str, str]:
    """Les réglages de répétition sont retirés de l'environnement en campagne officielle."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("PANDORA_E21F_")}
    return {**env, **(REHEARSAL_BENCH if cfg.rehearsal else {})}


def run_world_bench(cfg: Config, step: str, test: str, ca: str) -> tuple[StepOutput, str]:
    res = procs.run_logged(cargo_cmd("pandora-world", WORLD_BENCH, test), cfg.raw(step) / f"{test}.log", cfg.root, timeout_s=3600,
                           env=bench_env(cfg))
    out = StepOutput([Check(ca, f"banc {test}", verdict(res.returncode == 0), f"code {res.returncode}, {res.elapsed_s:.0f} s", "code 0",
                            detail="" if res.returncode == 0 else res.text.strip()[-300:])])
    return out, res.text


def step_rate(cfg: Config, ctx: Context) -> StepOutput:
    out, text = run_world_bench(cfg, "ca194-debit", "ca194_throughput", checks.RATE_CA)
    rates, build = e21checks.parse_lines(text, "E21F-RATE"), e21checks.parse_lines(text, "E21F-BUILD")
    out.checks += checks.estimate_checks(rates, build)
    out.perf.update({"rates": rates, "build": build})
    return out


def step_latency(cfg: Config, ctx: Context) -> StepOutput:
    out, text = run_world_bench(cfg, "ca193-delai", "ca193_latency", checks.LATENCY_CA)
    rows = e21checks.parse_lines(text, "E21F-LATENCY")
    trials = int(REHEARSAL_BENCH["PANDORA_E21F_TRIALS"]) if cfg.rehearsal else OFFICIAL_TRIALS
    out.checks += checks.latency_checks(rows, trials)
    out.checks.append(Check(checks.LATENCY_CA, "portée de la mesure", INFO, "hôte réel, présentation à 60 Hz", "consigné",
                            detail="ne compte ni la saisie dans l'interface ni la présentation par le GPU"))
    out.perf["latency"] = rows
    return out


STEP_FUNCS = {
    "build": lambda cfg, ctx, head: step_build(cfg, ctx),
    "portable": lambda cfg, ctx, head: q3steps.step_portable(cfg, ctx),
    "probe": lambda cfg, ctx, head: e21steps.step_probe(cfg, ctx, head),
    "demarrage": lambda cfg, ctx, head: step_startup(cfg, ctx),
    "accueil": lambda cfg, ctx, head: step_home(cfg, ctx),
    "e21-reference": lambda cfg, ctx, head: step_scene(cfg, ctx, e21checks.REFERENCE),
    "e21-tight": lambda cfg, ctx, head: step_scene(cfg, ctx, e21checks.TIGHT),
    "memoire": lambda cfg, ctx, head: step_memory(cfg, ctx),
    "ca127-shadows": lambda cfg, ctx, head: step_shadows(cfg, ctx),
    "sources": lambda cfg, ctx, head: step_lights(cfg, ctx),
    "ca194-debit": lambda cfg, ctx, head: step_rate(cfg, ctx),
    "ca193-delai": lambda cfg, ctx, head: step_latency(cfg, ctx),
}
