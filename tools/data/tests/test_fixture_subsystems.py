"""Lot 1a (CA-101) : la fixture `horizons-500b-t0.csv` couvre toutes les requêtes de `moonspec.all_requests()` aux 3 T0. Sans réseau."""

import unittest
from pathlib import Path

from .. import make_fixture_subsystems, moonspec

ROOT = Path(__file__).resolve().parents[3]
FIXTURE = ROOT / "crates" / "data" / "tests" / "fixtures" / "horizons-500b-t0.csv"


class FixtureSubsystemsTests(unittest.TestCase):
    def test_the_epochs_are_the_three_t0_of_ca_101(self) -> None:
        # 1976-01-01, 2026-01-01 (T0 de la scène de référence), 2076-12-30 (JD TDB).
        self.assertEqual(make_fixture_subsystems.EPOCHS_JD, [2442778.5, 2461041.5, 2479667.5])

    def test_the_request_list_is_17_stored_bodies_17_folded_and_mars_has_none(self) -> None:
        requests = moonspec.all_requests()
        self.assertEqual(len(requests), 34)
        self.assertEqual(sum(1 for _, _, role in requests if role == "member"), 17)
        self.assertEqual(sum(1 for _, _, role in requests if role == "folded"), 17)
        self.assertNotIn(("499", "500@4", "member"), requests)  # Mars : état = barycentre 4
        self.assertTrue(all(centre != "500@0" for _, centre, _ in requests))

    def test_the_committed_fixture_has_every_request_at_every_epoch(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        sources = [line.split(",") for line in text.splitlines() if line.startswith("source,")]
        expected = {(c, centre) for c, centre, _ in moonspec.all_requests()} | {("499", "500@4"), ("499", "500@0")}
        self.assertEqual({(s[1], s[2]) for s in sources}, expected)
        rows = [line.split(",") for line in text.splitlines() if line and line[0] not in "#s"]
        self.assertEqual(len(rows), len(expected) * 3)
        for command, centre in expected:
            jds = [float(r[2]) for r in rows if (r[0], r[1]) == (command, centre)]
            self.assertEqual(jds, make_fixture_subsystems.EPOCHS_JD, f"{command}@{centre}")
        self.assertTrue(all(len(r) == 9 for r in rows))


if __name__ == "__main__":
    unittest.main()
