import unittest

from q3 import gestures
from pathlib import Path

from q4c import shots

_WINDOWS = Path(__file__).resolve().parents[3] / "measurements" / "q4-e1.2" / "windows.csv"


class ShotScriptTests(unittest.TestCase):
    def test_the_script_searches_the_planet_captures_then_holds(self):
        s = shots.shot_script(shots.OFFICIAL, "Saturne", "C:/x/capture.png").split(";")
        self.assertEqual(s[0], "click:960:540")
        self.assertIn("type:Saturne", s)
        self.assertLess(s.index("keys:{ENTER}"), s.index("shot:C:/x/capture.png"))
        self.assertEqual(s[-1], "wait:25000")
        self.assertNotIn("keys:^a", s)         # pas de saut de date par défaut

    def test_a_start_date_adds_the_jump_before_the_search(self):
        s = shots.shot_script(shots.OFFICIAL, "Jupiter", "c.png", "2026-03-01 00:00:00").split(";")
        self.assertIn("type:2026-03-01 00:00:00", s)
        self.assertLess(s.index("type:2026-03-01 00:00:00"), s.index("type:Jupiter"))
        self.assertLess(shots.expected_duration_s(shots.OFFICIAL), shots.expected_duration_s(shots.OFFICIAL, "2026-03-01 00:00:00"))

    def test_the_measured_window_after_warmup_is_long_enough_in_both_modes(self):
        for t in (shots.OFFICIAL, shots.REHEARSAL):
            self.assertGreaterEqual(shots.expected_duration_s(t) - t.warmup_s, t.min_window_s, t)

    def test_both_planets_of_ca152_are_covered_with_distinct_folders(self):
        self.assertEqual([p for p, _ in shots.PLANETS], ["Saturne", "Jupiter"])
        self.assertEqual(len({f for _, f in shots.PLANETS}), 2)

    def test_jupiter_starts_at_a_catalogued_shadow_transit_window_and_saturn_at_the_product_date(self):
        self.assertIsNone(shots.SHOT_START_UTC["Saturne"])
        self.assertTrue(shots.SHOT_START_UTC["Jupiter"].startswith("2036-01-02 16:4"))
        self.assertEqual(set(shots.SHOT_START_UTC), {p for p, _ in shots.PLANETS})
        windows = {l.split(",")[0]: l.strip().split(",") for l in _WINDOWS.read_text(encoding="utf-8").splitlines()}
        _, _, a, b, _ = windows["jup-2036-01-02"]
        from datetime import datetime, timedelta
        utc = datetime.strptime(shots.SHOT_START_UTC["Jupiter"], "%Y-%m-%d %H:%M:%S")
        tdb = (utc - datetime(2000, 1, 1, 12)).total_seconds() + 69.184
        self.assertTrue(float(a) <= tdb <= float(b), (a, tdb, b))

    def test_the_coordinates_are_those_of_the_reference_scene(self):
        s = shots.shot_script(shots.OFFICIAL, "Jupiter", "c.png")
        self.assertIn(f"click:{gestures.SEARCH_BOX_CLICK[0]}:{gestures.SEARCH_BOX_CLICK[1]}", s)


if __name__ == "__main__":
    unittest.main()
