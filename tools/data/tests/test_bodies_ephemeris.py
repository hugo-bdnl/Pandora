import json
import tempfile
import unittest
from pathlib import Path

from .. import bodies, ephemeris, horizons
from .helpers import FakeServer

SOURCES = [{"id": 1, "key": "jpl-horizons"}, {"id": 2, "key": "jpl-sbdb"}]
HEADER = """KSIZE= 2036
GROUP   1040

  3
  EMRAT   GMB     GMS

GROUP   1041

  3
  0.813005682214972154D+02  0.899701139294734660D-09  0.295912208284119561D-03
GROUP   1070
"""


class BodiesTests(unittest.TestCase):
    def test_header_parsing_keeps_every_float64_digit(self) -> None:
        constants = bodies.parse_header(HEADER)
        self.assertEqual(constants["GMS"], 0.295912208284119561e-3)
        self.assertEqual(constants["EMRAT"], 81.3005682214972154)

    def test_sun_gm_is_the_value_verified_in_constantes_md(self) -> None:
        sun = bodies.BODIES[0]
        self.assertEqual(bodies.gm_si(sun, bodies.parse_header(HEADER)), 1.3271244004127947e20)

    def test_the_14_bodies_of_ef02_with_system_barycentres(self) -> None:
        self.assertEqual(len(bodies.BODIES), 14)
        self.assertEqual(bodies.BODIES[0].name, "Sun")
        self.assertEqual(
            {b.name: b.horizons_id for b in bodies.BODIES if b.system_barycentre},
            {"Mars": "4", "Jupiter": "5", "Saturn": "6", "Uranus": "7", "Neptune": "8", "Pluto": "9"},
        )
        self.assertEqual(len({b.object_id for b in bodies.BODIES}), 14)

    def test_a_missing_source_key_is_an_error_not_a_fallback(self) -> None:
        self.assertEqual(bodies.resolve_source(SOURCES, "jpl-sbdb"), 2)
        with self.assertRaises(KeyError):
            bodies.resolve_source(SOURCES, "iau-2015-b3")


class EphemerisTests(unittest.TestCase):
    def test_grid_matches_validation_md(self) -> None:
        self.assertEqual(ephemeris.jd_of_jan_1(1976), 2442778.5)
        self.assertEqual(ephemeris.jd_of_jan_1(2077) - 1.0, 2479668.5)
        self.assertEqual(sum(ephemeris.days_in_year(y) for y in range(1976, 2077)), 36891)
        self.assertEqual(ephemeris.calendar_label(2442778.5), "A.D. 1976-Jan-01 00:00:00.0000")
        # une seule requête par corps (raccords des petits corps, voir ephemeris.CHUNK_YEARS)
        self.assertEqual(ephemeris.chunk_ranges(), [(1976, 2076)])
        self.assertEqual(ephemeris.chunk_ranges(1976, 1980), [(1976, 1980)])

    def test_year_files_hold_the_exact_horizons_values_times_1000(self) -> None:
        server = FakeServer("JPL#48")
        specs = tuple(s for s in bodies.BODIES if s.name in ("Sun", "Ceres"))
        with tempfile.TemporaryDirectory() as tmp:
            client = horizons.Client(min_interval_s=0.0, transport=server)
            n = ephemeris.build_all(client, Path(tmp), SOURCES, 1976, 1977, log=lambda m: None, specs=specs)
            self.assertEqual(n, 2)
            doc = json.loads((Path(tmp) / "1976.json").read_text(encoding="utf-8"))
            self.assertEqual(doc["count"], 366)
            self.assertEqual(doc["first_epoch_tdb_s"], -757_425_600.0)
            self.assertEqual([b["horizons_id"] for b in doc["bodies"]], ["10", "1;"])
            sun = doc["bodies"][0]
            self.assertEqual(sun["horizons_source"], "JPL#48")
            self.assertEqual(sun["extracted_utc"], horizons.datetime.now(horizons.timezone.utc).strftime("%Y-%m-%d"))
            self.assertEqual(len(sun["states"]), 366)
            # nœud 1 (1976-01-02) : champ 0 = 1 + 0.123456789012345 km -> m
            self.assertEqual(sun["states"][1][0], float("1.123456789012345") * 1000.0)
            doc77 = json.loads((Path(tmp) / "1977.json").read_text(encoding="utf-8"))
            self.assertEqual(doc77["bodies"][0]["states"][0][0], float("366.123456789012345") * 1000.0)
            self.assertEqual(doc77["count"], 365)


if __name__ == "__main__":
    unittest.main()
