"""Pas des masses-tests avec une etoile compagne (D165) : implementation independante de evenements-corps-massifs.md
paragraphe 6.4, table de T19 (paragraphe 10.2). Bibliotheque standard seule.

    python tools/physics-lab/e21_dt_max_close_star.py
"""
import math

GM_SUN = 1.3271244004127947e20  # GM_SUN_M3_PER_S2 de crates/sim/src/constants.rs, m^3/s^2
GM_SUN_NOMINAL = 1.3271244e20  # IAU 2015 B3
AU = 149_597_870_700.0
DAY = 86_400.0
E_M = 0.2056
XI0 = 10.0
STAR_GM = 0.08 * GM_SUN_NOMINAL
BELT_Q = 5.5 * AU
CAP_BELT = 4.0 * DAY
MU_J = 1.267e17  # valeur de test (ordre de Jupiter), pas une constante physique
MU_T = 4.0e14  # valeur de test du paragraphe 10.1


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def osc(b1, b2):
    """(a, e, P, q) osculateurs, a = None si non lie."""
    r = [y - x for x, y in zip(b1[0], b2[0])]
    v = [y - x for x, y in zip(b1[1], b2[1])]
    mu = b1[2] + b2[2]
    d = math.sqrt(dot(r, r))
    eps = dot(v, v) / 2 - mu / d
    h2 = dot(r, r) * dot(v, v) - dot(r, v) ** 2
    e = math.sqrt(max(0.0, 1 + 2 * eps * h2 / mu**2))
    q = h2 / (mu * (1 + e))
    if not eps < 0:
        return None, e, None, q
    a = -mu / (2 * eps)
    return a, e, 2 * math.pi * math.sqrt(a**3 / mu), q


def amplitude(bodies, i, k, p, s):
    """Facteur d'amplitude de D61 a la longueur s (None : negligeable)."""
    mi, mk = bodies[i][2], bodies[k][2]
    if p in (i, k):
        j = k if i == p else i
        amp = bodies[j][2] / bodies[p][2] * s
        return min(1.0, (1.0e4 / amp) ** (1 / 8.5)) if amp > 1000.0 else None
    xi = mi * mk / (mi + mk) ** 2 * s * (s / AU) ** 4
    return (XI0 / xi) ** (1 / 8.5)


def companion(bodies, p):
    return any(j != p and b[2] >= STAR_GM for j, b in enumerate(bodies))


def dt_max(bodies, p, rule="D165"):
    """(dt_max en jours, brut en jours)."""
    comp = rule == "D165" and companion(bodies, p)
    best = math.inf
    for i in range(len(bodies)):
        for k in range(i + 1, len(bodies)):
            a, e, period, _ = osc(bodies[i], bodies[k])
            if a is None:
                continue
            f = amplitude(bodies, i, k, p, a)
            if f is None:
                continue
            peri = 1.0 if comp else min(1.0, (max(0.0, 1 - e) / (1 - E_M)) ** 1.5)
            best = min(best, period / 2.7 * f * peri)
    raw = best
    if comp and p is not None:
        for j, b in enumerate(bodies):
            if j != p and b[2] >= STAR_GM and osc(bodies[p], b)[3] <= BELT_Q:
                best = min(best, CAP_BELT)
    d = 32 * DAY
    while d > best and d > 32 * DAY / 32768:
        d /= 2
    return d / DAY, raw / DAY


def local_cap_days(bodies, p):
    """Plafond local (min sur les couples) a l'etat donne, en jours."""
    if not companion(bodies, p):
        return math.inf
    best = math.inf
    for i in range(len(bodies)):
        for k in range(i + 1, len(bodies)):
            s = math.dist(bodies[i][0], bodies[k][0])
            f = amplitude(bodies, i, k, p, s)
            if f is None:
                continue
            c = 2 * math.pi * math.sqrt(s**3 / (bodies[i][2] + bodies[k][2])) / 2.7 * f
            if p in (i, k):
                c /= (1 - E_M) ** 1.5
            best = min(best, c)
    return best / DAY


def around(c, gm, a, e, sign=1.0):
    """Corps de GM `gm` au pericentre de son orbite (a, e) autour de `c`, sur +x, vitesse sur +y."""
    q = a * (1 - e)
    v = math.sqrt((c[2] + gm) * (1 + e) / q)
    return ([c[0][0] + sign * q, c[0][1], 0.0], [c[1][0], c[1][1] + sign * v, 0.0], gm)


def main():
    sun = ([0.0] * 3, [0.0] * 3, GM_SUN)
    s = lambda d, e=0.0, m=1.0: around(sun, m * GM_SUN, d * AU, e)
    j = lambda st, a, e: around(st, MU_J, a * AU, e)
    t = lambda st, a, e: around(st, MU_T, a * AU, e)
    cases = [
        ("V1", "S(2)", [sun, s(2)], 0),
        ("V2", "S(10)", [sun, s(10)], 0),
        ("V3", "S(10) + J(0,34 ; 0,99)", [sun, s(10), j(s(10), 0.34, 0.99)], 0),
        ("V4", "V3, etoile a 0,079 Msol", [sun, s(10, 0, 0.079), j(s(10, 0, 0.079), 0.34, 0.99)], 0),
        ("V5", "S(5, e = 0,5)", [sun, s(5, 0.5)], 0),
        ("V6", "S(5,51)", [sun, s(5.51)], 0),
        ("V7", "S(1000) + T(0,05 ; 0)", [sun, s(1000), t(s(1000), 0.05, 0)], 0),
        ("V8", "S(1000) + T(0,4 ; 0)", [sun, s(1000), t(s(1000), 0.4, 0)], 0),
        ("V9", "V3 sans le Soleil", [s(10), j(s(10), 0.34, 0.99)], None),
        ("V10", "J autour du Soleil (5,2 ; 0,99), S(1000)", [sun, s(1000), j(sun, 5.2, 0.99)], 0),
        ("V11", "V10 sans etoile", [sun, j(sun, 5.2, 0.99)], 0),
        ("V12", "S(2), 0,5 Msol", [sun, s(2, 0, 0.5)], 0),
        ("V13", "S(10) + J(0,34 ; 0,99), 20 Msol", [sun, s(10, 0, 20), j(s(10, 0, 20), 0.34, 0.99)], 0),
        ("V14", "S(2) + T(0,1 ; 0), 3 Msol", [sun, s(2, 0, 3), t(s(2, 0, 3), 0.1, 0)], 0),
    ]
    print("cas | configuration | dt_max D165 (j) | brut (j) | dt_max D61 (j) | plafond local (j)")
    for name, label, b, p in cases:
        d, raw = dt_max(b, p)
        print(f"{name} | {label} | {d:g} | {raw:.4f} | {dt_max(b, p, 'D61')[0]:g} | {local_cap_days(b, p):.6f}")


if __name__ == "__main__":
    main()
