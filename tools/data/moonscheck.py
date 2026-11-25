"""Contrôle de cohérence du lot 0c avec le banc B0 (`measurements/b0/data/horizons-500b.json`, lu seulement).

Le banc B0 a extrait, avec la même recette (`CENTER='500@b'`, états bruts `w` depuis le barycentre du système), trois époques
par `TLIST` : T0 (nœud de la grille journalière) et deux époques hors grille (T0 + 365,25 j et T0 + 3652,5 j, à 18:00 et 12:00).
`run` compare : T0 contre la grille journalière extraite (même cache) ; les deux autres contre une requête `TLIST` de la même
recette, faite par ce client (les nœuds n'y sont pas).
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Callable

from .ephemeris import FIRST_YEAR, LAST_YEAR, jd_of_jan_1
from .horizons import Client, request_url
from .moons import Series, fetch_series
from .moonspec import all_requests

GetState = Callable[[str, float], list]


def _entries(b0: dict):
    for system in b0["systems"].values():
        for group in ("members", "folded"):
            yield from system[group].items()


def compare(b0: dict, get_state: GetState) -> dict:
    """Écart maximal (m, m/s) entre les états de B0 et `get_state(horizons_id, jd)`, par corps et au total."""
    bodies: dict[str, dict] = {}
    for hid, entry in _entries(b0):
        pos = vel = 0.0
        for row in entry["rows"]:
            mine = get_state(hid, row["jd_tdb"])
            theirs = row["state_m"]
            pos = max(pos, *(abs(a - b) for a, b in zip(mine[:3], theirs[:3])))
            vel = max(vel, *(abs(a - b) for a, b in zip(mine[3:], theirs[3:])))
        bodies[hid] = {"epochs": len(entry["rows"]), "max_position_m": pos, "max_velocity_m_per_s": vel}
    return {"bodies": bodies, "max_position_m": max(b["max_position_m"] for b in bodies.values()),
            "max_velocity_m_per_s": max(b["max_velocity_m_per_s"] for b in bodies.values())}


def run(client: Client, b0_path: Path, first_year: int = FIRST_YEAR, last_year: int = LAST_YEAR) -> dict:
    b0 = json.loads(b0_path.read_text(encoding="utf-8"))
    centres = {command: (centre, role) for command, centre, role in all_requests()}
    rows_of = dict(_entries(b0))
    first_jd = jd_of_jan_1(first_year)
    daily: dict[str, Series] = {}
    tlist: dict[str, dict[float, list]] = {}

    def get_state(hid: str, jd: float) -> list:
        centre, role = centres[hid]
        node = jd - first_jd
        if node == int(node):
            if hid not in daily:
                daily[hid] = fetch_series(client, hid, centre, role, first_year, last_year)
            return daily[hid].states[int(node)]
        if hid not in tlist:
            offgrid = [e["jd_tdb"] for e in rows_of[hid]["rows"] if (e["jd_tdb"] - first_jd) % 1.0 != 0.0]
            table = client.table(request_url(hid, centre, TLIST=" ".join(repr(j) for j in offgrid)))
            if [r.jd_tdb for r in table.rows] != offgrid:
                raise ValueError(f"{hid}@{centre} : époques TLIST reçues {[r.jd_tdb for r in table.rows]}")
            tlist[hid] = {r.jd_tdb: r.state_si for r in table.rows}
        return tlist[hid][jd]

    return compare(b0, get_state)
