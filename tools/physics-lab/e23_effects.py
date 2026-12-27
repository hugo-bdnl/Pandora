"""Cas chiffrés de docs/physics/effets-visuels.md (E2.3) : éclat d'une supernova, vitesse des ejecta, écart d'orbite,
rupture par marée, éclair, gerbe, planète refroidie. Usage : python tools/physics-lab/e23_effects.py   (math seul, < 10 s)
"""
import bisect
import math

G, C, SB = 6.6743e-11, 299792458.0, 5.670374419e-8
AU, DAY = 149597870700.0, 86400.0
MSUN, GMSUN, RSUN, LSUN, TSUN = 1.3271244e20 / G, 1.3271244e20, 6.957e8, 3.828e26, 5772.0
H_C2 = 6.62607015e-34 * C / 1.380649e-23
E_SN = 0.7e44                       # J, [SU16] § 7.1
KAPPA, BETA = 0.020, 13.8           # m²/kg, calée sur SN 1987A (effets-visuels.md § 1.3) ; [CH12]
EPS_NI, EPS_CO, TAU_NI, TAU_CO = 3.90e6, 6.78e5, 8.8 * DAY, 113.0 * DAY   # W/kg [VA08] ; durées [KW09]
T_REC = 6000.0
BC_T = (2800, 3060, 3210, 3430, 3560, 3850, 4100, 4440, 4830, 5270, 5772, 6550, 7220, 8100, 9700, 12300, 15700, 20600, 26000,
        31400, 37100, 44900)
BC_V = (-4.199, -3.110, -2.510, -1.930, -1.620, -1.150, -0.930, -0.630, -0.375, -0.195, -0.085, -0.020, 0.010, 0.0, -0.210,
        -0.730, -1.340, -2.030, -2.580, -2.990, -3.410, -4.010)


def rho_v(t):
    if t < BC_T[0] or t > BC_T[-1]:
        b = BC_T[0] if t < BC_T[0] else BC_T[-1]
        return rho_v(b) * math.expm1(H_C2 / (555.5e-9 * b)) / math.expm1(H_C2 / (555.5e-9 * t))
    i = min(max(bisect.bisect_right(BC_T, t) - 1, 0), len(BC_T) - 2)
    x = math.log(t / BC_T[i]) / math.log(BC_T[i + 1] / BC_T[i])
    return (t / TSUN) ** 4 * 10 ** (0.4 * (BC_V[i] + x * (BC_V[i + 1] - BC_V[i]) + 0.085))


def radius_eker(m):
    """[EK18], 7 à 31 Msun (au-delà : extrapolé), en rayons solaires (etoiles.md)."""
    x = math.log10(m)
    return 10 ** ((2.865 * x + 1.105) / 2) * (TSUN / 10 ** (-0.170 * x * x + 0.888 * x + 3.671)) ** 2


def v_edge(m, e=E_SN):
    return math.sqrt(10 * e / (3 * m))


def heating(t, m_ni):
    return m_ni * ((EPS_NI - EPS_CO) * math.exp(-t / TAU_NI) + EPS_CO * math.exp(-t / TAU_CO))


def compact(t, m_ej, r0, m_ni, e=E_SN, n=400):
    """[CH12] éq. 3 ; Simpson sur l'exposant croissant."""
    v = v_edge(m_ej, e)
    td = math.sqrt(2 * KAPPA * m_ej / (BETA * C * v))
    a = r0 / (v * td)
    w = lambda s: s * s + 2 * a * s
    x = t / td
    f = lambda s: (a + s) * math.exp(w(s) - w(x)) * heating(s * td, m_ni)
    s = f(0) + f(x) + sum((4 if k % 2 else 2) * f(x * k / n) for k in range(1, n))
    t0 = KAPPA * m_ej / (BETA * C * r0)
    return 2 * s * x / (3 * n) + (e / 2) / t0 * math.exp(-w(x))


def plateau(m_env, r0, e=E_SN):
    e51, m10, r500 = e / 1e44, m_env / (10 * MSUN), r0 / (500 * RSUN)
    return 1.85e35 * e51 ** (5 / 6) * m10 ** -0.5 * r500 ** (2 / 3), 88 * e51 ** (-1 / 6) * m10 ** 0.5 * r500 ** (1 / 6)


def kw09(m, r0, e, x_he):
    e51, m10, r500, x = e / 1e44, m / (10 * MSUN), r0 / (500 * RSUN), x_he / 0.33
    return 1.26e35 * e51 ** (5 / 6) * m10 ** -0.5 * r500 ** (2 / 3) * x, 122 * e51 ** -0.25 * m10 ** 0.5 * r500 ** (1 / 6) * x ** -0.5


def surface(lum, t, r0, v):
    r = r0 + v * t
    te = (lum / (4 * math.pi * SB * r * r)) ** 0.25
    return (r, te) if te > T_REC else (math.sqrt(lum / (4 * math.pi * SB * T_REC ** 4)), T_REC)


def orbit_gap(m0, mr, d_au, t_end):
    """Écart de position entre perte instantanée à t = 0 et sphère homogène d'ejecta en expansion (RK4)."""
    mej, d = m0 - mr, d_au * AU
    v = v_edge(mej * MSUN)

    def run(shell):
        s, h, n = [d, 0.0, 0.0, math.sqrt(GMSUN * m0 / d)], t_end / 4000, 4000

        def acc(s, t):
            r = math.hypot(s[0], s[1])
            m = mr + (mej * min(1.0, (r / (v * t)) ** 3) if shell and t > 0 else (mej if shell else 0.0))
            k = -GMSUN * m / r ** 3
            return [s[2], s[3], k * s[0], k * s[1]]
        for i in range(n):
            t = i * h
            k1 = acc(s, t)
            k2 = acc([a + h / 2 * b for a, b in zip(s, k1)], t + h / 2)
            k3 = acc([a + h / 2 * b for a, b in zip(s, k2)], t + h / 2)
            k4 = acc([a + h * b for a, b in zip(s, k3)], t + h)
            s = [a + h / 6 * (p + 2 * q + 2 * w + z) for a, p, q, w, z in zip(s, k1, k2, k3, k4)]
        return s
    a, b = run(True), run(False)
    return math.hypot(a[0] - b[0], a[1] - b[1]), math.hypot(a[2] - b[2], a[3] - b[3])


def visible(t, lo=380e-9, hi=750e-9, n=2000):
    f = lambda x: 1 / (x ** 5 * math.expm1(H_C2 / (x * t)))
    h = (hi - lo) / n
    s = f(lo) + f(hi) + sum((4 if k % 2 else 2) * f(lo + k * h) for k in range(1, n))
    return 2 * math.pi * 6.62607015e-34 * C * C * s * h / 3 / (SB * t ** 4)


def main():
    print("[KW09] Table 2 contre éq. 11 corrigée : L50 (erg/s), tp0 (j)")
    for name, m, r, e, x, l, tp in (("M12", 9.53, 625, 1.21, .30, 1.91, 116), ("M15", 11.29, 812, 1.21, .33, 2.16, 124),
                                    ("M20", 14.36, 1044, 1.22, .38, 2.61, 144), ("M25", 14.22, 1349, 1.22, .45, 3.94, 131)):
        a, b = kw09(m * MSUN, r * RSUN, e * 1e44, x)
        print("  %s  %.2f / %.2f   %.0f / %d   (X^+1/2 : %.0f)" % (name, a / 1e35, l, b, tp, b * x / .33))
    print("[SU16] 10 Msun, 500 Rsun, 1e44 J et 0,7e44 J :", *["%.4e W %.3f j ;" % plateau(10 * MSUN, 500 * RSUN, e) for e in (1e44, E_SN)])
    print("SN 1987A, B15-2 (14,20 Msun, 56,1 Rsun, 1,40e44 J, Ni 0,0722) contre Suntzeff 1991 (log erg/s)")
    for t, obs in ((13.8, 41.293), (30.8, 41.504), (59.7, 41.805), (80.7, 41.901), (103.7, 41.829), (132.1, 41.501), (195, 41.230), (308.8, 40.744)):
        l = compact(t * DAY, 14.2 * MSUN, 56.1 * RSUN, .0722 * MSUN, 1.4e44)
        print("  %.1f j : %.3f / %.3f ; dépôt %.3f" % (t, math.log10(l * 1e7), obs, math.log10(heating(t * DAY, .0722 * MSUN) * 1e7)))
    print("Étoiles d'E2.2a : L (W), R (m), T (K), éclat V en Soleils à distance égale")
    for name, mej, r0, ni in (("1 Msun détruite", 1.0, 1.0, .05), ("1 Msun, Ni = 0", 1.0, 1.0, 0), ("10", 8.8, radius_eker(10), .05), ("15", 13.556472, radius_eker(15), .05), ("40 (trou noir)", 33.418802, radius_eker(40), 0)):
        m, r = mej * MSUN, r0 * RSUN
        v = v_edge(m)
        td = math.sqrt(2 * KAPPA * m / (BETA * C * v))
        peak = max(range(1, 400), key=lambda d: compact(d * DAY, m, r, ni * MSUN, n=100))
        print(" %s : R0 %.2f Rsun, v %.1f km/s, td %.3f j, maximum au jour %d ; 1 au %.2f h ; 30 au %.2f j" % (name, r0, v / 1e3, td / DAY, peak, AU / v / 3600, 30 * AU / v / DAY))
        for t in (0, 1 / 24, 1, 10, peak, 100, 200):
            l = compact(t * DAY, m, r, ni * MSUN)
            rr, te = surface(l, t * DAY, r, v)
            print("   %8.4f j  %.5e  %.4e  %.1f  %.4e" % (t, l, rr, te, rho_v(te) * (rr / RSUN) ** 2))
    print("Écart d'orbite (km, km/s) à la fin")
    for m0, mr, d in ((15, 1.314028, 1), (15, 1.314028, 5.2), (15, 1.314028, 30.07), (1, 0, 1), (1, 0, 30.07)):
        t = 1.0 * d * AU / v_edge((m0 - mr) * MSUN)
        print("  %g->%g à %g au : bord au bout de %.3f j ;" % (m0, mr, d, t / DAY), *["x%d %.4g km %.3g km/s ;" % (k, *[q / 1e3 for q in orbit_gap(m0, mr, d, k * t)]) for k in (1, 3, 10)])
    print("rho_V :", *["%g K %.5g ;" % (t, rho_v(t)) for t in (2300, 2500, 3000, 6000, 25000, 44900, 1e5, 2.9e5)])
    print("a_fluide naine blanche 0,6 et Terre : %.4f Rsun" % (2.456 * 6.371e6 * (0.6 * GMSUN / 3.986004e14) ** (1 / 3) / RSUN))
    for q in (1.0, 0.5, 0.1):
        print("  q = %g Rsun : q/a_fluide %.3f" % (q, q / 1.3148))
    tau = math.sqrt((2.456 * 6.371e6) ** 3 / 3.986004e14)
    print("  étirement Terre à a_fluide : tau %.1f s ; x2 en %.1f s, x5 en %.1f s" % (tau, *[tau / math.sqrt(2) * math.acosh(k) for k in (2, 5)]))
    print("Part visible :", *["%g K %.4f ;" % (t, visible(t)) for t in (2500, 3000, 5772)])
    for name, e, v, eta in (("10 m Lune", 2.5133e15, 2e4, 1.5e-3), ("1,75 km", 1.5e21, 2e4, 3e-3), ("2013 (éta 2e-3)", 15.6 * 4.184e9, 1.7e4, 2e-3)):
        rf = .002 * e ** (1 / 3)
        print("  boule %s : Rf %.5g m, Tt %.4g s, tau %.4g s" % (name, rf, rf / v, eta * e / (2 * math.pi * rf ** 2 * SB * 3000 ** 4)))
    a, u, vesc = 10.0, 2e4, 2375.7
    rf = 724.2 / 2
    for x in (12, 30, 100, 300):
        print("  gerbe r %g m : v %.5g m/s" % (x, 1.5 * u * (x / a) ** (-1 / .55) * (1 - x / rf) ** .5))
    k = 3 * .3 / (4 * math.pi) * 1.5 ** 1.65
    print("  C %.5f ; M_ech/m_p %.4f" % (k, k * (vesc / (u * math.sin(math.pi / 4))) ** -1.65))
    px = 2 * math.tan(math.pi / 6) / 1080
    refl = .12 * 1361 * (px * 4.29 * 1737.4e3) ** 2
    e = 1.5e-3 * 2.5133e15
    for t in (2500, 3000):
        print("  éclair 1 s / pixel lunaire : total %.0f, visible %.0f (%g K)" % (e / refl, e / refl * visible(t) / visible(TSUN), t))
    print("  Refroidissement Terre nue 2300 K : %.3g W, %.2f Lsun x1e-6" % (4 * math.pi * 6.371e6 ** 2 * SB * 2300 ** 4, 4 * math.pi * 6.371e6 ** 2 * SB * 2300 ** 4 / LSUN * 1e6))


if __name__ == "__main__":
    main()
