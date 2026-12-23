"""Étapes du banc d'entrée d'E2.1. Réutilise le moteur de Q3 (construction du portable, sonde, passes pilotées) et les contrôles de
contenu de 4c ; ajoute les deux scènes et le banc de coût d'un pas."""
from __future__ import annotations

import os
from dataclasses import replace

from harness import contracts
from harness.results import FAIL, Check, verdict

from q3 import procs, product
from q3 import steps as q3steps
from q3.config import Config
from q3.steps import Context, StepOutput
from q4c import checks as q4checks

from . import checks

SCENE_ARG = "--e21-scene"
BENCH_FILTER = "binary(e21_step_cost)"
# Répétition : la scène sans saut de date est plus courte que celle de Q3 ; chauffe et fenêtre raccourcies d'autant.
REHEARSAL_WARMUP_S, REHEARSAL_MIN_WINDOW_S = 3.0, 4.0
# La fin de la répétition de Q3 (1,5 + 1 s) coupe le vol vers Saturne (au plus 6 s) : l'arrivée ne serait jamais contrôlée.
REHEARSAL_TAIL_MS = 8_000


def scene_step(scene: checks.Scene) -> str:
    return f"e21-{scene.name}"


def bench_cmd(no_run: bool = False) -> list[str]:
    cmd = ["cargo", "nextest", "run", "-p", "pandora-app", "--release", "--locked"]
    if no_run:
        return [*cmd, "--no-run"]
    return [*cmd, "--run-ignored", "ignored-only", "--test-threads", "1", "--no-capture", "-E", BENCH_FILTER]


def step_build(cfg: Config, ctx: Context) -> StepOutput:
    """Binaire du banc de coût, compilé AVANT le repos (le produit est compilé par l'étape `portable`)."""
    if not cfg.selected("e21-cost"):
        return StepOutput()
    res = procs.run_logged(bench_cmd(no_run=True), cfg.raw("build") / "banc.log", cfg.root, timeout_s=3600)
    return StepOutput([Check("Q3-build", "cargo banc de coût", verdict(res.returncode == 0), f"code {res.returncode}, {res.elapsed_s:.0f} s",
                             "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:])])


def step_probe(cfg: Config, ctx: Context, head: str) -> StepOutput:
    """Sonde de Q3, puis contenu d'E1.2 du portable (26 corps, 12 lunes, textures) : la base de la scène de référence."""
    out = q3steps.step_probe(cfg, ctx, head)
    content = [q4checks.e12_content_check(cfg.portable / "data"),
               *q4checks.moon_texture_checks(cfg.root, cfg.portable / "assets" / "textures", procs.sha256_file)]
    out.checks += [replace(c, ca="Q3-portable") for c in content]
    ctx.probe_ok = ctx.probe_ok and all(c.status != FAIL for c in out.checks)
    return out


def step_scene(cfg: Config, ctx: Context, scene: checks.Scene) -> StepOutput:
    step = scene_step(scene)
    if not ctx.probe_ok:
        return StepOutput([Check(ca, "sonde du dossier portable", FAIL, detail="sonde absente ou en échec : étape non jouée")
                           for ca in (*scene.cas, checks.FLUIDITY_CA)])
    if cfg.rehearsal:
        cfg = replace(cfg, warmup_s=REHEARSAL_WARMUP_S, min_window_s=REHEARSAL_MIN_WINDOW_S,
                      timing=replace(cfg.timing, tail_wait_ms=REHEARSAL_TAIL_MS))
    out = StepOutput()
    stop: list[str] = []
    # Sans saut de date : un saut reconstruirait le monde du jeu de données SANS les astres ; l'option démarre en 1980.
    dirs = q3steps.run_passes(cfg, step, cfg.portable_exe, cfg.scene_passes, [SCENE_ARG, scene.name], False, True, out.checks,
                              scene.image_ca, jump=False, abort=stop)
    out.abort = "; ".join(stop)
    passes = q3steps.analyze_dirs(dirs, cfg, out, scene.image_ca, scene=True)
    # Plantage, geste refusé ou sortie illisible : Q3 ne les porte que sur un CA ; ils valent pour le débit aussi.
    out.checks += [replace(c, ca=scene.rate_ca) for c in out.checks if c.ca == scene.image_ca]
    traces = {}
    for p, d in ((p, cfg.raw(step) / f"pass-{p.label.rsplit(' ', 1)[-1]}") for p in passes):
        try:
            traces[p.label] = checks.load_trace(d)
        except contracts.ContractViolation as exc:
            out.checks.append(Check(checks.FLUIDITY_CA, f"[{scene.name}, {p.label}] frames.csv", FAIL, detail=str(exc)))
    out.checks += checks.scene_checks(scene, passes, cfg.scene_passes, cfg.min_window_s, traces)
    out.checks += [replace(c, ca=ca) for ca in scene.cas for c in q4checks.pass_shadow_checks(cfg.raw(step))]
    out.perf["passes"] = [{"label": p.label, **p.stats, "yearsPerS": p.years_per_s, "longFrames": p.long_frames,
                           "cranWallS": p.cran_wall_s, "e21Scene": p.run.get("e21Scene")} for p in passes]
    return out


def step_cost(cfg: Config, ctx: Context) -> StepOutput:
    """Banc sans rendu (`crates/app/tests/e21_step_cost.rs`) : pas par an et coût d'un pas, trois configurations."""
    env = {**os.environ, "PANDORA_E21_COST_ROUNDS": "1" if cfg.rehearsal else "3", "PANDORA_E21_COST_YEARS": "0.5" if cfg.rehearsal else "3"}
    res = procs.run_logged(bench_cmd(), cfg.raw("e21-cost") / "e21_step_cost.log", cfg.root, timeout_s=3600, env=env)
    out = StepOutput([Check(checks.COST_CA, "banc e21_step_cost (contrôle bloc contre monde compris)", verdict(res.returncode == 0),
                            f"code {res.returncode}, {res.elapsed_s:.0f} s", "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:])])
    block, world = checks.parse_lines(res.text, checks.BLOCK_TAG), checks.parse_lines(res.text, checks.WORLD_TAG)
    out.checks += checks.cost_checks(block, world)
    out.perf.update({"block": block, "world": world})
    return out


STEP_FUNCS = {
    "build": lambda cfg, ctx, head: step_build(cfg, ctx),
    "portable": lambda cfg, ctx, head: q3steps.step_portable(cfg, ctx),
    "probe": lambda cfg, ctx, head: step_probe(cfg, ctx, head),
    scene_step(checks.REFERENCE): lambda cfg, ctx, head: step_scene(cfg, ctx, checks.REFERENCE),
    scene_step(checks.TIGHT): lambda cfg, ctx, head: step_scene(cfg, ctx, checks.TIGHT),
    "e21-cost": lambda cfg, ctx, head: step_cost(cfg, ctx),
}
