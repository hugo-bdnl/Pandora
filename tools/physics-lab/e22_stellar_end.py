"""Fin de vie d'une etoile simple a Z = 0,02 (docs/physics/evenements-astres.md § 1, E2.2a).

Portage des formules de Hurley, Pols, Tout 2000 (MNRAS 315:543) utiles de 5 a 100 Msol, vent compris, puis reste de Fryer et al. 2012
(ApJ 749:91, § 4.3, « delayed »). Metallicite fixee : seuls les termes en zeta = 0 des coefficients sont gardes.
Unites : masse, rayon, luminosite solaires ; temps en millions d'annees. Bibliotheque standard.
Usage : python tools/physics-lab/e22_stellar_end.py   (controles puis table M0 -> Mf, M_CO, Rf, fin)
"""
import math
from math import exp, log, log10

M_CH, M_HEF, M_FGB = 1.44, 1.995, 13.048 / 1.0012
RHO = 1.0
# § 5.1 : sequence principale. Zone d'age nul : Tout et al. 1996, MNRAS 281:257.
A1, A2, A3, A4, A5 = 1.593890e3, 2.706708e3, 1.466143e2, 4.141960e-2, 3.426349e-1
A6, A7, A8, A9, A10 = 1.949814e1, 4.903830, 5.212154e-2, 1.312179, 8.073972e-1
A13, A14, A15, A16 = 7.859573e2, 3.858911e3, 2.888720e2, 7.196580
A11, A12 = 1.031538 * A14, 1.043715 * A14
A23, A24, A25, A26 = 2.617890, 1.075567e-2, 1.476246, 5.502535
A31, A32 = 4.597479, 6.682518
A27, A28, A29, A30 = 9.511033e1, 3.113458e1, 1.413057 ** A32, 3.910862e1
B1, B2, B3 = 0.397, min(max(10 ** (-4.6739 - 0.9394 * log10(0.02)), -0.04167 + 55.67 * 0.02), 0.4771 - 9329.21 * 0.02 ** 2.94), \
    max(10 ** max(-0.1451, -2.2794 - 1.5175 * log10(0.02) - 0.254 * log10(0.02) ** 2), 0.7307 + 14265.1 * 0.02 ** 3.395)
B4, B5, B6, B7 = 9.960283e-1, 2.561062e-1, 1.157338, 4.022765e-1
B11, B12, B13 = 1.071738e2 ** 2, 7.348793e2, 9.219293 ** 2
B15 = 3.629118
B14, B16, B17 = 2.917412 ** B15, 4.916389 ** B15, 1 - 0.3880523
B25, B28 = 1.747500e-1, 3.518506
B24, B26, B27 = 1.609901e1 ** B28, 5.0 - 0.09138012 * 0.02 ** -0.3671407, 2.752869 ** (2 * B28)
B33 = 2.474401
B31, B32, B34 = 7.425137e1 ** B33, 9.268325e2, 1.127018e1 ** B33
B36, B37, B38 = 1.445216e-1 ** 4, 4 * 1.304129, 5.114149e-1 ** 4
B42 = 1.997378
B41, B43, B44 = 2.327037 ** B42, 1.079113e-1, 2.327409 ** 5
B45 = 1 - (2.47162 - 5.401682 + 3.247361)
B46 = -2.214315 * log10(M_HEF / M_FGB)
B47, B48, B49 = 1.127733 + 0.2344416 - 0.3793726, 5.072525, 5.139740
B50 = min(0.99164 - 743.123 * 0.02 ** 2.83, 1.0422) * B3
B51, B52, B53, B54 = 1.125124, 3.349489e-1, 1.467794, 4.658512e-1


def l_zams(m):
    return (0.3970417 * m ** 5.5 + 8.527626 * m ** 11) / (
        2.5546e-4 + m ** 3 + 5.432889 * m ** 5 + 5.563579 * m ** 7 + 0.7886606 * m ** 8 + 5.86685e-3 * m ** 9.5)


def r_zams(m):
    return (1.715359 * m ** 2.5 + 6.597788 * m ** 6.5 + 10.08855 * m ** 11 + 1.012495 * m ** 19 + 0.07490166 * m ** 19.5) / (
        0.01077422 + 3.082234 * m ** 2 + 17.84778 * m ** 8.5 + m ** 18.5 + 2.2582e-4 * m ** 19.5)


def t_bgb(m):
    return (A1 + A2 * m ** 4 + A3 * m ** 5.5 + m ** 7) / (A4 * m * m + A5 * m ** 7)


def hook_fraction(m):
    return max(0.5, 1 - 0.01 * max(A6 / m ** A7, A8 + A9 / m ** A10))


def l_tms(m):
    return (A11 * m ** 3 + A12 * m ** 4 + A13 * m ** (A16 + 1.8)) / (A14 + A15 * m ** 5 + m ** A16)


def r_tms(m):
    return (-8.672073e-2 * m ** 3 + A23 * m ** A26 + A24 * m ** (A26 + 1.5)) / (A25 + m ** 5)


def main_sequence(m, tau, x):
    """L et R a la fraction de vie tau (2 Msol et plus)."""
    al = (0.23214 + 1.163659e-2 * m ** 1.555590) / (m ** 0.4 + 1.048020e-2 * m ** 1.9)
    dl = min(0.1910302 / m ** 0.3931056, 0.3267776 / m ** 0.5990212)
    c = (4.907546e-1 * 5.210157 ** 1.796220) / (4.537070 + 5.210157 ** 2.256216)
    ar = c + 1.564231e-3 * (m - 5.210157) if m > 5.210157 else 4.907546e-1 * m ** 1.796220 / (4.537070 + m ** 2.256216)

    def rb(y):
        return 1.071489 * y ** 3.5 / (7.108492e-1 + y ** 3.478514)
    br = (rb(m) if m <= 16 else rb(16) + 3.969331e-3 * (m - 16)) - 1
    dr = (7.330122e-1 + 1.172768 * m ** 3.5) / (3.982622e-1 * m ** 3 + m ** 3.571038) - 1
    hook = hook_fraction(m) / x
    t1, t2 = min(1, tau / hook), max(0, min(1, (tau - 0.99 * hook) / (0.01 * hook)))
    lz, rz = l_zams(m), r_zams(m)
    ll = al * tau + (log10(l_tms(m) / lz) - al) * tau ** 2 - dl * (t1 ** 2 - t2 ** 2)
    lr = ar * tau + br * tau ** 10 + (log10(r_tms(m) / rz) - ar - br) * tau ** 3 - dr * (t1 ** 3 - t2 ** 3)
    return lz * 10 ** ll, rz * 10 ** lr


def l_hei(m):
    return (B11 + B12 * m ** 3.8) / (B13 + m * m)


def l_bagb(m):
    return (B31 + B32 * m ** (B33 + 1.8)) / (B34 + m ** B33)


def r_gb(m, lum):
    return min(B4 / m ** B5, B6 / m ** B7) * (lum ** B1 + B2 * lum ** B3)


def r_agb(m, lum):
    return min(B51 / m ** B52, B53 / m ** B54) * (lum ** B1 + B2 * lum ** B50)


def r_mhe(m):
    return (B24 * m + (B25 * m) ** B26 * m ** B28) / (B27 + m ** B28)


def mc_bagb(m):
    """Masse du coeur d'helium a la base de l'AGB, eq. 66."""
    return (B36 * m ** B37 + B38) ** 0.25


def gb_params(m, a_h):
    d = 10 ** max(-1.0, 0.975 * 5.37 - 0.18 * m, 0.5 * 5.37 - 0.06 * m)
    return a_h, max(3e4, 500 + 1.75e4 * m ** 0.6), d, 5.0, 2.0


D_HEF = 10 ** 5.37                                     # M <= M_HeF : p = 6, q = 3


def mc_of_l_hef(lum):
    mx = (max(3e4, 500 + 1.75e4 * M_HEF ** 0.6) / D_HEF) ** (1 / 3)
    return (lum / D_HEF) ** (1 / 6) if lum <= D_HEF * mx ** 6 else (lum / max(3e4, 500 + 1.75e4 * M_HEF ** 0.6)) ** (1 / 3)


def l_bgb(m):
    return (A27 * m ** A31 + A28 * m ** 9.301992) / (A29 + A30 * m ** 4.637345 + m ** A32)


def mc_ignition(m, ref):
    c1, c2 = 9.20925e-5, 5.402216
    return min(0.95 * mc_bagb(m), (mc_of_l_hef(ref) ** 4 - c1 * M_HEF ** c2 + c1 * m ** c2) ** 0.25)


class CoreGrowth:
    """Relation masse du coeur - luminosite a deux lois de puissance (eq. 37 a 42)."""

    def __init__(self, params, t0, mc0):
        self.a, self.b, self.d, self.p, self.q = params
        self.mx = (self.b / self.d) ** (1 / (self.p - self.q))
        p, q = self.p, self.q
        self.t1 = t0 + mc0 ** (1 - p) / ((p - 1) * self.a * self.d) if mc0 <= self.mx else None
        self.tx = self.t1 - self.mx ** (1 - p) / ((p - 1) * self.a * self.d) if self.t1 else t0
        self.t2 = self.tx + (self.mx if self.t1 else mc0) ** (1 - q) / ((q - 1) * self.a * self.b)

    def lum(self, mc):
        return min(self.b * mc ** self.q, self.d * mc ** self.p)

    def mc_of_l(self, lum):
        return max((lum / self.b) ** (1 / self.q), (lum / self.d) ** (1 / self.p))

    def mc(self, t):
        if self.t1 and t <= self.tx:
            return ((self.p - 1) * self.a * self.d * (self.t1 - t)) ** (1 / (1 - self.p))
        return ((self.q - 1) * self.a * self.b * (self.t2 - t)) ** (1 / (1 - self.q))

    def time(self, mc):
        if self.t1 and mc <= self.mx:
            return self.t1 - mc ** (1 - self.p) / ((self.p - 1) * self.a * self.d)
        return self.t2 - mc ** (1 - self.q) / ((self.q - 1) * self.a * self.b)


def l_zhe(m):
    return 15262 * m ** 10.25 / (m ** 9 + 29.54 * m ** 7.5 + 31.18 * m ** 6 + 0.0469)


def r_zhe(m):
    return 0.2391 * m ** 4.6 / (m ** 4 + 0.162 * m ** 3 + 0.0065)


def t_hems(m):
    return (0.4129 + 18.81 * m ** 4 + 1.853 * m ** 6) / m ** 6.5


def he_ms(m, tau):
    r = r_zhe(m) * (1 + max(0, 0.4 - 0.22 * log10(m)) * (tau - tau ** 6))
    return l_zhe(m) * (1 + 0.45 * tau + max(0, 0.85 - 0.08 * m) * tau * tau), r


def r_wd(m):
    y = (M_CH / m) ** (2 / 3)
    return 0.0115 * math.sqrt(max(1.48204e-6, y - 1 / y))


class Track:
    """options : a_he, he_wind (facteur du vent des etoiles d'helium), steps (finesse)."""

    def __init__(self, m0, a_he=7.66e-5, he_wind=1.0, steps=1.0, mc_guard=True):
        self.a_he, self.he_wind, self.steps, self.mc_guard = a_he, he_wind, steps, mc_guard
        self.m0, self.mt, self.mc, self.age, self.r_max = m0, m0, 0.0, 0.0, 0.0
        self.log = []
        self.phase = "MS"

    # vent (§ 7.1)
    def wind(self, lum, r, agb=False, helium=False):
        m = self.mt
        self.r_max = max(self.r_max, r)
        nj = 9.6e-15 * min(1, max(0, (lum - 4000) / 500)) * r ** 0.81 * lum ** 1.24 * m ** 0.16
        if self.phase == "MS":
            return nj
        reimers = 0.5 * 4e-13 * r * lum / m
        if helium:
            return max(reimers, 1e-13 * self.he_wind * lum ** 1.5)
        if agb:
            p0 = min(2000.0, 10 ** (-2.07 - 0.9 * log10(m) + 1.94 * log10(r)))
            reimers = max(reimers, min(10 ** (-11.4 + 0.0125 * (p0 - 100 * max(m - 2.5, 0))), 1.36e-9 * lum))
        rate = max(reimers, nj)
        mu = self.mu(lum)
        if mu < 1:
            rate = max(rate, 1e-13 * lum ** 1.5 * (1 - mu))
        x = 1e-5 * r * math.sqrt(lum)
        if lum > 6e5 and x > 1:
            rate += 0.1 * (x - 1) ** 3 * (lum / 6e5 - 1)
        return rate

    def mu(self, lum):
        return (self.mt - self.mc) / self.mt * min(5, max(1.2, (lum / 7e4) ** -0.5))

    def thin(self, lum, r, lc, rc, mu=None):
        """Enveloppe mince (§ 6.3)."""
        mu = self.mu(lum) if mu is None else mu
        if mu >= 1:
            return lum, r
        b, c = 0.002 * max(1, 2.5 / self.mt), 0.006 * max(1, 2.5 / self.mt)
        s = (1 + b ** 3) * (mu / b) ** 3 / (1 + (mu / b) ** 3)
        lum2 = lc * (lum / lc) ** s
        if r <= rc or mu <= 0:
            return lum2, rc
        fac = min(0.1 / log(r / rc), -14 / log10(mu))
        return lum2, rc * (r / rc) ** ((1 + c ** 3) * (mu / c) ** 3 * mu ** fac / (1 + (mu / c) ** 3))

    def lose(self, rate, dt, floor):
        """Perte sur dt (Myr), 1 % au plus : rend le pas reellement fait."""
        dm = rate * 1e6 * dt
        cap = min(0.01 / self.steps * self.mt, max(self.mt - floor, 0) if floor else math.inf)
        if dm > cap:
            dt *= cap / dm
            dm = cap
        self.mt -= dm
        self.age += dt
        return dt

    def mark(self, phase):
        self.phase = phase
        self.log.append((phase, self.age, self.mt))

    def run(self):
        n = 100 * self.steps
        x = 0.95                                        # Z = 0,02 : eq. 6
        tau = 0.0
        while tau < 1:
            m = self.mt
            tm = max(hook_fraction(m), x) * t_bgb(m)
            lum, r = main_sequence(m, tau, max(hook_fraction(m), x))
            tau += self.lose(self.wind(lum, r), min(1 / n, 1 - tau) * tm, 0) / tm
            if 1 - tau < 1e-12:
                break
        self.mark("HG")
        m0 = self.mt                                    # masse initiale effective
        high = m0 > M_FGB
        # H-R : ecart de Hertzsprung (eq. 26 a 31)
        fx = max(hook_fraction(m0), x)
        tb = t_bgb(m0)
        thg = tb * (1 - fx)
        mc_end = mc_ignition(m0, l_hei(M_HEF)) if high else mc_ignition(m0, l_bgb(M_HEF))
        rho = (1.586 + m0 ** 5.25) / (2.434 + 1.02 * m0 ** 5.25)
        lt, rt = l_tms(m0), r_tms(m0)
        le = l_hei(m0) if high else l_bgb(m0)
        tau = 0.0
        while tau < 1 - 1e-12:
            self.mc = ((1 - tau) * rho + tau) * mc_end
            if self.mc >= self.mt:
                return self.helium_ms(0.0)
            re_ = min(r_mhe(m0), r_agb(self.mt, l_hei(m0))) if high else r_gb(self.mt, le)
            lum, r = lt * (le / lt) ** tau, rt * (re_ / rt) ** tau
            lum, r = self.thin(lum, r, l_zhe(self.mc), r_zhe(self.mc))
            tau += self.lose(self.wind(lum, r), min(1 / n, 1 - tau) * thg, self.mc) / thg
        lhe, lba = l_hei(m0), l_bagb(m0)
        a_h = 10 ** max(-4.8, min(-5.7 + 0.8 * m0, -4.1 + 0.14 * m0))
        par = gb_params(m0, a_h)
        if not high:
            self.mark("GB")
            g = CoreGrowth(par, 0.0, CoreGrowth(par, 0, 0.1).mc_of_l(l_bgb(m0)))
            t_end, t = g.time(g.mc_of_l(lhe)), 0.0
            m1, m2 = mc_ignition(m0, l_bgb(M_HEF)), mc_ignition(m0, l_hei(M_HEF))
            while t < t_end * (1 - 1e-12):
                self.mc = m1 + (m2 - m1) * t / t_end
                lum = g.lum(g.mc(t))
                t += self.lose(self.wind(lum, r_gb(self.mt, lum)), min(t_end / n, t_end - t), self.mc)
        self.mark("CHeB")
        t_he = tb * (B41 * m0 ** B42 + B43 * m0 ** 5) / (B44 + m0 ** 5)
        mci, mcb = mc_ignition(m0, l_hei(M_HEF)), mc_bagb(m0)
        if high:
            def fbl(y):
                return y ** B48 * max(1e-12, 1 - r_mhe(y) / r_agb(y, l_hei(y))) ** B49
            tbl = min(1, max(0, (1 - B47) * fbl(m0) / fbl(M_FGB)))
        else:
            tbl = B45 * (m0 / M_FGB) ** 0.414 + (1 - B45 * (M_HEF / M_FGB) ** 0.414) * (
                log10(m0 / M_FGB) / log10(M_HEF / M_FGB)) ** B46
            tbl = min(1, max(0, tbl))
        cc = B17 / M_FGB ** 0.1 + (B16 * B17 - B14) / M_FGB ** (B15 + 0.1)
        lmin = lhe * (B14 + cc * m0 ** (B15 + 0.1)) / (B16 + m0 ** B15)
        tau = 0.0
        while tau < 1 - 1e-12:
            self.mc = (1 - tau) * mci + tau * mcb
            if self.mc >= self.mt:
                return self.helium_ms(tau)
            lum, r = self.cheb(m0, tau, tbl, high, lhe, lba, lmin)
            lum, r = self.thin(lum, r, *he_ms(self.mc, tau))
            tau += self.lose(self.wind(lum, r), min(1 / n, 1 - tau) * t_he, self.mc) / t_he
        # EAGB (§ 5.4)
        self.mark("EAGB")
        self.mc = mcb
        par = (self.a_he,) + par[1:]
        g = CoreGrowth(par, 0.0, CoreGrowth(par, 0, 0.1).mc_of_l(lba))
        mc_sn = max(M_CH, 0.773 * mcb - 0.35)
        if self.mc_guard:
            mc_sn = max(mc_sn, 1.05 * g.mc(0))
        mdu = 0.44 * mcb + 0.448 if 0.8 < mcb < 2.25 else mcb
        stop = min(mdu, mc_sn)
        t, t_end = 0.0, g.time(stop)
        while t < t_end * (1 - 1e-12):
            mco = g.mc(t)
            if self.mt <= self.mc * (1 + 1e-14):
                return self.helium_shell(self.mt, mco)
            lum = g.lum(mco)
            r = r_agb(self.mt, lum)
            lum, r = self.thin(lum, r, *self.he_giant(self.mc, mco))
            self.last = (lum, r)
            t += self.lose(self.wind(lum, r, agb=True), min(t_end / n, t_end - t), self.mc)
        if mcb < 2.25:
            return self.tpagb(m0, mdu, par, mcb)
        return self.end("SN", mc_sn, r_agb(self.mt, g.lum(stop)))

    def cheb(self, m0, tau, tbl, high, lhe, lba, lmin):
        if high:
            rmin = min(r_mhe(m0), r_agb(self.mt, lhe))
            rx = rmin * (r_gb(self.mt, lhe) / rmin) ** (log(m0 / 12) / log(M_FGB / 12)) if m0 <= 12 else rmin
            xi = min(2.5, max(0.4, rmin / rx))

            def lum_at(y):
                return lhe * (lba / lhe) ** (y ** xi)
            lum = lum_at(tau)
            if tau >= tbl:
                return lum, r_agb(self.mt, lum)
            ry, y = r_agb(self.mt, lum_at(tbl)), tau / tbl
        else:
            tx = 1 - tbl
            if tau < tx:
                lum = lmin * (lhe / lmin) ** (((tx - tau) / tx) ** 3)
                return lum, r_gb(self.mt, lum)
            rx, rmin = r_gb(self.mt, lmin), r_mhe(self.mt)
            xi = min(2.5, max(0.4, rmin / rx))
            rmin, ry, y = min(rmin, rx), r_agb(self.mt, lba), (tau - tx) / (1 - tx)
            lum = lmin * (lba / lmin) ** (y ** xi)
        rho = max(0, log(ry / rmin)) ** (1 / 3) * y - max(0, log(rx / rmin)) ** (1 / 3) * (1 - y)
        return lum, rmin * exp(abs(rho) ** 3)

    # etoiles d'helium (§ 6.1)
    def he_growth(self, m):
        par = (self.a_he, 4.1e4, 5.5e4 / (1 + 0.4 * m ** 4), 5.0, 3.0)
        l_th = he_ms(m, 1.0)[0]
        return CoreGrowth(par, 0.0, CoreGrowth(par, 0, 0.1).mc_of_l(l_th)), l_th

    def he_radius(self, m, lum, l_th):
        lam = 500 * (2 + m ** 5) / m ** 2.5
        r1 = r_zhe(m) * (lum / l_th) ** 0.2 + 0.02 * (exp(min(lum / lam, 300)) - exp(l_th / lam))
        return min(r1, 0.08 * lum ** 0.75)

    def he_giant(self, m, mco):
        g, l_th = self.he_growth(m)
        lum = max(g.lum(mco), l_th)
        return lum, self.he_radius(m, lum, l_th)

    def helium_ms(self, tau):
        self.mark("HeMS")
        n = 100 * self.steps
        while tau < 1 - 1e-12:
            m = self.mt
            lum, r = he_ms(m, tau)
            tau += self.lose(self.wind(lum, r, helium=True), min(1 / n, 1 - tau) * t_hems(m), 0) / t_hems(m)
        g, _ = self.he_growth(self.mt)
        return self.helium_shell(self.mt, g.mc(0.0))

    def helium_shell(self, m0, mco):
        self.mark("HeGB")
        g, l_th = self.he_growth(m0)
        t = max(0.0, g.time(mco))
        while True:
            mco = g.mc(t)
            limit = min(self.mt, 1.45 * self.mt - 0.31)
            top = min(limit, max(M_CH, 0.773 * m0 - 0.35))
            lum = g.lum(mco)
            r = self.he_radius(self.mt, lum, l_th)
            if mco >= top * (1 - 1e-12):
                return self.end("SN" if m0 > 1.6 and top >= M_CH else "WD", top, r)
            mu = 5 * (limit - mco) / limit
            lum, r = self.thin(lum, r, 635 * mco * 0.02 ** 0.4 / 1.5 ** 1.4, r_wd(mco), mu)
            self.mc = mco
            left = g.time(top) - t
            dt = min(left, max((g.t2 - t) / (50 * self.steps), 1e-9))
            t += self.lose(self.wind(lum, r, helium=True), dt, mco)

    def tpagb(self, m0, mdu, par, mcb):
        self.mark("TPAGB")
        g = CoreGrowth((1.27e-5,) + par[1:], 0.0, mdu)
        lam, t = min(0.9, 0.3 + 0.001 * m0 ** 5), 0.0
        while True:
            raw = g.mc(t)
            self.mc = raw - lam * (raw - mdu)
            lum = g.lum(raw)
            r = r_agb(self.mt, lum)
            if self.mc >= M_CH:
                return self.end("ECSN" if mcb >= 1.6 else "none", M_CH, r)
            if self.mt - self.mc < 1e-9:
                return self.end("WD", self.mc, r)
            lum, r = self.thin(lum, r, 635 * self.mc * 0.02 ** 0.4 / 1.5 ** 1.4, r_wd(self.mc))
            t += self.lose(self.wind(lum, r, agb=True), min((g.t2 - t) / (50 * self.steps), 0.005), self.mc)

    def end(self, kind, m_co, radius):
        self.mark(kind)
        return {"fin": kind, "age": self.age, "mf": self.mt, "mco": m_co, "rf": radius, "rmax": max(self.r_max, radius), "log": self.log}


def star_end(m0, **options):
    return Track(m0, **options).run()


def remnant(mf, mco, recipe="rapid", forced=False):
    """Reste (§ 4.2 et 4.3) : masses gravitationnelle et baryonique, part de retombee, nature. forced : retombee minimale."""
    if recipe == "rapid":
        proto = 1.0
        a = 0.25 - 1.275 / (mf - proto)
        part = 1.0 if 6 <= mco < 7 or mco >= 11 else a * mco + 1 - 11 * a if mco >= 7 else None
        fb = 0.2 if mco < 2.5 else 0.286 * mco - 0.514
    else:
        proto = 1.2 if mco < 3.5 else 1.3 if mco < 6 else 1.4 if mco < 11 else 1.6
        a = 0.133 - 0.093 / (mf - proto)
        part = 1.0 if mco >= 11 else a * mco + 1 - 11 * a if mco >= 3.5 else None
        fb = 0.2 if mco < 2.5 else 0.5 * mco - 1.05
    env = mf - proto
    if part is not None:
        fb = part * env
    if forced:
        fb = 0.2
    bar = proto + fb
    grav = (math.sqrt(1 + 0.3 * bar) - 1) / 0.15
    kind = "NS" if grav <= 2.5 else "BH"
    return {"m": grav if kind == "NS" else 0.9 * bar, "bar": bar, "ffb": fb / env, "fb": fb, "kind": kind}


def fryer_solar(m):
    """Controle : ajustement direct en masse initiale, eq. 5 et 7, metallicite solaire, « delayed »."""
    if m <= 11:
        return None
    if m <= 30:
        return 1.1 + 0.2 * exp((m - 11) / 4) - 3 * exp(0.4 * (m - 26))
    return min(33.35 + 6 * (m - 34), m - (1.3 * m - 18.35))


NODES = [8.2033, 8.3, 8.5, 9, 10, 11, 12, 13.2, 13.3, 14, 15, 16, 17, 18, 19, 19.4, 20, 20.5, 21, 21.9, 22, 23, 24, 24.1, 25, 26, 28, 30, 32,
         34, 36, 40, 45, 48, 50, 51, 52, 54, 57, 60, 65, 70, 80, 90, 100]


def table(steps=8.0):
    out = []
    for m in NODES:
        e = star_end(m, steps=steps)
        out.append((m, round(e["mf"], 3), round(e["mco"], 3), round(e["rmax"])))
    return out


def lookup(rows, m0):
    """Interpolation lineaire en M0 ; au-dela de 100 : valeurs de 100."""
    m = min(m0, rows[-1][0])
    for a, b in zip(rows, rows[1:]):
        if m <= b[0]:
            w = (m - a[0]) / (b[0] - a[0])
            return tuple(x + w * (y - x) for x, y in zip(a[1:], b[1:]))
    raise ValueError(m0)


if __name__ == "__main__":
    ref = star_end(5.0, a_he=8.0e-5, he_wind=0.5)
    print("5 Msol, reglages du code SSE distribue avec AMUSE (attendu : 104,0 104,4 104,7 120,1 120,9 121,5 ; 0,997 Msol)")
    for row in ref["log"]:
        print("  %-6s t = %.2f Myr  M = %.3f" % row)
    print("seuil (coeur d'helium 2,25) : %.6f Msol" % (((2.25 ** 4 - B38) / B36) ** (1 / B37)))
    rows = table()
    print("| M0 | Mf | M_CO | Rmax | rapid | delayed |")
    for m, mf, mco, rmax in rows:
        x, y = remnant(mf, mco), remnant(mf, mco, "delayed")
        print("| %g | %.3f | %.3f | %d | %s %.4f f=%.3f | %s %.3f |" % (m, mf, mco, rmax, x["kind"], x["m"], x["ffb"], y["kind"], y["m"]))
    worst = [0.0, 0.0]
    edges, last = [], None
    for k in range(8250, 100000, 250):
        m = k / 1000
        mf, mco, _ = lookup(rows, m)
        e = star_end(m)
        worst = [max(worst[0], abs(mf / e["mf"] - 1)), max(worst[1], abs(mco / e["mco"] - 1))]
    for k in range(8204, 100001):
        x = remnant(*lookup(rows, k / 1000)[:2])
        now = (x["kind"], x["ffb"] == 1.0)
        if now != last:
            edges.append((k / 1000, now))
            last = now
    print("interpolation contre calcul direct, pires ecarts relatifs Mf, M_CO :", worst)
    print("domaines (debut, nature, effondrement direct) :", edges)
