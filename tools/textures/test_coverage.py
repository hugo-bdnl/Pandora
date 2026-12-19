"""Tests de la chaîne de couverture (D105, CA-136, lot 2d) : masque natif, réduction pondérée, teinte neutre, alpha, bornes
supplémentaires ; puis contrôle des cartes réelles (originaux et KTX2) quand elles sont présentes (ignoré sinon, sauf si
PANDORA_REQUIRE_TEXTURES est défini : alors échec, comme les autres tests de textures du dépôt)."""

import json
import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

try:
    import numpy as np

    try:  # lancé par `unittest discover -s tools -t tools` (paquet `textures`) ou directement
        from . import bc7_mode6, build_textures, coverage, measure_b4
    except ImportError:
        import bc7_mode6
        import build_textures
        import coverage
        import measure_b4
except ImportError:  # numpy absent : tests ignorés
    np = None

REQUIRE = bool(os.environ.get("PANDORA_REQUIRE_TEXTURES"))


@unittest.skipIf(np is None, "numpy absent")
class MaskTests(unittest.TestCase):
    def test_native_mask_is_any_band_not_nodata(self):
        rgb = np.zeros((2, 3, 3), np.uint8)
        rgb[0, 0] = (0, 0, 1)
        rgb[1, 2] = (5, 5, 5)
        self.assertEqual(coverage.native_mask(rgb).tolist(), [[True, False, False], [False, False, True]])
        grey = np.array([[0, 7]], np.uint8)
        self.assertEqual(coverage.native_mask(grey).tolist(), [[False, True]])

    def test_a_masked_reduction_leaves_no_dark_halo(self):
        arr = np.zeros((8, 16, 1), np.uint8)
        arr[:, :6] = 200  # 6 colonnes cartographiées sur 16
        valid = coverage.native_mask(arr)
        values, cover = coverage.reduce_masked(arr, valid, (4, 2))  # 4 colonnes sources par texel
        self.assertEqual(cover[0].round(3).tolist(), [1.0, 0.5, 0.0, 0.0])
        self.assertAlmostEqual(float(values[0, 0, 0]), 200.0, places=3)
        self.assertAlmostEqual(float(values[0, 1, 0]), 200.0, places=3)  # texel à demi couvert : valeur NON assombrie

    def test_a_non_integer_scale_keeps_the_mean_of_the_valid_data(self):
        rng = np.random.default_rng(3)
        arr = rng.integers(60, 200, (30, 50, 1), dtype=np.uint8)
        arr[:, 35:] = 0
        valid = coverage.native_mask(arr)
        values, cover = coverage.reduce_masked(arr, valid, (20, 12))
        full = cover > 0.999
        self.assertTrue(full.any())
        self.assertAlmostEqual(float(values[full].mean()), float(arr[valid].mean()), delta=4.0)

    def test_enlarging_is_refused(self):
        arr = np.ones((4, 4, 1), np.uint8)
        with self.assertRaises(coverage.CoverageError):
            coverage.reduce_masked(arr, np.ones((4, 4), bool), (8, 4))

    def test_banded_reduction_follows_the_grid_like_a_single_pass(self):
        """Les bandes de rangées ne décalent pas l'image : même résultat qu'une réduction d'un seul tenant (bornes fractionnaires)."""
        from PIL import Image

        h, w, th = 1000, 64, 300  # 3,33 rangées sources par rangée cible, plusieurs bandes de BAND_ROWS
        ramp = np.repeat(np.arange(h, dtype=np.float32)[:, None], w, axis=1)
        single = np.asarray(Image.fromarray(ramp, "F").resize((w, th), Image.BOX), dtype=np.float32)[:, 0]
        banded = np.empty(th, np.float32)
        for t0 in range(0, th, coverage.BAND_ROWS):
            t1 = min(th, t0 + coverage.BAND_ROWS)
            y0, y1 = t0 * h / th, t1 * h / th
            s0 = int(y0)
            banded[t0:t1] = coverage._reduce_float_rows(ramp[s0 : min(h, int(np.ceil(y1)))], (w, t1 - t0), (0.0, y0 - s0, float(w), y1 - s0))[:, 0]
        self.assertEqual(float(np.abs(banded - single).max()), 0.0)
        values, _ = coverage.reduce_masked(np.clip(ramp, 0, 255).astype(np.uint8)[..., None], np.ones((h, w), bool), (w, th))
        centre = (np.arange(th) + 0.5) * h / th  # rangée source au centre de la rangée cible (valeurs écrêtées à 255)
        expected = np.clip(centre, 0, 255)
        keep = centre < 250
        self.assertLess(float(np.abs(values[keep, 0, 0] - expected[keep]).max()), 1.5)

    def test_only_zeros_linked_to_the_largest_gap_stay_unmapped(self):
        """zero_rule `largest_gap` (revue m1) : connexité 8, bords raccordés ; les autres 0 restent de la donnée."""
        arr = np.full((8, 10, 1), 9, np.uint8)
        arr[0:3, :] = 0  # grande lacune au nord
        arr[3, 9] = 0  # diagonale du coin (2, 0) à travers le bord : reliée par raccord gauche-droite
        arr[6, 4] = 0  # zéro isolé : donnée sombre
        arr[5, 1:3] = 0  # idem
        valid = coverage.native_mask(arr)
        gap, reclassified = coverage.largest_gap_only(~valid)
        self.assertEqual(reclassified, 3)
        self.assertTrue(gap[0:3].all() and gap[3, 9])
        self.assertFalse(gap[6, 4] or gap[5, 1] or gap[5, 2])
        rgba, report = coverage.build_rgba(arr, None, {"nodata": 0, "zero_rule": "largest_gap"})
        self.assertEqual(report["zero_pixels_reclassified_as_data"], 3)
        self.assertEqual(int((rgba[..., 3] == 0).sum()), 31)
        self.assertEqual(tuple(rgba[6, 4, :3]), (0, 0, 0))  # donnée à 0 : ni neutre ni interpolée
        self.assertEqual(rgba[6, 4, 3], 255)
        with self.assertRaises(coverage.CoverageError):
            coverage.build_rgba(arr, None, {"nodata": 0, "zero_rule": "autre"})

    def test_gap_connectivity_is_eight_and_wraps_the_edges(self):
        empty = np.zeros((4, 6), bool)
        empty[0, 5] = empty[1, 0] = True  # diagonale à travers le bord
        empty[3, 2] = True
        labels, sizes = coverage.gap_components(empty)
        self.assertEqual(sorted(sizes[sizes > 0].tolist()), [1, 2])
        self.assertEqual(labels[0, 5], labels[1, 0])


@unittest.skipIf(np is None, "numpy absent")
class NeutralTests(unittest.TestCase):
    @staticmethod
    def decode(c):
        c = c / 255.0
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    @staticmethod
    def encode(v):
        return 255.0 * (v * 12.92 if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055)

    def test_the_neutral_level_keeps_the_mean_linear_flux(self):
        # Moitié noire, moitié blanche : la moyenne des codes serait 127,5 ; la moyenne en lumière linéaire (0,5) est le code 188.
        rgb = np.zeros((4, 4, 3), np.uint8)
        rgb[:, :2] = 255
        self.assertEqual(coverage.neutral_level(rgb, np.ones((4, 4), bool)), 188)
        # Conservation du flux : la luminance d'un gris N égale la moyenne linéaire de la carte.
        n = coverage.neutral_level(rgb, np.ones((4, 4), bool))
        self.assertAlmostEqual(self.decode(n), 0.5, delta=0.01)

    def test_the_neutral_level_is_area_weighted_not_per_texel(self):
        h = 8
        rgb = np.zeros((h, 4, 3), np.uint8)
        rgb[0] = rgb[-1] = 240  # pôles clairs, poids faibles
        rgb[3] = rgb[4] = 40  # équateur sombre, poids forts
        rgb[1:3] = rgb[5:7] = 100
        mapped = np.ones((h, 4), bool)
        w = coverage.area_weights(h)
        lin = np.array([self.decode(v) for v in rgb[:, 0, 0]])
        expected = round(self.encode(float((w * lin).sum() / w.sum())))
        self.assertEqual(coverage.neutral_level(rgb, mapped), expected)
        texel = round(self.encode(float(lin.mean())))
        self.assertNotEqual(expected, texel)

    def test_a_tinted_map_uses_the_rec709_luminance_in_linear_light(self):
        rgb = np.zeros((4, 4, 3), np.uint8)
        rgb[..., 0], rgb[..., 1], rgb[..., 2] = 200, 100, 50
        y = 0.2126 * self.decode(200) + 0.7152 * self.decode(100) + 0.0722 * self.decode(50)
        self.assertEqual(coverage.neutral_level(rgb, np.ones((4, 4), bool)), round(self.encode(y)))

    def test_only_mapped_texels_count(self):
        rgb = np.full((4, 4, 3), 10, np.uint8)
        rgb[:, :2] = 180
        mapped = np.zeros((4, 4), bool)
        mapped[:, :2] = True
        self.assertEqual(coverage.neutral_level(rgb, mapped), 180)
        with self.assertRaises(coverage.CoverageError):
            coverage.neutral_level(rgb, np.zeros((4, 4), bool))


@unittest.skipIf(np is None, "numpy absent")
class BuildRgbaTests(unittest.TestCase):
    def synthetic(self):
        rng = np.random.default_rng(7)
        arr = rng.integers(40, 220, (64, 128), dtype=np.uint8)
        arr[40:] = 0  # sud non cartographié (tout)
        arr[30:40, :50] = 0  # bord irrégulier
        return arr

    def test_the_final_texture_follows_d105(self):
        arr = self.synthetic()
        rgba, report = coverage.build_rgba(arr, (64, 32), {"nodata": 0}, (1.0, 0.9, 0.78))
        mapped = rgba[..., 3] == 255
        self.assertTrue(mapped.any() and (~mapped).any())
        outside = rgba[~mapped][:, :3]
        self.assertTrue((outside == outside[0, 0]).all(), "R = G = B = même niveau hors masque")
        count, level = coverage.verify_neutral(rgba)
        self.assertEqual(count, int((~mapped).sum()))
        self.assertEqual(level, report["level"])
        # La teinte est sur les texels cartographiés seulement : ils ne sont PAS achromatiques.
        inside = rgba[mapped][:, :3].astype(int)
        self.assertTrue((inside[:, 0] > inside[:, 2]).mean() > 0.9)

    def test_the_rgb_map_is_not_tinted_and_keeps_its_colours(self):
        arr = np.zeros((16, 32, 3), np.uint8)
        arr[:8] = (200, 120, 60)
        rgba, _ = coverage.build_rgba(arr, None, {"nodata": 0})
        self.assertEqual(tuple(rgba[0, 0]), (200, 120, 60, 255))
        self.assertEqual(rgba[15, 0, 3], 0)

    def test_a_fully_mapped_map_is_opaque_and_untouched(self):
        arr = np.full((8, 16), 90, np.uint8)
        rgba, report = coverage.build_rgba(arr, None, {"nodata": 0})
        self.assertTrue((rgba[..., 3] == 255).all())
        self.assertTrue((rgba[..., :3] == 90).all())
        self.assertIsNone(report["level"])

    def test_verify_neutral_rejects_a_tinted_or_wrong_fill(self):
        arr = self.synthetic()
        rgba, _ = coverage.build_rgba(arr, (64, 32), {"nodata": 0}, (1.0, 0.9, 0.78))
        bad = rgba.copy()
        bad[bad[..., 3] == 0, 2] -= 20  # la zone vide teintée (défaut de l'ancienne chaîne de Pluton)
        with self.assertRaises(coverage.CoverageError):
            coverage.verify_neutral(bad)
        off = rgba.copy()
        mask = off[..., 3] == 0
        off[mask, :3] = off[mask, :3] + 3
        with self.assertRaises(coverage.CoverageError):
            coverage.verify_neutral(off)
        soft = rgba.copy()
        soft[0, 0, 3] = 128
        with self.assertRaises(coverage.CoverageError):
            coverage.verify_neutral(soft)

    def test_roll_moves_the_mask_with_the_colours(self):
        from PIL import Image

        arr = self.synthetic()
        rgba, _ = coverage.build_rgba(arr, (64, 32), {"nodata": 0}, (1.0, 1.0, 1.0))
        rolled = np.asarray(build_textures.apply_longitude_offset(Image.fromarray(rgba, "RGBA"), 180.0))
        self.assertTrue((rolled[:, :32] == rgba[:, 32:]).all())
        coverage.verify_neutral(rolled)  # la moyenne pondérée par la latitude ne dépend pas du roulement


@unittest.skipIf(np is None, "numpy absent")
class ExtraMaskTests(unittest.TestCase):
    def test_latitude_and_longitude_bounds(self):
        arr = np.full((18, 36, 1), 100, np.uint8)  # 10 degrés par texel
        out = coverage.extra_mask_pixels(arr, -180.0, [{"lat": [40.0, 90.0], "lon_east": [0.0, 90.0]}])
        rows, cols = np.where(out)
        self.assertEqual((rows.min(), rows.max()), (0, 4))
        self.assertEqual((cols.min(), cols.max()), (18, 26))  # 0 a 90 E avec bord gauche a -180 : colonnes 18 a 27 exclu

    def test_longitude_interval_wrapping_the_image_edge(self):
        arr = np.full((18, 36, 1), 100, np.uint8)
        out = coverage.extra_mask_pixels(arr, -180.0, [{"lat": [-90.0, 90.0], "lon_east": [170.0, 190.0]}])
        cols = np.where(out.any(axis=0))[0].tolist()
        self.assertEqual(cols, [0, 35])

    def test_pixel_criterion_inside_a_box(self):
        arr = np.full((18, 36, 1), 100, np.uint8)
        arr[2, 3, 0] = 0
        out = coverage.extra_mask_pixels(arr, -180.0, [{"lat": [-90.0, 90.0], "max_level": 5}])
        self.assertEqual(int(out.sum()), 1)

    def test_extra_mask_feeds_the_chain(self):
        arr = np.full((18, 36), 100, np.uint8)
        boxes = {"boxes": [{"lat": [60.0, 90.0]}]}
        rgba, report = coverage.build_rgba(arr, None, {"nodata": 0, "extra_mask": boxes}, None, -180.0)
        self.assertTrue((rgba[:3, :, 3] == 0).all() and (rgba[3:, :, 3] == 255).all())
        self.assertEqual(report["level"], 100)


def _heavy_keys():
    manifest = build_textures.load_manifest()
    return [t for t in manifest["textures"] if t["process"].get("coverage")]


@unittest.skipIf(np is None, "numpy absent")
class RealMapTests(unittest.TestCase):
    """CA-136 sur les cartes réelles : texture finale RGBA8 avant encodage (exact, ± 1 niveau, 100 % des texels hors masque) puis
    niveau 0 du KTX2 décodé (exact pour les blocs 4 x 4 entièrement hors masque, ± 2 niveaux sur ceux qui chevauchent le bord)."""

    def test_every_partial_map_declares_a_coverage_rule_and_its_original_hash_is_valid(self):
        """Les 13 cartes partielles déclarent `coverage` ; l'empreinte de l'original est bien formée, et égale à celle du fichier
        quand il est présent."""
        keys = [t["key"] for t in _heavy_keys()]
        for expected in ("pluto", "io", "europa", "ganymede", "callisto", "titan", "triton", "charon", "miranda", "ariel",
                         "umbriel", "titania", "oberon"):
            self.assertIn(expected, keys)
        for t in _heavy_keys():
            with self.subTest(key=t["key"]):
                self.assertRegex(t["source"]["sha256"], r"^[0-9a-f]{64}$")
                path = build_textures.ORIG / t["source"]["file"]
                if path.exists():
                    self.assertEqual(build_textures.sha256_of(path), t["source"]["sha256"], "original modifié ou corrompu")
        for key in ("miranda", "ariel", "umbriel", "titania", "oberon"):
            rule = {t["key"]: t for t in _heavy_keys()}[key]["process"]["coverage"].get("zero_rule")
            self.assertEqual(rule, "largest_gap", key)

    def test_the_manifest_and_the_renderer_table_list_the_same_moons(self):
        """`crates/render/src/planet/body_textures.rs` (CA-137) et le manifeste ne doivent pas diverger."""
        import re

        source = (build_textures.ROOT / "crates" / "render" / "src" / "planet" / "body_textures.rs").read_text(encoding="utf-8")
        table = re.findall(r'^\s*(standard|exception)\("([a-z]+)"(?:, (true|false))?', source, re.M)
        rust_keys = {key for _, key, _ in table}
        manifest = {t["key"]: t for t in build_textures.load_manifest()["textures"]}
        self.assertEqual(len(rust_keys), 13)
        for kind, key, partial in table:
            self.assertIn(key, manifest)
            rust_partial = kind == "exception" or partial == "true"  # `exception(...)` est toujours partielle
            self.assertEqual(rust_partial, bool(manifest[key]["process"].get("coverage")), f"{key} : partial (Rust) et coverage")
            width = manifest[key]["process"]["size"][0]
            self.assertEqual(kind == "exception", width < 4096, f"{key} : exception CA-61 et largeur {width}")
            self.assertEqual(
                kind == "exception", manifest[key]["process"].get("encoding") == "rgba8", f"{key} : RGBA8 non compressé"
            )

    def test_final_rgba_of_every_partial_map(self):
        ran = 0
        for t in _heavy_keys():
            if not (build_textures.ORIG / t["source"]["file"]).exists():
                if REQUIRE:
                    self.fail(f"{t['key']} : original absent et PANDORA_REQUIRE_TEXTURES défini")
                continue
            with self.subTest(key=t["key"]):
                img, stopgap = build_textures.load_pixels(t)
                self.assertFalse(stopgap)
                rgba = np.asarray(img)
                self.assertEqual(rgba.shape[2], 4)
                coverage.verify_neutral(rgba)  # exact, ± 1 niveau
                ran += 1
        if ran == 0 and not REQUIRE:
            self.skipTest("aucun original présent")

    def test_decoded_ktx2_level_zero_is_neutral_outside_the_mask(self):
        # `.cache/textures/BUILD.json` n'est pas versionné (D4 de la recette 4a) : sans lui, ignoré avec la raison, ou échec
        # si PANDORA_REQUIRE_TEXTURES est défini (même convention que les KTX2 absents).
        if not build_textures.BUILD_INFO.exists():
            if REQUIRE:
                self.fail(f"{build_textures.BUILD_INFO} absent et PANDORA_REQUIRE_TEXTURES défini")
            self.skipTest(f"{build_textures.BUILD_INFO} absent (non versionné : lancer tools/textures/build_textures.py)")
        ran = 0
        for t in _heavy_keys():
            path = build_textures.OUT / f"{t['key']}.ktx2"
            if not path.exists():
                if REQUIRE:
                    self.fail(f"{path.name} absent et PANDORA_REQUIRE_TEXTURES défini")
                continue
            with self.subTest(key=t["key"]):
                built = json.loads(build_textures.BUILD_INFO.read_text(encoding="utf-8"))["textures"].get(t["key"])
                self.assertIsNotNone(built, "absente de BUILD.json : texture périmée ou non générée par ce dépôt")
                self.assertEqual(
                    build_textures.sha256_of(path), built["ktx2_sha256"], "KTX2 différent de celui de BUILD.json : texture périmée"
                )
                info = measure_b4.read_ktx2(path)
                dec = measure_b4.decode_layer(info, 0)
                lossless = t["process"].get("encoding") == "rgba8"
                self.assertEqual(info.lossless, lossless, "format du KTX2 conforme à process.encoding")
                stats = check_decoded_neutral(self, dec, lossless)
                print(f"  {t['key']} (KTX2 décodé) : {stats}")
                ran += 1
        if ran == 0 and not REQUIRE:
            self.skipTest("aucun KTX2 présent")


def check_decoded_neutral(test, dec, lossless=False):
    """CA-136 sur un niveau 0 décodé. Les blocs 4 x 4 entièrement hors masque sont restitués à ± 1 niveau de N, et tout texel
    neutre à plus de ± 1 est dans un bloc 4 x 4 qui touche le masque (frange d'au plus un bloc : artefact de BC7 mode 6, pas un
    comblement). Non compressé (`lossless`) : aucun écart. Retourne les mesures (`coverage.decoded_stats`)."""
    stats = coverage.decoded_stats(dec)
    test.assertIsNotNone(stats["level"], "aucun texel hors masque (alpha < 128) : la texture n'a pas de masque de couverture")
    test.assertLessEqual(stats["outside_max_dev"], 1, f"blocs hors masque : R = G = B = N (± 1) : {stats}")
    test.assertTrue(stats["outside_fringe_ok"], f"écart > 1 hors d'un bloc qui touche le masque : {stats}")
    if lossless:
        test.assertEqual(stats["fringe_texels"], 0, f"carte non compressée : aucune frange : {stats}")
    return stats


@unittest.skipIf(np is None, "numpy absent")
class DecodedNeutralSelfTest(unittest.TestCase):
    def test_a_synthetic_texture_survives_bc7_with_the_stated_margins(self):
        arr = np.zeros((64, 128), np.uint8)
        rng = np.random.default_rng(11)
        arr[:40] = rng.integers(50, 200, (40, 128), dtype=np.uint8)
        rgba, _ = coverage.build_rgba(arr, None, {"nodata": 0}, (1.0, 0.95, 0.9))
        w, h, levels = bc7_mode6.encode_chain(rgba)
        dec = bc7_mode6.decode(levels[0], w, h)
        check_decoded_neutral(self, dec)


@unittest.skipIf(np is None, "numpy absent")
class Rgba8Ktx2Tests(unittest.TestCase):
    def test_uncompressed_ktx2_has_the_rgba8_srgb_format_exact_texels_and_a_full_chain(self):
        import struct
        import tempfile

        rng = np.random.default_rng(5)
        rgba = rng.integers(0, 256, (12, 20, 4), dtype=np.uint8)
        w, h, levels = build_textures.rgba8_chain(rgba, bc7_mode6)
        self.assertEqual((w, h, len(levels)), (20, 12, 5))  # 20x12, 10x6, 5x3, 2x1, 1x1
        self.assertEqual([len(level) for level in levels], [20 * 12 * 4, 10 * 6 * 4, 5 * 3 * 4, 2 * 1 * 4, 4])
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "t.ktx2"
            build_textures.write_ktx2(path, w, h, [levels], rgba8=True)
            data = path.read_bytes()
            fmt = struct.unpack_from("<I", data, 12)[0]
            self.assertEqual(fmt, 43)  # VK_FORMAT_R8G8B8A8_SRGB
            info = measure_b4.read_ktx2(path)
            self.assertTrue(info.lossless)
            self.assertTrue((measure_b4.decode_layer(info, 0) == rgba).all())
            dfd_offset, dfd_len = struct.unpack_from("<2I", data, 48)
            self.assertEqual(dfd_len, struct.unpack_from("<I", data, dfd_offset)[0])
            self.assertEqual(dfd_len, 92)


if __name__ == "__main__":
    unittest.main()
