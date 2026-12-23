"""Campagne de performance du lot 4c d'E1.2 (CA-150 à CA-159, CA-127, CA-96), une seule commande, depuis la racine du dépôt :

    $env:PANDORA_MACHINE = "<description de la machine>"         (obligatoire : refus sinon)
    python tools/q4c/run_q4c.py                                    mesures OFFICIELLES -> measurements/4c/official/
    python tools/q4c/run_q4c.py --list                             étapes et durée estimée, rien n'est lancé
    python tools/q4c/run_q4c.py --rehearsal                        répétition courte, NON OFFICIELLE -> measurements/4c/rehearsal/<horodatage>/

Procédure, seuils, durées, gestes manuels et points d'instrumentation : measurements/4c/PROTOCOLE.md. Mêmes refus, mêmes codes de
sortie et même règle « une étape présente n'est jamais écrasée » que Q3 (`tools/q3/run_q3.py`, dont ce programme réutilise le moteur).
"""
from __future__ import annotations

import sys
from pathlib import Path

if __package__ in (None, ""):  # exécution directe : `python tools/q4c/run_q4c.py`
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    __package__ = "q4c"

from q3 import gestures as q3gestures  # noqa: E402
from q3 import run_q3  # noqa: E402
from q3.config import Config  # noqa: E402

from q4c import shots, steps, summary  # noqa: E402

STEP_ORDER = ("build", "portable", "probe", "ca153-startup", "ca150-scene", "ca154-memory", "ca150-tracy", "lab-path", "ca152-shots",
              "ca158-load", "ca127-shadows", "suivis-render", "ca96-publish", "ca159-latency", "ca157-rate", "ca156-testmass")
COMPILE_STEPS = ("build", "portable")
PORTABLE_USERS = ("probe", "ca153-startup", "ca150-scene", "ca154-memory", "ca152-shots", "ca158-load")   # étapes qui lancent le portable
DEFAULT_PORTABLE = Path(r"D:\Projects\Pandora-portable\Pandora-0.0.0-4c")   # reconstruit par l'étape portable (hook --load-scene compris)
PERF_STEPS = tuple(s for s in STEP_ORDER if s not in COMPILE_STEPS)
# Durées estimées des bancs cargo (min, mesurées sur les sorties de 2a, 2c, 1d, 1e et p6 ; à recaler à la première campagne)
BENCH_ESTIMATE_S = {"ca127-shadows": 480.0, "suivis-render": 150.0, "ca96-publish": 90.0, "ca159-latency": 420.0, "ca157-rate": 420.0,
                    "ca156-testmass": 180.0}
# ca159-latency : un hôte neuf par classe (3 x 20 essais ; ~6 min d'essais + 3 x ~20 s de monde et de chauffe = 7 min) ; si le monde ne tient pas
# 1 an/s chaque essai attend son délai de 10 s : 60 x 10 s + 3 x 30 s, jusqu'à ~12 min.


def estimate_s(cfg: Config) -> dict[str, float]:
    """Durée murale estimée par étape (s). Les étapes de produit reprennent les formules de Q3 ; la compilation est un ordre de grandeur."""
    scene_s = q3gestures.expected_duration_s(cfg.timing) + 15.0
    shot_timing = shots.REHEARSAL if cfg.rehearsal else shots.OFFICIAL
    per = {
        "build": 900.0, "portable": 480.0, "probe": 30.0,
        "ca153-startup": cfg.startup_reps * 4.0 + (cfg.startup_reps - 1) * cfg.rest_s,
        "ca150-scene": cfg.scene_passes * scene_s + (cfg.scene_passes - 1) * cfg.rest_s,
        "ca154-memory": cfg.memory_passes * (scene_s + 10.0) + (cfg.memory_passes - 1) * cfg.rest_s,
        "ca150-tracy": scene_s + 30.0,
        # `path` r1 (référence B de CA-151) puis `path --scene e12` (CA-152) : deux séries de passes, repos entre les passes et entre les séries
        "lab-path": 2 * cfg.lab_passes * (cfg.path_duration_s + cfg.lab_warmup_s + 15.0) + (2 * cfg.lab_passes - 1) * cfg.rest_s,
        "ca152-shots": len(shots.PLANETS) * (shots.expected_duration_s(shot_timing) + 20.0) + (len(shots.PLANETS) - 1) * cfg.rest_s,
        "ca158-load": cfg.scene_passes * (q3gestures.expected_duration_s(cfg.timing, jump=False) + 15.0 + cfg.rest_s)
        + cfg.bench_reps * (cfg.bench_years * 3.0 + cfg.rest_s) + cfg.bench_years * 18.0 + cfg.lab_duration_s + cfg.lab_warmup_s + 30.0,
    }
    scale = 0.25 if cfg.rehearsal else 1.0
    per.update({k: v * scale for k, v in BENCH_ESTIMATE_S.items()})
    if any(cfg.selected(s) for s in PERF_STEPS):
        per["repos initial"] = cfg.idle_rest_s + 15.0
    return {k: v for k, v in per.items() if k == "repos initial" or cfg.selected(k)}


SPEC = run_q3.Spec(label="4c d'E1.2", prog="run_q4c", order=STEP_ORDER, funcs=steps.STEP_FUNCS, portable_users=PORTABLE_USERS,
                   tracy_step="ca150-tracy", compile_steps=COMPILE_STEPS, estimate=estimate_s, summ=summary,
                   campaign_dir=("measurements", "4c"), default_portable=DEFAULT_PORTABLE, doc=__doc__)


def main(argv: list[str] | None = None) -> int:
    return run_q3.main(argv, SPEC)


if __name__ == "__main__":
    sys.exit(main())
