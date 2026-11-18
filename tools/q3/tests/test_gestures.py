import unittest

from q3 import gestures


class GesturesTest(unittest.TestCase):
    def test_script_selects_one_year_per_second_then_warms_up_then_manoeuvres(self):
        s = gestures.reference_scene_script(gestures.OFFICIAL).split(";")
        self.assertEqual(s[0], "click:960:540")
        self.assertEqual(s[1], "click:690:1034")                        # cran 1 an/s, avant toute attente
        self.assertEqual(s[3], "wait:12000")                             # chauffe
        self.assertLess(s.index("wait:12000"), s.index("wheel:10:120"))  # la manoeuvre vient apres la chauffe
        self.assertIn("wheel:-100:150", s)                               # zoom arriere jusqu'a 10^5 au
        self.assertIn("wheel:100:150", s)                                # retour
        self.assertEqual(s[-2:], ["wait:7000", "wait:20000"])

    def test_warmup_shot_is_taken_during_the_warmup_only(self):
        s = gestures.reference_scene_script(gestures.OFFICIAL, "C:\\x\\warmup.png").split(";")
        shot = next(i for i, x in enumerate(s) if x.startswith("shot:"))
        self.assertEqual(s[shot], "shot:C:\\x\\warmup.png")
        self.assertLess(shot, s.index("wheel:10:120"))
        waits = sum(int(x[5:]) for x in s[:s.index("wheel:10:120")] if x.startswith("wait:"))
        self.assertEqual(waits, 12000)                                   # la capture ne change pas la duree de chauffe

    def test_no_empty_step(self):
        for t in (gestures.OFFICIAL, gestures.REHEARSAL):
            self.assertTrue(all(x for x in gestures.reference_scene_script(t, "C:\\a\\b.png").split(";")))

    def test_official_script_covers_the_warmup_plus_the_60_s_window(self):
        # fenetre mesuree = [10 s apres la premiere frame ; fin] ; le script demarre ~4 s apres la premiere frame
        self.assertGreaterEqual(gestures.expected_duration_s(gestures.OFFICIAL) + 4.0, 10.0 + 60.0)

    def test_rehearsal_is_much_shorter(self):
        self.assertLess(gestures.expected_duration_s(gestures.REHEARSAL), 0.4 * gestures.expected_duration_s(gestures.OFFICIAL))


if __name__ == "__main__":
    unittest.main()
