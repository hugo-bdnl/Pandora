"""Chemins et lanceurs communs aux tests du harnais."""
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TOOLS = HERE.parents[1]
REPO = HERE.parents[3]
SHARED = REPO / "proto" / "shared"
SCENES = SHARED / "data" / "scenes"
REF = SHARED / "reference" / "ts"
CATALOG = SHARED / "assets" / "catalog" / "hyg-subset.csv"
FAKE_SIM = [sys.executable, str(HERE / "fake_sim.py")]
FAKE_APP = [sys.executable, str(HERE / "fake_app.py")]


def set_env(**kw):
    """Positionne l'environnement de processus (hérité par les fakes) ; renvoie l'ancien pour restauration."""
    old = {k: os.environ.get(k) for k in kw}
    for k, v in kw.items():
        if v is None:
            os.environ.pop(k, None)
        else:
            os.environ[k] = v
    return old


def fake_env(mode="ok", variant="rs", **extra):
    env = dict(PANDORA_FAKE_MODE=mode, PANDORA_FAKE_VARIANT=variant, PANDORA_FAKE_REF_DIR=str(REF),
               PANDORA_FAKE_CATALOG=str(CATALOG), PANDORA_FAKE_STARTUP="0.05")
    env.update(extra)
    return set_env(**env)
