"""Génère `scene-e12.json` : les 12 lunes et les aplatissements d'E1.2 ajoutés à la scène `r1` (lot 4c, point I-5).

Entrées (dépôt, lecture seule) : `data/bodies/subsystems.json` (GM, rayons, pck00011) et `data/ephemeris-subsystems/2026.json`
(états Horizons relatifs au centroïde du système, 2026-01-01 00:00 TDB = époque de `scene-r1.json`). Usage, depuis la racine :
`python crates/lab/fixtures/gen_e12.py`. Bibliothèque standard seulement.
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
R1_EPOCH_TDB_S = 820497600.0
PARENT = {"5": "jupiter", "6": "saturn", "7": "uranus", "8": "neptune", "9": "pluto"}
SYSTEM_OF_PLANET = {"599": "jupiter", "699": "saturn", "799": "uranus", "899": "neptune", "999": "pluto"}


def main() -> None:
    subs = json.loads((ROOT / "data/bodies/subsystems.json").read_text(encoding="utf-8"))
    grid = json.loads((ROOT / "data/ephemeris-subsystems/2026.json").read_text(encoding="utf-8"))
    r1 = json.loads((ROOT / "crates/lab/fixtures/scene-r1.json").read_text(encoding="utf-8"))
    assert float(grid["first_epoch_tdb_s"]) == R1_EPOCH_TDB_S == r1["epochTdbS"]
    state0 = {b["horizons_id"]: b["states"][0] for b in grid["bodies"]}
    moons, shapes = [], []
    for system in subs["systems"]:
        planet = SYSTEM_OF_PLANET.get(system["planet_horizons_id"])
        for hid in system["member_horizons_ids"]:
            body = next(b for b in subs["bodies"] if b["horizons_id"] == hid)
            rho_m, rho_p = state0[hid], state0[system["planet_horizons_id"]]
            moons.append({
                "id": body["name"].lower(), "name": body["name"], "horizonsId": hid, "parent": planet,
                "gmM3PerS2": body["gm_m3_per_s2"]["value"], "radiusM": body["radius_m"]["value"],
                "relPositionM": [a - b for a, b in zip(rho_m[:3], rho_p[:3])],
                "relVelocityMPerS": [a - b for a, b in zip(rho_m[3:], rho_p[3:])],
            })
    radius_of = {b["id"]: b["radiusM"] for b in r1["bodies"]}
    flat = [(b["name"].lower(), b) for b in subs["bodies"] if b.get("shape")] + [(k, subs[k]) for k in ("earth", "mercury")]
    for sid, b in flat:
        a, c = b["shape"]["equatorial_m"]["value"], b["shape"]["polar_m"]["value"]
        if a != c:
            shapes.append({"id": sid, "equatorialM": a, "polarM": c, "referenceRadiusM": radius_of[sid]})
    out = {
        "formatVersion": 1, "name": "e12 (r1 + 12 lunes + aplatissements pck00011)", "epochTdbS": R1_EPOCH_TDB_S,
        "moons": moons, "shapes": shapes,
        "provenance": {"generator": "crates/lab/fixtures/gen_e12.py",
                       "sources": ["data/bodies/subsystems.json (GM, rayons, pck00011 BODY*_RADII)",
                                   "data/ephemeris-subsystems/2026.json (Horizons, rho_lune - rho_planète au premier nœud)"],
                       "note": "états relatifs à la planète à l'époque ; le lab propage chaque lune sur une orbite circulaire de substitution "
                               "(vitesse angulaire de l'époque), suffisante pour mesurer le COÛT de rendu, pas une éphéméride."},
    }
    (ROOT / "crates/lab/fixtures/scene-e12.json").write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    print(len(moons), "lunes,", len(shapes), "formes")


main()
