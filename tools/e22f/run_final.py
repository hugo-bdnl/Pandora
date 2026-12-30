"""Campagne finale d'E2.2a (spec 006 lot A6 : CA-254), une seule commande, depuis la racine du dépôt :

    $env:PANDORA_MACHINE = "<description de la machine>"         (obligatoire : refus sinon)
    python tools/e22f/run_final.py                                  mesures OFFICIELLES -> measurements/e22a-final/official/
    python tools/e22f/run_final.py --list                           étapes et durée estimée, rien n'est lancé
    python tools/e22f/run_final.py --rehearsal --allow-dirty        répétition courte, NON OFFICIELLE -> measurements/e22a-final/rehearsal/

Protocole : measurements/e22a-final/PROTOCOLE.md. Mêmes refus, codes de sortie et règle « une étape présente n'est jamais
écrasée » que Q3 (`tools/q3/run_q3.py`, dont ce programme réutilise le moteur).
"""
from __future__ import annotations

import sys
from pathlib import Path

if __package__ in (None, ""):  # exécution directe : `python tools/e22f/run_final.py`
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    __package__ = "e22f"

from q3 import gestures, run_q3  # noqa: E402
from q3.config import Config  # noqa: E402
from e21 import run_e21  # noqa: E402

from e22f import steps, summary  # noqa: E402

STEP_ORDER = ("build", "portable", "probe", "accueil", "e21-reference", "e21-tight", "e22-avance", "ca193-delai", "e22-restes")
COMPILE_STEPS = ("build", "portable")
PORTABLE_USERS = ("probe", "accueil", "e21-reference", "e21-tight", "e22-avance")
DEFAULT_PORTABLE = Path(r"D:\Projects\Pandora-portable\Pandora-0.0.0-e22f")


def estimate_s(cfg: Config) -> dict[str, float]:
    """Durée murale estimée par étape (s). Ordres de grandeur d'E2.1 (`official/steps`) ; avance : attente du script."""
    pass_s = gestures.expected_duration_s(cfg.timing, jump=False) + 15.0
    scene_s = cfg.scene_passes * pass_s + (cfg.scene_passes - 1) * cfg.rest_s
    short = cfg.rehearsal
    wait_s = (steps.REHEARSAL_ADVANCE_WAIT_MS if short else steps.ADVANCE_WAIT_MS) / 1000.0
    per = {"build": 600.0, "portable": 480.0, "probe": 30.0, "accueil": 20.0, "e21-reference": scene_s, "e21-tight": scene_s,
           "e22-avance": cfg.scene_passes * (wait_s + 30.0 + cfg.rest_s), "ca193-delai": 60.0 if short else 300.0,
           "e22-restes": 90.0 if short else 420.0}
    if any(cfg.selected(s) for s in STEP_ORDER if s not in COMPILE_STEPS):
        per["repos initial"] = cfg.idle_rest_s + 15.0
    return {k: v for k, v in per.items() if k == "repos initial" or cfg.selected(k)}


SPEC = run_q3.Spec(label="finale d'E2.2a (CA-254)", prog="run_final", order=STEP_ORDER, funcs=steps.STEP_FUNCS,
                   portable_users=PORTABLE_USERS, tracy_step="", compile_steps=COMPILE_STEPS, estimate=estimate_s, summ=summary,
                   campaign_dir=("measurements", "e22a-final"), default_portable=DEFAULT_PORTABLE, doc=__doc__,
                   extra_refusals=run_e21.untracked_refusals)


def main(argv: list[str] | None = None) -> int:
    # Passes des scènes E2.1 : mêmes gestes, sauf le cran « 1 an/s », déplacé par la barre du temps d'E2.2a.
    gestures.SPEED_1Y_CLICK = steps.SPEED_1Y_CLICK
    return run_q3.main(argv, SPEC)


if __name__ == "__main__":
    sys.exit(main())
