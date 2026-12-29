"""Visiteurs reels d'E2.2a (docs/physics/evenements-astres.md § 3.1, TOL-94) : 1I, 2I et 3I integres avec l'acceleration du JPL, contre Horizons.

11 corps (GM de data/bodies/bodies.json), 1PN du Soleil, depart Horizons environ un an avant le passage. Reseau : Horizons et SBDB, reponses gardees dans
.cache/e22-visitors. numpy et scipy. Usage : python tools/physics-lab/e22_visitors.py   (environ 2 min)
"""
import json
import math
import time
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np
from scipy.integrate import DOP853

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / ".cache" / "e22-visitors"
AU, DAY, C = 149597870700.0, 86400.0, 299792458.0
VISITORS = {"1I": "DES=1I;", "2I": "DES=C/2019 Q4;", "3I": "DES=C/2025 N1;"}
BODIES = {"10": "10", "199": "1", "299": "2", "399": "399", "301": "301", "4": "4", "5": "5", "6": "6", "7": "7", "8": "8", "9": "9"}


def fetch(url, name):
    path = CACHE / (name + ".json")
    if not path.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        path.write_bytes(urllib.request.urlopen(url, timeout=90).read())
        time.sleep(0.5)
    return json.loads(path.read_text(encoding="utf-8"))


def vectors(command, jds, name, center="500@0"):
    """[(jd, etat SI)], ICRF, TDB, par date croissante."""
    query = {"format": "json", "COMMAND": f"'{command}'", "EPHEM_TYPE": "'VECTORS'", "CENTER": f"'{center}'", "REF_SYSTEM": "'ICRF'",
             "REF_PLANE": "'FRAME'", "VEC_TABLE": "'2'", "OUT_UNITS": "'KM-S'", "CSV_FORMAT": "'YES'", "TIME_TYPE": "'TDB'", "TLIST_TYPE": "'JD'",
             "TLIST": "'" + " ".join("%.7f" % j for j in jds) + "'"}
    text = fetch("https://ssd.jpl.nasa.gov/api/horizons.api?" + urllib.parse.urlencode(query), name)["result"]
    rows = [line.split(",") for line in text.split("$$SOE")[1].split("$$EOE")[0].strip().splitlines()]
    return [(float(r[0]), np.array([float(x) * 1e3 for x in r[2:8]])) for r in rows]


def kepler_step(r, v, mu, dt):
    """Position a deux corps apres dt, variables universelles : elliptique ou hyperbolique."""
    r0, root = math.sqrt(r @ r), math.sqrt(mu)
    alpha, sigma = 2 / r0 - (v @ v) / mu, (r @ v) / root
    x = root * dt / r0
    for _ in range(60):
        z = alpha * x * x
        if abs(z) < 1e-6:
            c2, c3 = 0.5 - z / 24, 1 / 6 - z / 120
        elif z > 0:
            q = math.sqrt(z)
            c2, c3 = (1 - math.cos(q)) / z, (q - math.sin(q)) / q ** 3
        else:
            q = math.sqrt(-z)
            c2, c3 = (math.cosh(q) - 1) / -z, (math.sinh(q) - q) / q ** 3
        f = sigma * x * x * c2 + (1 - alpha * r0) * x ** 3 * c3 + r0 * x - root * dt
        step = f / (sigma * x * (1 - z * c3) + (1 - alpha * r0) * x * x * c2 + r0)
        x -= step
        if abs(step) <= 1e-13 * abs(x):
            break
    return (1 - x * x / r0 * c2) * r + (dt - x ** 3 / root * c3) * v


def nongravitational(r, v, mu, model, sign=1):
    """A1 r + A2 t + A3 n, loi g lue a la distance qu'avait l'objet DT plus tot (sign = 1)."""
    dist = math.sqrt(r @ r)
    lag = sign * model.get("DT", 0.0) * DAY
    seen = dist if lag == 0 else np.linalg.norm(kepler_step(r, v, mu, -lag))
    y = seen / (AU * model["R0"])
    g = model["ALN"] * y ** -model["NM"] * (1 + y ** model["NN"]) ** -model["NK"]
    er, h = r / dist, np.cross(r, v)
    en = h / np.linalg.norm(h)
    return g * AU / DAY ** 2 * (model["A1"] * er + model["A2"] * np.cross(en, er) + model["A3"] * en)


def integrate(gm, y0, model, t_end, times, sign):
    n = len(gm)

    def rhs(_, y):
        x, w = y[:3 * n + 3].reshape(-1, 3), y[3 * n + 3:].reshape(-1, 3)
        d = x[None, :n] - x[:, None]
        r2 = (d * d).sum(-1)
        r2[range(n), range(n)] = 1
        acc = (gm[None, :, None] * d * (r2 ** -1.5)[..., None]).sum(1)
        r, u = x[1:] - x[0], w[1:] - w[0]
        dist = np.sqrt((r * r).sum(1))
        pn = (gm[0] / (C * C * dist ** 3))[:, None] * ((4 * gm[0] / dist - (u * u).sum(1))[:, None] * r + 4 * (r * u).sum(1)[:, None] * u)
        acc[1:] += pn
        acc[0] -= (gm[1:, None] * pn[:-1]).sum(0) / gm[0]
        if model:
            acc[-1] += nongravitational(r[-1], u[-1], gm[0], model, sign)
        return np.concatenate([w.ravel(), acc.ravel()])
    solver, out = DOP853(rhs, 0, y0, t_end, rtol=1e-12, atol=1e-3), []
    while len(out) < len(times):
        solver.step()
        dense = solver.dense_output()
        while len(out) < len(times) and times[len(out)] <= solver.t * (1 + 1e-15):
            out.append(dense(times[len(out)])[3 * n:3 * n + 3])
    return out


def main():
    data = json.loads((ROOT / "data/bodies/bodies.json").read_text(encoding="utf-8"))["bodies"]
    gm = np.array([next(b for b in data if b["horizons_id"] == k)["gm_m3_per_s2"]["value"] for k in BODIES])
    for name, command in VISITORS.items():
        orbit = fetch(f"https://ssd-api.jpl.nasa.gov/sbdb.api?sstr={name}&full-prec=1", "sbdb-" + name)["orbit"]
        model = {m["name"]: float(m["value"]) for m in orbit["model_pars"]}
        tp = next(float(e["value"]) for e in orbit["elements"] if e["name"] == "tp")
        t0 = round(tp - 365.25) + 0.5
        jds = [t0, tp + 30, tp + 365.25, tp + 3652.5]
        truth = vectors(command, jds, "vis-" + name)
        start = np.array([vectors(c, [t0], f"{k}-{t0}")[0][1] for k, c in BODIES.items()] + [truth[0][1]])
        y0 = np.concatenate([start[:, :3].ravel(), start[:, 3:].ravel()])
        times = [(j - t0) * DAY for j, _ in truth[1:]]
        print(name, "solution", orbit["orbit_id"], "tp osculateur", tp, "depart JD", t0)
        for label, mod, sign in (("complet", model, 1), ("DT de signe oppose", model, -1), ("sans acceleration", None, 1)):
            if sign < 0 and "DT" not in model:
                continue
            got = integrate(gm, y0, mod, times[-1] * 1.0001, times, sign)
            print("  %-20s ecart km a +30 j, +1 an, +10 ans : %s" % (
                label, " ".join("%.4g" % (np.linalg.norm(g - s[:3]) / 1e3) for g, (_, s) in zip(got, truth[1:]))))
        near = vectors(command, [tp + h / 24 for h in range(-14, 15)], "peri-" + name, "500@10")
        k = next(i for i in range(len(near) - 1) if near[i][1][:3] @ near[i][1][3:] < 0 <= near[i + 1][1][:3] @ near[i + 1][1][3:])
        (j0, s0), mu, lo, hi = near[k], gm[0], 0.0, 3600.0
        for _ in range(60):                                                  # premiere estimation, a deux corps, a quelques secondes pres
            mid = (lo + hi) / 2
            a, b = kepler_step(s0[:3], s0[3:], mu, mid - 0.5), kepler_step(s0[:3], s0[3:], mu, mid + 0.5)
            lo, hi = (mid, hi) if a @ a > b @ b else (lo, mid)
        # Zero de r.v sur des etats Horizons a moins de 60 s : extrapoler une heure a deux corps oublie a_NG (2 s et 0,3 km pour 1I).
        guess = j0 + lo / DAY
        close = vectors(command, [guess + s / DAY for s in (-20, -10, 0, 10, 20)], "zero-" + name, "500@10")
        t = np.array([(j - guess) * DAY for j, _ in close])
        slope, at0 = np.polyfit(t, [s[:3] @ s[3:] for _, s in close], 1)
        zero = -at0 / slope
        q = np.polyval(np.polyfit(t, [np.linalg.norm(s[:3]) for _, s in close], 2), zero)
        print("  passage au plus pres du Soleil (Horizons) : JD TDB %.6f, %.1f km = %.9f au" % (guess + zero / DAY, q / 1e3, q / AU))


if __name__ == "__main__":
    main()
