import unittest

from q3 import gestures


class GesturesTest(unittest.TestCase):
    def test_script_selects_one_year_per_second_then_warms_up_then_manoeuvres(self):
        s = gestures.reference_scene_script(gestures.OFFICIAL).split(";")
        self.assertEqual(s[0], "click:960:540")
        speed = s.index("click:690:1034")                                # cran 1 an/s, avant toute attente de chauffe
        self.assertEqual(s[speed + 2], "wait:12000")                     # chauffe
        self.assertLess(s.index("wait:12000"), s.index("wheel:10:120"))  # la manoeuvre vient apres la chauffe
        self.assertIn("wheel:-100:150", s)                               # zoom arriere jusqu'a 10^5 au
        self.assertIn("wheel:100:150", s)                                # retour
        self.assertEqual(s[-2:], ["wait:7000", "wait:20000"])

    def test_warmup_shot_is_taken_during_the_warmup_only(self):
        s = gestures.reference_scene_script(gestures.OFFICIAL, "C:\\x\\warmup.png").split(";")
        shot = next(i for i, x in enumerate(s) if x.startswith("shot:"))
        self.assertEqual(s[shot], "shot:C:\\x\\warmup.png")
        self.assertLess(shot, s.index("wheel:10:120"))
        waits = sum(int(x[5:]) for x in s[s.index("click:690:1034"):s.index("wheel:10:120")] if x.startswith("wait:"))
        self.assertEqual(waits, 12000)                                   # la capture ne change pas la duree de chauffe

    def test_the_date_jump_comes_before_the_one_year_per_second_notch(self):
        s = gestures.reference_scene_script(gestures.OFFICIAL).split(";")
        field_click, go = s.index("click:860:1055"), s.index("click:973:1055")
        speed = s.index("click:690:1034")
        self.assertLess(field_click, s.index("type:1980-01-01 00:00:00"))
        self.assertLess(s.index("type:1980-01-01 00:00:00"), go)
        self.assertLess(go, speed)                                         # saut fait avant que l'horloge ne coure à 1 an/s
        self.assertGreaterEqual(sum(int(x[5:]) for x in s[go:speed] if x.startswith("wait:")), gestures.SCENE_JUMP_WAIT_MS)   # saut fini avant le clic (test_cran_gate)

    def test_the_whole_measurement_window_at_one_year_per_second_fits_in_the_simulation_range(self):
        # plage D42 : 1976-01-01 a 2076-12-31 ; a 1 an/s, 1 s = 1 an. L'horloge court du clic sur le cran jusqu'a la fermeture :
        # duree du script + 10 s de marge (fermeture, lenteur du pilote) ; elle ne doit jamais atteindre la borne.
        script = gestures.reference_scene_script(gestures.OFFICIAL)
        date = next(x[5:] for x in script.split(";") if x.startswith("type:"))
        start_year = int(date[:4])
        self.assertEqual(start_year, gestures.START_YEAR)
        self.assertGreaterEqual(start_year, 1976 + 2)                      # marge sous la borne basse
        end_year = start_year + gestures.expected_duration_s(gestures.OFFICIAL) + 10.0
        self.assertLess(end_year, 2076.9 - 5)                              # au moins 5 ans sous la borne haute
        # temoin : depuis le depart par defaut du produit (2026-01-01, crates/app/src/product.rs) la meme scene sortirait de la plage
        self.assertGreater(2026 + gestures.expected_duration_s(gestures.OFFICIAL), 2076.9)

    def test_keys_and_type_arguments_are_safe_for_sendkeys(self):
        # SendKeys : + ^ % ~ ( ) { } [ ] sont speciaux ; seul `^a` (Ctrl+A, selection du champ) est voulu
        self.assertFalse(set("+^%~(){}[]") & set(gestures.START_DATE_UTC))
        self.assertIn("keys:^a", gestures.reference_scene_script(gestures.REHEARSAL).split(";"))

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
