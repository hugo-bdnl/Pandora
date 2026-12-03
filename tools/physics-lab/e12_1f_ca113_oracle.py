"""Lot 1f E1.2, CA-113 : oracle INDEPENDANT de l'instant d'impact de Titan sur Saturne aplatie (TOL-24).

Scenario (crates/world/tests/e12_1f_ca113_members.rs) : a t_e = T0 + 5 j, Titan recoit une vitesse relative de 3 km/s dirigee
vers Saturne ; le contact a lieu quand la distance signee du centre de Titan a l'ellipsoide pck00011 de Saturne vaut R_Titan.

Entree : tools/physics-lab/e12_1f_ca113_state.txt, lignes ORACLE imprimees en hexadecimal (f64::to_bits) par le test #[ignore]
crates/world/tests/e12_1f_ca113_oracle_extract.rs : etats du monde a t_e (apres l'evenement, au bit pres), constantes du systeme
(GM, R_ref, J2, J4, Delta J2, Delta J4, ellipsoide), pole IAU echantillonne. Rien d'autre n'est lu du monde : les etats TRACK
servent au seul diagnostic (ecart de trajectoire), jamais de reference.

Modele (le meme que SubsystemIntegrator, crates/sim/src/subsystem/{model,tide}.rs), en coordonnee relative r = Titan - Saturne :
  r'' = -(mu_P' + mu_T) r / r^3
        + (1 + mu_T / mu_P') [ a_zonal(r ; mu_P, R_ref, J2 + dJ2, J4 + dJ4, pole(t)) + a_1PN(r, v ; mu_P') ]
        + sum_j GM_j [ (R_j - r) / |R_j - r|^3 - R_j / |R_j|^3 ]          (maree, R_j : corps j vu de Saturne)
  zonal ecrit ici depuis le potentiel (gradient analytique de mu/r [J2 (R/r)^2 P2 + J4 (R/r)^4 P4]), pas recopie du code Rust.
  Corps du global (13) : Soleil, Mercure, Venus, Terre, Lune, Mars, barycentres de Jupiter, Uranus, Neptune, Pluton (GM sommes,
  positions ponderees), Ceres, Pallas, Vesta ; positions relatives au barycentre B de Saturne par Taylor d'ordre 2 en t (erreur
  relative <= 2e-10 sur la maree du Soleil sur 1,9 j), Saturne a rho_S = -(mu_T / mu_S) r du barycentre.
Integrateur : RK4 classique a pas fixe h (independant d'IAS15), etude de convergence h = 8, 4, 2, 1 s : t_ref = moyenne,
incertitude = dispersion (l'arrondi domine la troncature a ces pas, ~1e-8 s ; mesure du 2026-12-02 : 9e-9 s). Racine : RK4 du dernier pas recoupe en sous-pas, bissection sur la distance signee calculee par brute() de
e12_1f_ellipsoid_bruteforce.py (minimisation directe sur l'angle de l'ellipse, ~1e-8 m).

Usage : python -I tools/physics-lab/e12_1f_ca113_oracle.py [--quick]   (depuis la racine du depot ; ~1 a 3 min)
"""
import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from e12_1f_ellipsoid_bruteforce import brute  # noqa: E402

C_LIGHT = 299_792_458.0  # m/s, IAU 1976 / SI (definition)
SATURN, TITAN = 7, 18
SYSTEMS = {"Jupiter": [6, 14, 15, 16, 17], "Uranus": [8, 19, 20, 21, 22, 23], "Neptune": [9, 24], "Pluto": [10, 25]}
WORLD_TC_S = None  # lu dans le fichier (ligne TC)


def f64(h):
    return struct.unpack(">d", bytes.fromhex(h))[0]


def load(path):
    out = {"bodies": {}, "pole": [], "track": {}}
    for raw in open(path, encoding="utf-8"):
        parts = raw.split()
        if not parts or parts[0] != "ORACLE":
            continue
        tag, rest = parts[1], parts[2:]
        if tag == "DEF":
            for kv in rest:
                if "=" in kv:
                    k, v = kv.split("=", 1)
                    if k != "members":
                        out[k] = f64(v)
        elif tag == "POLE":
            out["pole"].append((f64(rest[0]), [f64(x) for x in rest[1:4]]))
        elif tag == "BODY":
            i = int(rest[0])
            out["bodies"][i] = (rest[1], f64(rest[2]), [f64(x) for x in rest[3:6]], [f64(x) for x in rest[6:9]])
        elif tag in ("AFTER_SATURN", "AFTER_TITAN", "TRACK_SATURN", "TRACK_TITAN"):
            t = f64(rest[1])
            st = ([f64(x) for x in rest[2:5]], [f64(x) for x in rest[5:8]])
            out["track"].setdefault((tag, t), st)
        elif tag == "TC":
            out["tc"] = f64(rest[0])
            out["tc_minus_te"] = float(rest[1])
    return out


def sub(a, b):
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def norm(a):
    return math.sqrt(dot(a, a))


class Model:
    def __init__(self, d, t_e, tide=True, pn=True, j4=True, dj=True, ring=None):
        self.mu_p_eff, self.mu_p, self.mu_t = d["mu_eff"], d["mu_alone"], d["member_gm"]
        self.mu_s = self.mu_p_eff + self.mu_t
        self.r_ref = d["r_ref"]
        self.j2 = d["j2"] + (d["dj2"] if dj else 0.0)
        self.j4 = (d["j4"] + (d["dj4"] if dj else 0.0)) if j4 else 0.0
        self.ring = ring  # liste (mu_f, a_f) : anneaux physiques (ecart de modele, jamais le modele du monde)
        if ring:
            self.mu_p_eff_point = self.mu_p_eff - sum(m for m, _ in ring)
        self.pn, self.t_e = pn, t_e
        self.pole_samples = [(t - t_e, k) for t, k in d["pole"]]
        self.perturbers = self._perturbers(d) if tide else []

    def _perturbers(self, d):
        b = d["bodies"]
        sat, tit = d["track"][("AFTER_SATURN", self.t_e)], d["track"][("AFTER_TITAN", self.t_e)]
        bary = lambda ids, states: (
            sum(b[i][1] for i in ids),
            [sum(b[i][1] * states[i][0][c] for i in ids) / sum(b[i][1] for i in ids) for c in range(3)],
            [sum(b[i][1] * states[i][1][c] for i in ids) / sum(b[i][1] for i in ids) for c in range(3)],
        )
        states = {i: (b[i][2], b[i][3]) for i in b}
        states[SATURN], states[TITAN] = sat, tit
        merged = {i for ids in SYSTEMS.values() for i in ids}
        glob = {}
        for name, ids in SYSTEMS.items():
            glob[name] = bary(ids, states)
        for i in b:
            if i not in merged and i not in (SATURN, TITAN):
                glob[b[i][0]] = (b[i][1], states[i][0], states[i][1])
        glob["SaturnB"] = bary([SATURN, TITAN], {**states, SATURN: sat, TITAN: tit})
        # bary() lit les GM de b : Saturne = mu_P', Titan = mu_T (memes bits que DEF).
        assert len(glob) == 14, sorted(glob)
        acc = {}
        for k, (gm, x, _) in glob.items():
            a = [0.0, 0.0, 0.0]
            for k2, (gm2, x2, _) in glob.items():
                if k2 != k:
                    dx = sub(x2, x)
                    r3 = norm(dx) ** 3
                    for c in range(3):
                        a[c] += gm2 * dx[c] / r3
            acc[k] = a
        _, xb, vb = glob["SaturnB"]
        ab = acc["SaturnB"]
        return [(gm, sub(x, xb), sub(v, vb), sub(acc[k], ab)) for k, (gm, x, v) in glob.items() if k != "SaturnB"]

    def pole(self, tau):
        (t0, k0), (t1, k1) = self.pole_samples[0], self.pole_samples[-1]
        w = (tau - t0) / (t1 - t0)
        k = [k0[c] + w * (k1[c] - k0[c]) for c in range(3)]
        n = norm(k)
        return [x / n for x in k]

    def zonal(self, r, k):
        # a = grad [ -mu sum_n J_n R^n P_n(z) / r^(n+1) ] (potentiel U = mu/r [1 - sum J_n (R/r)^n P_n]), z = r.k/|r|.
        rn = norm(r)
        z = dot(r, k) / rn
        a = [0.0, 0.0, 0.0]
        for n_, jn in ((2, self.j2), (4, self.j4)):
            if jn == 0.0:
                continue
            if n_ == 2:
                p, dp = 0.5 * (3 * z * z - 1), 3 * z
            else:
                p, dp = (35 * z ** 4 - 30 * z * z + 3) / 8, (140 * z ** 3 - 60 * z) / 8
            c = -self.mu_p * jn * self.r_ref ** n_
            # V = c P(z) / r^(n+1) ; grad V = c [ -(n+1) P r_hat / r^(n+2) + P'(z) (k - z r_hat) / r^(n+2) ]
            f = c / rn ** (n_ + 2)
            for i in range(3):
                rh = r[i] / rn
                a[i] += f * (-(n_ + 1) * p * rh + dp * (k[i] - z * rh))
        return a

    def ring_accel(self, r, k):
        # Anneau circulaire equatorial (mu_f, a_f), potentiel exact par integrales elliptiques completes (AGM) : gradient par
        # differences centrees (ecart de modele seulement).
        def pot(x):
            z = dot(x, k)
            rho = math.sqrt(max(dot(x, x) - z * z, 0.0))
            s = 0.0
            for mu_f, a_f in self.ring:
                m = 4 * a_f * rho / ((a_f + rho) ** 2 + z * z)
                kk = math.pi / (2 * agm(1.0, math.sqrt(1 - m)))
                s += mu_f * 2 * kk / (math.pi * math.sqrt((a_f + rho) ** 2 + z * z))
            return s
        h = 100.0
        return [(pot([r[0] + h * (i == 0), r[1] + h * (i == 1), r[2] + h * (i == 2)])
                 - pot([r[0] - h * (i == 0), r[1] - h * (i == 1), r[2] - h * (i == 2)])) / (2 * h) for i in range(3)]

    def accel(self, tau, r, v):
        rn = norm(r)
        mu_pair = (self.mu_p_eff_point if self.ring else self.mu_p_eff) + self.mu_t
        a = [-mu_pair * x / rn ** 3 for x in r]
        k = self.pole(tau)
        extra = self.zonal(r, k)
        if self.pn:
            mu = self.mu_p_eff
            v2, rv = dot(v, v), dot(r, v)
            f = mu / (C_LIGHT * C_LIGHT * rn ** 3)
            radial = 4 * mu / rn - v2
            for i in range(3):
                extra[i] += f * (radial * r[i] + 4 * rv * v[i])
        if self.ring:
            ra = self.ring_accel(r, k)
            for i in range(3):
                extra[i] += ra[i]
        ratio = 1.0 + self.mu_t / self.mu_p_eff
        for i in range(3):
            a[i] += ratio * extra[i]
        if self.perturbers:
            rho_s = [-(self.mu_t / self.mu_s) * x for x in r]
            for gm, x0, v0, a0 in self.perturbers:
                rj = [x0[i] + v0[i] * tau + 0.5 * a0[i] * tau * tau - rho_s[i] for i in range(3)]
                d = sub(rj, r)
                d3, r3 = norm(d) ** 3, norm(rj) ** 3
                for i in range(3):
                    a[i] += gm * (d[i] / d3 - rj[i] / r3)
        return a


def agm(a, b):
    for _ in range(60):
        a, b = 0.5 * (a + b), math.sqrt(a * b)
        if abs(a - b) <= 1e-16 * a:
            break
    return a


def rk4(model, tau, r, v, h):
    a1 = model.accel(tau, r, v)
    r2 = [r[i] + 0.5 * h * v[i] for i in range(3)]; v2 = [v[i] + 0.5 * h * a1[i] for i in range(3)]
    a2 = model.accel(tau + 0.5 * h, r2, v2)
    r3 = [r[i] + 0.5 * h * v2[i] for i in range(3)]; v3 = [v[i] + 0.5 * h * a2[i] for i in range(3)]
    a3 = model.accel(tau + 0.5 * h, r3, v3)
    r4 = [r[i] + h * v3[i] for i in range(3)]; v4 = [v[i] + h * a3[i] for i in range(3)]
    a4 = model.accel(tau + h, r4, v4)
    rn = [r[i] + h / 6 * (v[i] + 2 * v2[i] + 2 * v3[i] + v4[i]) for i in range(3)]
    vn = [v[i] + h / 6 * (a1[i] + 2 * a2[i] + 2 * a3[i] + a4[i]) for i in range(3)]
    return rn, vn


def gap(model, d, tau, r):
    k = model.pole(tau)
    z = dot(r, k)
    rho = math.sqrt(max(dot(r, r) - z * z, 0.0))
    return brute(d["a"], d["c"], rho, z) - d["titan_radius"]


def fall(model, d, r0, v0, h, track=None):
    """Integre jusqu'au contact ; rend (tau_c, r_c, ecarts aux instants de track)."""
    tau, r, v = 0.0, r0[:], v0[:]
    outer = d["a"] + d["titan_radius"]
    diffs = []
    while True:
        rn, vn = rk4(model, tau, r, v, h)
        tn = tau + h
        if track:
            for tt, rw in track:
                if tau < tt <= tn:
                    rs, _ = rk4(model, tau, r, v, tt - tau)
                    diffs.append((tt, norm(sub(rs, rw))))
        if norm(rn) <= outer * 1.0001 and gap(model, d, tn, rn) <= 0.0:
            lo, hi = 0.0, h
            for _ in range(60):
                mid = 0.5 * (lo + hi)
                rm, _ = rk4(model, tau, r, v, mid)
                if gap(model, d, tau + mid, rm) > 0.0:
                    lo = mid
                else:
                    hi = mid
            rc, _ = rk4(model, tau, r, v, 0.5 * (lo + hi))
            return tau + 0.5 * (lo + hi), rc, diffs
        tau, r, v = tn, rn, vn


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    d = load(os.path.join(here, "e12_1f_ca113_state.txt"))
    t_e = d["pole"][0][0]
    sat, tit = d["track"][("AFTER_SATURN", t_e)], d["track"][("AFTER_TITAN", t_e)]
    r0, v0 = sub(tit[0], sat[0]), sub(tit[1], sat[1])
    tc_world = d["tc_minus_te"]
    print(f"t_e = {t_e!r} s TDB ; |r0| = {norm(r0):.3f} m ; |v0| = {norm(v0):.9f} m/s ; r0.v0/|r0||v0| = {dot(r0, v0) / norm(r0) / norm(v0):.12f}")
    print(f"monde : t_c - t_e = {tc_world!r} s")
    track = []
    for (tag, t), st in sorted(d["track"].items(), key=lambda x: x[0][1]):
        if tag == "TRACK_TITAN" and t > t_e + 1.0:
            s = d["track"][("TRACK_SATURN", t)]
            track.append((t - t_e, sub(st[0], s[0])))
    quick = "--quick" in sys.argv
    steps = [8.0, 4.0] if quick else [8.0, 4.0, 2.0, 1.0]
    full = Model(d, t_e)
    res = []
    for h in steps:
        tc, rc, diffs = fall(full, d, r0, v0, h, track if h == steps[-1] else None)
        res.append(tc)
        print(f"modele du monde, RK4 h = {h:4.1f} s : t_c - t_e = {tc:.9f} s, |r_c| = {norm(rc):.4f} m")
    # A ces pas, l'erreur de troncature de RK4 (~1e-10 s a h = 4 s) est sous l'arrondi accumule : la suite n'est plus monotone en h^4
    # et Richardson n'a pas de sens. t_ref = moyenne des pas, incertitude = dispersion (max - min).
    t_ref = sum(res) / len(res)
    spread = max(res) - min(res)
    print(f"t_ref - t_e = {t_ref:.9f} s, dispersion des pas {steps} = {spread:.3e} s")
    ulp_t = math.ulp(d["tc"])
    print(f"t_ref absolu = {t_e + t_ref!r} s TDB ; t_c(monde) = {d['tc']!r} s TDB ; ulp(t_c) = {ulp_t:.3e} s")
    print(f"|t_c(monde) - t_ref| = {abs(tc_world - t_ref):.3e} s (TOL-24 = 10 s)")
    for tt, dr in diffs:
        print(f"  diagnostic : tau = {tt:9.1f} s, |r_monde - r_oracle| = {dr:.4f} m")
    h = steps[-2] if not quick else steps[-1]
    base = res[steps.index(h)]
    print(f"Ablations (RK4 h = {h} s, effet sur t_c = t_c(sans) - t_c(modele du monde)) :")
    ring = [(2 * d["mu_alone"] * dj2 * (d["r_ref"] / af) ** 2, af) for af, dj2 in RING_TABLE]
    for label, kw in [
        ("sans maree (13 corps du global)", dict(tide=False)),
        ("sans 1PN de la planete", dict(pn=False)),
        ("sans J4 ni dJ4", dict(j4=False)),
        ("sans dJ2, dJ4 des repliees", dict(dj=False)),
        ("repliees en anneaux physiques (au lieu de dJn et GM au centre)", dict(dj=False, ring=ring)),
    ]:
        tc, _, _ = fall(Model(d, t_e, **kw), d, r0, v0, h)
        print(f"  {label:62s} : {tc - base:+.6f} s")


# Lunes repliees de Saturne dans dJ_n (docs/physics/constantes.md, table « Lunes repliees », a_f km et dJ2) :
# mu_f = 2 mu_P dJ2_f (R_ref / a_f)^2 (inverse de lunes-et-aplatissement.md § 3.5).
RING_TABLE = [
    (186_022_578.0, 3.1375e-7),   # Mimas
    (238_411_408.0, 1.4843e-6),   # Encelade
    (294_975_056.0, 1.2987e-5),   # Tethys
    (377_653_497.0, 3.7766e-5),   # Dione
    (527_213_652.0, 1.5497e-4),   # Rhea
    (377_411_049.0, 2.4542e-10),  # Helene
]

if __name__ == "__main__":
    main()
