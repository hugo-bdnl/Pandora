"""Tests du rapport de CA-102 / CA-103 : pire nœud, verdicts PASS / C7 / FAIL."""
from __future__ import annotations

import unittest

from event_bench import cells_report as cr

SAMPLE = """B4B,2026-01-01,10 ans,3652,lune,Oberon,TOL-63,40.0,15,-
B4B,2026-01-01,10 ans,3653,lune,Oberon,TOL-63,59.0,15,-
B4B,2026-01-01,10 ans,3652,lune,Io,TOL-63,12.0,30,2000
B4B,2026-01-01,10 ans,3652,lune,Callisto,TOL-63,3000.0,300,950
B4B,2026-01-01,1 an,365,global,Earth,TOL-01,0.5,1,-
B4B,2026-01-01,1 an,365,global,Moon,TOL-04,61.0,60,-
B4B,1976-01-01,100 ans,36525,planete,Saturn,TOL-62,3.0,-,-
B4B-HORS-PLAGE,2076-01-01,10 ans,3652
bruit
"""


class CellsReportTests(unittest.TestCase):
    def test_worst_node_is_kept_and_verdicts_follow_the_c7_rule(self) -> None:
        cells, out = cr.parse(SAMPLE)
        by = {(c.kind, c.name, c.horizon): c for c in cells}
        oberon = by[("lune", "Oberon", "10 ans")]
        self.assertEqual(oberon.err_km, 59.0)  # le pire des deux nœuds
        self.assertEqual(oberon.verdict, "C7")  # alerte dépassée, pas d'exigence D103 : écart présenté
        self.assertEqual(by[("lune", "Io", "10 ans")].verdict, "PASS")
        self.assertEqual(by[("lune", "Callisto", "10 ans")].verdict, "FAIL")  # au-delà de l'exigence D103 (950 km)
        self.assertEqual(by[("global", "Earth", "1 an")].verdict, "PASS")
        self.assertEqual(by[("global", "Moon", "1 an")].verdict, "FAIL")  # seuil ferme dépassé
        self.assertEqual(by[("planete", "Saturn", "100 ans")].verdict, "info")
        self.assertEqual(out, ["2076-01-01,10 ans,3652"])

    def test_margin_is_limit_over_error(self) -> None:
        cells, _ = cr.parse(SAMPLE)
        earth = next(c for c in cells if c.name == "Earth")
        self.assertAlmostEqual(earth.margin or 0.0, 2.0)

    def test_malformed_line_is_an_error(self) -> None:
        with self.assertRaises(ValueError):
            cr.parse("B4B,a,b")

    def test_markdown_lists_every_horizon_present(self) -> None:
        cells, out = cr.parse(SAMPLE)
        md = cr.markdown(cells, out)
        self.assertIn("| Oberon | 10 ans | 2026-01-01 | 59 | 15 |", md)
        self.assertIn("Cellules hors plage", md)


if __name__ == "__main__":
    unittest.main()
