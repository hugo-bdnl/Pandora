"""Détection des événements de CA-104 : UN seul module, appliqué à la trajectoire Horizons et à la trajectoire Pandora.

Racines par bissection de la fonction géométrique, à 1 ms ; minimum (maximum d'éclipse) par recherche à section dorée à 1 ms.
Les fonctions viennent de `geometry` (distance à l'axe de l'ombre, limbe de l'ellipsoïde de Jupiter). Définitions
(`ombres-eclipses.md` § 5) :

- éclipse de Lune : maximum = distance minimale du centre de la Lune à l'axe de l'ombre ; contacts U1 / U4 (entrée / sortie de
  l'ombre agrandie, limbe de la Lune tangent à l'extérieur : `rho = rho_u + R_L`), U2 / U3 (limbe tangent à l'intérieur :
  `rho = rho_u - R_L`) ;
- éclipse de Soleil : maximum = distance minimale de l'axe de l'ombre de la Lune au centre de la Terre ;
- transit d'ombre : entrée / sortie = l'axe de l'ombre de la lune touche / quitte l'ellipsoïde de Jupiter (métrique aplatie).
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import Callable

from .geometry import R_MOON_M, JupiterShadow, MoonEarthSun

ROOT_TOL_S = 1e-3
GOLDEN = 0.6180339887498949


def bisect_root(f: Callable[[float], float], lo: float, hi: float) -> float:
    """Zéro de `f` entre `lo` et `hi` (signes opposés), à `ROOT_TOL_S`."""
    f_lo = f(lo)
    if f_lo == 0.0:
        return lo
    for _ in range(80):
        mid = 0.5 * (lo + hi)
        f_mid = f(mid)
        if f_mid == 0.0:
            return mid
        if (f_mid < 0.0) == (f_lo < 0.0):
            lo, f_lo = mid, f_mid
        else:
            hi = mid
        if hi - lo < ROOT_TOL_S:
            break
    return 0.5 * (lo + hi)


def golden_min(f: Callable[[float], float], lo: float, hi: float) -> float:
    """Abscisse du minimum de `f` sur [lo, hi] (unimodale), à `ROOT_TOL_S`."""
    a, b = lo, hi
    c, d = b - GOLDEN * (b - a), a + GOLDEN * (b - a)
    fc, fd = f(c), f(d)
    while b - a > ROOT_TOL_S:
        if fc < fd:
            b, d, fd = d, c, fc
            c = b - GOLDEN * (b - a)
            fc = f(c)
        else:
            a, c, fc = c, d, fd
            d = a + GOLDEN * (b - a)
            fd = f(d)
    return 0.5 * (a + b)


def sign_changes(f: Callable[[float], float], t0: float, t1: float, step_s: float) -> list[tuple[float, int]]:
    """Instants de changement de signe de `f` sur [t0, t1] échantillonné au pas `step_s` : (t, +1 si `-` -> `+`, -1 sinon)."""
    out: list[tuple[float, int]] = []
    n = max(int((t1 - t0) // step_s), 1)
    prev_t, prev_f = t0, f(t0)
    for i in range(1, n + 1):
        t = min(t0 + i * step_s, t1)
        cur = f(t)
        if (prev_f < 0.0) != (cur < 0.0):
            out.append((bisect_root(f, prev_t, t), +1 if cur >= 0.0 else -1))
        prev_t, prev_f = t, cur
    return out


def minimum_of(f: Callable[[float], float], t0: float, t1: float, step_s: float) -> float:
    """Minimum global de `f` sur [t0, t1] : balayage au pas `step_s`, puis section dorée autour du plus petit échantillon."""
    n = max(int((t1 - t0) // step_s), 1)
    times = [min(t0 + i * step_s, t1) for i in range(n + 1)]
    values = [f(t) for t in times]
    k = min(range(len(values)), key=values.__getitem__)
    return golden_min(f, times[max(k - 1, 0)], times[min(k + 1, len(times) - 1)])


@dataclass(frozen=True)
class LunarEclipse:
    maximum_s: float
    contacts_s: dict[str, float]  # "U1" ... "U4" présents
    at_maximum: dict[str, float]  # rho, rayons de l'ombre et de la pénombre (m), distance de la Lune (m)


def lunar_eclipse(geo: MoonEarthSun, t0: float, t1: float, step_s: float = 60.0) -> LunarEclipse:
    """Éclipse de Lune dans [t0, t1] (une seule éclipse attendue)."""
    rho = lambda t: geo.lunar(t)["rho_m"]  # noqa: E731
    t_max = minimum_of(rho, t0, t1, step_s)
    outer = lambda t: (lambda g: g["rho_m"] - (g["umbra_m"] + R_MOON_M))(geo.lunar(t))  # noqa: E731
    inner = lambda t: (lambda g: g["rho_m"] - (g["umbra_m"] - R_MOON_M))(geo.lunar(t))  # noqa: E731
    contacts: dict[str, float] = {}
    for f in (outer, inner):
        if f(t_max) < 0.0 and (f(t0) <= 0.0 or f(t1) <= 0.0):
            raise ValueError("fenêtre d'éclipse de Lune trop courte : la Lune est déjà (ou encore) dans l'ombre à une borne")
    # Chaque fonction est négative autour du maximum : un seul passage de chaque côté.
    for name_in, name_out, f in (("U1", "U4", outer), ("U2", "U3", inner)):
        if f(t_max) < 0.0:
            contacts[name_in] = bisect_root(f, t0, t_max)
            contacts[name_out] = bisect_root(f, t_max, t1)
    return LunarEclipse(t_max, contacts, geo.lunar(t_max))


@dataclass(frozen=True)
class SolarEclipse:
    maximum_s: float
    gamma_m: float  # distance minimale de l'axe au centre de la Terre


def solar_eclipse(geo: MoonEarthSun, t0: float, t1: float, step_s: float = 60.0) -> SolarEclipse:
    t_max = minimum_of(geo.solar_rho_m, t0, t1, step_s)
    return SolarEclipse(t_max, geo.solar_rho_m(t_max))


@dataclass(frozen=True)
class Transit:
    entry_s: float
    exit_s: float
    impact: float  # paramètre d'impact : distance affine minimale de l'axe au centre, en rayons équatoriaux

    @property
    def middle_s(self) -> float:
        return 0.5 * (self.entry_s + self.exit_s)


def transits(shadow: JupiterShadow, t0: float, t1: float, step_s: float) -> list[Transit]:
    """Transits d'ombre complets (entrée puis sortie) dans [t0, t1] ; un transit coupé par une borne est ignoré."""
    g = lambda t: shadow.margin(t)[0]  # noqa: E731
    d = lambda t: shadow.margin(t)[1]  # noqa: E731
    events = sign_changes(g, t0, t1, step_s)
    out: list[Transit] = []
    i = 0
    while i + 1 < len(events):
        (t_a, kind_a), (t_b, kind_b) = events[i], events[i + 1]
        if kind_a == -1 and kind_b == +1:
            t_close = golden_min(d, t_a, t_b)
            out.append(Transit(t_a, t_b, d(t_close)))
            i += 2
        else:
            i += 1
    return out
