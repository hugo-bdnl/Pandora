"""Points ouverts PO-1, PO-3, PO-6 et PO-8 de la spec 006 (docs/physics/evenements-astres.md, exemples-astres.md § 1.5).

Température et éclat V d'une étoile à neutrons, impulsion après retombée, préréglages des visiteurs (Horizons), effet de σ(A1).
Usage : python tools/physics-lab/e22_open_points.py   (réseau au premier lancement, réponses gardées dans .cache/e22-visitors)
"""
import json
import math
import sys

import numpy as np
from scipy.integrate import DOP853

from e22_event_cases import EPS, lookup, pose, remnant, reread, table
from e22_visitors import AU, CACHE, DAY, VISITORS, nongravitational, vectors

R_SUN, T_SUN, R_NS = 6.957e8, 5772.0, 12450.0
C2 = 6.62607015e-34 * 299792458.0 / 1.380649e-23
GM_SUN = 1.32712440041279419e20
YEAR = 365.25 * DAY


def x_v(t):
    return math.expm1(C2 / (555.5e-9 * t))


def neutron_star():
    rho_edge = (44900 / T_SUN) ** 4 * 10 ** (0.4 * (-4.010 + 0.085))
    print("PO-1  M  L(Lsun)  T(K)  rho_V  rho_V corps noir pur  E/Esun  M_V  T_eq/T_eq(Soleil)")
    for m in (1.107936, 1.314028, 1.701225, 1.896497, 2.5):
        lum = 0.02 * m ** (2 / 3) / 0.01
        t = T_SUN * (lum / (R_NS / R_SUN) ** 2) ** 0.25
        rho = rho_edge * x_v(44900) / x_v(t)
        e = rho * (R_NS / R_SUN) ** 2
        print("  %.6f %.7f %.1f %.4f %.1f %.6e %.2f %.4f" % (m, lum, t, rho, x_v(T_SUN) / x_v(t), e, 4.81 - 2.5 * math.log10(e), lum ** 0.25))
    print("  rho_V(44900) = %.5f ; corps noir pur %.5f" % (rho_edge, x_v(T_SUN) / x_v(44900)))


def kick(rows):
    print("PO-3  M0  f_fb  M_fb  f  v tirée z=0  v appliquée")
    for m0, forced in ((10, False), (15, False), (20, False), (28, True), (40, False)):
        mf, mco, _ = lookup(rows, m0)
        rem = remnant(mf, mco, forced=forced)
        fb = rem["bar"] - 1.0
        frac = fb / (mf - 1.0)
        f = 1.0 if fb <= 0.2 + 1e-12 else 1 - frac
        print("  %g %.6f %.6f %.6f %.4f %.4f" % (m0, frac, fb, f, math.exp(5.6), math.exp(5.6) * f))


def to_ecliptic(v):
    c, s = math.cos(EPS), math.sin(EPS)
    return np.array([v[0], v[1] * c + v[2] * s, -v[1] * s + v[2] * c])


def presets():
    """Asymptote d'arrivée depuis l'état Horizons barycentrique de 1976 (masse totale), q et t_q héliocentriques du § 3.1."""
    data = json.loads((CACHE.parents[1] / "data/bodies/bodies.json").read_text(encoding="utf-8"))["bodies"]
    mu_tot = GM_SUN + sum(b["gm_m3_per_s2"]["value"] for b in data if b["horizons_id"] in list("45678"))
    passage = {"1I": (2458005.994585, 0.256050342), "2I": (2458826.053623, 2.006523260), "3I": (2460977.982345, 1.356449297)}
    out = {}
    print("PO-6  v_inf(km/s) lambda beta RA Dec theta q")
    for name, command in VISITORS.items():
        tp, q = passage[name]
        far, = vectors(command, [2442778.5], "far-" + name)
        near = vectors(command, [tp], f"atq-{name}-{tp}", "500@10")[0][1]
        v_inf, s, _, _ = reread(mu_tot, far[1][:3], far[1][3:])
        src = -s
        ecl = to_ecliptic(src)
        lam, bet = math.atan2(ecl[1], ecl[0]) % (2 * math.pi), math.asin(ecl[2])
        dot = lambda th: near[:3] @ pose(GM_SUN, v_inf, lam, bet, th, q * AU, 0.0)[0]
        theta = max(np.radians(np.arange(0, 360, 0.1)), key=dot)
        r = pose(GM_SUN, v_inf, lam, bet, theta, q * AU, 0.0)[0]
        ang = math.degrees(math.acos(min(1, r @ near[:3] / np.linalg.norm(r) / np.linalg.norm(near[:3]))))
        print("  %s %.4f %.3f %.3f  %.3f %+.3f  %.1f  %.6f  écart au périhélie %.2f deg" % (
            name, v_inf / 1e3, math.degrees(lam), math.degrees(bet), math.degrees(math.atan2(src[1], src[0])) % 360,
            math.degrees(math.asin(src[2])), math.degrees(theta), q, ang))
        out[name] = v_inf
    return out


def spread(v_infs):
    """Écart de position dû à A1 ± σ, Soleil seul, départ un an avant le passage (celui du § 3.1)."""
    years = (10, 100, 1000, 10000)
    print("PO-8  écart (km) dû à σ(A1) à +10, +100, +1 000, +10 000 ans ; puis distance au Soleil (au)")
    for name, command in VISITORS.items():
        orbit = json.loads((CACHE / f"sbdb-{name}.json").read_text(encoding="utf-8"))["orbit"]
        base = {m["name"]: float(m["value"]) for m in orbit["model_pars"]}
        sig = float(next(m["sigma"] for m in orbit["model_pars"] if m["name"] == "A1"))
        tp = {"1I": 2458005.994585, "2I": 2458826.053623, "3I": 2460977.982345}[name]
        y0 = vectors(command, [tp - 365.25], f"helio-{name}-{tp}", "500@10")[0][1]
        ends = []
        for model in (base, {**base, "A1": base["A1"] + sig}):
            def rhs(_, y):
                r, v = y[:3], y[3:]
                return np.concatenate([v, -GM_SUN * r / np.linalg.norm(r) ** 3 + nongravitational(r, v, GM_SUN, model)])
            solver, got, times = DOP853(rhs, 0, y0, 10002 * YEAR, rtol=1e-12, atol=1e-3), [], [(1 + n) * YEAR for n in years]
            while len(got) < 4:
                solver.step()
                while len(got) < 4 and times[len(got)] <= solver.t:
                    got.append(solver.dense_output()(times[len(got)])[:3])
            ends.append(got)
        print("  %s %s ; %s" % (name, " ".join("%.2e" % (np.linalg.norm(a - b) / 1e3) for a, b in zip(*ends)),
                                " ".join("%.0f" % (np.linalg.norm(a) / AU) for a in ends[0])))
        el = {e["name"]: (float(e["value"]), float(e["sigma"])) for e in orbit["elements"] if e["sigma"]}
        (e, se), (q, sq) = el["e"], el["q"]
        dv = v_infs[name] / 2 * math.hypot(se / (e - 1), sq / q)
        angle = max(math.radians(el[k][1]) for k in ("i", "om", "w"))
        print("     σ(e), σ(q) : δv∞ = %.3g m/s soit %.2g km/an ; σ(angle) max : %.2g km/an" % (
            dv, dv * YEAR / 1e3, v_infs[name] * angle * YEAR / 1e3))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    neutron_star()
    kick(table())
    spread(presets())
