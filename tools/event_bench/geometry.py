"""Géométrie d'ombre de CA-104 (`docs/physics/ombres-eclipses.md` § 1.3, § 2, § 5) : temps de lumière, axe d'ombre, distances.

Toutes les positions viennent d'une `Track` (ICRF, m). Le récepteur est pris au CENTRE du corps (§ 2, « récepteur pris au
centre »). Les constantes portent leur source ; aucune n'est écrite de mémoire :

- c : CODATA / DE440 (`constantes.md`, vitesse de la lumière) ;
- R_SUN : IAU 2015 B3, valeur nominale (`constantes.md`) ;
- R_MOON, ellipsoïdes de la Terre et de Jupiter : `constantes.md` (« Formes et rayons », pck00011) ;
- enlargement de la Terre 1/85 : règle de Danjon (`ombres-eclipses.md` § 1.3) ;
- pôles : IAU 2015 / pck00011 (`constantes.md`, « Pôles »). Pour Jupiter, les termes de précession-nutation
  (`BODY599_NUT_PREC`, <= 0,0021 degré) sont omis : ils déplacent l'ombre de 2,5 km au plus, de la même façon sur les deux
  trajectoires comparées (l'écart ENTRE trajectoires n'en dépend pas au premier ordre).
"""
from __future__ import annotations

import math
from typing import Callable

from .track import Track, Vec

C_M_PER_S = 299_792_458.0
R_SUN_M = 695_700e3
R_MOON_M = 1_737.4e3
EARTH_A_M, EARTH_C_M = 6_378_136.6, 6_356_751.9
JUPITER_A_M, JUPITER_C_M = 71_492e3, 66_854e3
DANJON = 1.0 + 1.0 / 85.0
LIGHT_TIME_APPLICATIONS = 2  # ombres-eclipses.md § 2 : tau_0 puis 2 applications

J2000_CENTURY_S = 36525.0 * 86400.0


def sub(a: Vec, b: Vec) -> Vec:
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def dot(a: Vec, b: Vec) -> float:
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def norm(a: Vec) -> float:
    return math.sqrt(dot(a, a))


def scale(a: Vec, k: float) -> Vec:
    return (a[0] * k, a[1] * k, a[2] * k)


def cross(a: Vec, b: Vec) -> Vec:
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a: Vec) -> Vec:
    n = norm(a)
    return (a[0] / n, a[1] / n, a[2] / n)


def pole_from_angles(alpha0_deg: float, delta0_deg: float) -> Vec:
    a, d = math.radians(alpha0_deg), math.radians(delta0_deg)
    return (math.cos(d) * math.cos(a), math.cos(d) * math.sin(a), math.sin(d))


def earth_pole(t_tdb_s: float) -> Vec:
    """Pôle de la Terre : alpha0 = 0,00 - 0,641 T, delta0 = 90,00 - 0,557 T (T : siècles juliens depuis J2000), pck00011."""
    big_t = t_tdb_s / J2000_CENTURY_S
    return pole_from_angles(0.0 - 0.641 * big_t, 90.0 - 0.557 * big_t)


def jupiter_pole(t_tdb_s: float) -> Vec:
    """Pôle de Jupiter : alpha0 = 268,056595 - 0,006499 T, delta0 = 64,495303 + 0,002413 T (sans termes de nutation)."""
    big_t = t_tdb_s / J2000_CENTURY_S
    return pole_from_angles(268.056595 - 0.006499 * big_t, 64.495303 + 0.002413 * big_t)


def retarded(body: Track, receiver: Vec, t: float, c: float | None = C_M_PER_S) -> tuple[Vec, float]:
    """Position retardée du corps vue du récepteur fixe `receiver` à `t` : `tau_0 = |x - r(t)|/c`, puis 2 applications de
    `tau_k = |x - r(t - tau_{k-1})|/c`, position lue à `t - tau_2` (§ 2, couple instant-position cohérent). `c = None` : sans
    retard (tests). Rend (position, tau_2)."""
    if c is None:
        return body.position(t), 0.0
    tau = norm(sub(receiver, body.position(t))) / c
    for _ in range(LIGHT_TIME_APPLICATIONS):
        tau = norm(sub(receiver, body.position(t - tau))) / c
    return body.position(t - tau), tau


def line_distance(point: Vec, origin: Vec, direction_unit: Vec) -> tuple[float, float]:
    """Distance de `point` à la droite (origin, direction) et abscisse du pied sur la droite (depuis `origin`)."""
    rel = sub(point, origin)
    s = dot(rel, direction_unit)
    perp = sub(rel, scale(direction_unit, s))
    return norm(perp), s


def ellipsoid_support(a: float, c: float, pole: Vec, n_hat: Vec) -> float:
    """Fonction d'appui d'un ellipsoïde de révolution (rayons a, a, c, axe `pole`) dans la direction unitaire `n_hat` :
    `sqrt(a^2 (1 - (n.k)^2) + c^2 (n.k)^2)`."""
    nk = dot(n_hat, pole)
    return math.sqrt(a * a * (1.0 - nk * nk) + c * c * nk * nk)


# --- Éclipses de Lune et de Soleil (Terre-Lune) ---------------------------------------------------------------------------


class MoonEarthSun:
    """Les trois trajectoires d'un banc Terre-Lune."""

    def __init__(self, sun: Track, earth: Track, moon: Track, c: float | None = C_M_PER_S) -> None:
        self.sun, self.earth, self.moon, self.c = sun, earth, moon, c

    # Éclipse de Lune : récepteur = centre de la Lune, axe = Soleil retardé -> Terre retardée.
    def lunar(self, t: float) -> dict[str, float]:
        x = self.moon.position(t)
        s, _ = retarded(self.sun, x, t, self.c)
        e, _ = retarded(self.earth, x, t, self.c)
        axis_len = norm(sub(e, s))
        u = scale(sub(e, s), 1.0 / axis_len)
        rel = sub(x, e)
        lx = dot(rel, u)  # abscisse axiale depuis le centre de la Terre, vers l'ombre
        perp = sub(rel, scale(u, lx))
        rho = norm(perp)
        n_hat = scale(perp, 1.0 / rho) if rho > 0.0 else (1.0, 0.0, 0.0)
        radius = DANJON * ellipsoid_support(EARTH_A_M, EARTH_C_M, earth_pole(t), n_hat)
        sin_u, sin_p = (R_SUN_M - radius) / axis_len, (R_SUN_M + radius) / axis_len
        tan_u, tan_p = sin_u / math.sqrt(1 - sin_u * sin_u), sin_p / math.sqrt(1 - sin_p * sin_p)
        rho_umbra = (radius / sin_u - lx) * tan_u
        rho_penumbra = (radius / sin_p + lx) * tan_p
        return {
            "rho_m": rho,
            "umbra_m": rho_umbra,
            "penumbra_m": rho_penumbra,
            "earth_radius_m": radius,
            "axial_m": lx,
            "moon_distance_m": norm(rel),
        }

    # Éclipse de Soleil : récepteur = centre de la Terre, axe = Soleil retardé -> Lune retardée.
    def solar_rho_m(self, t: float) -> float:
        x = self.earth.position(t)
        s, _ = retarded(self.sun, x, t, self.c)
        m, _ = retarded(self.moon, x, t, self.c)
        u = unit(sub(m, s))
        return line_distance(x, m, u)[0]


# --- Transits d'ombre galiléens ---------------------------------------------------------------------------------------------


class JupiterShadow:
    """Axe de l'ombre d'une galiléenne contre l'ellipsoïde de Jupiter (métrique aplatie : axe polaire étiré par a/c)."""

    def __init__(self, sun: Track, jupiter: Track, moon: Track, c: float | None = C_M_PER_S,
                 pole_fn: Callable[[float], Vec] = jupiter_pole, a_m: float = JUPITER_A_M, c_m: float = JUPITER_C_M) -> None:
        self.sun, self.jupiter, self.moon, self.c = sun, jupiter, moon, c
        self.pole_fn, self.a_m, self.c_m = pole_fn, a_m, c_m

    def _affine(self, v: Vec, k: Vec) -> Vec:
        """Affinité ellipsoïde -> sphère unité : composante le long du pôle divisée par c, les autres par a."""
        along = dot(v, k)
        perp = sub(v, scale(k, along))
        return (perp[0] / self.a_m + k[0] * along / self.c_m,
                perp[1] / self.a_m + k[1] * along / self.c_m,
                perp[2] / self.a_m + k[2] * along / self.c_m)

    def margin(self, t: float) -> tuple[float, float]:
        """(g, d) : `d` distance affine (rayons équatoriaux) de l'axe de l'ombre au centre de Jupiter, `g = d - 1` si le pied
        est en aval de la lune (l'ombre tombe vers Jupiter), `|q| - 1` sinon (continu : `d = |q|` au pied nul). `g < 0` : l'axe
        coupe l'ellipsoïde, la lune est en transit d'ombre."""
        x = self.jupiter.position(t)  # récepteur : centre de Jupiter
        s, _ = retarded(self.sun, x, t, self.c)
        m, _ = retarded(self.moon, x, t, self.c)
        k = self.pole_fn(t)
        q = self._affine(sub(m, x), k)  # la lune, repère de Jupiter, métrique aplatie
        w = self._affine(sub(m, s), k)  # sens de l'axe : du Soleil vers la lune, puis au-delà
        w_hat = unit(w)
        foot = -dot(q, w_hat)  # abscisse du pied depuis la lune, vers l'aval
        perp = sub(q, scale(w_hat, dot(q, w_hat)))
        d = norm(perp)
        if foot > 0.0:
            return d - 1.0, d
        return norm(q) - 1.0, d
