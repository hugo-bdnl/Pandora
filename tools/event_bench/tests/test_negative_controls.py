"""Contrôles négatifs du banc CA-104 sur les trajectoires Horizons archivées : un décalage connu d'une trajectoire DOIT déplacer
les instants détectés de la quantité attendue, sinon la comparaison Pandora / Horizons ne prouverait rien (comme le contrôle
négatif de CA-122)."""
from __future__ import annotations

import unittest
from pathlib import Path

from event_bench import bench, detect, geometry, windows
from event_bench.geometry import JupiterShadow, MoonEarthSun
from event_bench.track import Track

HORIZONS = Path(__file__).resolve().parents[3] / "measurements" / "q4-e1.2" / "horizons"
KM = 1000.0


def shifted(tr: Track, along: tuple[float, float, float], metres: float) -> Track:
    """La même trajectoire, translatée de `metres` le long du vecteur unitaire `along` (vitesses inchangées)."""
    p = tuple((x + along[0] * metres, y + along[1] * metres, z + along[2] * metres) for x, y, z in tr.p)
    return Track(tr.name, tr.t, p, tr.v)


@unittest.skipUnless((HORIZONS / "lunar-2036-02-11.csv").is_file(), "trajectoires Horizons archivées absentes")
class NegativeControlTests(unittest.TestCase):
    def test_a_moon_shifted_along_its_track_moves_every_lunar_eclipse_event(self) -> None:
        w = windows.by_name("lunar-2036-02-11")
        tr = bench.load_window(HORIZONS, w)
        t0, t1 = w.start_tdb_s + bench.EARTH_MARGIN_START_S, w.stop_tdb_s - bench.EARTH_MARGIN_STOP_S
        base = detect.lunar_eclipse(MoonEarthSun(tr["Sun"], tr["Earth"], tr["Moon"]), t0, t1)
        mid = len(tr["Moon"].t) // 2
        rel_v = geometry.sub(tr["Moon"].v[mid], tr["Earth"].v[mid])
        along = geometry.unit(rel_v)
        moved = detect.lunar_eclipse(MoonEarthSun(tr["Sun"], tr["Earth"], shifted(tr["Moon"], along, 70 * KM)), t0, t1)
        for name in ("U1", "U2", "U3", "U4"):
            self.assertGreater(abs(moved.contacts_s[name] - base.contacts_s[name]), 60.0, f"70 km doivent dépasser TOL-64 ({name})")
        small = detect.lunar_eclipse(MoonEarthSun(tr["Sun"], tr["Earth"], shifted(tr["Moon"], along, 20 * KM)), t0, t1)
        ratio = abs(small.maximum_s - base.maximum_s) / 20.0  # s par km
        self.assertGreater(ratio, 0.9)
        self.assertLess(ratio, 1.3)  # vitesse relative de l'ordre de 0,8 à 1,1 km/s (tolerances.md, TOL-74)

    def test_an_io_shifted_along_its_orbit_moves_the_transit_by_distance_over_speed(self) -> None:
        w = windows.by_name("jup-2036-01-01")
        tr = bench.load_window(HORIZONS, w)
        t0, t1 = w.start_tdb_s + bench.JUPITER_MARGIN_START_S, w.stop_tdb_s
        base = detect.transits(JupiterShadow(tr["Sun"], tr["Jupiter"], tr["Io"]), t0, t1, 60.0)
        self.assertEqual(len(base), 1)
        mid = len(tr["Io"].t) // 2
        along = geometry.unit(geometry.sub(tr["Io"].v[mid], tr["Jupiter"].v[mid]))
        moved = detect.transits(JupiterShadow(tr["Sun"], tr["Jupiter"], shifted(tr["Io"], along, 100 * KM)), t0, t1, 60.0)
        self.assertEqual(len(moved), 1)
        # 100 km à 17,3 km/s : 5,8 s (le décalage le long de la trajectoire déplace l'instant sans changer la durée).
        self.assertAlmostEqual(abs(moved[0].entry_s - base[0].entry_s), 5.8, delta=1.0)
        self.assertAlmostEqual(abs(moved[0].exit_s - base[0].exit_s), 5.8, delta=1.0)

    def test_a_transverse_shift_changes_the_impact_parameter_not_only_the_instant(self) -> None:
        w = windows.by_name("jup-2036-01-02")
        tr = bench.load_window(HORIZONS, w)
        t0, t1 = w.start_tdb_s + bench.JUPITER_MARGIN_START_S, w.stop_tdb_s
        base = detect.transits(JupiterShadow(tr["Sun"], tr["Jupiter"], tr["Ganymede"]), t0, t1, 60.0)
        self.assertEqual(len(base), 1)
        # Ganymède (b = 0,91, la plus sensible) : un décalage vers le pôle de Jupiter de 500 km change b de 500 / 71 492.
        k = geometry.jupiter_pole(w.start_tdb_s)
        moved = detect.transits(JupiterShadow(tr["Sun"], tr["Jupiter"], shifted(tr["Ganymede"], k, 500 * KM)), t0, t1, 60.0)
        self.assertEqual(len(moved), 1)
        self.assertGreater(abs(moved[0].impact - base[0].impact), 0.002)
        self.assertGreater(abs((moved[0].exit_s - moved[0].entry_s) - (base[0].exit_s - base[0].entry_s)), 1.0)


if __name__ == "__main__":
    unittest.main()
