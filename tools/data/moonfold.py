"""Lunes repliées : `a_f` et `ΔJ_n` figés sur les états Horizons du 2026-01-01 00:00 TDB (JD 2461041,5).

Définition : `docs/physics/constantes.md` § « Lunes repliées : a_f et ΔJ_n figés » et `lunes-et-aplatissement.md` § 3.5.
`a_f` : demi-grand axe osculateur à deux corps, `1/a = 2/r - v^2/(mu_P + mu_f)` (`mu_P` = GM de la planète seule), vecteur
planétocentrique `w_f - w_P` des états `500@b`. Condition d'emploi `a_f <= 0,5 r_min` (`r_min` : distance du membre le plus proche
à la même date). `ΔJ2 = sum mu_f/(2 mu_P) (a_f/R_ref)^2`, `ΔJ4 = -sum 3 mu_f/(8 mu_P) (a_f/R_ref)^4` sur les lunes retenues, somme
dans l'ordre des numéros NAIF.
"""

from __future__ import annotations

import math
from decimal import Decimal

from .moonspec import ZONALS, System, gm_si

EPOCH_JD_TDB = 2461041.5  # 2026-01-01 00:00 TDB
CONDITION = 0.5  # a_f <= CONDITION * r_min


def _sub(a: list, b: list) -> list:
    return [x - y for x, y in zip(a, b)]


def _norm(v: list) -> float:
    return math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])


def semi_major_axis_m(rel: list, mu_total: float) -> float:
    """Demi-grand axe osculateur (m) d'un vecteur relatif `[x, y, z, vx, vy, vz]` (m, m/s)."""
    r = _norm(rel[:3])
    v2 = rel[3] * rel[3] + rel[4] * rel[4] + rel[5] * rel[5]
    return 1.0 / (2.0 / r - v2 / mu_total)


def fold_constants(system: System, states: dict[str, list], mars_gm: float | None = None) -> dict | None:
    """`a_f`, condition et `ΔJ_n` d'un système ; `None` s'il n'a pas de lune repliée. `states` : `w` de `500@b` à l'époque
    figée pour la planète, les membres et les repliées."""
    if not system.folded:
        return None
    mu_p = gm_si(system.planet.gm_km3)
    r_ref = float(Decimal(ZONALS[system.planet.horizons_id][0]) * 1000)
    w_p = states[system.planet.horizons_id]
    r_min = min(_norm(_sub(states[m.horizons_id], w_p)[:3]) for m in system.members)
    out, dj2, dj4 = [], 0.0, 0.0
    for f in system.folded:
        mu_f = gm_si(f.gm_km3)
        rel = _sub(states[f.horizons_id], w_p)
        a_f = semi_major_axis_m(rel, mu_p + mu_f)
        kept = a_f <= CONDITION * r_min
        d2 = mu_f / (2.0 * mu_p) * (a_f / r_ref) ** 2
        d4 = -3.0 * mu_f / (8.0 * mu_p) * (a_f / r_ref) ** 4
        if kept:
            dj2 += d2
            dj4 += d4
        out.append({"horizons_id": f.horizons_id, "w_minus_planet": rel, "a_f_m": a_f, "a_over_r_min": a_f / r_min,
                    "in_delta_j": kept, "delta_j2": d2 if kept else None, "delta_j4": d4 if kept else None})
    return {"r_min_m": r_min, "r_ref_m": r_ref, "folded": out, "delta_j2": dj2, "delta_j4": dj4}
