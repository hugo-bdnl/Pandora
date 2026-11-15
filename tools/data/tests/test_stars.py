"""Tests R3a : fusion Gaia DR3 + Hipparcos 1997, photométrie, format binaire ADR-0025. Aucun réseau : lignes synthétiques."""

import hashlib
import json
import math
import struct
import tempfile
import unittest
from pathlib import Path

from .. import starformat, stars
from ..starformat import Star
from ..stars import GaiaRow, HipRow

FIXTURES = Path(__file__).resolve().parents[3] / "crates" / "data" / "tests" / "fixtures"
ARCSEC_DEG = 1.0 / 3600.0


def gaia(source_id: int, ra: float, dec: float, g: float = 8.0, *, plx: float | None = 5.0, e_plx: float | None = 0.02,
         pmra: float | None = 1.0, pmdec: float | None = 2.0, bp_rp: float | None = 0.8) -> GaiaRow:
    return GaiaRow(source_id, ra, dec, plx, e_plx, pmra, pmdec, g, bp_rp)


def hip(hip_id: int, ra: float, dec: float, v: float = 8.0, *, hp: float | None = None, plx: float | None = 5.0,
        e_plx: float | None = 0.5, pmra: float | None = 0.0, pmde: float | None = 0.0, b_v: float | None = 0.65) -> HipRow:
    return HipRow(hip_id, ra, dec, v, v if hp is None else hp, plx, e_plx, pmra, pmde, b_v)


def g_for(hp: float, b_v: float = 0.65) -> float:
    """G d'une étoile Hipparcos selon la relation de fusion : le contrepartie Gaia plausible."""
    return hp + stars.g_minus_hp(b_v)


class FusionTests(unittest.TestCase):
    def test_fusion_keeps_hipparcos_without_gaia_counterpart(self) -> None:
        result = stars.fuse([gaia(1, 10.0, 20.0)], [hip(100, 50.0, -30.0, 7.0)])
        self.assertEqual([h.hip for h in result.hip], [100])
        self.assertEqual([g.source_id for g in result.gaia], [1])
        self.assertEqual(result.counts["hipparcos_kept_without_counterpart"], 1)

    def test_fusion_keeps_hipparcos_when_hp_le_3(self) -> None:
        # Contrepartie Gaia valide (parallaxe, bonne magnitude, 1" d'écart) : l'étoile Hipparcos de Hp <= 3 gagne quand même.
        h = hip(200, 100.0, 10.0, 2.5)
        g = gaia(2, 100.0 + ARCSEC_DEG / math.cos(math.radians(10.0)), 10.0, g_for(2.5))
        result = stars.fuse([g], [h])
        self.assertEqual([x.hip for x in result.hip], [200])
        self.assertEqual(result.gaia, ())
        self.assertEqual(result.counts["hipparcos_kept_hp_le_3"], 1)
        self.assertEqual(result.counts["gaia_removed_counterpart"], 1)

    def test_fusion_keeps_hipparcos_when_counterpart_has_no_parallax(self) -> None:
        h = hip(300, 100.0, 10.0, 7.5)
        g = gaia(3, 100.0, 10.0 + ARCSEC_DEG, g_for(7.5), plx=None, e_plx=None)
        result = stars.fuse([g], [h])
        self.assertEqual([x.hip for x in result.hip], [300])
        self.assertEqual(result.gaia, ())
        self.assertEqual(result.counts["hipparcos_kept_counterpart_without_parallax"], 1)

    def test_fusion_keeps_gaia_and_drops_hipparcos_when_counterpart_is_good(self) -> None:
        h = hip(400, 100.0, 10.0, 7.5)
        g = gaia(4, 100.0, 10.0 + ARCSEC_DEG, g_for(7.5))
        result = stars.fuse([g], [h])
        self.assertEqual(result.hip, ())
        self.assertEqual([x.source_id for x in result.gaia], [4])
        self.assertEqual(result.counts["hipparcos_ignored_gaia_kept"], 1)

    def test_counterpart_needs_matching_magnitude(self) -> None:
        # Source à 1" mais 3 mag plus faible que prévu : pas une contrepartie, donc Hipparcos gardé (puis règle 6).
        h = hip(500, 100.0, 10.0, 7.5)
        g = gaia(5, 100.0, 10.0 + ARCSEC_DEG, g_for(7.5) + 3.0)
        result = stars.fuse([g], [h])
        self.assertEqual([x.hip for x in result.hip], [500])
        self.assertEqual(result.counts["hipparcos_kept_without_counterpart"], 1)

    def test_fusion_removes_all_gaia_within_3_arcsec_of_bright_hipparcos(self) -> None:
        h = hip(600, 100.0, 10.0, 4.0)  # Hp <= 6 : 4 bis
        near = [gaia(10 + k, 100.0, 10.0 + 2.5 * ARCSEC_DEG, 9.9 - k) for k in range(3)]  # toutes magnitudes, 2,5"
        far = gaia(20, 100.0, 10.0 + 3.5 * ARCSEC_DEG, 9.0)
        result = stars.fuse(near + [far], [h])
        self.assertEqual([x.hip for x in result.hip], [600])
        self.assertEqual([x.source_id for x in result.gaia], [20])
        self.assertEqual(result.counts["gaia_removed_rule_4bis"], 3)

    def test_no_duplicate_pair_within_3_arcsec(self) -> None:
        # Hipparcos faible (Hp > 6) avec un compagnon Gaia de magnitude différente : règle 6, réduit à l'étoile Hipparcos.
        h = hip(700, 200.0, -40.0, 8.5)
        companion = gaia(30, 200.0, -40.0 + 2.0 * ARCSEC_DEG, 9.9)  # 1,4 mag plus faible que prévu
        other = gaia(31, 201.0, -40.0, 9.0)
        result = stars.fuse([companion, other], [h])
        self.assertEqual(stars.close_pairs(result.gaia, result.hip), [])
        self.assertEqual([x.source_id for x in result.gaia], [31])
        self.assertEqual(result.counts["gaia_removed_rule_6"], 1)

    def test_counterpart_found_after_proper_motion_propagation(self) -> None:
        # Hipparcos J1991,25 : l'étoile a bougé de 24,75 ans x 1000 mas/an = 24,75" vers le nord à J2016,0.
        h = hip(800, 100.0, 10.0, 7.5, pmde=1000.0, pmra=0.0)
        g = gaia(40, 100.0, 10.0 + 24.75 * ARCSEC_DEG, g_for(7.5))
        result = stars.fuse([g], [h])
        self.assertEqual(result.hip, ())
        self.assertEqual([x.source_id for x in result.gaia], [40])

    def test_hipparcos_propagated_to_j2016(self) -> None:
        # Sirius (HIP 32349, valeurs de public.hipparcos) : 24,75 ans de mouvement propre en delta = -30,27".
        ra, dec = stars.propagate_hipparcos(hip(32349, 101.28854105, -16.71314306, -1.44, pmra=-546.01, pmde=-1223.08))
        self.assertAlmostEqual(math.degrees(dec), -16.71314306 - 1223.08 * 24.75 / 3.6e6, places=9)
        shift_ra = (math.degrees(ra) - 101.28854105) * math.cos(math.radians(-16.71314306)) * 3600.0
        self.assertAlmostEqual(shift_ra, -546.01 * 24.75 / 1000.0, places=4)
        self.assertEqual(stars.propagate_hipparcos(hip(1, 10.0, 5.0, pmra=None, pmde=None)), (math.radians(10.0), math.radians(5.0)))


class PhotometryTests(unittest.TestCase):
    def test_v_from_g_bp_rp_matches_solar_control(self) -> None:
        # § 4 bis : BP - RP = 0,82 donne G - V = -0,153 (arrondi du texte ; coefficients de la Table 5.9 : -0,1525).
        self.assertAlmostEqual(stars.g_minus_v(0.82), -0.153, delta=1e-3)
        photometry = stars.v_from_g_bp_rp(5.0, 0.82)
        self.assertAlmostEqual(photometry.v_mag, 5.0 + 0.1525, delta=1e-3)
        self.assertFalse(photometry.out_of_domain)

    def test_g_minus_hp_relation_solar_control(self) -> None:
        self.assertAlmostEqual(stars.g_minus_hp(0.65), -0.28, delta=5e-3)

    def test_colour_out_of_domain_clamped_and_flagged(self) -> None:
        for raw, edge in ((6.0, 5.0), (-0.7, -0.5)):
            star = stars.gaia_star(gaia(1, 10.0, 20.0, 8.0, bp_rp=raw))
            self.assertEqual(star.colour, starformat.f32(edge))
            self.assertTrue(star.flags & starformat.FLAG_COLOUR_OUT_OF_DOMAIN)
            self.assertAlmostEqual(star.v_mag, 8.0 - stars.g_minus_v(edge), places=5)
        ok = stars.gaia_star(gaia(1, 10.0, 20.0, 8.0, bp_rp=1.0))
        self.assertFalse(ok.flags & starformat.FLAG_COLOUR_OUT_OF_DOMAIN)

    def test_missing_colour_uses_g_and_flags(self) -> None:
        star = stars.gaia_star(gaia(1, 10.0, 20.0, 8.0, bp_rp=None))
        self.assertEqual(star.v_mag, starformat.f32(8.0))
        self.assertTrue(star.flags & starformat.FLAG_COLOUR_ABSENT)
        self.assertEqual(star.colour_type, starformat.COLOUR_NONE)
        self.assertTrue(math.isnan(star.colour))

    def test_distance_bin_median_when_parallax_poor(self) -> None:
        # Tranches de 1 mag en V, médiane sur l'union des deux catalogues (§ 5.1) ; `bp_rp=None` : V = G.
        good = [stars.gaia_star(gaia(i, float(i), 0.0, 8.2, plx=1000.0 / d, bp_rp=None))
                for i, d in ((1, 100.0), (2, 200.0), (3, 400.0))]
        good_hip = stars.hip_star(hip(100, 0.5, 0.1, 8.7, plx=1000.0 / 300.0, e_plx=0.5))  # V = 8,7 : même tranche
        other_bin = stars.gaia_star(gaia(4, 4.0, 0.0, 9.5, plx=1000.0 / 900.0, bp_rp=None))
        poor = stars.gaia_star(gaia(5, 5.0, 0.0, 8.9, plx=0.01, e_plx=0.02, bp_rp=None))  # rapport < 5
        absent = stars.gaia_star(gaia(6, 6.0, 0.0, 8.0, plx=None, e_plx=None, bp_rp=None))
        poor_hip = stars.hip_star(hip(101, 0.6, 0.2, 8.4, plx=0.1, e_plx=1.0))  # rapport < 5, bin 8 lui aussi
        out = stars.estimate_distances(good + [good_hip, other_bin, poor, absent, poor_hip])
        median = starformat.f32(250.0)  # médiane de 100, 200, 300, 400 pc : Hipparcos et Gaia confondus
        for estimated in (out[5], out[6]):
            self.assertEqual(estimated.distance_pc, median)
            self.assertTrue(estimated.flags & starformat.FLAG_DISTANCE_ESTIMATED)
        self.assertEqual(out[7].distance_pc, median)
        self.assertEqual(out[7].catalogue, starformat.CATALOGUE_HIPPARCOS)
        self.assertEqual(out[0].distance_pc, starformat.f32(100.0))
        self.assertFalse(out[0].flags & starformat.FLAG_DISTANCE_ESTIMATED)
        self.assertEqual(out[4].distance_pc, starformat.f32(1000.0 / (1000.0 / 900.0)))

    def test_distance_bin_uses_nearest_bin_when_empty(self) -> None:
        measured = stars.gaia_star(gaia(1, 1.0, 0.0, 9.5, plx=1.0, bp_rp=None))
        lone = stars.gaia_star(gaia(2, 2.0, 0.0, 3.2, plx=None, e_plx=None, bp_rp=None))
        out = stars.estimate_distances([measured, lone])
        self.assertEqual(out[1].distance_pc, starformat.f32(1000.0))
        self.assertEqual(stars.count_distance_fallbacks([measured, lone]), 1)


def synthetic_stars() -> list[Star]:
    f = starformat.f32
    return starformat.sort_stars([
        Star(0, 32349, 2, 0, starformat.COLOUR_B_V, 1.7, -0.3, f(-546.0), f(-1223.0), f(2.64), f(-1.44), math.nan, f(0.009)),
        Star(2**63 + 5, 0, 1, starformat.FLAG_PM_ABSENT, starformat.COLOUR_BP_RP, 0.1, 0.2, 0.0, 0.0, f(50.0), f(8.0), f(8.1), f(0.8)),
        Star(2**63 + 4, 0, 1, starformat.FLAG_COLOUR_ABSENT | starformat.FLAG_DISTANCE_ESTIMATED, starformat.COLOUR_NONE,
             6.0, 1.0, f(3.0), f(-4.0), f(300.0), f(8.0), f(8.0), math.nan),
    ])


class BinaryTests(unittest.TestCase):
    def test_header_and_record_layout_are_the_ones_of_adr_0025(self) -> None:
        data = starformat.encode(synthetic_stars())
        self.assertEqual(data[:8], b"PANDSTAR")
        self.assertEqual(data[8:16], bytes([1, 0, 0, 0, 4, 3, 2, 1]))
        self.assertEqual(struct.unpack_from("<II", data, 16), (3, starformat.RECIPE_VERSION))
        self.assertEqual(struct.unpack_from("<d", data, 24)[0], 504_921_600.0)
        self.assertEqual(data[32:64], hashlib.sha256(data[128:]).digest())
        self.assertEqual(struct.unpack_from("<fII", data, 64), (10.0, 2, 1))
        self.assertEqual(data[76:128], bytes(52))
        self.assertEqual(len(data), 128 + 3 * 56)
        # Premier enregistrement = Sirius (V la plus faible) : HIP 32349 à l'octet 8, catalogue 2 à l'octet 12.
        self.assertEqual(struct.unpack_from("<QIBBBB", data, 128), (0, 32349, 2, 0, starformat.COLOUR_B_V, 0))
        self.assertEqual(struct.unpack_from("<dd", data, 128 + 16), (1.7, -0.3))

    def test_binary_round_trip(self) -> None:
        original = synthetic_stars()
        data = starformat.encode(original)
        decoded = starformat.decode(data)
        self.assertEqual(len(decoded.stars), 3)
        for a, b in zip(original, decoded.stars):
            self.assertEqual(starformat.bits_of(a), starformat.bits_of(b))  # NaN compris : comparaison bit à bit
        self.assertEqual(starformat.encode(decoded.stars), data)
        self.assertEqual((decoded.gaia_count, decoded.hip_count, decoded.g_limit), (2, 1, 10.0))

    def test_decode_refuses_corruption(self) -> None:
        data = starformat.encode(synthetic_stars())
        for bad in (b"PANDXXXX" + data[8:], data[:12] + bytes([4, 3, 2, 0]) + data[16:], data[:-1],
                    data[:200] + bytes([data[200] ^ 1]) + data[201:]):
            with self.assertRaises(starformat.FormatError):
                starformat.decode(bad)

    def test_encode_refuses_unsorted_or_non_finite(self) -> None:
        s = synthetic_stars()
        with self.assertRaises(starformat.FormatError):
            starformat.encode(list(reversed(s)))
        with self.assertRaises(starformat.FormatError):
            starformat.encode([s[0]._replace(ra_rad=math.inf)])

    def test_sorted_by_v_then_catalogue_then_id(self) -> None:
        f = starformat.f32
        base = Star(0, 0, 1, 0, 0, 0.0, 0.0, 0.0, 0.0, f(1.0), f(5.0), f(5.0), math.nan)
        shuffled = [
            base._replace(gaia_id=9),
            base._replace(gaia_id=0, hip_id=7, catalogue=2),
            base._replace(gaia_id=3),
            base._replace(v_mag=f(4.0), gaia_id=99),
            base._replace(gaia_id=0, hip_id=2, catalogue=2),
        ]
        ordered = starformat.sort_stars(shuffled)
        self.assertEqual([(s.v_mag, s.catalogue, s.gaia_id or s.hip_id) for s in ordered],
                         [(4.0, 1, 99), (5.0, 1, 3), (5.0, 1, 9), (5.0, 2, 2), (5.0, 2, 7)])
        starformat.encode(ordered)

    def test_reference_fixture_is_what_the_generator_writes(self) -> None:
        self.assertEqual((FIXTURES / "stars-reference.bin").read_bytes(), starformat.reference_bytes())
        self.assertEqual((FIXTURES / "stars-reference.expected.json").read_text(encoding="utf-8"), starformat.reference_expected_text())
        decoded = starformat.decode(starformat.reference_bytes())
        self.assertEqual(10, len(decoded.stars))


GAIA_CSV = (
    "source_id,ra,dec,parallax,parallax_error,pmra,pmdec,phot_g_mean_mag,bp_rp\n"
    "4472832130942575872,269.4520769,4.6933649,546.97,0.04,-798.58,10328.12,8.19,2.84\n"
    "6000000000000000001,10.0,-5.0,,,,,9.7,\n"
)
HIP_CSV = (
    "hip,ra,de,rahms,dedms,vmag,hpmag,plx,e_plx,pmra,pmde,b_v\n"
    "32349,101.28854105,-16.71314306,06 45 08.92,-16 42 47.3,-1.44,-1.0876,379.21,1.58,-546.01,-1223.08,0.009\n"
    "99999,,,01 02 03.00,-04 05 06.0,9.1,9.2,,,,,\n"
)


class ParsingTests(unittest.TestCase):
    def test_parse_gaia_rows_with_empty_cells(self) -> None:
        rows = stars.parse_gaia_csv(GAIA_CSV)
        self.assertEqual(rows[0].source_id, 4472832130942575872)  # > 2^53 : entier exact
        self.assertEqual(rows[1].parallax, None)
        self.assertEqual(rows[1].bp_rp, None)
        self.assertEqual(rows[1].g, 9.7)

    def test_parse_hipparcos_falls_back_on_sexagesimal_position(self) -> None:
        rows = stars.parse_hipparcos_csv(HIP_CSV)
        self.assertEqual(rows[0].ra_deg, 101.28854105)
        self.assertAlmostEqual(rows[1].ra_deg, (1 + 2 / 60 + 3 / 3600) * 15.0, places=9)
        self.assertAlmostEqual(rows[1].dec_deg, -(4 + 5 / 60 + 6 / 3600), places=9)
        self.assertEqual(rows[1].pmra, None)


class FakeTap:
    """Faux archive TAP : répond aux quatre requêtes de l'extraction, compte les appels."""

    def __init__(self) -> None:
        self.calls: list[str] = []

    def __call__(self, tap_url: str, query: str) -> stars.FetchResult:
        self.calls.append(query)
        if query == stars.GAIA_COUNT_QUERY:
            return stars.FetchResult("n\n2\n", "job-1")
        if query == stars.GAIA_QUERY:
            return stars.FetchResult(GAIA_CSV, "job-2")
        if query == stars.HIPPARCOS_COUNT_QUERY:
            return stars.FetchResult("n\n2\n", "job-3")
        if query == stars.HIPPARCOS_QUERY:
            return stars.FetchResult(HIP_CSV, "job-4")
        raise AssertionError(query)


class ExtractionTests(unittest.TestCase):
    def run_once(self, root: Path, cache: Path, tap: FakeTap) -> tuple[bytes, str]:
        stars.extract(root, cache, tap, now_utc=lambda: "2026-11-16T10:00:00Z", strict=False)
        return (root / "data" / "stars" / "stars.bin").read_bytes(), (root / "data" / "stars" / "stars.json").read_text(encoding="utf-8")

    def test_same_cache_same_sha256(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, cache = Path(tmp) / "a", Path(tmp) / "cache"
            tap = FakeTap()
            first, manifest_a = self.run_once(root, cache, tap)
            self.assertEqual(len(tap.calls), 4)
            # Autre racine, autre horloge, même cache : mêmes octets, aucune requête.
            other = Path(tmp) / "b"
            stars.extract(other, cache, tap, now_utc=lambda: "2030-01-01T00:00:00Z", strict=False)
            self.assertEqual(len(tap.calls), 4)
            second = (other / "data" / "stars" / "stars.bin").read_bytes()
            self.assertEqual(hashlib.sha256(first).hexdigest(), hashlib.sha256(second).hexdigest())
            self.assertEqual(manifest_a, (other / "data" / "stars" / "stars.json").read_text(encoding="utf-8"))
            document = json.loads(manifest_a)
            self.assertEqual(document["stars_bin"]["file_sha256"], hashlib.sha256(first).hexdigest())
            self.assertEqual(document["stars_bin"]["stars"], 4)
            self.assertEqual(document["sources"]["gaia-dr3"]["query"], stars.GAIA_QUERY)
            self.assertEqual(document["sources"]["gaia-dr3"]["retrieved_utc"], "2026-11-16T10:00:00Z")

    def test_truncated_download_is_refused(self) -> None:
        class Short(FakeTap):
            def __call__(self, tap_url: str, query: str) -> stars.FetchResult:
                if query == stars.GAIA_COUNT_QUERY:
                    return stars.FetchResult("n\n3\n", "job")
                return super().__call__(tap_url, query)

        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(stars.ExtractionError):
                stars.extract(Path(tmp) / "r", Path(tmp) / "c", Short(), now_utc=lambda: "2026-11-16T10:00:00Z")

    def test_ca63_checks_flag_missing_bright_star_and_duplicates(self) -> None:
        problems = stars.check_ca63(synthetic_stars())
        self.assertTrue(any("HIP 30438" in p for p in problems))  # Canopus absente du jeu synthétique
        self.assertFalse(any("32349" in p for p in problems))
        f = starformat.f32
        a = Star(5, 0, 1, 0, 0, 1.0, 0.5, 0.0, 0.0, f(1.0), f(5.0), f(5.0), math.nan)
        b = Star(0, 9, 2, 0, 0, 1.0, 0.5 + math.radians(2.0 / 3600.0), 0.0, 0.0, f(1.0), f(5.0), math.nan, math.nan)
        self.assertTrue(any("doublon" in p for p in stars.check_ca63([a, b])))


if __name__ == "__main__":
    unittest.main()
