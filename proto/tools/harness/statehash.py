"""Hachage d'état D7 et chargement de JSON / scène."""
from __future__ import annotations

import hashlib
import json
import struct
from pathlib import Path
from typing import Any

from .errors import ContractViolation, HarnessError


def load_json(path: str | Path) -> Any:
    try:
        with open(path, encoding="utf-8") as fh:
            return json.load(fh)
    except (OSError, ValueError) as exc:
        raise HarnessError(f"JSON illisible: {path} ({exc})") from exc


def scene_gm(scene: dict) -> list[tuple[str, float]]:
    """[(id, GM)] dans l'ordre de la scène."""
    return [(b["id"], float(b["gmM3PerS2"])) for b in scene["bodies"]]


def state_hash(t_tdb_s: float, bodies: list[dict], gm_in_order: list[tuple[str, float]]) -> str:
    """D7 : SHA-256 des octets LE de t, puis pour chaque corps (ordre de la scène) x,y,z,vx,vy,vz,GM (f64)."""
    if [b["id"] for b in bodies] != [i for i, _ in gm_in_order]:
        raise ContractViolation("ordre ou ensemble des corps différent de la scène")
    m = hashlib.sha256(struct.pack("<d", float(t_tdb_s)))
    for b, (_, gm) in zip(bodies, gm_in_order):
        m.update(struct.pack("<7d", *b["positionM"], *b["velocityMPerS"], gm))
    return m.hexdigest()
