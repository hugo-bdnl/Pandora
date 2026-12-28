"""Références DE441 de CA-225 (TOL-97) : écrit crates/world/tests/fixtures/e22a/de441_advance.csv.

    python measurements/e22a-avance/refs.py

Horizons : vecteurs géométriques, centre 500@0, repère ICRF, TDB, km et km/s (tools/data/horizons.py), convertis en m et
m/s. Cache .cache/horizons : sans lui, les requêtes sont refaites. Ne lit jamais le simulateur.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "measurements" / "e22-entree"))
import e22_long_horizon as entree  # noqa: E402

OUT = ROOT / "crates/world/tests/fixtures/e22a/de441_advance.csv"
JD_2026 = 2461041.5  # 2026-01-01 00:00 TDB
STARTS = {1976: (entree.JD_1976, [600, 1000, 8000]), 2026: (JD_2026, [600, 1000])}
BODIES = ["10", "199", "299", "399", "301", "4", "5", "6", "7", "8", "9"]


def main():
    client = entree.client()
    gm = {b["horizons_id"]: b["gm_m3_per_s2"]["value"] for b in entree.bodies()}
    lines = [
        "# DE441, API Horizons : EPHEM_TYPE=VECTORS, CENTER=500@0, REF_SYSTEM=ICRF, REF_PLANE=FRAME, VEC_CORR=NONE,",
        "# TIME_TYPE=TDB ; SI (m, m/s). Corps 4 à 9 : barycentres de système. Instants : départ (1er janvier 00:00 TDB) +",
        "# 365,25 j x annees. Écrit par measurements/e22a-avance/refs.py, lu le 2026-12-28.",
        "# gm_m3_per_s2 : data/bodies/bodies.json.",
        "depart;corps;annees;gm_m3_per_s2;x_m;y_m;z_m;vx_m_s;vy_m_s;vz_m_s",
    ]
    for start, (jd0, years) in STARTS.items():
        for body in BODIES:
            states = entree.reference(client, body, jd0, years)
            for y in years:
                lines.append(";".join([str(start), body, str(y), repr(gm[body]), *map(repr, states[y])]))
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(lines) - 5} états, {client.network_requests} requêtes réseau")


if __name__ == "__main__":
    main()
