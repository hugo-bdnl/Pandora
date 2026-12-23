"""Banc d'entrée d'E2.1 (CA-169), une seule commande, depuis la racine du dépôt :

    $env:PANDORA_MACHINE = "<description de la machine>"         (obligatoire : refus sinon)
    python tools/e21/run_e21.py                                    mesures OFFICIELLES -> measurements/e21-entree/official/
    python tools/e21/run_e21.py --list                             étapes et durée estimée, rien n'est lancé
    python tools/e21/run_e21.py --rehearsal --allow-dirty          répétition courte, NON OFFICIELLE -> measurements/e21-entree/rehearsal/

Protocole : measurements/e21-entree/PROTOCOLE.md. Mêmes refus, mêmes codes de sortie et même règle « une étape présente n'est jamais
écrasée » que Q3 (`tools/q3/run_q3.py`, dont ce programme réutilise le moteur).
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

if __package__ in (None, ""):  # exécution directe : `python tools/e21/run_e21.py`
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    __package__ = "e21"

from q3 import gestures, run_q3  # noqa: E402
from q3.config import Config  # noqa: E402

from e21 import checks, steps, summary  # noqa: E402

SCENE_STEPS = tuple(steps.scene_step(s) for s in checks.SCENES)
STEP_ORDER = ("build", "portable", "probe", *SCENE_STEPS, "e21-cost")
COMPILE_STEPS = ("build", "portable")
PORTABLE_USERS = ("probe", *SCENE_STEPS)
DEFAULT_PORTABLE = Path(r"D:\Projects\Pandora-portable\Pandora-0.0.0-e21")   # distinct de celui de 4c (preuve archivée)


SOURCE_DIRS = ("crates", "data", "assets", "tools")


def untracked_refusals(cfg: Config) -> list[str]:
    """Un fichier non suivi sous ces dossiers entre dans le binaire sans `-dirty` : la mesure porterait sur un commit incomplet."""
    out = subprocess.run(["git", "-C", str(cfg.root), "-c", "core.quotepath=off", "ls-files", "--others", "--exclude-standard", "--",
                          *SOURCE_DIRS], capture_output=True, text=True, encoding="utf-8", errors="replace")
    if out.returncode != 0:
        return ["fichiers non suivis : git ne répond pas"]
    files = out.stdout.splitlines()
    if not files:
        return []
    return [f"{len(files)} fichier(s) non suivi(s) sous {', '.join(SOURCE_DIRS)} (commiter ou retirer) : " + ", ".join(files[:5])]


def estimate_s(cfg: Config) -> dict[str, float]:
    """Durée murale estimée par étape (s) ; compilation et banc : ordres de grandeur."""
    pass_s = gestures.expected_duration_s(cfg.timing, jump=False) + 15.0
    scene_s = cfg.scene_passes * pass_s + (cfg.scene_passes - 1) * cfg.rest_s
    per = {"build": 600.0, "portable": 480.0, "probe": 30.0, **{s: scene_s for s in SCENE_STEPS},
           "e21-cost": 60.0 if cfg.rehearsal else 240.0}
    if any(cfg.selected(s) for s in STEP_ORDER if s not in COMPILE_STEPS):
        per["repos initial"] = cfg.idle_rest_s + 15.0
    return {k: v for k, v in per.items() if k == "repos initial" or cfg.selected(k)}


SPEC = run_q3.Spec(label="CA-169 (banc d'entrée d'E2.1)", prog="run_e21", order=STEP_ORDER, funcs=steps.STEP_FUNCS,
                   portable_users=PORTABLE_USERS, tracy_step="", compile_steps=COMPILE_STEPS, estimate=estimate_s, summ=summary,
                   campaign_dir=("measurements", "e21-entree"), default_portable=DEFAULT_PORTABLE, doc=__doc__,
                   extra_refusals=untracked_refusals)


def main(argv: list[str] | None = None) -> int:
    return run_q3.main(argv, SPEC)


if __name__ == "__main__":
    sys.exit(main())
