"""Référence haute précision de la propagation képlérienne (fixture de TOL-42, lot P7).

Source : script de revue de l'astrophysicist (2026-10-27, `ref.py`), repris ici sans la sonde Rust : les cas
(éléments, instants) sont définis dans ce fichier, jamais produits par le simulateur ; la référence est calculée en
précision étendue (mpmath, 50 chiffres) à partir des MÊMES éléments f64 que ceux lus par le test Rust
(`state_from_elements`), conique exacte (équation de Kepler résolue par Newton à 50 chiffres).

Usage : produit `crates/world/tests/fixtures/kepler_reference.txt` (lu par `crates/world/tests/p7_ca51_fidelity.rs`,
tolérance TOL-42 de `docs/physics/tolerances.md`). À relancer seulement si la liste des cas change ; ne jamais
régénérer la fixture depuis le simulateur.

Dépendance : mpmath (pip install mpmath), Python 3.12.
Commande (depuis la racine du dépôt) :
    python tools/physics-lab/kepler_reference.py crates/world/tests/fixtures/kepler_reference.txt

Format d'une ligne (nombres en notation `repr` Python, parsables par `f64::from_str`) :
    a_m e i_rad raan_rad argp_rad m0_rad mu_m3_per_s2 t_s period_s x_m y_m z_m
avec epoch = 0 s. `t_s` n'est pas un multiple de la période ; `period_s` sert à calculer N = t / P du seuil.
"""
import sys
from mpmath import mp, mpf, sin, cos, sqrt, pi, floor

mp.dps = 50

AU_M = 149597870700.0           # IAU 2012 B2, exacte
GM_SUN = 1.3271244004127947e20  # DE440, m^3 s^-2 (valeur de `sim::constants::GM_SUN_M3_PER_S2`)

# (a en au, e, i, raan, argp, M0) : 6 orbites de e = 0,0167 à 0,999 999, a de 1 à 30 au.
ORBITS = [
    (1.0, 0.0167, 0.3, 1.0, 2.0, 0.7),
    (5.2, 0.5, 1.2, 0.2, 5.5, 3.0),
    (2.5, 0.9, 2.5, 4.0, 0.3, 6.0),
    (30.0, 0.99, 0.01, 5.9, 1.1, 0.1),
    (10.0, 0.999, 1.5707963267948966, 3.3, 2.2, 0.5),
    (30.0, 0.999999, 0.8, 0.4, 4.4, 0.001),
]
# t / P : instants non multiples de la période, jusqu'à 10^5 périodes.
PERIODS = [0.1, 0.37, 1.5, 10.37, 1000.31, 100000.77]


def reference(a, e, i, raan, argp, m0, mu, t):
    a, e, i, raan, argp, m0, mu, t = (mpf(v) for v in (a, e, i, raan, argp, m0, mu, t))
    n = sqrt(mu / a**3)
    m = m0 + n * t
    m = m - 2 * pi * floor(m / (2 * pi))
    big_e = m if e < 0.8 else pi
    for _ in range(400):
        big_e = big_e - (big_e - e * sin(big_e) - m) / (1 - e * cos(big_e))
    b = sqrt(1 - e * e)
    x, y = a * (cos(big_e) - e), a * b * sin(big_e)
    so, co, si, ci, sw, cw = sin(raan), cos(raan), sin(i), cos(i), sin(argp), cos(argp)
    p = [co * cw - so * sw * ci, so * cw + co * sw * ci, sw * si]
    q = [-co * sw - so * cw * ci, -so * sw + co * cw * ci, cw * si]
    return [x * p[k] + y * q[k] for k in range(3)]


def main(path):
    lines = []
    for au, e, i, raan, argp, m0 in ORBITS:
        a = au * AU_M
        period = float(2 * pi * sqrt(mpf(a) ** 3 / mpf(GM_SUN)))
        for ratio in PERIODS:
            t = ratio * period
            r = reference(a, e, i, raan, argp, m0, GM_SUN, t)
            fields = [a, e, i, raan, argp, m0, GM_SUN, t, period] + [float(c) for c in r]
            lines.append(" ".join(repr(float(v)) for v in fields))
    with open(path, "w", encoding="utf-8", newline="\n") as out:
        out.write("# Généré par tools/physics-lab/kepler_reference.py (mpmath, 50 chiffres) : ne pas modifier à la main.\n")
        out.write("# a_m e i_rad raan_rad argp_rad m0_rad mu_m3_per_s2 t_s period_s x_m y_m z_m\n")
        out.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main(sys.argv[1])
