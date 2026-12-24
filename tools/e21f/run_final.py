"""Campagne finale d'E2.1 (spec 005 lot 6 : CA-192, CA-193, CA-194), une seule commande, depuis la racine du dépôt :

    $env:PANDORA_MACHINE = "<description de la machine>"         (obligatoire : refus sinon)
    python tools/e21f/run_final.py                                  mesures OFFICIELLES -> measurements/e21-final/official/
    python tools/e21f/run_final.py --list                           étapes et durée estimée, rien n'est lancé
    python tools/e21f/run_final.py --rehearsal --allow-dirty        répétition courte, NON OFFICIELLE -> measurements/e21-final/rehearsal/

Protocole : measurements/e21-final/PROTOCOLE.md. Mêmes refus, codes de sortie et règle « une étape présente n'est jamais
écrasée » que Q3 (`tools/q3/run_q3.py`, dont ce programme réutilise le moteur).
"""
from __future__ import annotations

import sys
from pathlib import Path

if __package__ in (None, ""):  # exécution directe : `python tools/e21f/run_final.py`
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    __package__ = "e21f"

from q3 import gestures, run_q3  # noqa: E402
from q3.config import Config  # noqa: E402
from e21 import run_e21  # noqa: E402

from e21f import steps, summary  # noqa: E402

STEP_ORDER = ("build", "portable", "probe", "demarrage", "accueil", "e21-reference", "e21-tight", "memoire", "ca127-shadows",
              "sources", "ca194-debit", "ca193-delai")
COMPILE_STEPS = ("build", "portable")
PORTABLE_USERS = ("probe", "demarrage", "accueil", "e21-reference", "e21-tight", "memoire")
DEFAULT_PORTABLE = Path(r"D:\Projects\Pandora-portable\Pandora-0.0.0-e21f")   # ceux de 4c et du banc d'entrée restent intacts


def estimate_s(cfg: Config) -> dict[str, float]:
    """Durée murale estimée par étape (s). Passes : durée du geste ; compilations et bancs : ordres de grandeur."""
    pass_s = gestures.expected_duration_s(cfg.timing, jump=False) + 15.0
    scene_s = cfg.scene_passes * pass_s + (cfg.scene_passes - 1) * cfg.rest_s
    short = cfg.rehearsal
    per = {"build": 600.0, "portable": 480.0, "probe": 30.0,
           "demarrage": (cfg.startup_reps + steps.PHASE_RUNS) * (8.0 + cfg.rest_s), "accueil": 20.0,
           "e21-reference": scene_s, "e21-tight": scene_s,
           "memoire": 2 * cfg.memory_passes * (pass_s + 10.0 + cfg.rest_s),
           "ca127-shadows": 480.0, "sources": 60.0, "ca194-debit": 60.0 if short else 240.0, "ca193-delai": 60.0 if short else 300.0}
    if any(cfg.selected(s) for s in STEP_ORDER if s not in COMPILE_STEPS):
        per["repos initial"] = cfg.idle_rest_s + 15.0
    return {k: v for k, v in per.items() if k == "repos initial" or cfg.selected(k)}


SPEC = run_q3.Spec(label="finale d'E2.1 (CA-192 à CA-194)", prog="run_final", order=STEP_ORDER, funcs=steps.STEP_FUNCS,
                   portable_users=PORTABLE_USERS, tracy_step="", compile_steps=COMPILE_STEPS, estimate=estimate_s, summ=summary,
                   campaign_dir=("measurements", "e21-final"), default_portable=DEFAULT_PORTABLE, doc=__doc__,
                   extra_refusals=run_e21.untracked_refusals)


def main(argv: list[str] | None = None) -> int:
    return run_q3.main(argv, SPEC)


if __name__ == "__main__":
    sys.exit(main())
