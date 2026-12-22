"""Controle geometrique des cadrages (a) a (d) de D106 : que voit la camera, et qu'est-ce qui la cache ?

Usage : python e12_4d_framing_checks.py   (reseau : API Horizons ; vecteurs geometriques TDB, ICRF, centre SSB)
Ombre : axe Soleil-occultant geometrique (temps de lumiere du Soleil sur les derniers 1e6 km neglige, < 5 s).
"""
import json
import urllib.parse
import urllib.request

import numpy as np

R_SUN, R_MOON, R_IO = 695_700.0, 1737.4, 1821.49
EARTH, JUPITER, SATURN = (6378.137, 6356.752), (71492.0, 66854.0), (60268.0, 54364.0)
# Poles ICRF (deg), IAU 2015 : constantes.md § Poles (precession sur 26 ans < 0,2 deg, sans effet ici)
POLES = {"earth": (0.0, 90.0), "jupiter": (268.057, 64.495), "saturn": (40.589, 83.537)}
RINGS_AB = (91_975.0, 136_780.0)  # bord interieur de B, bord exterieur de A (km)


def horizons(target, epoch):
    p = {"format": "json", "COMMAND": f"'{target}'", "OBJ_DATA": "NO", "EPHEM_TYPE": "VECTORS", "CENTER": "'@0'",
         "REF_PLANE": "FRAME", "REF_SYSTEM": "ICRF", "VEC_TABLE": "1", "VEC_CORR": "NONE", "OUT_UNITS": "KM-S",
         "CSV_FORMAT": "YES", "TIME_TYPE": "TDB", "TLIST": f"'{epoch}'"}
    url = "https://ssd.jpl.nasa.gov/api/horizons.api?" + urllib.parse.urlencode(p)
    text = json.load(urllib.request.urlopen(url))["result"]
    return np.array([float(v) for v in text.split("$$SOE")[1].split("$$EOE")[0].split(",")[2:5]])


def unit(v):
    return v / np.linalg.norm(v)


def pole(name):
    ra, de = np.radians(POLES[name])
    return np.array([np.cos(de) * np.cos(ra), np.cos(de) * np.sin(ra), np.sin(de)])


def surface(shape, axis, n=1200):
    """Points de l'ellipsoide de revolution (km, repere centre), latitudes planetocentriques et normales."""
    a, c = shape
    e1 = unit(np.cross(axis, [0.3, 0.9, 0.1]))
    e2 = np.cross(axis, e1)
    z = (np.arange(n) + 0.5) / n * 2 - 1
    lam = (np.arange(2 * n) + 0.5) / n * np.pi
    zz, ll = [g.ravel()[:, None] for g in np.meshgrid(z, lam)]
    s = np.sqrt(1 - zz**2)
    pts = a * s * (np.cos(ll) * e1 + np.sin(ll) * e2) + c * zz * axis
    nrm = pts / a**2 + (pts @ axis)[:, None] * axis * (1 / c**2 - 1 / a**2)
    lat = np.degrees(np.arctan2(pts @ axis, a * s[:, 0]))
    return pts, nrm / np.linalg.norm(nrm, axis=1)[:, None], lat


def sphere_blocks(pts, target, centre, radius):
    d = target - pts
    dist = np.linalg.norm(d, axis=1)
    d = d / dist[:, None]
    rel = centre - pts
    along = np.einsum("ij,ij->i", rel, d)
    return (along > 0) & (along < dist) & (np.einsum("ij,ij->i", rel, rel) - along**2 < radius**2)


def umbra_mask(pts, nrm, sun, occ, r_occ):
    """Ombre complete : le disque de l'occultant couvre celui du Soleil."""
    to_s, to_o = sun - pts, occ - pts
    ds, do = np.linalg.norm(to_s, axis=1), np.linalg.norm(to_o, axis=1)
    sep = np.linalg.norm(np.cross(to_s, to_o), axis=1) / (ds * do)
    lit = np.einsum("ij,ij->i", nrm, to_s) > 0
    inner, outer = r_occ / do - R_SUN / ds, r_occ / do + R_SUN / ds
    front = np.einsum("ij,ij->i", to_s, to_o) > 0
    full = lit & front & (sep < inner)
    return full, lit & front & (sep < outer), np.median((inner * do)[full]), np.median((outer * do)[full])


def camera(sun_dir, axis, phase_deg, toward, dist):
    """Camera a `phase_deg` de la direction du Soleil, ecartee vers `toward` (vecteur)."""
    t = unit(toward - (toward @ sun_dir) * sun_dir)
    a = np.radians(phase_deg)
    return dist * (np.cos(a) * sun_dir + np.sin(a) * t)


def seen(pts, nrm, cam):
    return np.einsum("ij,ij->i", nrm, cam - pts) > 0


def capture_a():
    ep = "2026-Aug-12 17:47:05"
    e = horizons(399, ep)
    m, s = horizons(301, ep) - e, horizons(10, ep) - e
    ax = pole("earth")
    pts, nrm, lat = surface(EARTH, ax)
    umb, pen, ru, _ = umbra_mask(pts, nrm, s, m, R_MOON)
    c = pts[umb].mean(0)
    sd = unit(s)
    ang = np.degrees(np.arccos(unit(c) @ sd))
    print(f"(a) Lune a {np.linalg.norm(m):.0f} km ; tache d'ombre complete : latitude {lat[umb].mean():.1f}, a {ang:.1f} deg du point "
          f"subsolaire (sin = {np.sin(np.radians(ang)):.2f} R), rayon du cone d'ombre {ru:.0f} km, penombre {pen.sum() / (nrm @ sd > 0).sum():.0%} "
          f"de l'hemisphere eclaire")
    side = c - (c @ sd) * sd
    for ph, name, tw in ((0, "axe Soleil-Terre", side), (5, "5 deg cote oppose a l'ombre", -side), (10, "10 deg cote oppose", -side),
                         (5, "5 deg cote ombre", side), (10, "10 deg cote ombre", side), (15, "15 deg cote ombre", side)):
        cam = camera(sd, ax, ph, tw, 1.5e6)
        v = seen(pts[umb], nrm[umb], cam)
        hid = sphere_blocks(pts[umb], cam, m, R_MOON)
        cd = unit(cam)
        off = lambda x: np.linalg.norm(x - (x @ cd) * cd) * 1.5e6 / (1.5e6 - x @ cd) / EARTH[0]
        print(f"    {name:30s}: ombre visible {np.mean(v & ~hid):.0%} (cachee par la Lune {np.mean(hid):.0%}), ombre a {off(c):.2f} R, "
              f"Lune a {off(m):.2f} R du centre, rayon apparent {R_MOON * 1.5e6 / (1.5e6 - m @ cd) / EARTH[0]:.2f} R")


def capture_b():
    ep = "2026-Mar-03 11:34:52"
    e = horizons(399, ep)
    m, s = horizons(301, ep) - e, horizons(10, ep) - e
    axis = -unit(s)
    d = m - (m @ axis) * axis
    t, ds = m @ axis, np.linalg.norm(s)
    r_o = 6371.0084 * (1 + 1 / 85)
    r_u = r_o - t * (R_SUN - r_o) / ds
    north = np.array([0.0, 0.0, 1.0])
    rho = np.linalg.norm(d)
    east = np.cross(north, unit(m))
    print("    vu de la Terre, le centre de l'ombre est a l'", "est" if -d @ east > 0 else "ouest", " du nord de la Lune", sep="")
    print(f"(b) Lune a {np.linalg.norm(m):.0f} km ; centre a {rho:.0f} km de l'axe, {'nord' if d @ north > 0 else 'sud'} ; ombre {r_u:.0f} km ; "
          f"q du disque : {(rho - R_MOON) / r_u:.3f} a {(rho + R_MOON) / r_u:.3f} ; direction centre d'ombre / nord celeste "
          f"{np.degrees(np.arccos(unit(-d) @ north)):.0f} deg ; diametre vu du centre de la Terre "
          f"{np.degrees(2 * np.arcsin(R_MOON / np.linalg.norm(m))):.3f} deg")


def capture_c():
    ep = "2026-Jan-13 04:19"
    j = horizons(599, ep)
    io, s = horizons(501, ep) - j, horizons(10, ep) - j
    ax = pole("jupiter")
    pts, nrm, lat = surface(JUPITER, ax, 3000)
    umb, pen, ru, rp = umbra_mask(pts, nrm, s, io, R_IO)
    c, sd = pts[umb].mean(0), unit(s)
    east = np.cross(ax, sd)
    print(f"(c) ombre : latitude planetocentrique {lat[umb].mean():+.1f}, latitude subsolaire {np.degrees(np.arcsin(sd @ ax)):+.2f} ; "
          f"rayon umbra {ru:.0f} km, penombre {rp:.0f} km")
    for sign, name in ((1, "cote est du Soleil (sens de l'orbite)"), (-1, "cote ouest")):
        cam = camera(sd, ax, 20, sign * east, 3e6)
        cd = unit(cam)
        off = lambda x: np.linalg.norm(x - (x @ cd) * cd) * 3e6 / (3e6 - x @ cd) / JUPITER[0]
        print(f"    camera 20 deg {name}: ombre visible {np.mean(seen(pts[umb], nrm[umb], cam) & ~sphere_blocks(pts[umb], cam, io, R_IO)):.0%}, "
              f"a {off(c):.2f} R du centre ; Io a {off(io):.2f} R")


def ring_crossing(pts, direction, axis):
    t = -(pts @ axis) / (direction @ axis)
    x = pts + t[:, None] * direction
    r = np.linalg.norm(x, axis=1)
    return (t > 0) & (r > RINGS_AB[0]) & (r < RINGS_AB[1])


def capture_d():
    ep = "2026-Jul-01 00:00"
    sat = horizons(699, ep)
    s = horizons(10, ep) - sat
    ax, sd = pole("saturn"), unit(s)
    pts, nrm, lat = surface(SATURN, ax)
    lit = nrm @ sd > 0
    shadow = lit & ring_crossing(pts, sd, ax)
    print(f"(d) elevation du Soleil {np.degrees(np.arcsin(sd @ ax)):+.2f} deg ; ombre de B+A sur le globe : latitudes "
          f"{lat[shadow].min():+.1f} a {lat[shadow].max():+.1f}, {np.mean(lat[shadow] > 0):.0%} au nord")
    eq = unit(sd - (sd @ ax) * ax)
    side = np.cross(ax, eq)
    for el in (-9, -15, -20, -30):
        # azimut tel que l'angle de phase vaille 60 deg
        b, bs = np.radians(el), np.arcsin(sd @ ax)
        az = np.arccos((0.5 - np.sin(b) * np.sin(bs)) / (np.cos(b) * np.cos(bs)))
        cd = np.cos(b) * (np.cos(az) * eq + np.sin(az) * side) + np.sin(b) * ax
        v = nrm[shadow] @ cd > 0
        free = v & ~ring_crossing(pts[shadow], cd, ax)
        print(f"    camera a {el} deg du plan, phase 60 deg : part de l'ombre tournee vers la camera {v.mean():.0%}, "
              f"dont non cachee par A et B {free.sum() / v.sum():.0%}")
    # ombre du globe sur les anneaux
    r = np.linspace(*RINGS_AB, 300)
    print("    ombre du globe : du cote oppose au Soleil, s'etend au-dela du bord de A :",
          SATURN[1] / np.sin(abs(np.arcsin(sd @ ax))) > r[-1])


if __name__ == "__main__":
    capture_a()
    capture_b()
    capture_c()
    capture_d()
