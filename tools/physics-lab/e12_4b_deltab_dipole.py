"""Écart dipolaire du résidu delta_B porté en r_P (bac à sable de visée, référence à un bloc) au lieu de r_B (produit).

lunes-et-aplatissement.md § 4.2, règle 8 (lot 4b, 2026-12-19). Deux mesures :
1. Borne instantanée |Δa| <= 2 delta_B |rho_P| / d^3 (d >> |rho_P|), et valeur exacte au rayon de la planète.
2. Équation variationnelle d'une masse-test sur un an dans un modèle plan planète + lune dominante en orbite circulaire
   autour de B (Soleil et autres lunes ignorés) : δx'' = J(x) δx + Δa(x, t), Δa = champ de delta_B en r_P moins en r_B.
   Donne l'écart de position du projectile accumulé par le seul déplacement du point delta_B.

Données : delta_B et mu_S de la table du § 4.2 (DE440 / SAT441 / PLU060) ; |rho_P| et |rho_m - rho_P| lus dans
data/ephemeris-subsystems/1976.json (366 états journaliers). Usage : python tools/physics-lab/e12_4b_deltab_dipole.py
"""

import json
import math
import sys
from pathlib import Path

import numpy as np
from scipy.integrate import solve_ivp

ROOT = Path(__file__).resolve().parents[2]
YEAR_S = 365.25 * 86400.0
# (système, id planète, id lune dominante, mu_S m3/s2, delta_B m3/s2, rayon moyen planète m, v_lib de la lune m/s (1,5 v_lib))
# mu_S, delta_B : lunes-et-aplatissement.md § 4.2 ; GM des lunes, rayons : constantes.md (Saturne 58 232, Pluton 1 188,3,
# Neptune 24 622 ; Titan 2 574,76, Charon 606,0, Triton 1 352,60 km).
SYSTEMS = [
    ("Saturne/Titan", "699", "606", 37_940_462.35714089e9, 122.484659e9, 58_232e3, 8_978.137095521046e9, 2_574.76e3),
    ("Pluton/Charon", "999", "901", 975.4272614547626e9, 0.0727385e9, 1_188.3e3, 106.1011388236118e9, 606.0e3),
    ("Neptune/Triton", "899", "801", 6_836_531.640925203e9, -4.540345e9, 24_622e3, 1_428.495e9, 1_352.6e3),
]


def load_states():
    data = json.loads((ROOT / "data/ephemeris-subsystems/1976.json").read_text(encoding="utf-8"))
    return {b["horizons_id"]: np.array([s[:3] for s in b["states"]]) for b in data["bodies"]}


def accel(x, centre, gm):
    r = x - centre
    return -gm * r / np.linalg.norm(r) ** 3


def jac(x, centre, gm):
    r = x - centre
    n = np.linalg.norm(r)
    return -gm / n**3 * (np.eye(2) - 3.0 * np.outer(r, r) / n**2)


def run(mu_s, delta_b, gm_m, s, a_p, e_p, phase):
    mu_p = mu_s - gm_m
    w = math.sqrt(mu_s / s**3)

    def bodies(t):
        u = np.array([math.cos(w * t), math.sin(w * t)]) * s
        return -(gm_m / mu_s) * u, (mu_p / mu_s) * u

    def rhs(t, y):
        x, v, dx, dv = y[0:2], y[2:4], y[4:6], y[6:8]
        rp, rm = bodies(t)
        a = accel(x, rp, mu_p) + accel(x, rm, gm_m) + accel(x, np.zeros(2), delta_b)
        j = jac(x, rp, mu_p) + jac(x, rm, gm_m) + jac(x, np.zeros(2), delta_b)
        da = accel(x, rp, delta_b) - accel(x, np.zeros(2), delta_b)
        return np.concatenate([v, a, dv, j @ dx + da])

    r0 = a_p * (1 - e_p)
    v0 = math.sqrt(mu_s * (1 + e_p) / r0)
    x0 = r0 * np.array([math.cos(phase), math.sin(phase)])
    v0v = v0 * np.array([-math.sin(phase), math.cos(phase)])
    sol = solve_ivp(rhs, (0, YEAR_S), np.concatenate([x0, v0v, np.zeros(4)]), method="DOP853",
                    rtol=1e-11, atol=1e-3, dense_output=False, max_step=s / 2e4)
    dx = np.linalg.norm(sol.y[4:6], axis=0)
    dmin = min(np.linalg.norm(sol.y[0:2, k] - bodies(sol.t[k])[1]) for k in range(sol.t.size))
    return dx.max(), dmin


def main():
    states = load_states()
    for name, pid, mid, mu_s, delta_b, radius, gm_m, r_m in SYSTEMS:
        rho_p = np.linalg.norm(states[pid], axis=1)
        sep = np.linalg.norm(states[mid] - states[pid], axis=1)
        s = sep.mean()
        bound = lambda d: 2 * abs(delta_b) * rho_p.max() / d**3
        # Exact à la surface de la planète, direction la plus défavorable (projectile sur l'axe B–P, côté P).
        d_surf = radius
        exact = abs(delta_b) * abs(1 / d_surf**2 - 1 / (d_surf + rho_p.max()) ** 2)
        print(f"{name}: |rho_P| max {rho_p.max():.4e} m, lune à {s:.4e} m ; borne 2 dB rho/d^3 à d = a_lune "
              f"{bound(s):.3e} m/s2, à 2 a_lune {bound(2 * s):.3e} ; surface (exact) {exact:.3e} m/s2 "
              f"(mu_S/R^2 = {mu_s / radius**2:.3e})")
        v_imp = 1.5 * math.sqrt(2 * gm_m / r_m)
        worst = 0.0
        for a_fac in (0.6, 1.3, 2.0, 3.0):
            for e_p in (0.0, 0.3):
                for phase in (0.5, 2.0):
                    dx, dmin = run(mu_s, delta_b, gm_m, s, a_fac * s, e_p, phase)
                    if dmin < 0.1 * s:  # rencontre proche : linéarisation non représentative
                        continue
                    worst = max(worst, dx)
        print(f"  1 an, orbites a = 0,6 à 3 a_lune, e = 0 / 0,3 : max |δx| = {worst:.3e} m ; "
              f"/ (1,5 v_lib lune = {v_imp:.0f} m/s) = {worst / v_imp:.3e} s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
