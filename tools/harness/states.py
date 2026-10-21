"""Comparaison d'états : écart de position par corps entre deux états, séries de hachages, hachage D7.

Format d'un état (celui de la sortie `pandora-sim run` du prototype, repris par `sim-cli`) :
  {"tTdbS": float, "bodies": [{"id": str, "positionM": [x,y,z], "velocityMPerS": [vx,vy,vz]}], "stateSha256": "<hex>"}
Les tolérances viennent de docs/physics/tolerances.md et sont passées par l'appelant : aucune n'est codée ici.
"""
from __future__ import annotations

import hashlib
import json
import math
import struct
from pathlib import Path
from typing import Any

from .errors import ContractViolation, HarnessError
from .results import Check, verdict


def load_json(path: str | Path) -> Any:
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise HarnessError(f"JSON illisible: {path} ({exc})") from exc


def state_hash(t_tdb_s: float, bodies: list[dict], gm_in_order: list[tuple[str, float]]) -> str:
    """D7 : SHA-256 des octets LE de t, puis pour chaque corps (ordre de la scène) x,y,z,vx,vy,vz,GM (f64)."""
    if [b["id"] for b in bodies] != [i for i, _ in gm_in_order]:
        raise ContractViolation("ordre ou ensemble des corps différent de la scène")
    m = hashlib.sha256(struct.pack("<d", float(t_tdb_s)))
    for b, (_, gm) in zip(bodies, gm_in_order):
        m.update(struct.pack("<7d", *b["positionM"], *b["velocityMPerS"], gm))
    return m.hexdigest()


def _validate(state: dict) -> None:
    """Au moins 1 corps, `id` uniques, positionM et velocityMPerS à 3 composantes finies, tTdbS fini."""
    bodies = state.get("bodies")
    if not isinstance(bodies, list) or not bodies:
        raise ContractViolation("état sans corps")
    if not isinstance(state.get("tTdbS"), (int, float)) or not math.isfinite(state["tTdbS"]):
        raise ContractViolation("tTdbS manquant ou non fini")
    ids = [b.get("id") for b in bodies]
    if len(set(ids)) != len(ids):
        raise ContractViolation(f"id de corps en double: {ids}")
    for b in bodies:
        for k in ("positionM", "velocityMPerS"):
            v = b.get(k)
            if not (isinstance(v, list) and len(v) == 3 and all(isinstance(x, (int, float)) and math.isfinite(x) for x in v)):
                raise ContractViolation(f"corps {b.get('id')}: {k} doit avoir 3 composantes finies")


def _by_id(state: dict) -> dict[str, dict]:
    _validate(state)
    return {b["id"]: b for b in state["bodies"]}


def _dist(a: list[float], b: list[float]) -> float:
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)))


def position_errors_m(state: dict, ref: dict) -> dict[str, float]:
    """Écart de position (m) par corps. Mêmes instants et mêmes corps exigés (sinon ContractViolation)."""
    _validate(state)
    _validate(ref)
    if state["tTdbS"] != ref["tTdbS"]:
        raise ContractViolation(f"instants différents: {state['tTdbS']!r} contre {ref['tTdbS']!r}")
    a, b = _by_id(state), _by_id(ref)
    if list(a) != list(b):
        raise ContractViolation(f"corps différents: {list(a)} contre {list(b)}")
    return {k: _dist(a[k]["positionM"], b[k]["positionM"]) for k in a}


def check_positions(state: dict, ref: dict, limit_m: float, ca: str, tol: str, label: str = "") -> Check:
    """Écart de position maximal <= limit_m (tolérance citée de docs/physics/tolerances.md, identifiant `tol`)."""
    name = f"écart de position max{' ' + label if label else ''}"
    try:
        errs = position_errors_m(state, ref)
    except ContractViolation as exc:
        return Check(ca, name, "FAIL", "", f"<= {limit_m:g} m", tol, str(exc))
    worst = max(errs, key=errs.get)
    return Check(ca, name, verdict(errs[worst] <= limit_m), f"{errs[worst]:.6g} m ({worst})", f"<= {limit_m:g} m", tol,
                 data={"perBody": errs})


def check_hashes(samples: list[dict], gm_in_order: list[tuple[str, float]]) -> Check:
    """Cohérence interne : stateSha256 de chaque état = D7 recalculé depuis les corps publiés."""
    if not samples:
        return Check("D7", "stateSha256 = SHA-256 recalculé", "FAIL", "aucun état", ">= 1 état")
    bad = [i for i, s in enumerate(samples) if state_hash(s["tTdbS"], s["bodies"], gm_in_order) != s["stateSha256"]]
    return Check("D7", "stateSha256 = SHA-256 recalculé", verdict(not bad), f"{len(bad)} état(s) incohérent(s)", "0",
                 detail=f"indices {bad[:5]}" if bad else "")


def compare_hash_series(a: list[dict], b: list[dict]) -> tuple[bool, str]:
    """Deux séries d'états : mêmes instants et mêmes hachages à chaque indice (déterminisme)."""
    if not a or not b:
        return False, "série vide : rien n'est prouvé"
    if len(a) != len(b):
        return False, f"{len(a)} états contre {len(b)}"
    for i, (x, y) in enumerate(zip(a, b)):
        if x["tTdbS"] != y["tTdbS"] or x["stateSha256"] != y["stateSha256"]:
            return False, f"premier écart à l'état {i} (t={x['tTdbS']})"
    return True, f"{len(a)} états identiques"
