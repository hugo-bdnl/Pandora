"""Lot 0c : données des 12 lunes (extraction par système, recentrage, corps, pôles). Aucune requête réseau."""

import hashlib
import json
import re
import tempfile
import unittest
import urllib.parse
from decimal import Decimal
from pathlib import Path

from .. import bodies, moonbodies, moons, moonscheck, moonspec, pck
from ..horizons import Client
from .helpers import fake_result

ROOT = Path(__file__).resolve().parents[3]
SOURCES = [{"id": i + 1, "key": key} for i, key in enumerate(moonbodies.SOURCE_KEYS)]
HEADER_CONSTANTS = {"EMRAT": 81.3, "DENUM": 440.0, "GM4": 9.549548829725812e-11, "RE": 6378.1366,
                    "J2E": 1.08262539e-3, "J4E": -1.619898e-6}
PCK_SAMPLE = r"""
\begintext
 BODY501_POLE_RA = ( 1 2 3 )
\begindata
 BODY5_NUT_PREC_ANGLES = ( 73.32 91472.9
                           24.62 45137.2 )
 BODY501_POLE_RA       = (  268.05   -0.009   0. )
 BODY501_POLE_DEC      = (   64.50    0.003   0. )
 BODY501_NUT_PREC_RA   = (    0.     0.094 )
 BODY501_NUT_PREC_DEC  = (    0.     0.040 )
 BODY501_PM            = (  200.39  203.4889538  0. )
 BODY501_NUT_PREC_PM   = (    0.    -0.085 )
 BODY599_POLE_RA       = (  268.056595 -0.006499 0. )
 BODY599_POLE_DEC      = (   64.495303  0.002413 0. )
 BODY599_NUT_PREC_RA   = ( 0.0 0.0001 )
 BODY599_NUT_PREC_DEC  = ( 0.0 0.0002 )
 BODY399_POLE_RA       = ( 0. -0.641 0. )
 BODY399_POLE_DEC      = ( 90. -0.557 0. )
 BODY4_MAX_PHASE_DEGREE = 2
 BODY4_NUT_PREC_ANGLES = ( 10.0 20.0 3.0 )
\begintext
"""


def _by_id(body_id: str) -> str:
    return body_id.replace("@", "-")


class ServerBySystem:
    """Faux Horizons : états déterministes par (corps, jour), source et centre déclarés comme l'API."""

    def __init__(self) -> None:
        self.requests: list[dict] = []

    def __call__(self, url: str) -> str:
        query = {k: v[0].strip("'") for k, v in urllib.parse.parse_qs(urllib.parse.urlparse(url).query).items()}
        self.requests.append(query)
        first = float(query["START_TIME"].removeprefix("JD "))
        last = float(query["STOP_TIME"].removeprefix("JD "))
        command, centre = query["COMMAND"], query["CENTER"]
        text = fake_result(command, first, last, source="fake_" + centre.split("@")[1])
        text = text.replace("$$SOE", f"Center body name: Centre {centre} ({centre.split('@')[1]})   "
                            f"{{source: fake_{centre.split('@')[1]}}}\n$$SOE", 1)
        return json.dumps({"signature": {"version": "1.2"}, "result": text})


def _offline(url: str) -> str:
    raise AssertionError("requête réseau en mode hors ligne : " + url)


def circular_states(planet_radius_scale: float = 0.9) -> dict:
    """États `w` synthétiques à l'époque figée : planète à l'origine, membres et repliées en orbite circulaire équatoriale."""
    states = {}
    for system in moonspec.SYSTEMS:
        mu_p = moonspec.gm_si(system.planet.gm_km3)
        states[system.planet.horizons_id] = [0.0] * 6
        for k, m in enumerate(system.members):
            r = 4.0e8 * (k + 1)
            states[m.horizons_id] = [r, 0.0, 0.0, 0.0, (mu_p / r) ** 0.5, 0.0]
        for k, f in enumerate(system.folded):
            r = 1.0e8 * (k + 1) * planet_radius_scale
            states[f.horizons_id] = [0.0, r, 0.0, -((mu_p + moonspec.gm_si(f.gm_km3)) / r) ** 0.5, 0.0, 0.0]
    return states


class SpecTests(unittest.TestCase):
    def test_the_recipe_has_17_stored_bodies_and_17_folded_ones(self) -> None:
        stored = [h for s in moonspec.SYSTEMS for h in moons.stored_ids(s)]
        folded = [f.horizons_id for s in moonspec.SYSTEMS for f in s.folded]
        # Mars n'a plus d'état stocké : l'état de la planète effective est celui du barycentre DE441 (§ 4.1).
        self.assertEqual(len(stored), 17)
        self.assertEqual(len(folded), 17)
        self.assertEqual(sum(1 for s in moonspec.SYSTEMS for _ in s.members), 12)
        self.assertEqual(len(moonspec.all_requests()), 34)
        self.assertEqual(len(set(stored + folded)), 34)

    def test_object_ids_are_unique_and_below_the_testmass_range(self) -> None:
        ids = [m.object_id for s in moonspec.SYSTEMS for m in (s.planet, *s.members)]
        self.assertEqual(len(set(ids)), 18)
        self.assertEqual(sorted(i for i in ids if i >= 14), list(range(14, 26)))
        self.assertTrue(all(i < 1 << 20 for i in ids))

    def test_every_system_sum_equals_the_documented_simulated_system_gm(self) -> None:
        for system in moonspec.SYSTEMS:
            if system.mu_system_km3 is None:
                continue
            gms = moons.system_gms(system)
            total = gms[system.planet.horizons_id] + sum(gms[f.horizons_id] for f in system.folded)
            total += sum(gms[m.horizons_id] for m in system.members)
            expected = moonspec.gm_si(system.mu_system_km3)
            self.assertLessEqual(abs(total - expected) / expected, system.mu_system_tolerance, system.name)

    def test_gm_conversion_is_one_exact_decimal_rounding(self) -> None:
        self.assertEqual(moonspec.gm_si("5959.915466180539"), float(Decimal("5959.915466180539e9")))

    def test_values_equal_the_constantes_md_table(self) -> None:
        text = (ROOT / "docs" / "physics" / "constantes.md").read_text(encoding="utf-8")
        section = text.split("### GM des planètes au corps et des lunes")[1].split("### Zonaux")[0]
        checked = 0
        for line in section.splitlines():
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) < 3 or not cells[1].isdigit():
                continue
            value = re.fullmatch(r"([\d ]+,\d+)(?: × 10(⁷|⁸|⁶))?", cells[2])
            if value is None:
                continue
            number = Decimal(value.group(1).replace(" ", "").replace(",", "."))
            number *= Decimal(10) ** {None: 0, "⁶": 6, "⁷": 7, "⁸": 8}[value.group(2)]
            member = {m.horizons_id: m for s in moonspec.SYSTEMS for m in (s.planet, *s.members)}.get(cells[1])
            if member is None or cells[1] == "499":
                continue
            self.assertEqual(Decimal(member.gm_km3), number, cells[0])
            checked += 1
        self.assertEqual(checked, 17)  # 5 planètes (sans Mars) + 12 lunes


class RecentreTests(unittest.TestCase):
    def test_momentum_is_zero_and_relative_vectors_are_horizons_ones(self) -> None:
        w_p = [1.0e9, -2.0e8, 3.0e7, 10.0, -20.0, 5.0]
        w_f = [1.1e9, -2.1e8, 2.0e7, 12.0, -22.0, 6.0]
        w_a = [0.5e9, 1.0e8, -4.0e7, -3.0, 40.0, 1.0]
        w_b = [2.0e9, 3.0e8, 6.0e7, 8.0, -9.0, 7.0]
        mu_p, mu_f, mu_a, mu_b = 1.0e17, 1.0e9, 5.0e12, 3.0e12
        mu_eff, w_eff = moons.effective_planet(mu_p, w_p, [(mu_f, w_f)])
        mu_s, rho = moons.recentre(mu_eff, w_eff, [(mu_a, w_a), (mu_b, w_b)])
        self.assertEqual(mu_s, mu_p + mu_f + mu_a + mu_b)
        for c in range(6):
            total = sum(m * r[c] for m, r in zip((mu_eff, mu_a, mu_b), rho))
            bound = 4 * 2.0**-52 * mu_eff * max(abs(v[c]) for v in (w_p, w_f, w_a, w_b))  # arrondi des w_k - c
            self.assertLessEqual(abs(total), bound)
            self.assertAlmostEqual(rho[1][c] - rho[0][c], w_a[c] - w_eff[c], delta=1e-6)  # arrondi de w_k - c

    def test_a_planet_without_folded_moons_keeps_its_horizons_state_exactly(self) -> None:
        w_p = [1.0e9, 2.0, 3.0, 4.0, 5.0, 6.0]
        self.assertEqual(moons.effective_planet(7.0e16, w_p, []), (7.0e16, w_p))

    def test_mars_stores_nothing_its_state_is_the_one_of_the_barycentre(self) -> None:
        mars = next(s for s in moonspec.SYSTEMS if s.barycentre_state)
        self.assertEqual(moons.stored_ids(mars), [])
        self.assertEqual(moons.build_frames(mars, {}, 1), {})
        self.assertNotIn("499", [command for command, _, _ in moonspec.all_requests()])


class ExtractionTests(unittest.TestCase):
    def build(self, tmp: str, transport, first: int = 2000, last: int = 2001) -> tuple[Path, dict, Client]:
        out = Path(tmp) / "out"
        client = Client(cache_dir=Path(tmp) / "cache", min_interval_s=0.0, transport=transport, sleep=lambda s: None)
        manifest = moons.build_all(client, out, 1, 4.2828375815756e13, first, last, log=lambda m: None)
        return out, manifest, client

    def test_one_request_per_body_for_the_whole_range_never_centred_on_the_ssb(self) -> None:
        server = ServerBySystem()
        with tempfile.TemporaryDirectory() as tmp:
            _, _, client = self.build(tmp, server)
        self.assertEqual(client.network_requests, 34)
        centres = {(r["COMMAND"], r["CENTER"]) for r in server.requests}
        self.assertEqual(len(centres), 34)
        self.assertTrue(all(c != "500@0" and c.startswith("500@") for _, c in centres))
        self.assertIn(("501", "500@5"), centres)
        self.assertIn(("901", "500@9"), centres)
        self.assertNotIn(("499", "500@4"), centres)  # Mars : état = barycentre 4, aucune requête
        self.assertIn(("715", "500@7"), centres)
        for r in server.requests:
            self.assertEqual((r["START_TIME"], r["STOP_TIME"], r["STEP_SIZE"]), ("JD 2451544.5", "JD 2452274.5", "1 d"))
            self.assertEqual((r["EPHEM_TYPE"], r["REF_SYSTEM"], r["REF_PLANE"], r["VEC_CORR"], r["OUT_UNITS"],
                              r["TIME_TYPE"]), ("VECTORS", "ICRF", "FRAME", "NONE", "KM-S", "TDB"))

    def test_year_files_hold_the_stored_bodies_with_sources_per_body_and_centre(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out, manifest, _ = self.build(tmp, ServerBySystem())
            doc = json.loads((out / "2000.json").read_text(encoding="utf-8"))
        self.assertEqual((doc["format"], doc["version"], doc["year"], doc["count"]), ("pandora-ephemeris-subsystems", 1, 2000, 366))
        self.assertEqual(len(doc["bodies"]), 17)
        io = next(b for b in doc["bodies"] if b["horizons_id"] == "501")
        self.assertEqual((io["centre"], io["horizons_source"], io["centre_source"]), ("500@5", "fake_5", "fake_5"))
        self.assertEqual(len(io["states"]), 366)
        self.assertEqual(io["source"], 1)
        jupiter_header = next(s for s in doc["systems"] if s["barycentre_horizons_id"] == "5")
        self.assertEqual([f["horizons_id"] for f in jupiter_header["folded"]], ["505", "514", "515", "516"])
        self.assertTrue(all(f["gm_m3_per_s2"] > 0 and f["horizons_source"] for f in jupiter_header["folded"]))
        self.assertEqual(len(manifest["bodies"]), 34)
        self.assertEqual(set(manifest["files_sha256"]), {"2000", "2001"})

    def test_stored_states_are_rho_whose_momentum_sums_to_zero(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out, _, _ = self.build(tmp, ServerBySystem())
            doc = json.loads((out / "2001.json").read_text(encoding="utf-8"))
        gms = moons.system_gms(next(s for s in moonspec.SYSTEMS if s.barycentre == "6"))
        titan = next(b for b in doc["bodies"] if b["horizons_id"] == "606")["states"][10]
        saturn = next(b for b in doc["bodies"] if b["horizons_id"] == "699")["states"][10]
        mu_eff = gms["699"] + sum(gms[f] for f in ("601", "602", "603", "604", "605", "612"))
        for c in range(6):
            self.assertLessEqual(abs(mu_eff * saturn[c] + gms["606"] * titan[c]), 32 * 2.0**-52 * mu_eff * 1.0e6)

    def test_offline_replay_gives_the_same_bytes_and_no_request(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out, first, _ = self.build(tmp, ServerBySystem())
            before = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(out.iterdir())}
            _, second, client = self.build(tmp, _offline)
            after = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(out.iterdir())}
        self.assertEqual(client.network_requests, 0)
        self.assertEqual(before, after)
        self.assertEqual(first, second)


class PckTests(unittest.TestCase):
    def test_only_begindata_blocks_are_read_and_terms_follow_the_system_angles(self) -> None:
        variables = pck.parse_variables(PCK_SAMPLE)
        self.assertEqual(variables["BODY501_POLE_RA"], [268.05, -0.009, 0.0])
        entry = pck.pole(variables, 501, 5)
        self.assertEqual(entry["angles"], [{"phase_deg": 24.62, "rate_deg_per_cy": 45137.2, "accel_deg_per_cy2": 0.0}])
        self.assertEqual(entry["alpha_sin_terms_deg"], [[0, 0.094]])
        self.assertEqual(entry["delta_cos_terms_deg"], [[0, 0.040]])
        self.assertEqual(entry["pm_deg_poly"], [200.39, 203.4889538, 0.0])
        self.assertEqual(entry["pm_sin_terms_deg"], [[0, -0.085]])
        self.assertEqual(pck.pole_at(entry, 0.0)[0], 268.05 + 0.094 * __import__("math").sin(__import__("math").radians(24.62)))

    def test_a_missing_pole_is_an_error(self) -> None:
        with self.assertRaises(pck.PckError):
            pck.pole(pck.parse_variables(PCK_SAMPLE), 502, 5)

    def test_mars_pole_at_j2000_and_the_long_term_match_constantes_md(self) -> None:
        cache = ROOT / "target" / "data-cache" / "pck00011.tpc"
        if not cache.is_file():
            self.skipTest("pck00011.tpc absent du cache (python tools/data/cli.py moons-bodies)")
        variables = pck.parse_variables(cache.read_text(encoding="utf-8"))
        mars = pck.pole(variables, 499, 4)
        alpha, delta = pck.pole_at(mars, 0.0)
        self.assertAlmostEqual(alpha, 317.681, places=3)  # constantes.md § Pôles, contrôle Mars
        self.assertAlmostEqual(delta, 52.886, places=3)
        import math
        t = 0.37
        s = math.sin
        alpha_doc = (317.269202 - 0.10927547 * t + 0.000068 * s(math.radians(198.991226 + 19139.4819985 * t))
                     + 0.000238 * s(math.radians(226.292679 + 38280.8511281 * t))
                     + 0.000052 * s(math.radians(249.663391 + 57420.7251593 * t))
                     + 0.000009 * s(math.radians(266.183510 + 76560.6367950 * t))
                     + 0.419057 * s(math.radians(79.398797 + 0.5042615 * t)))
        self.assertAlmostEqual(pck.pole_at(mars, t)[0], alpha_doc, places=5)


class BodiesDocumentTests(unittest.TestCase):
    def document(self) -> dict:
        return moonbodies.build_document(HEADER_CONSTANTS, PCK_SAMPLE_FULL, SOURCES, "2026-11-25", "2026-11-25",
                                         circular_states())

    def test_a_missing_source_key_is_an_error_not_a_fallback(self) -> None:
        with self.assertRaises(KeyError):
            moonbodies.build_document(HEADER_CONSTANTS, {}, SOURCES[:-1], "2026-11-25", "2026-11-25")

    def test_eighteen_bodies_each_quantity_has_value_source_and_origin(self) -> None:
        doc = self.document()
        self.assertEqual([b["id"] for b in doc["bodies"]], [5, 6, 7, 8, 9, 10, *range(14, 26)])
        valid = {s["id"] for s in SOURCES}
        for b in doc["bodies"]:
            for key in ("gm_m3_per_s2", "radius_m"):
                q = b[key]
                self.assertTrue(q["value"] > 0 and q["source"] in valid and q["origin"], (b["name"], key))
            self.assertTrue(b["pole"]["source"] in valid)

    def test_gm_radius_and_zonals_equal_constantes_md(self) -> None:
        by_name = {b["name"]: b for b in self.document()["bodies"]}
        self.assertEqual(by_name["Io"]["gm_m3_per_s2"]["value"], 5959.915466180539e9)
        self.assertEqual(by_name["Io"]["radius_m"]["value"], 1821490.0)
        self.assertEqual(by_name["Io"]["figure"]["j2_s"]["value"], 1.8236e-3)
        self.assertEqual(by_name["Jupiter"]["zonal"]["r_ref_m"]["value"], 71492000.0)
        self.assertEqual(by_name["Jupiter"]["zonal"]["j4"]["value"], -5.866085e-4)
        self.assertEqual(by_name["Uranus"]["zonal"]["j2"]["value"], 3.508966976546036e-3)
        self.assertEqual(by_name["Mars"]["gm_m3_per_s2"]["value"], bodies.to_si(HEADER_CONSTANTS["GM4"]))
        self.assertIsNone(by_name["Mars"]["zonal"]["j4"])
        self.assertEqual(by_name["Pluto"]["zonal"]["j2"]["value"], 0.0)
        self.assertEqual(by_name["Jupiter"]["radius_m"]["value"], 69_911_000.0)  # rayon d'E1.1 repris

    def test_systems_give_the_folded_omitted_and_derived_gms(self) -> None:
        systems = {s["name"]: s for s in self.document()["systems"]}
        self.assertEqual([f["horizons_id"] for f in systems["Saturn"]["folded"]], ["601", "602", "603", "604", "605", "612"])
        self.assertEqual([f["horizons_id"] for f in systems["Saturn"]["omitted"]], ["607", "608", "609"])
        self.assertEqual([f["horizons_id"] for f in systems["Pluto"]["omitted"]], ["902", "903", "904", "905"])
        jup = systems["Jupiter"]
        self.assertLess(abs(jup["system_gm_m3_per_s2"]["value"] / jup["system_gm_reference_m3_per_s2"]["value"] - 1), 1e-12)

    def test_the_generator_writes_the_rotation_only_bodies_and_the_mars_moons_of_the_versioned_file(self) -> None:
        """Lot 3g : régénérer le fichier ne doit perdre ni `orientations`, ni `gm_included_moons` (hors numéro de source)."""
        versioned = json.loads((ROOT / "data" / "bodies" / "subsystems.json").read_text(encoding="utf-8"))
        variables = {}
        for (_, _, naif_id), o in zip(moonbodies.ORIENTATION_ONLY, versioned["orientations"], strict=True):
            for name, key in (("POLE_RA", "alpha0_deg_poly"), ("POLE_DEC", "delta0_deg_poly"), ("PM", "pm_deg_poly")):
                variables[f"BODY{naif_id}_{name}"] = o["pole"][key]
        source = versioned["orientations"][0]["pole"]["source"]
        mine = [moonbodies._orientation_only(*o, variables, {"naif-pck00011": source}) for o in moonbodies.ORIENTATION_ONLY]
        self.assertEqual(mine, versioned["orientations"])
        of_mars = lambda doc: next(s for s in doc["systems"] if s["name"] == "Mars")["gm_included_moons"]  # noqa: E731
        generated, expected = of_mars(self.document()), of_mars(versioned)
        self.assertEqual({**generated, "source": 0}, {**expected, "source": 0})
        self.assertEqual(set(self.document()), set(versioned))

    def test_the_versioned_file_is_byte_for_byte_what_the_writer_produces(self) -> None:
        path = ROOT / "data" / "bodies" / "subsystems.json"
        with tempfile.TemporaryDirectory() as tmp:
            copy = Path(tmp) / "subsystems.json"
            moonbodies.write_document(json.loads(path.read_text(encoding="utf-8")), copy)
            self.assertEqual(copy.read_bytes(), path.read_bytes())
        manifest = json.loads((ROOT / moons.OUT_DIR / moons.MANIFEST_NAME).read_text(encoding="utf-8"))
        self.assertEqual(manifest["inputs_sha256"]["data/bodies/subsystems.json"], hashlib.sha256(path.read_bytes()).hexdigest())

    def test_the_file_round_trips_through_json(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "subsystems.json"
            moonbodies.write_document(self.document(), path)
            self.assertEqual(json.loads(path.read_text(encoding="utf-8")), self.document())


class B0Tests(unittest.TestCase):
    def test_the_comparison_reports_the_largest_deviation(self) -> None:
        b0 = {"systems": {"5": {"members": {"501": {"source": "s", "rows": [
            {"jd_tdb": 2461041.5, "state_m": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]}]}}, "folded": {}}}}
        mine = {"501": [[1.0, 2.0, 3.5, 4.0, 5.0, 6.0]]}
        report = moonscheck.compare(b0, lambda hid, jd: mine[hid][0])
        self.assertEqual(report["max_position_m"], 0.5)
        self.assertEqual(report["max_velocity_m_per_s"], 0.0)
        self.assertEqual(report["bodies"]["501"]["epochs"], 1)


PCK_SAMPLE_FULL = {
    **pck.parse_variables(PCK_SAMPLE),
    **{f"BODY{n}_POLE_RA": [1.0, 0.0, 0.0] for n in (199, 299, 301, 499, 699, 799, 899, 999, 502, 503, 504, 606, 701, 702, 703, 704,
                                                      705, 801, 901, 10, 2000001, 2000002, 2000004)},
    **{f"BODY{n}_POLE_DEC": [2.0, 0.0, 0.0] for n in (199, 299, 301, 499, 699, 799, 899, 999, 502, 503, 504, 606, 701, 702, 703, 704,
                                                       705, 801, 901, 10, 2000001, 2000002, 2000004)},
}

if __name__ == "__main__":
    unittest.main()
