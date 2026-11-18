"""Tests de SSIM / PSNR et du banc B4 (ignorés si numpy est absent)."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

try:
    import numpy as np

    try:  # `unittest discover -s tools -t tools` (paquet `textures`) ou exécution directe
        from . import bc7_mode6, build_textures, measure_b4, ssim
    except ImportError:
        import bc7_mode6
        import build_textures
        import measure_b4
        import ssim
except ImportError:
    np = None


@unittest.skipIf(np is None, "numpy absent")
class SsimTests(unittest.TestCase):
    def test_window_is_normalised_and_symmetric(self):
        g = ssim.gaussian_window()
        self.assertEqual(len(g), 11)
        self.assertAlmostEqual(float(g.sum()), 1.0, places=12)
        self.assertTrue(np.allclose(g, g[::-1]))

    def test_identical_images_give_one(self):
        rng = np.random.default_rng(3)
        a = rng.integers(0, 256, (40, 50)).astype(np.float64)
        self.assertAlmostEqual(ssim.ssim(a, a), 1.0, places=12)

    def test_constant_images_match_the_closed_form(self):
        # Deux plans constants a et b : covariance et variances nulles, reste le terme de luminance.
        a, b = 100.0, 150.0
        got = ssim.ssim(np.full((20, 20), a), np.full((20, 20), b))
        want = (2 * a * b + ssim.C1) / (a * a + b * b + ssim.C1)
        self.assertAlmostEqual(got, want, places=12)

    def test_inverted_noise_is_strongly_negative_in_structure(self):
        rng = np.random.default_rng(4)
        a = rng.integers(0, 256, (32, 32)).astype(np.float64)
        self.assertLess(ssim.ssim(a, 255.0 - a), 0.0)

    def test_light_noise_lowers_ssim_but_stays_high(self):
        rng = np.random.default_rng(5)
        a = np.add.outer(np.linspace(0, 200, 64), np.linspace(0, 50, 64))
        b = a + rng.normal(0, 2.0, a.shape)
        s = ssim.ssim(a, b)
        self.assertLess(s, 1.0)
        self.assertGreater(s, 0.5)

    def test_map_shape_and_errors(self):
        self.assertEqual(ssim.ssim_map(np.zeros((30, 40)), np.zeros((30, 40))).shape, (20, 30))
        with self.assertRaises(ValueError):
            ssim.ssim_map(np.zeros((30, 40)), np.zeros((30, 41)))
        with self.assertRaises(ValueError):
            ssim.ssim_map(np.zeros((10, 40)), np.zeros((10, 40)))

    def test_psnr(self):
        a = np.zeros((8, 8))
        self.assertEqual(ssim.psnr(a, a), 99.0)
        self.assertAlmostEqual(ssim.psnr(a, a + 1.0), 20 * np.log10(255.0), places=9)

    def test_luma_709(self):
        self.assertAlmostEqual(float(ssim.luma709(np.array([255, 255, 255]))), 255.0, places=9)
        self.assertAlmostEqual(float(ssim.luma709(np.array([0, 255, 0]))), 0.7152 * 255, places=9)


@unittest.skipIf(np is None, "numpy absent")
class MeasureTests(unittest.TestCase):
    def test_tile_edges_cover_the_dimension(self):
        for n in (10, 511, 512, 1000, 1023, 1024, 10800):
            e = measure_b4.tile_edges(n, 512)
            self.assertEqual((e[0], e[-1]), (0, n))
            self.assertTrue(all(b - a >= min(n, 512) for a, b in zip(e, e[1:])))

    def test_ktx2_roundtrip_and_metrics(self):
        rng = np.random.default_rng(7)
        base = np.add.outer(np.linspace(0, 200, 64), np.linspace(0, 40, 64))
        img = np.zeros((64, 64, 4), np.uint8)
        img[..., :3] = np.clip(base[..., None] + rng.normal(0, 3, (64, 64, 1)), 0, 255)
        img[..., 3] = 255
        w, h, levels = bc7_mode6.encode_chain(img)
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "t.ktx2"
            build_textures.write_ktx2(path, w, h, [levels, levels])
            info = measure_b4.read_ktx2(path)
            self.assertEqual((info.width, info.height, info.layers), (64, 64, 2))
            for layer in range(2):
                dec = measure_b4.decode_layer(info, layer)
                self.assertEqual(dec.shape, (64, 64, 4))
                m = measure_b4.measure_pair(img, dec)
                self.assertGreater(m["ssim_luma"], 0.9)
                self.assertGreater(m["psnr_rgb"], 30.0)
                self.assertEqual(m["alpha_max_err"], 0)

    def test_measure_pair_identical(self):
        img = np.random.default_rng(1).integers(0, 256, (40, 40, 4), dtype=np.uint8)
        m = measure_b4.measure_pair(img, img)
        self.assertAlmostEqual(m["ssim_luma"], 1.0, places=12)
        self.assertEqual(m["psnr_rgb"], 99.0)


if __name__ == "__main__":
    unittest.main()
