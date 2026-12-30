"""Étapes de la campagne finale d'E2.2a : images et délai d'E2.1 rejoués tels quels (`e21f`), puis l'avance et les restes."""
from __future__ import annotations

import os
from dataclasses import replace

from harness import contracts
from harness.errors import HarnessError
from harness.results import FAIL, Check, verdict

from q3 import gestures, procs, product
from q3.config import Config
from q3.steps import Context, StepOutput
from e21 import checks as e21checks
from e21f import steps as e21fsteps

from . import checks

REST_BENCH, REST_TEST = "e22a_final_bench", "ca254_throughput_around_a_remnant"
REST_TAG = "E22F-RATE"
REHEARSAL_REST = {"PANDORA_E22F_ROUNDS": "1", "PANDORA_E22F_YEARS": "0.5"}

# Coordonnées dans la zone client 1920 x 1080, relevées sur les captures du produit (A1.5, 1.920 x 1.080, anglais) et recoupées
# sans fenêtre par la mise en page `pandora-ui`. La barre du temps a gagné la ligne « Avancer… » : le cran « 1 an/s » d'E2.1
# (690, 1034) tombe désormais près de ce bouton. Un geste raté donne « aucun saut de date » ou une passe INVALIDE, jamais un PASS.
SPEED_1Y_CLICK = (690, 965)
ADVANCE_CLICK = (705, 1041)
SPAN_10000_CLICK = (426, 171)
SUBMIT_CLICK = (43, 836)
ADVANCE_WAIT_MS, REHEARSAL_ADVANCE_WAIT_MS = 260_000, 260_000     # 178 s mesurées (CA-226), marge de 45 %


def advance_script(wait_ms: int, shot: str) -> str:
    """Ouvre « Avancer… », choisit + 10 000 ans, lance et attend l'arrivée. Caméra de départ, inchangée."""
    steps = ["wait:10000"]
    for x, y in (ADVANCE_CLICK, SPAN_10000_CLICK):
        steps += [f"click:{x}:{y}", "wait:2000"]
    steps += [f"shot:{shot}", f"click:{SUBMIT_CLICK[0]}:{SUBMIT_CLICK[1]}", f"move:{gestures.CURSOR_OVER_VIEW[0]}:{gestures.CURSOR_OVER_VIEW[1]}",
              f"wait:{wait_ms}"]
    return ";".join(steps)


def step_advance(cfg: Config, ctx: Context) -> StepOutput:
    """CA-254 « pendant une avance » : une passe par `scene_passes`, produit seul (monde du produit, 10^4 astéroïdes)."""
    if not ctx.probe_ok:
        return StepOutput([Check(checks.ADVANCE_CA, "sonde du dossier portable", FAIL, detail="étape non jouée")])
    out = StepOutput()
    wait_ms = REHEARSAL_ADVANCE_WAIT_MS if cfg.rehearsal else ADVANCE_WAIT_MS
    min_window = checks.REHEARSAL_MIN_WINDOW_S if cfg.rehearsal else checks.MIN_WINDOW_S
    for k in range(1, cfg.scene_passes + 1):
        d = cfg.raw("e22-avance") / f"pass-{k}"
        d.mkdir(parents=True, exist_ok=True)
        label = f"passe {k}"
        try:
            run = procs.run_product_pass(cfg.portable_exe, [], d, advance_script(wait_ms, str(d / "formulaire.png")),
                                         timeout_s=wait_ms / 1000.0 + 300.0)
            out.checks += product.process_checks("CA-03", label, run)
            frames = contracts.load_frames(d / "frames.csv")
            out.checks += checks.advance_checks(label, frames["t_wall_s"], frames["sim_t_tdb_s"], min_window)
        except (HarnessError, contracts.ContractViolation) as exc:
            out.checks.append(Check(checks.ADVANCE_CA, f"[{label}] exécution", FAIL, detail=str(exc)))
        procs.rest(cfg.rest_s)
    return out


def step_rests(cfg: Config, ctx: Context) -> StepOutput:
    """CA-254 débits autour d'un reste : banc sans rendu `crates/world/tests/e22a_final_bench.rs`."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("PANDORA_E22F_")}
    env = {**env, **(REHEARSAL_REST if cfg.rehearsal else {})}
    res = procs.run_logged(e21fsteps.cargo_cmd("pandora-world", REST_BENCH, REST_TEST), cfg.raw("e22-restes") / "banc.log",
                           cfg.root, timeout_s=3600, env=env)
    out = StepOutput([Check(checks.RESTES_CA, "banc e22a_final_bench", verdict(res.returncode == 0),
                            f"code {res.returncode}, {res.elapsed_s:.0f} s", "code 0",
                            detail="" if res.returncode == 0 else res.text.strip()[-300:])])
    rows = e21checks.parse_lines(res.text, REST_TAG)
    out.checks += checks.rest_checks(rows)
    out.perf["restes"] = rows
    return out


def step_build(cfg: Config, ctx: Context) -> StepOutput:
    """Bancs compilés AVANT le repos."""
    out = e21fsteps.step_build(cfg, ctx)
    if cfg.selected("e22-restes"):
        res = procs.run_logged(e21fsteps.cargo_cmd("pandora-world", REST_BENCH, no_run=True),
                               cfg.raw("build") / f"{REST_BENCH}.log", cfg.root, timeout_s=3600)
        out.checks.append(Check("Q3-build", f"cargo {REST_BENCH}", verdict(res.returncode == 0),
                                f"code {res.returncode}, {res.elapsed_s:.0f} s", "code 0",
                                detail="" if res.returncode == 0 else res.text.strip()[-300:]))
    return out


REUSED = ("portable", "probe", "accueil", "e21-reference", "e21-tight", "ca193-delai")
STEP_FUNCS = {
    **{name: e21fsteps.STEP_FUNCS[name] for name in REUSED},
    "build": lambda cfg, ctx, head: step_build(cfg, ctx),
    "e22-avance": lambda cfg, ctx, head: step_advance(cfg, ctx),
    "e22-restes": lambda cfg, ctx, head: step_rests(cfg, ctx),
}
