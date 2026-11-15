"""Contrôles physiques du catalogue d'étoiles R3 (A-1, A-2, G-V, distances estimées, appariement).

Usage : python tools/physics-lab/r3_star_checks.py [data/stars/stars.bin]
Lecture seule de `stars.bin` (format : tools/data/starformat.py). Résultats cités dans docs/physics/catalogue-etoiles.md.
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

HEADER = 128
REC = np.dtype([("gaia", "<u8"), ("hip", "<u4"), ("cat", "u1"), ("flags", "u1"), ("ctype", "u1"), ("res", "u1"),
                ("ra", "<f8"), ("dec", "<f8"), ("pmra", "<f4"), ("pmde", "<f4"), ("dist", "<f4"), ("v", "<f4"),
                ("g", "<f4"), ("col", "<f4")])
MAS = np.pi / 648_000_000.0
ARCSEC = np.pi / 648_000.0
YEARS = (1976.0 - 2016.0, 2076.0 - 2016.0)


def load(path: Path) -> np.ndarray:
    return np.frombuffer(path.read_bytes()[HEADER:], dtype=REC)


def vector_dir(s: np.ndarray, dt: float) -> np.ndarray:
    ra, de = s["ra"], s["dec"]
    u0 = np.stack([np.cos(de) * np.cos(ra), np.cos(de) * np.sin(ra), np.sin(de)], 1)
    ea = np.stack([-np.sin(ra), np.cos(ra), np.zeros_like(ra)], 1)
    ed = np.stack([-np.sin(de) * np.cos(ra), -np.sin(de) * np.sin(ra), np.cos(de)], 1)
    mu = ea * (s["pmra"].astype(float) * MAS)[:, None] + ed * (s["pmde"].astype(float) * MAS)[:, None]
    v = u0 + mu * dt
    return v / np.linalg.norm(v, axis=1)[:, None]


def linear_dir(s: np.ndarray, dt: float) -> np.ndarray:
    de0 = s["dec"]
    ra = s["ra"] + s["pmra"].astype(float) * MAS * dt / np.cos(de0)
    de = de0 + s["pmde"].astype(float) * MAS * dt
    return np.stack([np.cos(de) * np.cos(ra), np.cos(de) * np.sin(ra), np.sin(de)], 1)


def angle(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return 2.0 * np.arcsin(np.clip(np.linalg.norm(a - b, axis=1) / 2.0, 0, 1))


def a1(s: np.ndarray) -> None:
    print("== A-1 : vectorielle (v_r = 0) contre linéaire en (alpha, delta)")
    for dt in YEARS:
        d = angle(vector_dir(s, dt), linear_dir(s, dt)) / ARCSEC
        i = int(np.argmax(d))
        mu = np.hypot(s["pmra"][i], s["pmde"][i]) / 1000
        print(f"  dt={dt:+.0f} an : max {d[i]:.4f}\" (gaia {s['gaia'][i]} hip {s['hip'][i]} "
              f"dec {np.degrees(s['dec'][i]):.2f} mu {mu:.3f}\"/an), >0.2\" : {(d > 0.2).sum()}, >0.1\" : {(d > 0.1).sum()}")
    # Second ordre attendu : (mu_a* dt)^2 tan(delta) / 2 pour l'écart en delta.
    i = int(np.argmax(np.hypot(s["pmra"], s["pmde"])))
    dt = 60.0
    d = angle(vector_dir(s[i:i + 1], dt), linear_dir(s[i:i + 1], dt))[0] / ARCSEC
    print(f"  plus grand mu (gaia {s['gaia'][i]}) : {np.hypot(s['pmra'][i], s['pmde'][i]) / 1000:.3f}\"/an, écart 60 ans {d:.4f}\"")
    # Courbure de la vectorielle elle-même : atan(mu dt) contre mu dt (mouvement rectiligne, v_r = 0).
    x = np.hypot(s["pmra"][i], s["pmde"][i]) * MAS * 60
    print(f"  vectorielle, arc parcouru atan(x) - x à 60 ans : {(np.arctan(x) - x) / ARCSEC:.2e}\"")


def colours(s: np.ndarray) -> None:
    print("== Couleurs")
    gaia, hip = s["cat"] == 1, s["cat"] == 2
    absent = (s["flags"] & 1) != 0
    ood = (s["flags"] & 2) != 0
    print(f"  absente : gaia {(absent & gaia).sum()}, hip {(absent & hip).sum()} ; hors domaine {ood.sum()} "
          f"(au bord haut {(ood & (s['col'] >= 4.999)).sum()}, au bord bas {(ood & (s['col'] <= -0.499)).sum()})")
    c = s["col"][gaia & ~absent]
    print(f"  BP-RP gaia : quantiles 0,1/1/50/99/99,9 % = {np.percentile(c, [0.1, 1, 50, 99, 99.9]).round(3)}")
    print(f"  BP-RP < 0 : {(c < 0).sum()}, > 1,8 : {(c > 1.8).sum()}, > 3 : {(c > 3).sum()}, >= 4 : {(c >= 4).sum()}")
    b = s["col"][hip & ~absent]
    print(f"  B-V hip : min {b.min():.3f} max {b.max():.3f}, < -0,4 : {(b < -0.4).sum()}, > 2 : {(b > 2).sum()}")
    va = s["v"][absent]
    print(f"  sans couleur : V min {va.min():.2f}, médiane {np.median(va):.2f}")
    vo = s["v"][ood]
    print(f"  hors domaine : V min {vo.min():.2f}, médiane {np.median(vo):.2f}, G médiane {np.nanmedian(s['g'][ood]):.2f}")


def g_minus_v(s: np.ndarray) -> None:
    print("== G - V")
    gaia = (s["cat"] == 1) & ((s["flags"] & 1) == 0)
    vg = s["v"][gaia] - s["g"][gaia]
    print(f"  V - G : min {vg.min():.3f} max {vg.max():.3f} ; V max {s['v'].max():.3f}")
    print(f"  V > 10 : {(s['v'] > 10).sum()} (gaia {(s['v'][gaia] > 10).sum()}) ; V > 11 : {(s['v'] > 11).sum()} ; "
          f"V > 12 : {(s['v'] > 12).sum()}")
    for lo, hi in ((1.8, 3), (3, 4), (4, 5.01)):
        m = gaia & (s["col"] >= lo) & (s["col"] < hi)
        print(f"  BP-RP [{lo}, {hi}) : {m.sum()}")


def distances(s: np.ndarray) -> None:
    print("== Distances estimées")
    est = (s["flags"] & 4) != 0
    for cat, name in ((1, "gaia"), (2, "hip")):
        m = est & (s["cat"] == cat)
        vals = np.unique(s["dist"][m])
        print(f"  {name} : {m.sum()} estimées, {len(vals)} valeurs distinctes : {np.sort(vals).round(1)[:12]}")
        mag = s["g"] if cat == 1 else s["v"]
        for k in np.unique(np.floor(mag[m])).astype(int):
            sel = m & (np.floor(mag) == k)
            good = (~est) & (s["cat"] == cat) & (np.floor(mag) == k)
            print(f"    tranche {k} : {sel.sum()} estimées -> {np.unique(s['dist'][sel]).round(1)} pc "
                  f"(mesurées dans la tranche : {good.sum()})")
    pm0 = (s["flags"] & 8) != 0
    print(f"  mouvement propre absent : {pm0.sum()} (gaia {(pm0 & (s['cat'] == 1)).sum()}, hip {(pm0 & (s['cat'] == 2)).sum()}),"
          f" dont distance estimée {(pm0 & est).sum()}")
    for hip in (102098, 24436, 27989, 30438):
        i = np.nonzero(s["hip"] == hip)[0]
        if len(i):
            j = i[0]
            print(f"    HIP {hip} : d = {s['dist'][j]:.1f} pc, estimée {bool(s['flags'][j] & 4)}")


def main() -> None:
    path = Path(sys.argv[1] if len(sys.argv) > 1 else "data/stars/stars.bin")
    s = load(path)
    print(f"{len(s)} étoiles")
    a1(s)
    colours(s)
    g_minus_v(s)
    distances(s)


if __name__ == "__main__":
    main()


def hipparcos_raw(path: Path) -> dict[int, dict[str, str]]:
    import csv
    with path.open(newline="") as f:
        return {int(r["hip"]): r for r in csv.DictReader(f)}


def hip_detail(s: np.ndarray, raw_path: Path) -> None:
    """Distances estimées Hipparcos : parallaxe brute, biais de troncature, médianes par tranche de V (Gaia + Hip)."""
    print("== Hipparcos estimées : parallaxes brutes")
    raw = hipparcos_raw(raw_path)
    est = (s["flags"] & 4) != 0
    hips = s["hip"][est & (s["cat"] == 2)]
    plx = np.array([float(raw[h]["plx"]) if raw[h]["plx"] else np.nan for h in hips])
    err = np.array([float(raw[h]["e_plx"]) if raw[h]["e_plx"] else np.nan for h in hips])
    snr = plx / err
    print(f"  {len(hips)} : plx absente {np.isnan(plx).sum()}, plx <= 0 {(plx <= 0).sum()}, 0 < snr < 2 "
          f"{((snr > 0) & (snr < 2)).sum()}, 2 <= snr < 5 {((snr >= 2) & (snr < 5)).sum()}")
    meas = ~est
    v = s["v"]
    print("  médiane des distances mesurées par tranche de V : Gaia seul | Hipparcos seul | union")
    for k in range(-1, 14):
        sel = meas & (np.floor(v) == k)
        g = s["dist"][sel & (s["cat"] == 1)]
        h = s["dist"][sel & (s["cat"] == 2)]
        u = s["dist"][sel]
        f = lambda a: f"{np.median(a):7.1f} ({len(a)})" if len(a) else "      - (0)"
        print(f"    V {k:3d} : {f(g)} | {f(h)} | {f(u)}")
    for hip in (102098, 27989, 24436, 80763):
        r = raw.get(hip)
        if r:
            print(f"    HIP {hip} : plx {r['plx']} +- {r['e_plx']} mas, V {r['vmag']}")


def two_param_kept(s: np.ndarray, raw_path: Path, gaia_path: Path) -> None:
    """Hipparcos gardées dont la contrepartie Gaia est sans parallaxe : qualité de la parallaxe Hipparcos."""
    print("== Hipparcos gardées (toutes) : parallaxe et mouvement propre")
    raw = hipparcos_raw(raw_path)
    hip = s[s["cat"] == 2]
    est = (hip["flags"] & 4) != 0
    pm0 = (hip["flags"] & 8) != 0
    print(f"  {len(hip)} gardées : distance mesurée {(~est).sum()}, estimée {est.sum()}, mouvement propre absent {pm0.sum()}")
    vs = hip["v"]
    print(f"  V des gardées : <= 3 {(vs <= 3).sum()}, 3-6 {((vs > 3) & (vs <= 6)).sum()}, 6-9 {((vs > 6) & (vs <= 9)).sum()}, > 9 {(vs > 9).sum()}")


if __name__ == "__main__" and len(sys.argv) > 2:
    stars = load(Path(sys.argv[1]))
    hip_detail(stars, Path(sys.argv[2]))
    two_param_kept(stars, Path(sys.argv[2]), Path(sys.argv[3]) if len(sys.argv) > 3 else Path())
