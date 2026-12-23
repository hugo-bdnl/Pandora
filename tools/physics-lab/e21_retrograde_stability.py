"""Critères S-3 à S-7 hors du plan (creation-astres.md § 6, TOL-87) : orbites inclinées et rétrogrades.

Trois corps newtoniens, Dormand-Prince 5(4) à pas adaptatif, bibliothèque standard. Unités : au, an, masse solaire
(G = 4 pi^2, à 10^-4 près : sans effet sur un classement). Pas d'aplatissement, de marée ni de relativité.
« 8/8 » : nombre de phases de départ (au pas de 45 degrés) où l'orbite survit. Usage : python e21_retrograde_stability.py [lune|S-6 :|S-6 long|S-7 bref|S-7 long|S-3|seuils|allongée|posée]
(tout le jeu : plus d'une heure sur 12 fils ; une section : 1 à 12 minutes).
"""
import math
import sys
from concurrent.futures import ProcessPoolExecutor

G = 4 * math.pi**2
EARTH, JUP = 3.0035e-6, 9.5458e-4
R_SUN, R_EARTH = 0.00465, 4.26e-5
TOL = 1e-8
# Dormand, Prince 1980
A = ((1 / 5,), (3 / 40, 9 / 40), (44 / 45, -56 / 15, 32 / 9),
     (19372 / 6561, -25360 / 2187, 64448 / 6561, -212 / 729),
     (9017 / 3168, -355 / 33, 46732 / 5247, 49 / 176, -5103 / 18656),
     (35 / 384, 0, 500 / 1113, 125 / 192, -2187 / 6784, 11 / 84))
E = (71 / 57600, 0, -71 / 16695, 71 / 1920, -17253 / 339200, 22 / 525, -1 / 40)


# ---------------------------------------------------------------- limites publiées
def s4(e_p, e_s=0.0):  # [RF20]
    return 0.4031 * (1 - 1.1230 * e_p - 0.1862 * e_s)


def s5_low(e_p):  # [Q21] éq. 9
    return 0.6684 * (1 - 1.236 * e_p)


def s5_up(e_p, e_s=0.0):  # [D06]
    return 0.9309 * (1 - 1.0764 * e_p - 0.9812 * e_s + 0.9446 * e_p * e_s)


def s6(m, e):  # [HW99] éq. 1
    return 0.464 - 0.380 * m - 0.631 * e + 0.586 * m * e + 0.150 * e * e - 0.198 * m * e * e


def s6_retro(m, e):  # [Q20] Table 4, 180 degrés
    return 0.617 - 0.457 * m - 0.787 * e + 0.586 * m * e + 0.163 * e * e - 0.128 * m * e * e


def s7(m, e):  # [HW99] éq. 3
    return 1.60 + 5.10 * e - 2.22 * e * e + 4.12 * m - 4.27 * e * m - 5.09 * m * m + 4.61 * e * e * m * m


def s7_any(m, i, eb, ep):  # [G24] éq. 10 à 12 : (intérieure, extérieure)
    l = math.log10(m)
    xi = (1, l, i, eb, ep, l * l, i * i, eb * eb, ep * ep, l * eb, l * ep, i * eb, l * eb * eb, l * ep * ep,
          i * i * eb, l**3)
    bi = (0.20729, -0.32875, 0.10339, 0.58433, 0.36623, -0.25569, -0.06425, -0.38387, 1.01951, 0.26910, 0.38912,
          -0.19863, -0.25361, -0.30333, 0.09080, -0.05955)
    xo = (1, l, i, eb, ep, l * l, i * i, eb * eb, ep * ep, i * eb, i * ep, i * i * eb, l**3, i**3, eb**3, ep**3)
    bo = (0.23612, -0.29377, 0.22710, 1.06753, 0.62109, -0.21512, -0.06648, -1.52936, -0.4748, -0.31329, -0.00869,
          0.11846, -0.03932, -0.00933, 0.87506, 1.25895)
    return 10 ** sum(b * x for b, x in zip(bi, xi)), 10 ** sum(b * x for b, x in zip(bo, xo))


def verdict_s7(m, eb, i, a, ep):
    """`a` en unités de `a_b`. Règle retenue pour S-7 : [HW99] en prograde (i < 39,2 degrés), [G24] avec 10 % de marge au-delà."""
    if a <= 0:
        return "S-7"
    if math.cos(i) > math.sqrt(0.6):
        lim = s7(m, eb)
        return "S-7" if a < lim else "non évaluée" if eb > 0.7 or a * (1 - ep) < lim else "rien"
    if eb > 0.9 or ep > 0.8:
        return "non évaluée"
    low, up = s7_any(m, i, eb, ep)
    return "S-7" if a < 0.9 * low else "non évaluée" if a < 1.1 * up else "rien"


# ---------------------------------------------------------------- intégration
def deriv(y, g):
    x0, y0, z0, x1, y1, z1, x2, y2, z2 = y[:9]
    g0, g1, g2 = g
    ax, ay, az = x1 - x0, y1 - y0, z1 - z0
    bx, by, bz = x2 - x0, y2 - y0, z2 - z0
    cx, cy, cz = x2 - x1, y2 - y1, z2 - z1
    ra = (ax * ax + ay * ay + az * az) ** -1.5
    rb = (bx * bx + by * by + bz * bz) ** -1.5
    rc = (cx * cx + cy * cy + cz * cz) ** -1.5
    a1, a0, b2, b0, c2, c1 = g1 * ra, g0 * ra, g2 * rb, g0 * rb, g2 * rc, g1 * rc
    return y[9:] + [a1 * ax + b2 * bx, a1 * ay + b2 * by, a1 * az + b2 * bz,
                    c2 * cx - a0 * ax, c2 * cy - a0 * ay, c2 * cz - a0 * az,
                    -b0 * bx - c1 * cx, -b0 * by - c1 * cy, -b0 * bz - c1 * cz]


def elements(r, v, mu):
    d = math.sqrt(sum(x * x for x in r))
    v2, rv = sum(x * x for x in v), sum(x * w for x, w in zip(r, v))
    a = 1 / (2 / d - v2 / mu)
    return a, math.sqrt(max(0.0, (1 - d / a) ** 2 + rv * rv / (mu * a))) if a > 0 else 9.0


def orbit(a, e, inc, phase, mu):
    """Départ au périastre si e > 0 ; noeud sur l'axe x, périastre à `phase` du noeud."""
    q = a * (1 - e)
    v = math.sqrt(mu * (1 + e) / q)
    c, s, ci, si = math.cos(phase), math.sin(phase), math.cos(inc), math.sin(inc)
    return [q * c, q * s * ci, q * s * si], [-v * s, v * c * ci, v * c * si]


def run(case):
    """Corps 0 : hôte ; 1 : compagnon ; 2 : astre jugé. Rend (issue, durée, e max, a min/a0, a max/a0)."""
    kind, masses, first, second, inc, phase, span, lost, radii = case
    g = [G * m for m in masses]
    r1, v1 = orbit(*first, 0.0, 0.0, g[0] + g[1])
    f = masses[1] / (masses[0] + masses[1])
    cr, cv = ([f * x for x in r1], [f * x for x in v1]) if kind == "pair" else ([0.0] * 3, [0.0] * 3)
    mu = g[0] + g[2] + (g[1] if kind == "pair" else 0.0)
    if kind == "kept":  # astre qui garde la vitesse de son ancienne orbite autour de l'hôte seul, étoile posée après
        mu = g[0] + g[2]
    r2, v2 = orbit(*second, inc, phase, mu)
    y = [0.0] * 3 + r1 + [p + q for p, q in zip(r2, cr)] + [0.0] * 3 + v1 + [p + q for p, q in zip(v2, cv)]
    t, h, k1 = 0.0, 1e-4 * second[0] ** 1.5, None
    a0, emax, amin, amax, n = second[0], 0.0, 1e9, 0.0, 0
    k1 = deriv(y, g)
    while t < span:
        ks = [k1]
        for row in A:
            y1 = [yi + h * sum(c * kk for c, kk in zip(row, col)) for yi, col in zip(y, zip(*ks))]
            ks.append(deriv(y1, g))
        # erreur relative à la distance et à la vitesse de l'astre jugé
        err = [h * sum(c * kk for c, kk in zip(E, col)) for col in zip(*ks)]
        d2 = [y1[6 + i] - y1[i] for i in range(3)]
        w2 = [y1[15 + i] - y1[9 + i] for i in range(3)]
        d, w = math.sqrt(sum(x * x for x in d2)), math.sqrt(sum(x * x for x in w2))
        ratio = max(max(map(abs, err[:9])) / d, max(map(abs, err[9:])) / w) / TOL
        if ratio > 1:
            h *= max(0.2, 0.9 * ratio**-0.2)
            continue
        y, k1, t, n = y1, ks[6], t + h, n + 1
        h *= min(4.0, 0.9 * max(ratio, 1e-9) ** -0.2)
        dc = math.sqrt(sum((y[6 + i] - y[3 + i]) ** 2 for i in range(3)))
        if d < radii[0] or dc < radii[1]:
            return "contact", t, emax, amin / a0, amax / a0
        if kind in ("pair", "kept"):
            d2 = [y[6 + i] - (1 - f) * y[i] - f * y[3 + i] for i in range(3)]
            w2 = [y[15 + i] - (1 - f) * y[9 + i] - f * y[12 + i] for i in range(3)]
            d = math.sqrt(sum(x * x for x in d2))
        if d > lost:
            return "perdue", t, emax, amin / a0, amax / a0
        if n % 8 == 0 and kind != "kept":
            a, e = elements(d2, w2, mu)
            emax = max(emax, e)
            if a > 0:
                amin, amax = min(amin, a), max(amax, a)
    return "liée", t, emax, amin / a0, amax / a0


def report(pool, title, cases):
    if len(sys.argv) > 1 and sys.argv[1] not in title:
        return
    print(f"\n{title}", flush=True)
    flat = [(label, [c[:5] + (k * math.pi / 4,) + c[5:] for k in range(8)], limit) for label, c, limit in cases]
    futures = [(label, [pool.submit(run, c) for c in runs], limit) for label, runs, limit in flat]
    for label, fs, limit in futures:
        res = [f.result() for f in fs]
        out = {k: sum(r[0] == k for r in res) for k in ("liée", "perdue", "contact")}
        lost = [r[1] for r in res if r[0] != "liée"]
        kept = [r for r in res if r[0] == "liée"]
        line = f"  {label:<44} {out['liée']}/8 liées, {out['perdue']} perdues, {out['contact']} contacts"
        if lost:
            line += f", fin {min(lost):.3g} à {max(lost):.3g} an"
        if kept:
            line += f", e max {max(r[2] for r in kept):.2f}, a/a0 {min(r[3] for r in kept):.2f} à {max(r[4] for r in kept):.2f}"
        print(line + f" | {limit}", flush=True)


def cross(x, y):
    return [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]]


def star_inside_verdict(a_b, i, phase):
    """Verdict de la règle pour la Terre (circulaire, 1 au, vitesse gardée) quand 1 Msol est posé à a_b du Soleil."""
    rs, vs = orbit(a_b, 0.0, 0.0, 0.0, 2 * G)
    re, ve = orbit(1.0, 0.0, i, phase, G * (1 + EARTH))
    r, v = [p - q / 2 for p, q in zip(re, rs)], [p - q / 2 for p, q in zip(ve, vs)]
    a, e = elements(r, v, 2 * G)
    n1, n2 = cross(r, v), cross(rs, vs)
    tilt = math.atan2(math.hypot(*cross(n1, n2)), sum(p * q for p, q in zip(n1, n2)))
    return verdict_s7(0.5, 0.0, tilt, a / a_b, e)


def star_inside(pool, inside):
    print("\nposée : étoile de 1 Msol posée à l'intérieur de l'orbite de la Terre, 300 ans, 8 phases ; verdict -> issues")
    for i in (0, 60, 90, 120, 180):
        for ab in (.05, .2, .35, .8):
            angle = [k * math.pi / 4 for k in range(8)]
            runs = [pool.submit(run, c[:5] + (p,) + c[5:]) for p, c in zip(angle, [inside(ab, i)] * 8)]
            seen = {}
            for p, f in zip(angle, runs):
                key = (star_inside_verdict(ab, math.radians(i), p), "survit" if f.result()[0] == "liée" else "perdue")
                seen[key] = seen.get(key, 0) + 1
            print(f"  i={i}, a_b={ab} : " + ", ".join(f"{v} -> {o} x{n}" for (v, o), n in sorted(seen.items())), flush=True)


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    deg = math.radians
    hill = (EARTH / 3) ** (1 / 3)
    print("Limites : S-5 e_p=0 : %.4f / %.4f ; e_p=0,5 : %.4f / %.4f" % (s5_low(0), s5_up(0), s5_low(.5), s5_up(.5)))
    for m, e in ((.5, 0), (.5, .5), (.3 / 1.3, .2)):
        print("S-6 mu=%.4f e=%.1f : prograde %.5f, rétrograde %.5f" % (m, e, s6(m, e), s6_retro(m, e)))
    for m, e in ((.5, 0), (.5, .5), (.1, 0), (.1, .5)):
        row = " ; ".join("%d° %.4f-%.4f" % (i, *s7_any(m, deg(i), e, 0)) for i in (0, 90, 180))
        print("S-7 mu=%.1f e=%.1f : HW99 %.4f ; G24 %s" % (m, e, s7(m, e), row))

    def moon(frac, i, ep, span, es=0.0):  # hôte = Terre, compagnon = étoile
        return ("host", (EARTH, 1.0, 1e-12), (1.0, ep), (frac * hill, es), deg(i), span, 3 * hill, (R_EARTH, R_SUN))

    def s_type(a, i, e, span):  # paire 1 + 1 à 1 au
        return ("host", (1.0, 1.0, 9e-6), (1.0, e), (a, 0.0), deg(i), span, 1.5, (1e-3, 1e-3))

    def p_type(a, i, e, span, m2=1.0, ep=0.0):
        return ("pair", (1.0, m2, 9e-6), (1.0, e), (a, ep), deg(i), span, 50.0, (1e-3, 1e-3))

    def twins(a2, i, span=5e3):  # hôte = Soleil, « compagnon » = Jupiter intérieur
        return ("host", (1.0, JUP, JUP), (5.2, 0.0), (a2, 0.0), deg(i), span, 100.0, (R_SUN, 5e-4))

    def inside(a_b, i):  # étoile posée à a_b, la Terre garde sa vitesse
        return ("kept", (1.0, 1.0, EARTH), (a_b, 0.0), (1.0, 0.0), deg(i), 300.0, 100.0, (R_SUN, R_SUN))

    with ProcessPoolExecutor() as pool:
        report(pool, "S-4, S-5 : lune de la Terre, 100 ans",
               [(f"i={i}, e_p={ep}, {x} R_H", moon(x, i, ep, 100.0), lim) for i, ep, x, lim in (
                   (180, 0, .6, "sous Q21"), (180, 0, .65, "sous Q21"), (180, 0, .75, "entre"), (180, 0, .85, "entre"),
                   (180, 0, .92, "entre"), (180, 0, 1.0, "sur D06"), (150, 0, .6, "sous Q21"), (145, 0, .6, "sous Q21"),
                   (180, .5, .22, "sous Q21"), (180, .5, .35, "entre"), (180, .5, .5, "sur D06"),
                   (35, 0, .35, "sous RF20"), (60, 0, .3, "zone Kozai"), (90, 0, .2, "zone Kozai"),
                   (90, 0, .6, "zone Kozai"), (90, 0, .95, "sur D06"), (60, 0, .95, "sur D06"))])
        report(pool, "S-6 : paire 1 + 1 à 1 au, 1000 périodes de paire (700 ans)",
               [(f"i={i}, e={e}, a={a}", s_type(a, i, e, 700.0), lim) for i, e, a, lim in (
                   (0, 0, .25, "sous HW99 .274"), (0, 0, .33, "sur HW99"), (180, 0, .33, "sous Q20 .3885"),
                   (180, 0, .37, "sous Q20"), (180, 0, .45, "sur Q20"), (150, 0, .33, "sous Q20"),
                   (0, .5, .14, "sur HW99 .118"), (180, .5, .14, "sous Q20 .166"), (180, .5, .2, "sur Q20"),
                   (90, 0, .1, "zone Kozai"), (60, 0, .1, "zone Kozai"), (90, 0, .42, "sur Q20"), (60, 0, .42, "sur Q20"),
                   (120, 0, .42, "sur Q20"))])
        report(pool, "S-6 long : même paire, 3 000 périodes (2 100 ans)",
               [(f"i={i}, e={e}, a={a}", s_type(a, i, e, 2100.0), lim) for i, e, a, lim in (
                   (180, 0, .42, "sur Q20"), (180, 0, .45, "sur Q20"),
                   (180, 0, .5, "sur Q20"), (180, 0, .55, "sur Q20"), (180, 0, .65, "sur Q20"),
                   (180, .5, .25, "sur Q20"), (180, .5, .33, "sur Q20"))])
        report(pool, "S-7 long : même paire, 10 000 périodes (7 000 ans)",
               [(f"i={i}, e={e}, a={a}", p_type(a, i, e, 7000.0), lim) for i, e, a, lim in (
                   (180, 0, 1.45, "sur 1,1 x G24 1.305"), (180, .5, 3.0, "sur 1,1 x G24 2.943"))])
        report(pool, "seuils : lune à 0,72 R_H dans la zone Kozai (1,08 x Q21), 100 ans",
               [(f"i={i}", moon(.72, i, 0, 100.0), "sur Q21") for i in (45, 60, 75, 120, 135, 145)])
        report(pool, "allongée : lune rétrograde d'excentricité e_s, 100 ans",
               [(f"e_s={es}, {x} R_H", moon(x, 180, 0, 100.0, es), "D06 %.3f, apoastre %.2f" % (s5_up(0, es), x * (1 + es)))
                for es, x in ((.3, .45), (.3, .7), (.6, .35), (.6, .42), (.8, .15), (.8, .25), (.8, .4))])
        report(pool, "seuils : S-6 rétrograde à 1,2 et 1,55 x Q20, 1 + m2 à 1 au, 1000 périodes au plus (700 ans)",
               [(f"mu={mu}, e={e}, x{x}",
                 ("host", (1 - mu, mu, 9e-6), (1.0, e), (x * s6_retro(mu, e), 0.0), math.pi, 700.0, 1.5, (1e-3, 1e-3)),
                 "a=%.3f" % (x * s6_retro(mu, e)))
                for mu, e in ((.1, 0), (.3, .3), (.9, 0), (.9, .4), (.5, .7)) for x in (1.2, 1.55)])
        report(pool, "seuils : S-6 dans la zone Kozai à 1,08 x Q20, 700 ans",
               [(f"i={i}, mu={mu}, e={e}",
                 ("host", (1 - mu, mu, 9e-6), (1.0, e), (1.08 * s6_retro(mu, e), 0.0), deg(i), 700.0, 1.5, (1e-3, 1e-3)),
                 "a=%.3f" % (1.08 * s6_retro(mu, e)))
                for mu, e in ((.1, 0), (.5, .5), (.9, 0)) for i in (45, 90, 135, 145)])
        report(pool, "S-7 bref : paire 1 + 1 (ou 1 + 0,111) à 1 au, 1000 ans",
               [(f"i={i}, m2={m2}, e={e}, e_p={ep}, a={a}", p_type(a, i, e, 1000.0, m2, ep),
                 "G24 %.3f-%.3f ; HW99 %.3f" % (*s7_any(m2 / (1 + m2), deg(i), e, ep), s7(m2 / (1 + m2), e)))
                for i, m2, e, ep, a in (
                   (0, 1.0, 0, 0, 1.9), (0, 1.0, 0, 0, 2.45), (180, 1.0, 0, 0, 1.2), (180, 1.0, 0, 0, 1.45),
                   (180, 1.0, 0, 0, 1.7), (180, 1.0, 0, 0, 2.0), (90, 1.0, 0, 0, 1.5), (90, 1.0, 0, 0, 1.9),
                   (90, 1.0, 0, 0, 2.3), (180, 1.0, .5, 0, 1.7), (180, 1.0, .5, 0, 2.2), (180, 1.0, .5, 0, 3.0),
                   (90, 1.0, .5, 0, 1.7), (90, 1.0, .5, 0, 2.5), (90, 1.0, .5, 0, 3.6), (180, .1111, 0, 0, 1.9),
                   (180, 1.0, 0, .4, 2.0), (180, 1.0, 0, .4, 4.5), (60, 1.0, .5, 0, 2.0), (60, 1.0, .5, 0, 3.6))])
        report(pool, "S-3 : deux Jupiter, intérieur à 5,2 au, 5 000 ans (Hill prograde : 1,346)",
               [(f"i={i}, a2/a1={x}", twins(5.2 * x, i), lim) for i, x, lim in (
                   (0, 1.1154, "S-3"), (0, 1.25, "S-3"), (180, 1.1154, "S-3"), (180, 1.25, "S-3"), (150, 1.25, "S-3"),
                   (60, 1.1154, "S-3"), (90, 1.1154, "S-3"), (90, 1.25, "S-3"), (120, 1.1154, "S-3"), (120, 1.25, "S-3"),
                   (90, 2.0, "rien"), (60, 2.0, "rien"))])
        if len(sys.argv) < 2 or sys.argv[1] == "posée":
            star_inside(pool, inside)


if __name__ == "__main__":
    main()
