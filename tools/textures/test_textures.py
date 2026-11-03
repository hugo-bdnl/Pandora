"""Tests de l'encodeur BC7 et de l'écriture KTX2 (ignorés si numpy est absent)."""

import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

try:
    import numpy as np

    try:  # lancé par `unittest discover -s tools -t tools` (paquet `textures`) ou directement
        from . import bc7_mode6, build_textures
    except ImportError:
        import bc7_mode6
        import build_textures
except ImportError:  # numpy absent : tests ignorés
    np = None


@unittest.skipIf(np is None, "numpy absent")
class Bc7Tests(unittest.TestCase):
    def test_a_flat_opaque_block_stays_opaque_and_within_one_level(self):
        flat = np.full((4, 4, 4), 100, np.uint8)
        flat[..., 3] = 255
        out = bc7_mode6.decode(bc7_mode6.encode(flat), 4, 4)
        self.assertTrue((out[..., 3] == 255).all())
        self.assertLessEqual(int(np.abs(out[..., :3].astype(int) - 100).max()), 1)

    def test_the_last_texel_index_is_not_lost(self):
        grad = np.zeros((4, 4, 4), np.uint8)
        grad[..., 3] = 255
        grad[..., 0] = np.arange(16).reshape(4, 4) * 16
        out = bc7_mode6.decode(bc7_mode6.encode(grad), 4, 4)[..., 0].ravel()
        self.assertLessEqual(int(np.abs(out.astype(int) - grad[..., 0].ravel()).max()), 3)

    def test_noisy_gradient_psnr(self):
        rng = np.random.default_rng(1)
        y, x = np.mgrid[0:64, 0:64]
        img = np.stack([x * 4, y * 4, (x + y) * 2, np.full_like(x, 255)], -1).astype(np.float32)
        img[..., :3] += rng.normal(0, 4, img[..., :3].shape)
        img = np.clip(img, 0, 255).astype(np.uint8)
        self.assertGreater(bc7_mode6.psnr(img, bc7_mode6.decode(bc7_mode6.encode(img), 64, 64)), 36.0)

    def test_alpha_is_kept(self):
        img = np.zeros((8, 8, 4), np.uint8)
        img[:, :4, 3] = 255
        img[:, :4, :3] = 200
        out = bc7_mode6.decode(bc7_mode6.encode(img), 8, 8)
        self.assertGreater(int(out[:, :4, 3].min()), 250)
        self.assertLess(int(out[:, 4:, 3].max()), 5)

    def test_mip_chain_reaches_one_texel_with_the_right_sizes(self):
        img = np.full((6, 10, 4), 128, np.uint8)
        w, h, levels = bc7_mode6.encode_chain(img)
        self.assertEqual((w, h, len(levels)), (10, 6, 4))
        sizes = [len(l) for l in levels]
        self.assertEqual(sizes, [16 * 3 * 2, 16 * 2 * 1, 16, 16])

    def test_srgb_mips_average_in_linear_light(self):
        checker = np.zeros((2, 2, 4), np.uint8)
        checker[..., 3] = 255
        checker[0, 0, :3] = 255
        checker[1, 1, :3] = 255
        mip = bc7_mode6.downsample(checker)
        self.assertAlmostEqual(int(mip[0, 0, 0]), 188, delta=1)


@unittest.skipIf(np is None, "numpy absent")
class RingMipTests(unittest.TestCase):
    def test_ring_mips_weight_colour_by_alpha(self):
        # Un texel blanc opaque parmi trois transparents NOIRS : en alpha prémultiplié le mip reste blanc (alpha 64), sinon gris.
        cell = np.zeros((2, 2, 4), np.uint8)
        cell[0, 0] = (255, 255, 255, 255)
        weighted = bc7_mode6.downsample(cell, premultiplied=True)
        plain = bc7_mode6.downsample(cell)
        self.assertEqual(int(weighted[0, 0, 3]), 64)
        self.assertGreaterEqual(int(weighted[0, 0, 0]), 254)
        self.assertLess(int(plain[0, 0, 0]), 200)

    def test_a_fully_transparent_cell_does_not_divide_by_zero(self):
        cell = np.full((2, 2, 4), 7, np.uint8)
        cell[..., 3] = 0
        out = bc7_mode6.downsample(cell, premultiplied=True)
        self.assertEqual(int(out[0, 0, 3]), 0)
        self.assertEqual(int(out[0, 0, 0]), 7)


class IntegrityTests(unittest.TestCase):
    def test_a_missing_or_different_digest_is_refused(self):
        if np is None:
            self.skipTest("numpy absent")
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "f.bin"
            path.write_bytes(b"abc")
            good = build_textures.sha256_of(path)
            self.assertEqual(build_textures.verify_sha256(path, good, "test"), good)
            with self.assertRaises(build_textures.IntegrityError):
                build_textures.verify_sha256(path, "0" * 64, "test")
            with self.assertRaises(build_textures.IntegrityError):
                build_textures.verify_sha256(path, None, "test")

    def test_the_user_agent_carries_no_personal_data_by_default(self):
        if np is None:
            self.skipTest("numpy absent")
        import os

        saved = os.environ.pop("PANDORA_BUILD_CONTACT", None)
        try:
            self.assertEqual(build_textures.user_agent(), "PandoraTextureBuild/1.0")
            self.assertNotIn("@", build_textures.user_agent())
        finally:
            if saved is not None:
                os.environ["PANDORA_BUILD_CONTACT"] = saved

    def test_the_manifest_ring_extent_matches_the_renderer_constant(self):
        if np is None:
            self.skipTest("numpy absent")
        manifest = build_textures.load_manifest()
        rings = next(t for t in manifest["textures"] if t["role"] == "rings")
        build_textures.check_ring_extent(rings, "stopgap")
        wrong = dict(rings, ring_extent_m={"stopgap": {"inner_m": 1.0, "outer_m": 2.0}})
        with self.assertRaises(build_textures.IntegrityError):
            build_textures.check_ring_extent(wrong, "stopgap")
        build_textures.check_ring_extent(rings, "original")  # original 8K recalé (même étendue, voir le manifeste)
        with self.assertRaises(build_textures.IntegrityError):
            build_textures.check_ring_extent(dict(rings, ring_extent_m={"stopgap": None, "original": None}), "original")

    def test_record_registers_a_present_original_without_any_download(self):
        if np is None:
            self.skipTest("numpy absent")
        import argparse
        from unittest import mock

        with tempfile.TemporaryDirectory() as d:
            orig = Path(d)
            (orig / "x.bin").write_bytes(b"abc")
            manifest = {"textures": [{"key": "x", "source": {"file": "x.bin", "sha256": None, "url": "https://e.invalid/x"}}]}
            saved = []
            args = argparse.Namespace(keys=None, record=True)
            with mock.patch.object(build_textures, "ORIG", orig), mock.patch.object(
                build_textures, "OUT", orig
            ), mock.patch.object(build_textures, "save_manifest", saved.append), mock.patch.object(
                build_textures.urllib.request, "urlopen", side_effect=AssertionError("réseau interdit")
            ):
                build_textures.cmd_download(manifest, args)
            self.assertEqual(manifest["textures"][0]["source"]["sha256"], build_textures.sha256_of(orig / "x.bin"))
            self.assertEqual(len(saved), 1)

    def test_every_texture_declares_its_longitude_convention(self):
        """Règle : chaque texture déclare la convention de longitude de sa source et le décalage appliqué ; le décalage
        se déduit du bord gauche déclaré (rendu : u = 0 à -180 E, méridien 0 au centre, est vers la droite)."""
        for t in build_textures.load_manifest()["textures"]:
            conv = t.get("longitude")
            self.assertIsInstance(conv, dict, t["key"])
            self.assertIn(conv.get("kind"), ("fixed", "arbitrary", "radial"), t["key"])
            self.assertTrue(conv.get("source"), f"{t['key']} : source de la convention absente")
            self.assertIn("longitude_offset_deg", t["process"], t["key"])
            offset = t["process"]["longitude_offset_deg"]
            if conv["kind"] == "fixed":
                self.assertIsNotNone(conv.get("left_edge_deg_east"), t["key"])
                self.assertAlmostEqual((conv["left_edge_deg_east"] + 180.0) % 360.0, offset % 360.0, msg=t["key"])
            else:
                self.assertEqual(offset, 0.0, t["key"])

    def test_ceres_and_pluto_are_rolled_by_half_a_turn(self):
        by_key = {t["key"]: t for t in build_textures.load_manifest()["textures"]}
        for key in ("ceres", "pluto"):
            self.assertEqual(by_key[key]["process"]["longitude_offset_deg"], 180.0)  # étiquette PDS : CenterLongitude 180
        self.assertEqual(by_key["vesta"]["process"]["longitude_offset_deg"], 0.0)  # CenterLongitude 0

    def test_the_longitude_roll_moves_the_requested_column_to_the_left_edge(self):
        if np is None:
            self.skipTest("numpy absent")
        from PIL import Image

        row = np.arange(8, dtype=np.uint8)
        img = Image.fromarray(np.tile(row, (2, 1)))  # colonne c porte la valeur c
        rolled = np.asarray(build_textures.apply_longitude_offset(img, 180.0))
        self.assertEqual(rolled[0].tolist(), [4, 5, 6, 7, 0, 1, 2, 3])
        quarter = np.asarray(build_textures.apply_longitude_offset(img, 90.0))
        self.assertEqual(quarter[0].tolist(), [2, 3, 4, 5, 6, 7, 0, 1])
        self.assertIs(build_textures.apply_longitude_offset(img, 0.0), img)
        with self.assertRaises(build_textures.IntegrityError):
            build_textures.apply_longitude_offset(img, 10.0)  # 8 * 10 / 360 : pas un nombre entier de colonnes

    def test_every_present_original_has_a_recorded_digest(self):
        if np is None:
            self.skipTest("numpy absent")
        for t in build_textures.load_manifest()["textures"]:
            if (build_textures.ORIG / t["source"]["file"]).exists():
                self.assertTrue(t["source"].get("sha256"), t["key"])

    def test_every_present_stopgap_has_a_recorded_digest(self):
        if np is None:
            self.skipTest("numpy absent")
        for t in build_textures.load_manifest()["textures"]:
            stop = t.get("stopgap")
            if stop and (build_textures.OUT / stop["file"]).exists():
                self.assertTrue(stop.get("sha256"), t["key"])


@unittest.skipIf(np is None, "numpy absent")
class Ktx2Tests(unittest.TestCase):
    def test_header_levels_and_alignment(self):
        img = np.full((8, 8, 4), 90, np.uint8)
        w, h, levels = bc7_mode6.encode_chain(img)
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "t.ktx2"
            build_textures.write_ktx2(path, w, h, [levels, levels])
            data = path.read_bytes()
        self.assertEqual(data[:12], b"\xabKTX 20\xbb\r\n\x1a\n")
        fmt, type_size, pw, ph, pd, layers, faces, count, scheme = struct.unpack_from("<9I", data, 12)
        self.assertEqual((fmt, pw, ph, layers, faces, count, scheme), (146, 8, 8, 2, 1, 4, 0))
        for level in range(count):
            offset, length, uncompressed = struct.unpack_from("<3Q", data, 80 + 24 * level)
            self.assertEqual(offset % 16, 0)
            self.assertEqual(length, uncompressed)
            self.assertEqual(length, 2 * len(levels[level]))
            self.assertEqual(data[offset : offset + 16], levels[level][:16])


if __name__ == "__main__":
    unittest.main()
