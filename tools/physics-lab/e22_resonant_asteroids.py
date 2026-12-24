"""Asteroides remis en place apres une avance de plus de 100 ans (docs/physics/evenements-astres.md § 5.4, question 2 d'ADR-0033).

Compare trois placements a l'arrivee : integration, ellipse de depart, ellipse a argument de resonance conserve ; puis integre 1 000 ans de plus et compte
les corps restes en resonance. Soleil et quatre geantes, Newton, Yoshida d'ordre 4, pas de 50 j ; corps sans masse (SBDB, les plus brillants). numpy.
Usage : python tools/physics-lab/e22_resonant_asteroids.py 1000   (duree de l'avance en annees ; 1 000 ans : environ 1 min ; reseau, cache .cache/e22-visitors)
"""
import json
import math
import sys
import urllib.parse

import numpy as np

from e22_visitors import AU, DAY, fetch, vectors

MU, JD0, EPS = 1.32712440041279e20, 2461200.5, math.radians(84381.448 / 3600)
PLANETS = (("10", MU), ("5", 1.267127641e17), ("6", 3.79405848418e16), ("7", 5.7945564e15), ("8", 6.83652710058e15))
# Mouvement moyen, rad par siecle : JPL, Approximate Positions of the Planets, table 2a. Le mouvement osculateur perdrait un tour en 10 000 ans.
RATE = {1: math.radians(3034.90371757), 4: math.radians(218.46515314)}
CLASSES = {"troyens 1:1": ((5.05, 5.35), (0, 0.3), 10.5, 300, 1, 1, 1), "Hilda 3:2": ((3.9, 4.02), (0, 0.35), 12.5, 150, 3, 2, 1),
           "Pluton 2:3": ((39.2, 39.7), (0.1, 0.35), 7.0, 80, 2, 3, 4), "ceinture": ((2.2, 3.2), (0, 0.3), 8.2, 150, 0, 0, 0)}


def catalogue(name):
    (a0, a1), (e0, e1), h, limit = CLASSES[name][:4]
    cond = {"AND": [f"a|RG|{a0}|{a1}", f"e|RG|{e0}|{e1}", f"H|LT|{h}"]}
    query = {"fields": "epoch,e,a,i,om,w,ma", "sb-cdata": json.dumps(cond), "limit": limit, "sort": "H"}
    rows = fetch("https://ssd-api.jpl.nasa.gov/sbdb_query.api?" + urllib.parse.urlencode(query), "class-" + name.split()[0])["data"]
    table = np.array(rows, float)
    return table[np.abs(table[:, 0] - JD0) < 1][:, 1:]


def state(a, e, i, node, peri, m):
    ecc = m.copy()
    for _ in range(50):
        ecc -= (ecc - e * np.sin(ecc) - m) / (1 - e * np.cos(ecc))
    s = np.sqrt(1 - e * e)
    k = np.sqrt(MU / a) / (1 - e * np.cos(ecc))
    co, so, cw, sw, ci, si = np.cos(node), np.sin(node), np.cos(peri), np.sin(peri), np.cos(i), np.sin(i)
    p = np.stack([co * cw - so * sw * ci, so * cw + co * sw * ci, sw * si], 1)
    q = np.stack([-co * sw - so * cw * ci, -so * sw + co * cw * ci, cw * si], 1)
    x, y, vx, vy = a * (np.cos(ecc) - e), a * s * np.sin(ecc), -k * np.sin(ecc), k * s * np.cos(ecc)
    return p * x[:, None] + q * y[:, None], p * vx[:, None] + q * vy[:, None]


def elements(r, v):
    d, h = np.linalg.norm(r, axis=1), np.cross(r, v)
    hn = np.linalg.norm(h, axis=1)
    ev = np.cross(v, h) / MU - r / d[:, None]
    e, a = np.linalg.norm(ev, axis=1), 1 / (2 / d - (v * v).sum(1) / MU)
    node = np.arctan2(h[:, 0], -h[:, 1])
    n = np.stack([np.cos(node), np.sin(node), 0 * node], 1)
    peri = np.arctan2((ev * np.cross(h / hn[:, None], n)).sum(1), (ev * n).sum(1))
    es = (r * v).sum(1) / np.sqrt(MU * np.abs(a))
    ecc = np.arctan2(es / e, (1 - d / a) / e)
    return a, e, np.arccos(h[:, 2] / hn), node, peri, ecc - es


def integrate(x, w, years, record=False, dt=50 * DAY):
    gm, n = np.array([g for _, g in PLANETS]), round(years * 365.25 * DAY / dt)
    dt = years * 365.25 * DAY / n
    w1 = 1 / (2 - 2 ** (1 / 3))
    out = []

    def acc(x):
        d = x[None, :5] - x[:, None]
        r2 = (d * d).sum(2)
        r2[range(5), range(5)] = np.inf
        return (d * (gm / r2 ** 1.5)[:, :, None]).sum(1)
    for k in range(n):
        for z in (w1, 1 - 2 * w1, w1):
            x = x + w * (z * dt / 2)
            w = w + acc(x) * (z * dt)
            x = x + w * (z * dt / 2)
        if record and k % 3 == 0:
            out.append((x, w))
    return x, w, out


def librating(history, sel, p, q, body):
    """Vrai si l'argument p L' - q L - (p - q) varpi ne fait pas le tour."""
    phi = []
    for x, w in history:
        a, e, i, node, peri, m = elements(x[5:][sel] - x[0], w[5:][sel] - w[0])
        big = elements(x[[body]] - x[0], w[[body]] - w[0])
        phi.append(p * sum(big[3:]) - q * (node + peri + m) - (p - q) * (node + peri))
    phi = np.unwrap(np.array(phi), axis=0)
    return phi.max(0) - phi.min(0) < 0.95 * 2 * math.pi


def main(years):
    parts = [catalogue(c) for c in CLASSES]
    label = np.concatenate([[k] * len(p) for k, p in enumerate(parts)])
    el = np.concatenate(parts)
    c, s = math.cos(EPS), math.sin(EPS)
    ecl = np.array([[1, 0, 0], [0, c, s], [0, -s, c]])
    big = np.array([vectors(k, [JD0], f"{k}-{JD0}")[0][1] for k, _ in PLANETS])
    px, pv = big[:, :3] @ ecl.T, big[:, 3:] @ ecl.T
    r, v = state(el[:, 1] * AU, el[:, 0], *np.radians(el[:, 2:]).T)
    x0, v0 = np.vstack([px, r + px[0]]), np.vstack([pv, v + pv[0]])
    kept = {}
    first = integrate(x0, v0, 1000, True)[2]
    for k, (name, spec) in enumerate(CLASSES.items()):
        if spec[4]:
            kept[k] = np.where(label == k)[0][librating(first, label == k, *spec[4:])]
            print(f"{name} : {(label == k).sum()} corps, {len(kept[k])} en resonance pendant 1 000 ans")
    x1, v1, _ = integrate(x0, v0, years)
    a, e, i, node, peri, m = elements(r, v)
    span = years * 365.25 * DAY
    move = np.sqrt(MU / a ** 3) * span
    locked = move.copy()
    for k, spec in enumerate(CLASSES.values()):
        if spec[4]:
            p, q, b = spec[4:]
            l0, l1 = (elements(y[[b]] - y[0], z[[b]] - z[0]) for y, z in ((x0, v0), (x1, v1)))
            d = sum(l1[3:]) - sum(l0[3:])
            d += 2 * math.pi * np.round((RATE[b] * years / 100 - d) / (2 * math.pi))
            locked[label == k] = p / q * d
    for name, shift in (("integre", None), ("ellipse", move), ("resonance", locked)):
        if shift is None:
            rr, vv = x1[5:], v1[5:]
        else:
            rr, vv = state(a, e, i, node, peri, np.mod(m + shift, 2 * math.pi))
            rr, vv = rr + x1[0], vv + v1[0]
        after = integrate(np.vstack([x1[:5], rr]), np.vstack([v1[:5], vv]), 1000, True)[2]
        text = [f"{list(CLASSES)[k]} {librating(after, sel, *list(CLASSES.values())[k][4:]).sum()}/{len(sel)}" for k, sel in kept.items()]
        print(f"+ {years:g} ans, place par {name} ; en resonance 1 000 ans plus tard : " + " ; ".join(text))
        if name == "ellipse":
            belt = label == 3
            u, w = elements(x1[5:][belt] - x1[0], v1[5:][belt] - v1[0]), elements(rr[belt] - x1[0], vv[belt] - v1[0])
            gap = np.degrees(np.abs((sum(u[3:]) - sum(w[3:]) + math.pi) % (2 * math.pi) - math.pi))
            print("  ceinture, ellipse contre integration, medianes : longitude %.0f deg ; |da|/a %.1e ; |de| %.3f ; |di| %.2f deg" % (
                np.median(gap), np.median(np.abs(u[0] / w[0] - 1)), np.median(np.abs(u[1] - w[1])), np.degrees(np.median(np.abs(u[2] - w[2])))))


if __name__ == "__main__":
    main(float(sys.argv[1]) if len(sys.argv) > 1 else 1000.0)
