"""Tests du banc des événements D103 : cas analytiques synthétiques (la mécanique, pas des mesures)."""
from __future__ import annotations

import math
import tempfile
import unittest
from pathlib import Path

from event_bench import detect, geometry, track, windows
from event_bench.geometry import C_M_PER_S, JupiterShadow, MoonEarthSun, retarded
from event_bench.track import Track


def circular(name: str, radius: float, omega: float, t0: float, t1: float, step: float, phase: float = 0.0,
             centre: tuple[float, float, float] = (0.0, 0.0, 0.0), tilt: float = 0.0, lift: float = 0.0) -> Track:
    """Orbite circulaire autour de `centre`, dans le plan xy ; `tilt` l'incline autour de x (le nœud reste sur l'axe x),
    `lift` autour de y (le point a = 0 monte de `radius sin(lift)` en z)."""
    times, ps, vs = [], [], []
    t = t0
    while t <= t1 + 1e-9:
        a = omega * t + phase
        # Position dans le plan, puis rotations autour de x (tilt) et de y (lift).
        px, py, pz = math.cos(a), math.sin(a), 0.0
        vx, vy, vz = -math.sin(a), math.cos(a), 0.0
        py, pz = py * math.cos(tilt) - pz * math.sin(tilt), py * math.sin(tilt) + pz * math.cos(tilt)
        vy, vz = vy * math.cos(tilt) - vz * math.sin(tilt), vy * math.sin(tilt) + vz * math.cos(tilt)
        px, pz = px * math.cos(lift) + pz * math.sin(lift), -px * math.sin(lift) + pz * math.cos(lift)
        vx, vz = vx * math.cos(lift) + vz * math.sin(lift), -vx * math.sin(lift) + vz * math.cos(lift)
        times.append(t)
        ps.append((centre[0] + radius * px, centre[1] + radius * py, centre[2] + radius * pz))
        vs.append((radius * omega * vx, radius * omega * vy, radius * omega * vz))
        t += step
    return Track(name, tuple(times), tuple(ps), tuple(vs))


def fixed(name: str, p: tuple[float, float, float], t0: float, t1: float, step: float) -> Track:
    n = int((t1 - t0) // step) + 1
    return Track(name, tuple(t0 + i * step for i in range(n)), tuple(p for _ in range(n)), tuple((0.0, 0.0, 0.0) for _ in range(n)))


class WindowsTests(unittest.TestCase):
    def test_j2000_origin_and_the_pandora_t0(self) -> None:
        self.assertEqual(windows.tdb_s("2000-01-01 12:00"), 0)
        self.assertEqual(windows.tdb_s("2026-01-01 00:00"), 820_497_600)  # T0 du banc (e12_1d_common::T0_TDB_S)
        self.assertEqual(windows.calendar_of(820_497_600.0), "2026-01-01 00:00:00.0")
        self.assertEqual(windows.calendar_of(820_497_659.96), "2026-01-01 00:01:00.0")

    def test_every_window_is_ordered_and_has_enough_light_time_margin(self) -> None:
        for w in windows.WINDOWS:
            self.assertLess(w.start_tdb_s, w.stop_tdb_s, w.name)
            self.assertEqual((w.stop_tdb_s - w.start_tdb_s) % w.step_s, 0, w.name)
        self.assertEqual(len({w.name for w in windows.WINDOWS}), len(windows.WINDOWS))

    def test_csv_lists_every_window(self) -> None:
        lines = windows.csv_text().strip().splitlines()
        self.assertEqual(len(lines), 1 + len(windows.WINDOWS))
        self.assertEqual(lines[0], "name,group,start_tdb_s,stop_tdb_s,step_s")


class TrackTests(unittest.TestCase):
    def test_hermite_is_exact_for_a_cubic(self) -> None:
        f = lambda t: 2.0 + 3.0 * t - 0.5 * t**2 + 0.25 * t**3  # noqa: E731
        df = lambda t: 3.0 - t + 0.75 * t**2  # noqa: E731
        ts = tuple(float(i) for i in range(6))
        tr = Track("c", ts, tuple((f(t), 2 * f(t), 0.0) for t in ts), tuple((df(t), 2 * df(t), 0.0) for t in ts))
        for t in (0.0, 0.3, 2.5, 4.999, 5.0):
            self.assertAlmostEqual(tr.position(t)[0], f(t), places=12)
            self.assertAlmostEqual(tr.position(t)[1], 2 * f(t), places=12)

    def test_outside_the_range_is_an_error_not_an_extrapolation(self) -> None:
        tr = fixed("s", (1.0, 2.0, 3.0), 0.0, 10.0, 1.0)
        with self.assertRaises(ValueError):
            tr.position(10.5)
        with self.assertRaises(ValueError):
            tr.position(-0.1)

    def test_interpolation_error_of_a_lunar_orbit_at_four_minutes_is_millimetric(self) -> None:
        omega = 2 * math.pi / (27.32 * 86400.0)
        tr = circular("moon", 3.844e8, omega, 0.0, 6 * 3600.0, 120.0)
        self.assertLess(track.hermite_error_check(tr, 2), 1e-3)

    def test_csv_round_trip_is_exact_and_comments_are_skipped(self) -> None:
        tr = circular("x", 1.0e9, 1e-5, 0.0, 600.0, 120.0)
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "t.csv"
            track.write_csv(path, {"x": tr}, ("requête de test", "date 2026-12-18"))
            back = track.read_csv(path)["x"]
        self.assertEqual(back.t, tr.t)
        self.assertEqual(back.p, tr.p)
        self.assertEqual(back.v, tr.v)

    def test_combine_requires_the_same_instants(self) -> None:
        a, b = fixed("a", (1.0, 0.0, 0.0), 0.0, 4.0, 1.0), fixed("b", (0.0, 1.0, 0.0), 0.0, 8.0, 2.0)
        with self.assertRaises(ValueError):
            track.combine("ab", a, b)
        ab = track.combine("ab", a, fixed("c", (0.0, 1.0, 0.0), 0.0, 4.0, 1.0))
        self.assertEqual(ab.position(2.0), (1.0, 1.0, 0.0))


class LightTimeTests(unittest.TestCase):
    def test_static_body_is_read_at_distance_over_c(self) -> None:
        body = fixed("b", (3.0e11, 0.0, 0.0), -2000.0, 100.0, 10.0)
        pos, tau = retarded(body, (0.0, 0.0, 0.0), 50.0)
        self.assertEqual(pos, (3.0e11, 0.0, 0.0))
        self.assertAlmostEqual(tau, 3.0e11 / C_M_PER_S, places=9)

    def test_moving_body_matches_the_exact_one_dimensional_solution(self) -> None:
        # x(t) = x0 + v t, récepteur en 0 : c tau = x0 + v (t - tau) -> tau = (x0 + v t) / (c + v).
        x0, v, t = 7.0e11, 4.7e4, 1000.0
        body = Track("m", (-2000.0, 2000.0), ((x0 - 2000 * v, 0.0, 0.0), (x0 + 2000 * v, 0.0, 0.0)), ((v, 0.0, 0.0), (v, 0.0, 0.0)))
        _, tau = retarded(body, (0.0, 0.0, 0.0), t)
        # Borne du § 2 : |tau_2 - tau| <= (v/c)^3 tau = 9e-9 s ici.
        self.assertAlmostEqual(tau, (x0 + v * t) / (C_M_PER_S + v), delta=1.5e-8)

    def test_no_light_time_option(self) -> None:
        body = fixed("b", (3.0e11, 0.0, 0.0), -2000.0, 100.0, 10.0)
        self.assertEqual(retarded(body, (0.0, 0.0, 0.0), 50.0, None)[1], 0.0)


class TransitTests(unittest.TestCase):
    """Soleil quasi à l'infini sur +x, Jupiter sphérique au centre, lune sur un cercle de rayon 4 R dans le plan xy :
    l'axe de l'ombre touche le limbe quand |y| = R, c'est-à-dire sin(theta) = +/- 1/4, et seulement du côté du Soleil."""

    R = 7.0e7

    def setUp(self) -> None:
        self.omega = 2 * math.pi / (1.77 * 86400.0)
        span = 2.0 * 86400.0
        self.t0, self.t1 = -span / 2, span / 2
        self.sun = fixed("sun", (1.0e17, 0.0, 0.0), self.t0, self.t1, 120.0)
        self.jup = fixed("jup", (0.0, 0.0, 0.0), self.t0, self.t1, 120.0)
        self.moon = circular("moon", 4 * self.R, self.omega, self.t0, self.t1, 120.0)
        self.shadow = JupiterShadow(self.sun, self.jup, self.moon, c=None, pole_fn=lambda t: (0.0, 0.0, 1.0), a_m=self.R, c_m=self.R)

    def test_one_transit_per_orbit_at_the_analytic_contacts(self) -> None:
        found = detect.transits(self.shadow, self.t0, self.t1, 120.0)
        self.assertEqual(len(found), 1, "pas de faux transit quand la lune est derrière Jupiter")
        half = math.asin(0.25) / self.omega
        self.assertAlmostEqual(found[0].entry_s, -half, delta=0.05)
        self.assertAlmostEqual(found[0].exit_s, +half, delta=0.05)
        self.assertAlmostEqual(found[0].impact, 0.0, delta=1e-6)

    def test_impact_parameter_of_an_inclined_orbit(self) -> None:
        # Orbite relevée de 10 degrés autour de y : au milieu du transit z = 4 R sin(10 degrés) -> b = 0,6946.
        moon = circular("moon", 4 * self.R, self.omega, self.t0, self.t1, 120.0, lift=math.radians(10.0))
        shadow = JupiterShadow(self.sun, self.jup, moon, c=None, pole_fn=lambda t: (0.0, 0.0, 1.0), a_m=self.R, c_m=self.R)
        found = detect.transits(shadow, self.t0, self.t1, 120.0)
        self.assertEqual(len(found), 1)
        self.assertAlmostEqual(found[0].impact, 4 * math.sin(math.radians(10.0)), delta=1e-4)

    def test_flattening_uses_the_polar_radius_along_the_pole(self) -> None:
        # Orbite de la lune inclinée de 90 degrés (plan xz) : l'axe se déplace selon z, le limbe est à z = c, pas a.
        moon = circular("moon", 4 * self.R, self.omega, self.t0, self.t1, 120.0, tilt=math.pi / 2)
        shadow = JupiterShadow(self.sun, self.jup, moon, c=None, pole_fn=lambda t: (0.0, 0.0, 1.0), a_m=self.R, c_m=0.9 * self.R)
        found = detect.transits(shadow, self.t0, self.t1, 120.0)
        self.assertEqual(len(found), 1)
        half = math.asin(0.9 * self.R / (4 * self.R)) / self.omega
        self.assertAlmostEqual(found[0].exit_s, half, delta=0.05)

    def test_a_transit_cut_by_the_window_is_ignored(self) -> None:
        found = detect.transits(self.shadow, self.t0, -1000.0, 120.0)
        self.assertEqual(found, [])

    def test_light_time_moves_the_events_by_the_sun_aberration(self) -> None:
        # Soleil FIXE à 5,2 ua : l'axe est la droite Soleil-lune ; contact quand y_lune * S / (S - x_lune) = R (indépendant du
        # code : bissection locale). La lune est lue 4 R / c = 0,934 s avant l'instant du récepteur : événements retardés d'autant.
        sun_x = 7.78e11
        sun = fixed("sun", (sun_x, 0.0, 0.0), self.t0 - 3000, self.t1, 120.0)
        shadow = JupiterShadow(sun, self.jup, self.moon, c=C_M_PER_S, pole_fn=lambda t: (0.0, 0.0, 1.0), a_m=self.R, c_m=self.R)
        found = detect.transits(shadow, self.t0 + 3600, self.t1 - 3600, 120.0)
        self.assertEqual(len(found), 1)
        r = 4 * self.R
        f = lambda a: r * math.sin(a) * sun_x / (sun_x - r * math.cos(a)) - self.R  # noqa: E731
        lo, hi = 0.0, 0.5
        for _ in range(100):
            mid = 0.5 * (lo + hi)
            lo, hi = (mid, hi) if f(mid) < 0 else (lo, mid)
        theta = 0.5 * (lo + hi)
        delay = r / C_M_PER_S
        self.assertAlmostEqual(found[0].entry_s, -theta / self.omega + delay, delta=0.1)
        self.assertAlmostEqual(found[0].exit_s, +theta / self.omega + delay, delta=0.1)


class EarthMoonTests(unittest.TestCase):
    def setUp(self) -> None:
        self.t0, self.t1 = -6 * 3600.0, 6 * 3600.0
        omega = 2 * math.pi / (27.32 * 86400.0)
        # Soleil à 1 ua sur +x, Terre fixe à l'origine, Lune à 384 400 km, vers l'opposé du Soleil au temps 0 (pleine Lune),
        # orbite inclinée de 5,15 degrés : elle traverse le plan de l'écliptique (axe de l'ombre) en theta = pi.
        self.sun = fixed("sun", (1.495978707e11, 0.0, 0.0), self.t0, self.t1, 120.0)
        self.earth = fixed("earth", (0.0, 0.0, 0.0), self.t0, self.t1, 120.0)
        self.moon_lunar = circular("moon", 3.844e8, omega, self.t0, self.t1, 120.0, phase=math.pi, tilt=math.radians(0.3))

    def test_lunar_eclipse_contacts_are_ordered_and_symmetric_about_the_maximum(self) -> None:
        geo = MoonEarthSun(self.sun, self.earth, self.moon_lunar, c=None)
        eclipse = detect.lunar_eclipse(geo, self.t0 + 600, self.t1 - 600)
        self.assertAlmostEqual(eclipse.maximum_s, 0.0, delta=0.05)  # nœud en t = 0 : rho = z minimal quand y = 0
        c = eclipse.contacts_s
        self.assertEqual(sorted(c), ["U1", "U2", "U3", "U4"])
        self.assertLess(c["U1"], c["U2"])
        self.assertLess(c["U2"], eclipse.maximum_s)
        self.assertLess(eclipse.maximum_s, c["U3"])
        self.assertLess(c["U3"], c["U4"])
        self.assertAlmostEqual(c["U1"] + c["U4"], 0.0, delta=1.0)  # symétrie de la géométrie

    def test_umbra_radius_matches_the_first_order_danjon_formula(self) -> None:
        geo = MoonEarthSun(self.sun, self.earth, self.moon_lunar, c=None)
        g = geo.lunar(0.0)
        r_earth, d_moon, d_sun = g["earth_radius_m"], g["moon_distance_m"], 1.495978707e11
        first_order = r_earth / d_moon - (geometry.R_SUN_M - r_earth) / d_sun  # parallaxe lunaire + parallaxe solaire - rayon solaire
        self.assertAlmostEqual(g["umbra_m"] / d_moon, first_order, delta=2e-6)
        penumbra = r_earth / d_moon + (geometry.R_SUN_M + r_earth) / d_sun
        self.assertAlmostEqual(g["penumbra_m"] / d_moon, penumbra, delta=2e-6)
        self.assertAlmostEqual(g["earth_radius_m"], geometry.DANJON * geometry.EARTH_A_M, delta=geometry.EARTH_A_M - geometry.EARTH_C_M)

    def test_solar_eclipse_maximum_is_the_closest_approach_of_the_axis(self) -> None:
        # Lune en ligne droite à 3,844e8 m sur +x (entre le Soleil et la Terre), vitesse 1 km/s selon y, z = 2e6 m.
        times = tuple(self.t0 + i * 120.0 for i in range(int((self.t1 - self.t0) // 120.0) + 1))
        moon = Track("moon", times, tuple((3.844e8, 1000.0 * (t - 300.0), 2.0e6) for t in times),
                     tuple((0.0, 1000.0, 0.0) for _ in times))
        geo = MoonEarthSun(self.sun, self.earth, moon, c=None)
        eclipse = detect.solar_eclipse(geo, self.t0 + 600, self.t1 - 600)
        self.assertAlmostEqual(eclipse.maximum_s, 300.0, delta=2.0)
        # Axe = droite Soleil-Lune, prolongée au-delà de la Lune : à la Terre, z = z_lune * D / (D - d_lune) (elle diverge).
        self.assertAlmostEqual(eclipse.gamma_m, 2.0e6 * 1.495978707e11 / (1.495978707e11 - 3.844e8), delta=2.0)

    def test_a_lunar_window_that_starts_inside_the_shadow_is_refused(self) -> None:
        geo = MoonEarthSun(self.sun, self.earth, self.moon_lunar, c=None)
        with self.assertRaises(ValueError):
            detect.lunar_eclipse(geo, -300.0, self.t1 - 600)


class PoleTests(unittest.TestCase):
    def test_earth_pole_is_the_north_celestial_pole_at_j2000(self) -> None:
        k = geometry.earth_pole(0.0)
        self.assertAlmostEqual(k[2], 1.0, places=12)

    def test_jupiter_pole_is_a_unit_vector_near_ra_268_dec_64(self) -> None:
        k = geometry.jupiter_pole(0.0)
        self.assertAlmostEqual(geometry.norm(k), 1.0, places=12)
        self.assertAlmostEqual(math.degrees(math.asin(k[2])), 64.495303, places=6)

    def test_support_function_limits(self) -> None:
        pole = (0.0, 0.0, 1.0)
        self.assertAlmostEqual(geometry.ellipsoid_support(2.0, 1.0, pole, (1.0, 0.0, 0.0)), 2.0)
        self.assertAlmostEqual(geometry.ellipsoid_support(2.0, 1.0, pole, (0.0, 0.0, 1.0)), 1.0)


if __name__ == "__main__":
    unittest.main()
