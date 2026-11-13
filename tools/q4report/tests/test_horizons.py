import unittest

from q4report import horizons

RAW = """\
bruit
Q4H 2026-01-01 | 1 an | jour 365 | earth | TOL-01 | écart_km 0.500000 | seuil_km 1
Q4H 2026-01-01 | 1 an | jour 366 | earth | TOL-01 | écart_km 0.700000 | seuil_km 1
Q4H 2026-01-01 | 1 an | jour 365 | moon | TOL-04 | écart_km 61.0 | seuil_km 60
Q4H 2026-01-01 | 50 ans (info) | jour 18262 | moon | TOL-04 | écart_km 800.0 | seuil_km -
Q4H 2026-01-01 | 100 ans | jour 36525 | HORS-PLAGE (au-delà du 2076-12-31)
Q4H 2076-01-01 | 1 an | jour 366 | HORS-PLAGE (au-delà du 2076-12-31)
Q4H 2076-01-01 | 1 an | jour 365 | earth | TOL-01 | écart_km 0.1 | seuil_km 1
"""


class HorizonsTable(unittest.TestCase):
    def test_worst_node_is_kept_per_body(self):
        cells, _ = horizons.parse(RAW)
        earth = [c for c in cells if c.body == "earth" and c.t0 == "2026-01-01"]
        self.assertEqual(len(earth), 1)
        self.assertEqual(earth[0].err_km, 0.7)

    def test_verdict_uses_the_threshold_strictly(self):
        cells, _ = horizons.parse(RAW)
        moon = next(c for c in cells if c.body == "moon" and c.horizon == "1 an")
        self.assertEqual(horizons.verdict(moon), "NON TENU")
        info = next(c for c in cells if c.horizon.startswith("50"))
        self.assertEqual(horizons.verdict(info), "info")

    def test_summary_picks_largest_ratio_not_largest_error(self):
        cells, _ = horizons.parse(RAW)
        rows = horizons.summary_by_horizon(cells)
        row = next(r for r in rows if r["t0"] == "2026-01-01" and r["horizon"] == "1 an")
        self.assertEqual(row["body"], "moon")  # 61/60 > 0.7/1
        self.assertEqual(row["verdict"], "NON TENU")

    def test_partially_out_of_range_cell_stays_measured(self):
        _, oor = horizons.parse(RAW)
        self.assertIn(("2026-01-01", "100 ans"), oor)
        self.assertNotIn(("2076-01-01", "1 an"), oor)

    def test_markdown_flags_unmeasured(self):
        cells, oor = horizons.parse(RAW)
        self.assertIn("NON MESURÉ", horizons.markdown(cells, oor))


if __name__ == "__main__":
    unittest.main()
