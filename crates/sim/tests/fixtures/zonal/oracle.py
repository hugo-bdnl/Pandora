"""Oracle de TOL-67 pour le terme zonal J2 / J4 (lot 1b d'E1.2, CA-110, CA-114 (a)).

Evalue l'acceleration zonale en precision etendue (module `decimal`, 60 chiffres : la bibliotheque standard seule,
comme tout le harnais de `tools/`) par une voie INDEPENDANTE de la formule fermee du code : l'acceleration est le
gradient cartesien du potentiel perturbateur de `docs/physics/lunes-et-aplatissement.md` § 3.3,

    U(r) = - (mu / r) * sum_n J_n (R_ref / r)^n P_n(z),   z = (r . k) / r,   a = grad U,

calcule par difference centree (pas relatif 1e-20, erreur de troncature ~ 1e-40 en relatif, hors de portee de f64).
Les polynomes de Legendre sont ceux de la doc (P2, P4). Les entrees (`mu`, `R_ref`, J2, J4, vecteurs `r` et `k`) sont des
`f64` lus tels quels (`Decimal(float)` est exact) : l'ecart mesure est donc celui de l'evaluation en `f64` seule.

Coefficients : `docs/physics/constantes.md` § Corps d'E1.2, « Zonaux et rayons de reference » (JUP365, SAT441, URA182, NEP098,
DE440 header.440, MAR099, HGM008, MGN180) ; GM : mu de la planete seule, valeurs de `data/bodies/bodies.json` (Terre, Mercure, Venus : DE440) et de `data/bodies/subsystems.json`
(Jupiter a Neptune : eph. de satellites ; Mars : MAR099), lues le 2026-11-27.
Rien n'est lu d'un simulateur : la sortie `oracle_cases.rs` est ecrite par ce script (`python -I oracle.py <sortie>`).
"""

import math
import sys
from decimal import Decimal, getcontext

getcontext().prec = 60

# (nom, mu m^3/s^2, R_ref m, J2, J4) ; J4 = 0 quand il n'est pas utilise (constantes.md).
BODIES = [
    ("jupiter", 1.266865319003704e17, 71_492_000.0, 1.46965063e-2, -5.866085e-4),
    ("saturn", 3.793120623436167e16, 60_330_000.0, 1.629061510215236e-2, -9.351185734877162e-4),
    ("uranus", 5793950610340896.0, 25_559_000.0, 3.508966976546036e-3, -3.579347133056984e-5),
    ("neptune", 6835099968446816.0, 24_764_000.0, 3.536205996177839e-3, -3.595236402334314e-5),
    ("earth", 398600435507022.7, 6_378_136.6, 1.08262539e-3, 0.0),
    ("mars", 4.282837485735626e13, 3_396_000.0, 1.956608633534895e-3, 0.0),
    ("mercury", 22031868551400.01, 2_440_000.0, 5.029142693e-5, 0.0),
    ("venus", 324858592000000.1, 6_051_000.0, 4.404435325e-6, 0.0),
]

D = Decimal


def legendre(n, z):
    if n == 2:
        return (3 * z * z - 1) / 2
    return (35 * z**4 - 30 * z * z + 3) / 8


def potential(r, k, mu, rref, j2, j4):
    rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt()
    z = (r[0] * k[0] + r[1] * k[1] + r[2] * k[2]) / rn
    s = D(0)
    for n, j in ((2, j2), (4, j4)):
        s += j * (rref / rn) ** n * legendre(n, z)
    return -(mu / rn) * s


def gradient(r, k, mu, rref, j2, j4):
    rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt()
    h = rn * D("1e-20")
    out = []
    for c in range(3):
        rp, rm = list(r), list(r)
        rp[c] += h
        rm[c] -= h
        out.append((potential(rp, k, mu, rref, j2, j4) - potential(rm, k, mu, rref, j2, j4)) / (2 * h))
    return out


def unit(v):
    n = math.sqrt(sum(c * c for c in v))
    return [c / n for c in v]


def basis(k):
    # base orthonormee (e1, e2, k) en flottants ; les entrees finales sont ecrites en f64 puis relues exactement
    helper = [1.0, 0.0, 0.0] if abs(k[0]) < 0.9 else [0.0, 1.0, 0.0]
    d = sum(a * b for a, b in zip(helper, k))
    e1 = unit([helper[i] - d * k[i] for i in range(3)])
    e2 = [k[1] * e1[2] - k[2] * e1[1], k[2] * e1[0] - k[0] * e1[2], k[0] * e1[1] - k[1] * e1[0]]
    return e1, e2


def main(path):
    # pole incline : alpha = 40 degres, delta = 75 degres (vecteur unitaire, arrondi f64)
    alpha, delta = math.radians(40.0), math.radians(75.0)
    k = [math.cos(delta) * math.cos(alpha), math.cos(delta) * math.sin(alpha), math.sin(delta)]
    e1, e2 = basis(k)
    # (nom de la position, latitude geomagnetique en degres, longitude en degres) : pole, equateur, 35 degres
    places = [("pole", 90.0, 0.0), ("equator", 0.0, 25.0), ("lat35", 35.0, 110.0), ("lat_minus50", -50.0, 300.0)]
    # deux distances en rayons de reference : 1,5 et 30 ; plus 400 pour la limite lointaine
    radii = [1.5, 30.0, 400.0]
    lines = []
    lines.append("// Genere par oracle.py (decimal, 60 chiffres) : ne pas editer a la main.")
    lines.append("// (corps, lieu, mu, r_ref, j2, j4, r[3], k[3], a_oracle[3])")
    lines.append("pub type Case = (&'static str, &'static str, f64, f64, f64, f64, [f64; 3], [f64; 3], [f64; 3]);")
    lines.append("pub const CASES: &[Case] = &[")
    for name, mu, rref, j2, j4 in BODIES:
        for place, lat, lon in places:
            for rr in radii:
                la, lo = math.radians(lat), math.radians(lon)
                d = rr * rref
                r = [
                    d * (math.cos(la) * math.cos(lo) * e1[i] + math.cos(la) * math.sin(lo) * e2[i] + math.sin(la) * k[i])
                    for i in range(3)
                ]
                rd = [D(c) for c in r]
                kd = [D(c) for c in k]
                a = gradient(rd, kd, D(mu), D(rref), D(j2), D(j4))
                lines.append(
                    f'    ("{name}", "{place}", {mu!r}, {rref!r}, {j2!r}, {j4!r}, '
                    f"{[float(c) for c in r]!r}, {k!r}, {[float(c) for c in a]!r}),".replace("'", "")
                )
    lines.append("];")
    with open(path, "w", encoding="utf8") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main(sys.argv[1])
