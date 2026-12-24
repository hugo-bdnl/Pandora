"""Cas chiffres d'E2.2a (docs/physics/evenements-astres.md, TOL-89 a TOL-98) : reste et orbites apres une supernova, energie recue,
part liee et amas d'une rupture par maree, pose hyperbolique, pole terrestre au-dela de 2076, erreur de la rotation terrestre.

Usage : python tools/physics-lab/e22_event_cases.py            (environ 1 min ; numpy et scipy pour les integrations de controle)
"""
import contextlib
import io
import math

import numpy as np
from scipy.integrate import solve_ivp

with contextlib.redirect_stdout(io.StringIO()):
    from e22_stellar_end import lookup, remnant, table

GM_N, AU, G, C = 1.3271244e20, 149597870700.0, 6.67430e-11, 299792458.0
MSUN = GM_N / G
E_MAX, V_E, ROCHE = 2.03e44, 0.7e44, 2.456
EPS = math.radians(84381.448 / 3600)


def orbit(r, v, mu):
    r, v = np.array(r, float), np.array(v, float)
    d = np.linalg.norm(r)
    a = 1 / (2 / d - v @ v / mu)
    e = np.linalg.norm(np.cross(v, np.cross(r, v)) / mu - r / d)
    return a, e


# 1. supernova -------------------------------------------------------------------------------------------------------------------
def supernova(m0, rows, forced=False):
    mf, mco, _ = lookup(rows, m0)
    x = remnant(mf, mco, forced=forced)
    ej, nu = m0 - x["bar"], x["bar"] - x["m"]
    return x, mco, mf, ej, nu


def shell(m0, mr, d_au, energy=V_E):
    """Perte instantanee contre ejecta reels : boule uniforme en expansion homologue (theoreme de Gauss)."""
    vmax = math.sqrt(10 * energy / 3 / ((m0 - mr) * MSUN))
    mu0, mur, d = GM_N * m0, GM_N * mr, d_au * AU

    def f(t, y):
        r = math.hypot(y[0], y[1])
        mu = mur + (mu0 - mur) * min(1, (r / (vmax * max(t, 1e-3))) ** 3)
        return [y[2], y[3], -mu * y[0] / r ** 3, -mu * y[1] / r ** 3]
    v = math.sqrt(mu0 / d)
    end = 60 * d / vmax
    y = solve_ivp(f, (0, end), [d, 0, 0, v], rtol=1e-11, atol=1e-3, max_step=end / 3000).y[:, -1]
    return orbit([d, 0, 0], [0, v, 0], mur), orbit([y[0], y[1], 0], [y[2], y[3], 0], mur)


def received(d, gm, radius, energy=E_MAX):
    fluence = energy / (4 * math.pi * d * d)
    return fluence, fluence * math.pi * radius ** 2, 0.6 * gm * gm / (G * radius)


# 2. rupture ---------------------------------------------------------------------------------------------------------------------
def split(mu_p, mu_s, radius, d, a):
    """Part echappee f, s = r_crit/R, decalages des amas selon la verticale (en R) et kappa."""
    s = d * d / (2 * a - d) / radius
    if s >= 1 or s <= -1:
        return (0.0 if s >= 1 else 1.0), s, 0.0, 0.0
    return (1 - s) ** 2 * (2 + s) / 4, s, 0.75 * (1 + s) ** 2 / (2 + s), min(6.0, 0.35 * d / radius)


def clusters(mu_p, mu_s, radius, d, a, q):
    """Etats des deux amas par rapport a P, puis energies obtenues (trois corps) en unites mu R/d^2."""
    f, s, zu, kappa = split(mu_p, mu_s, radius, d, a)
    mu = mu_p + mu_s
    v2 = mu * (2 / d - 1 / a)
    vt = math.sqrt(mu * q * (2 - q / a)) / d
    v = np.array([-math.sqrt(max(0, v2 - vt * vt)), vt])
    u, r, speed = np.array([1.0, 0.0]), np.array([d, 0.0]), math.sqrt(v2)
    big_u, big_b = (1 - f) * kappa * radius, -f * kappa * radius
    zu *= radius
    zb = -f * zu / (1 - f)
    aim = mu / (d + zb) - mu / (d + zu)
    w = (aim + mu / (d + big_u) - mu / (d + big_b)) / speed
    for _ in range(5):
        w -= (((speed + (1 - f) * w) ** 2 - (speed - f * w) ** 2) / 2 - mu / (d + big_u) + mu / (d + big_b) - aim) / speed
    states = (r + big_b * u, v - f * w * v / speed, r + big_u * u, v + (1 - f) * w * v / speed)
    mus = [mu_p, (1 - f) * mu_s, f * mu_s]

    def rhs(_, y):
        x = y[:6].reshape(3, 2)
        acc = np.zeros((3, 2))
        for i in range(3):
            for j in range(3):
                if i != j:
                    g = x[j] - x[i]
                    acc[i] += mus[j] * g / (g @ g) ** 1.5
        return np.concatenate([y[6:], acc.ravel()])
    y0 = np.concatenate([[0, 0], states[0], states[2], [0, 0], states[1], states[3]])
    y = solve_ivp(rhs, (0, 60 * math.sqrt(d ** 3 / mu)), y0, rtol=1e-9, atol=1e-7 * radius).y[:, -1]
    unit = mu * radius / d ** 2
    got = []
    for i in (1, 2):
        x, w_ = y[2 * i:2 * i + 2] - y[:2], y[6 + 2 * i:8 + 2 * i] - y[6:8]
        got.append((w_ @ w_ / 2 - (mu_p + mus[i]) / np.linalg.norm(x)) / unit)
    gap = np.linalg.norm(y[4:6] - y[2:4]) / radius
    return f, s, (v2 / 2 - mu / (d + zb)) / unit, (v2 / 2 - mu / (d + zu)) / unit, got[0], got[1], gap


# 3. visiteurs inventes ----------------------------------------------------------------------------------------------------------
def pose(mu, v_inf, lon, lat, theta, q, dt):
    """Etat relatif au centre, axes ICRF, dt secondes apres le passage (§ 3.2)."""
    ce, se = math.cos(EPS), math.sin(EPS)

    def icrf(x):
        return np.array([x[0], x[1] * ce - x[2] * se, x[1] * se + x[2] * ce])
    s = icrf([-math.cos(lat) * math.cos(lon), -math.cos(lat) * math.sin(lon), -math.sin(lat)])
    t = np.cross(s, icrf([0, 0, 1]))
    t = t / np.linalg.norm(t) if np.linalg.norm(t) > 1e-9 else np.array([1.0, 0, 0])
    b = math.cos(theta) * t + math.sin(theta) * np.cross(s, t)
    em1 = q * v_inf ** 2 / mu
    e, root = 1 + em1, math.sqrt(em1 * (2 + em1))
    a, m = mu / v_inf ** 2, v_inf ** 3 / mu * dt
    p, w = s / e + root / e * b, root / e * s - b / e
    h = math.copysign(min(math.asinh(abs(m) / em1), (6 * abs(m)) ** (1 / 3)), m)      # au-dela de la racine : Newton monotone
    for _ in range(100):
        # e sinh h - h, sans perte pres de 0
        step = (em1 * math.sinh(h) + (math.sinh(h) - h) - m) / (e * math.cosh(h) - 1)
        h -= step
        if abs(step) <= 1e-15 * max(1.0, abs(h)):
            break
    x = a * (em1 - 2 * math.sinh(h / 2) ** 2)
    r = a * (em1 + 2 * e * math.sinh(h / 2) ** 2)
    k = math.sqrt(mu * a) / r
    return x * p + a * root * math.sinh(h) * w, -k * math.sinh(h) * p + k * root * math.cosh(h) * w, e


def reread(mu, r, v):
    """Vitesse a l'infini, direction de fuite amont, perihelie, temps depuis le passage."""
    h, d = np.cross(r, v), np.linalg.norm(r)
    v_inf = math.sqrt(v @ v - 2 * mu / d)
    a, h2 = mu / v_inf ** 2, h @ h
    e = math.sqrt(1 + h2 / (a * mu))
    ev = np.cross(v, h) / mu - r / d
    p = ev / np.linalg.norm(ev)
    s = p / e + math.sqrt(h2 / (a * mu)) / e * np.cross(h / math.sqrt(h2), p)
    sh = (r @ v) / math.sqrt(mu * a) / e
    return v_inf, s, h2 / (mu * (1 + e)), (e * sh - math.asinh(sh)) * a / v_inf


# 4. pole terrestre --------------------------------------------------------------------------------------------------------------
XPOL, YPOL = (5453.282155, 0.4252841, -0.00037173, -0.000000152), (-73750.930350, -0.7675452, -0.00018725, 0.000000231)
XYPER = ((256.75, -819.940624, 75004.344875, 81491.287984, 1558.515853), (708.15, -8444.676815, 624.033993, 787.163481, 7774.939698),
         (274.20, 2600.009459, 1251.136893, 1251.296102, -2219.534038), (241.45, 2755.175630, -1102.212834, -1257.950837, -2523.969396),
         (2309.00, -167.659835, -2660.664980, -2966.799730, 247.850422), (492.20, 871.855056, 699.291817, 639.744522, -846.485643),
         (396.10, 44.769698, 153.167220, 131.600209, -1393.124055), (288.90, -512.313065, -950.865637, -445.040117, 368.526116),
         (231.10, -819.415595, 499.754645, 584.522874, 749.045012), (1610.00, -538.071099, -145.188210, -89.756563, 444.704518),
         (620.00, -189.793622, 558.116553, 524.429630, 235.934465), (157.87, -402.922932, -23.923029, -13.549067, 374.049623),
         (220.30, 179.516345, -165.405086, -210.157124, -171.330180), (1200.00, -9.814756, 9.344131, -44.919798, -22.899655))
T1 = 28123.5 / 36525                                     # 2076-12-31 00:00 TDB, siecles depuis J2000 (T0_MAX)


def vondrak(t):
    x, y = (sum(c * t ** i for i, c in enumerate(p)) for p in (XPOL, YPOL))
    for period, cx, cy, sx, sy in XYPER:
        w = 2 * math.pi * t / period
        x += cx * math.cos(w) + sx * math.sin(w)
        y += cy * math.cos(w) + sy * math.sin(w)
    x, y = (c * math.pi / 648000 for c in (x, y))
    return np.array([x, y, math.sqrt(1 - x * x - y * y)])


def iau(t):
    a, d = math.radians(-0.641 * t), math.radians(90 - 0.557 * t)
    return np.array([math.cos(d) * math.cos(a), math.cos(d) * math.sin(a), math.sin(d)])


def earth_pole(t):
    if t <= T1:
        return iau(t)
    k = vondrak(t) + (iau(T1) - vondrak(T1))
    return k / np.linalg.norm(k)


def angle(a, b):
    return math.degrees(math.atan2(np.linalg.norm(np.cross(a, b)), a @ b))


def delta_t(y):
    if y < 2050:
        return 62.92 + 0.32217 * (y - 2000) + 0.005589 * (y - 2000) ** 2
    return -20 + 32 * ((y - 1820) / 100) ** 2 - (0.5628 * (2150 - y) if y < 2150 else 0)


def main():
    rows = table()
    print("SN1 reste : M0 | Mf | M_CO | nature | M reste | baryonique | f_fb | ejecte | neutrinos | rayon m | v_ej km/s")
    for m0 in (8.25, 10, 15, 20, 23, 28, 28.0, 40, 60):
        forced = m0 == 28.0 and isinstance(m0, float)
        x, mco, mf, ej, nu = supernova(m0, rows, forced)
        radius = 12450.0 if x["kind"] == "NS" else 2 * GM_N * x["m"] / C ** 2
        speed = math.sqrt(2 * V_E / (ej * MSUN)) / 1e3
        print(" %s%s | %.4f | %.4f | %s | %.6f | %.6f | %.6f | %.6f | %.6f | %.1f | %.0f" % (
            m0, " forcee" if forced else "", mf, mco, x["kind"], x["m"], x["bar"], x["ffb"], ej, nu, radius, speed))
    print("SN2 orbites, 10 Msol, perte seule (sans impulsion)")
    d, v = AU, math.sqrt(GM_N * 10 / AU)
    for name, mr, r_, v_ in (("liee", 7, [d, 0, 0], [0, v, 0]), ("liberee", 1.4, [d, 0, 0], [0, v, 0]),
                             ("e = 0,3 au periastre", 7, [0.7 * d, 0, 0], [0, v * math.sqrt(1.3 / 0.7), 0]),
                             ("e = 0,3 a l'apoastre", 5, [1.3 * d, 0, 0], [0, v * math.sqrt(0.7 / 1.3), 0]),
                             ("impulsion 20 km/s vers la planete", 7, [d, 0, 0], [-20e3, v, 0])):
        a, e = orbit(r_, v_, GM_N * mr)
        print("  %-34s a = %.9f au  e = %.9f  v_inf = %.6f km/s" % (name, a / AU, e, math.sqrt(-GM_N * mr / a) / 1e3 if a < 0 else 0))
    print("SN3 perte instantanee contre ejecta en expansion : a, e")
    for c in ((10, 7, 0.1), (10, 7, 1), (10, 7, 10), (15, 1.314, 1), (15, 1.314, 30)):
        (a, e), (b, g) = shell(*c)
        print("  %s : %.6f %.6f | %.6f %.6f | ecart a %.1e e %.1e" % (c, a / AU, e, b / AU, g, b / a - 1, g - e))
    print("SN4 energie recue : corps, d | J/m2 | J | liaison J | rapport | distance du rapport 1")
    for name, gm, radius, dist in (("Terre", 3.986004355070226e14, 6371008.4, 1), ("Terre", 3.986004355070226e14, 6371008.4, 2),
                                   ("Terre", 3.986004355070226e14, 6371008.4, 30), ("Jupiter", 1.2668653e17, 69911000.0, 5.2)):
        w, e, b = received(dist * AU, gm, radius)
        print("  %s %g au | %.6e | %.6e | %.6e | %.6g | %.3f au" % (name, dist, w, e, b, e / b, dist * math.sqrt(e / b)))
    print("  Terre a 4,2465 al : %.4e J/m2" % received(4.2465 * 9.4607304725808e15, 1, 1)[0])
    print("R1 rupture : cas | a_fluide m | s | f echappee | f calcul N-corps")
    sun, earth, r_e = 1.3271244004127942e20, 3.986004355070226e14, 6371008.4
    for name, a in (("a = 0,5 au", 0.5 * AU), ("a = 1,5 au", 1.5 * AU), ("a = 2,6 au", 2.6 * AU), ("a = 20 au", 20 * AU),
                    ("v_inf = 5 km/s", -(sun + earth) / 5e3 ** 2), ("v_inf = 40 km/s", -(sun + earth) / 4e4 ** 2)):
        d = ROCHE * r_e * (sun / earth) ** (1 / 3)
        f, s, zu, kappa = split(sun, earth, r_e, d, a)
        z = np.linspace(-1, 1, 200001)
        num = np.where(z > s, 1 - z * z, 0).sum() / (1 - z * z).sum()
        print("  %-15s d = %.3f s = %.9f f = %.9f (quadrature %.6f) z_u = %.6f kappa = %.2f" % (name, d, s, f, num, zu, kappa))
    d = ROCHE * r_e * (sun / earth) ** (1 / 3)
    a, q, mu = 2.6 * AU, 0.7 * d, sun + earth
    e = 1 - q / a
    ec = math.acos((1 - d / a) / e)
    print("  instant : a = 2,6 au, q = 0,7 d, depart a l'aphelie %.6f au (v = %.9f m/s) : franchissement a %.6f s ; periastre %.6f s ; |dr/dt| = %.1f m/s" % (
        a * (1 + e) / AU, math.sqrt(mu / a * (1 - e) / (1 + e)), math.sqrt(a ** 3 / mu) * (math.pi - ec + e * math.sin(ec)), math.pi * math.sqrt(a ** 3 / mu),
        math.sqrt(mu * a) * e * math.sin(ec) / d))
    print("R2 amas : 20 cas par couple (s de -0,8 a 0,8 ; q/d de 0,3 a 0,99)")
    for name, mp, ms, radius in (("Terre/Soleil", sun, earth, r_e), ("Jupiter/Soleil", sun, 1.2668653e17, 69911000.0),
                                 ("Lune/Terre", earth, 4.902800118e12, 1737400.0), ("d/R = 10", earth * (10 / ROCHE) ** 3, earth, r_e),
                                 ("d/R = 8", earth * (8 / ROCHE) ** 3, earth, r_e)):
        d, good, off = ROCHE * radius * (mp / ms) ** (1 / 3), 0, []
        for s in (-0.8, -0.4, 0.001, 0.4, 0.8):
            for qd in (0.3, 0.6, 0.9, 0.99):
                x = clusters(mp, ms, radius, d, (d * d / (s * radius) + d) / 2, qd * d)
                good += x[4] < 0 < x[5] and x[6] > 30
                off += [abs(x[4] - x[2]), abs(x[5] - x[3])]
        print("  %-15s d/R = %.1f : %d/20 separes, un lie et un echappe ; ecart d'energie max %.2f, median %.2f mu R/d2" % (
            name, d / radius, good, max(off), np.median(off)))
    print("V1 pose hyperbolique : v_inf, lon, lat, theta (deg), q (au), dt (j) -> e, deviation (deg), r (m), v (m/s)")
    for vi, lon, lat, th, q, dt in ((26400.0, 0, 0, 0, 0.25, -365.25), (32000.0, 60, 30, 120, 2, -3652.5), (58000.0, 290, -5, 200, 1.35, 100)):
        r, v, e = pose(sun, vi, *(math.radians(x) for x in (lon, lat, th)), q * AU, dt * 86400)
        print("  ", (vi, lon, lat, th, q, dt), "e = %.9f dev = %.6f" % (e, 2 * math.degrees(math.asin(1 / e))),
              " ".join("%.9e" % x for x in (*r, *v)))
    rng, worst = np.random.default_rng(1), np.zeros(4)
    for _ in range(20000):
        vi, q = 10 ** rng.uniform(3, 5.3), 10 ** rng.uniform(8.845, 12.87)
        lon, lat, th = rng.uniform(0, 6.28), rng.uniform(-1.57, 1.57), rng.uniform(0, 6.28)
        dt = 10 ** rng.uniform(4, 9.8) * rng.choice((-1, 1))
        r, v, _ = pose(sun, vi, lon, lat, th, q, dt)
        if np.linalg.norm(r) > 1e15:
            continue
        cr, cv = np.array([1e9, -5e8, 2e8]), np.array([9.0, -8.0, 3.0])
        got = reread(sun, (r + cr) - cr, (v + cv) - cv)
        far = pose(sun, vi, lon, lat, th, q, -1e16)[1]
        worst = np.maximum(worst, [abs(got[0] / vi - 1), np.linalg.norm(np.cross(got[1], far / np.linalg.norm(far))) if vi > 2e4 else 0,
                                   abs(got[2] / q - 1), abs(got[3] - dt) / abs(dt)])
    print("   relecture, pires ecarts relatifs v_inf, direction (approchee par t = -1e16 s), q, instant :", worst)
    print("L1 pole terrestre : annee | x y z | ecart au modele IAU (deg) | a Vondrak (deg) | inclinaison sur l'ecliptique J2000")
    ecl = np.array([0, -math.sin(EPS), math.cos(EPS)])
    for y in (2000, 2100, 2500, 3000, 5000, 8000, 12077):
        t = (y - 2000) / 100
        k = earth_pole(t)
        print("  %d | %.12f %.12f %.12f | %.4f | %.5f | %.3f (IAU %.3f)" % (y, *k, angle(k, iau(t)), angle(k, vondrak(t)), angle(k, ecl), angle(iau(t), ecl)))
    print("L2 rotation : annee, ecart de face (deg)", [(y, round((delta_t(y) - 69.184) * 360.9856 / 86400, 1)) for y in (2077, 2176, 2276, 2576, 2885, 3000, 7000)])


if __name__ == "__main__":
    main()
