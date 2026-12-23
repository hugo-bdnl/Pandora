"""Recoupement de la capture (e) de D106 : evenement Pluton-Charon du 1988-01-07.

Compare la geometrie Horizons (plu060_merged) a la table I de Tholen, Buie & Swift 1987, AJ 94:1681
(evenement « Inf » du 1988-01-07 : contacts 1 et 4 a 03:02 et 07:43 UT, profondeur maximale 05:06 UT, vus de la Terre).
Un evenement « Inf » reunit le passage de Charon devant Pluton (vu de la Terre) et celui de son ombre (vu du Soleil) :
le contact 1 est le premier des deux, le contact 4 le dernier.

Usage : python e12_4d_pluto_charon_1988.py   (reseau : API Horizons)
Vecteurs geometriques, centre SSB, ICRF, TDB. t = instant a Pluton ; T = instant de reception sur Terre.
"""
import json
import urllib.parse
import urllib.request
from datetime import datetime, timedelta

import numpy as np

C_KM_S = 299_792.458
TDB_MINUS_UTC_S = 56.18  # 1988, Delta AT = 24 s (docs/physics/ombres-eclipses.md, § 4)
START = datetime(1988, 1, 6, 18)
STEP_S = 300.0
EVENT_1988_01_07 = {"C1": "03:02", "max": "05:06", "C4": "07:43"}  # Tholen et al. 1987, table I (UT)
# (rayon Pluton, rayon Charon) km : table II de l'article ; valeurs du projet (constantes.md)
RADII = {"Tholen 1987, table II": (1122.7, 600.0), "Pandora (PLU060)": (1188.3, 606.0)}


def horizons(target):
    params = {
        "format": "json", "COMMAND": f"'{target}'", "OBJ_DATA": "NO", "EPHEM_TYPE": "VECTORS", "CENTER": "'@0'",
        "REF_PLANE": "FRAME", "REF_SYSTEM": "ICRF", "VEC_TABLE": "1", "VEC_CORR": "NONE", "OUT_UNITS": "KM-S",
        "CSV_FORMAT": "YES", "TIME_TYPE": "TDB", "START_TIME": "'1988-Jan-06 18:00'",
        "STOP_TIME": "'1988-Jan-07 14:00'", "STEP_SIZE": "'5 m'",
    }
    url = "https://ssd.jpl.nasa.gov/api/horizons.api?" + urllib.parse.urlencode(params)
    text = json.load(urllib.request.urlopen(url))["result"]
    rows = text.split("$$SOE")[1].split("$$EOE")[0].strip().splitlines()
    return np.array([[float(v) for v in r.split(",")[2:5]] for r in rows])


def interp(table, t_s):
    """Interpolation de Lagrange cubique (pas de 5 min)."""
    x = t_s / STEP_S
    i = int(min(max(np.floor(x) - 1, 0), len(table) - 4))
    out = np.zeros(3)
    for j in range(4):
        w = np.prod([(x - i - k) / (j - k) for k in range(4) if k != j])
        out += w * table[i + j]
    return out


def clock(t_s):
    return (START + timedelta(seconds=float(t_s))).strftime("%m-%d %H:%M")


def reception_time(tables, t_s):
    p, big_t = interp(tables["pluto"], t_s), t_s + 15_000.0
    for _ in range(4):
        big_t = t_s + np.linalg.norm(p - interp(tables["earth"], big_t)) / C_KM_S
    return big_t


def separation(tables, t_s, viewer):
    """Distance de Charon a l'axe Pluton-source (km) et cote (positif : Charon du cote de la source)."""
    p, c = interp(tables["pluto"], t_s), interp(tables["charon"], t_s) - interp(tables["pluto"], t_s)
    src = interp(tables["earth"], reception_time(tables, t_s)) if viewer == "earth" else interp(tables["sun"], t_s)
    u = (src - p) / np.linalg.norm(src - p)
    return np.linalg.norm(c - c.dot(u) * u), c.dot(u), u, c


def lost_fraction(tables, t_s, r_p, r_c, n=300):
    """Part de la lumiere de Pluton perdue (disque lambertien) : cachee par Charon ou dans son ombre."""
    _, _, u_e, c = separation(tables, t_s, "earth")
    u_s = separation(tables, t_s, "sun")[2]
    a = np.cross(u_e, [0.0, 0.0, 1.0])
    a /= np.linalg.norm(a)
    b = np.cross(u_e, a)
    g = (np.arange(n) + 0.5) / n * 2 - 1
    x, y = np.meshgrid(g, g)
    ok = x**2 + y**2 < 1
    x, y = x[ok], y[ok]
    pts = r_p * (x[:, None] * a + y[:, None] * b + np.sqrt(1 - x**2 - y**2)[:, None] * u_e)
    weight = np.clip(pts @ u_s, 0, None)

    def blocked(u):
        d = c - pts
        along = d @ u
        return (along > 0) & (np.einsum("ij,ij->i", d, d) - along**2 < r_c**2)

    hidden, shadowed = blocked(u_e), blocked(u_s)
    return (weight * (hidden | shadowed)).sum() / weight.sum()


def framing(tables, t_s, dist=1.0e5, r_p=1188.3, r_c=606.0):
    """Ce que voit une camera a `dist` km de Pluton, ecartee du Soleil dans le plan equatorial (capture (e))."""
    _, _, sd, c = separation(tables, t_s, "sun")
    ra, de = np.radians([132.993, -6.163])  # pole de Pluton, constantes.md
    axis = np.array([np.cos(de) * np.cos(ra), np.cos(de) * np.sin(ra), np.sin(de)])
    side = np.cross(axis, sd)
    side /= np.linalg.norm(side)
    jd = 2447166.5 + 0.75 + t_s / 86400.0  # START = 1988-01-06 18:00 TDB
    w = np.radians((302.695 + 56.3625225 * (jd - 2451545.0)) % 360)  # orientation-corps.md, § 3
    node = np.cross([0, 0, 1.0], axis)
    node /= np.linalg.norm(node)
    x = np.cos(w) * node + np.sin(w) * np.cross(axis, node)
    print(f"\ncadrage (e) a {clock(t_s)} TDB : longitude subsolaire {np.degrees(np.arctan2(sd @ np.cross(axis, x), sd @ x)):.1f} E, "
          f"latitude {np.degrees(np.arcsin(sd @ axis)):+.2f}")
    sun_r = 695_700.0 * (np.linalg.norm(c) - r_p) / np.linalg.norm(interp(tables["sun"], t_s) - interp(tables["pluto"], t_s))
    print(f"  ombre {r_c - sun_r:.0f} km, penombre {r_c + sun_r:.0f} km")
    axis_off = c - (c @ sd) * sd
    spot = axis_off + np.sqrt(r_p**2 - axis_off @ axis_off) * sd
    for deg in (0, 5, 10, 20, 30):
        u = np.cos(np.radians(deg)) * sd + np.sin(np.radians(deg)) * side
        off = lambda v: np.linalg.norm(v - (v @ u) * u) * dist / (dist - v @ u) / r_p
        print(f"  camera a {deg:2d} deg : ombre a {off(spot):.2f} R, Charon a {off(c):.2f} R, "
              f"rayon apparent de Charon {r_c * dist / (dist - c @ u) / r_p:.2f} R")


def main():
    tables = {k: horizons(v) for k, v in {"pluto": 999, "charon": 901, "sun": 10, "earth": 399}.items()}
    grid = np.arange(3 * 3600, 12 * 3600, 60.0)
    mid = {}
    for viewer in ("sun", "earth"):
        sep = np.array([separation(tables, t, viewer)[0] for t in grid])
        k = sep.argmin()
        mid[viewer] = grid[k]
        side = "devant" if separation(tables, grid[k], viewer)[1] > 0 else "derriere"
        name = "ombre de Charon (Soleil)" if viewer == "sun" else "Charon devant Pluton (Terre)"
        print(f"{name:30s} min {sep[k]:6.0f} km, {side}, {clock(grid[k])} TDB a Pluton, "
              f"recu {clock(reception_time(tables, grid[k]) - TDB_MINUS_UTC_S)} UTC")
    t0 = 7 * 3600 + 20 * 60.0
    print(f"temps de lumiere Pluton-Terre a {clock(t0)} TDB : {(reception_time(tables, t0) - t0) / 60:.2f} min")
    for name, (r_p, r_c) in RADII.items():
        inside = {v: [t for t in grid if separation(tables, t, v)[0] < r_p + r_c] for v in ("sun", "earth")}
        lost = [lost_fraction(tables, t, r_p, r_c) for t in grid[::2]]
        ut = lambda t: clock(reception_time(tables, t) - TDB_MINUS_UTC_S)
        first, last = min(v[0] for v in inside.values()), max(v[-1] for v in inside.values())
        print(f"\n{name} : R_P = {r_p}, R_C = {r_c} km")
        for v in ("sun", "earth"):
            print(f"  {v:5s} contacts a Pluton {clock(inside[v][0])} / {clock(inside[v][-1])} TDB, "
                  f"recus {ut(inside[v][0])} / {ut(inside[v][-1])} UTC")
        best = grid[::2][int(np.argmax(lost))]
        print(f"  evenement combine : C1 {ut(first)}, max {ut(best)} (perte {max(lost):.3f}), C4 {ut(last)} UTC")
    print("\nTholen et al. 1987 :", EVENT_1988_01_07)
    framing(tables, t0)


if __name__ == "__main__":
    main()
