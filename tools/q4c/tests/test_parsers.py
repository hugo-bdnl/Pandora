import math
import unittest

from q4c import parsers

SHADOWS = """adaptateur : AMD Radeon RX 6700  (Vulkan), profil release
plein_ecran_orbite_400km_dans_la_penombre_de_la_lune : 100.0 % des pixels traversent l'atmosphère, 100.0 % d'entre eux sont dans la pénombre
plein_ecran_orbite_400km_dans_la_penombre_de_la_lune : surcoût médian des 3 passes +2.0874 ms (min +2.0824, max +2.0894)
lune_plein_ecran_penombre_de_la_terre_ellipsoide (pire cas de l'occultant ellipsoïdal : intégrale par cordes (R_o = 3,6) sur chaque pixel de la Lune) : surcoût médian des 3 passes +1.8181 ms (min +1.7704, max +1.8242)
eclipse_lune_lune_pleine_image : surcoût médian des 3 passes -0.0366 ms (min -0.0373, max +0.0353)
"""
CA45 = """essai,classe,operation,t_e_tdb_s,latence_exacte_s,latence_quelconque_s,notice_s,avance_monde_envoi_s,saut_horloge_s,fils,commit
0,MasseTest,spawn-body,-6.1e8,0.104098,0.104098,0.0166666,2656342.8,0,6,abc
1,Massif,spawn-body,-5.5e8,0.1205347,0.0882452,0.0833344,2672238.4,0,6,abc
2,Massif,remove-body,-5.5e8,,0.0882452,0.0833344,2672238.4,0,6,abc
3,Massif,remove-body,-5.5e8,inf,0.0882452,0.0833344,2672238.4,0,6,abc
"""


class ParserTests(unittest.TestCase):
    def test_shadow_lines_are_read_with_descriptions_signs_and_colons_inside(self):
        costs = parsers.parse_shadow_costs(SHADOWS)
        self.assertEqual([c.scene for c in costs], ["plein_ecran_orbite_400km_dans_la_penombre_de_la_lune",
                                                    "lune_plein_ecran_penombre_de_la_terre_ellipsoide", "eclipse_lune_lune_pleine_image"])
        self.assertAlmostEqual(costs[0].median_ms, 2.0874)
        self.assertAlmostEqual(costs[1].max_ms, 1.8242)
        self.assertAlmostEqual(costs[2].median_ms, -0.0366)
        self.assertEqual(costs[0].passes, 3)

    def test_the_real_stored_outputs_are_readable(self):
        from pathlib import Path
        root = Path(__file__).resolve().parents[3] / "measurements"
        for rel, n in (("2a/shadows_cost_apres_final.txt", 5), ("e12-2c/e12_2c_cost.txt", 5), ("e12-2b/e12_2b_cost.txt", 4)):
            text = (root / rel).read_text(encoding="utf-8")
            self.assertEqual(len(parsers.parse_shadow_costs(text)), n, rel)

    def test_text_without_measure_lines_gives_nothing(self):
        self.assertEqual(parsers.parse_shadow_costs("running 0 tests"), [])
        self.assertEqual(parsers.parse_atmosphere_costs(""), [])
        self.assertIsNone(parsers.parse_label_cost("rien"))
        self.assertIsNone(parsers.parse_publish("rien"))
        self.assertEqual(parsers.parse_throughput("rien"), {})
        self.assertEqual(parsers.parse_contract("rien", "CA156"), [])

    def test_atmosphere_label_publish_and_throughput_lines(self):
        self.assertEqual(parsers.parse_atmosphere_costs("atmosphère GPU, limbe 400 km : médiane 2.6300 ms, p5 2.5000, p95 2.9000 (812 images)"),
                         [("limbe 400 km", 2.63, 812)])
        self.assertEqual(parsers.parse_label_cost("coût des libellés : 26 marqueurs, 18 libellés, médiane 41.2 us, p99 80.1 us par image"),
                         (26, 18, 41.2, 80.1))
        pub = parsers.parse_publish("CA96 (NON OFFICIELLE) objets=26 masses_tests=10000 publish médiane=0.312 ms p99=0.5 ms min=0.2 ms (seuil 0,45 ms)")
        self.assertEqual((pub["objects"], pub["testMasses"], pub["medianMs"]), (26, 10000, 0.312))
        thr = parsers.parse_throughput("THROUGHPUT threads=6 bloc=2.100 an/s (rondes [2.1]) sous-systèmes=3.180 an/s (rondes [3.1])")
        self.assertEqual(thr, {6: (2.1, 3.18)})

    def test_contract_lines_are_grouped_by_tag(self):
        text = ("CA156 threads=1 e11_s_per_year=0.461 e12_s_per_year=0.497 j2_earth=true test_masses=10000\n"
                "CA157 threads=6 warp_years_per_s=5 achieved_years_per_s=3.1 moons=12 test_masses=10000\n"
                "CA156 threads=6 e11_s_per_year=0.112 e12_s_per_year=0.126 j2_earth=true test_masses=10000\n")
        a = parsers.parse_contract(text, "CA156")
        self.assertEqual([r["threads"] for r in a], ["1", "6"])
        self.assertEqual(parsers.parse_contract(text, "CA157")[0]["achieved_years_per_s"], "3.1")

    def test_latencies_keep_missing_and_infinite_trials_as_infinite(self):
        got = parsers.latencies_by_class(CA45)
        self.assertEqual(got["MasseTest"], [0.104098])
        self.assertEqual(len(got["Massif"]), 3)
        self.assertTrue(math.isinf(got["Massif"][1]) and math.isinf(got["Massif"][2]))
        self.assertTrue(math.isinf(parsers.median_inf(got["Massif"])))
        with self.assertRaises(ValueError):
            parsers.latencies_by_class("a,b\n1,2\n")

    def test_trials_keep_the_operation_of_each_trial(self):
        text = "essai,classe,operation,latence_exacte_s\n0,Massif,spawn-body,0.1\n1,Massif,non-joue-plage-epuisee,\n"
        self.assertEqual(parsers.trials_by_class(text), {"Massif": [("spawn-body", 0.1), ("non-joue-plage-epuisee", math.inf)]})

    def test_median_with_infinity_never_averages_it_away(self):
        self.assertEqual(parsers.median_inf([0.1, 0.3, 0.2]), 0.2)
        self.assertEqual(parsers.median_inf([0.1, 0.3]), 0.2)
        self.assertTrue(math.isinf(parsers.median_inf([0.1, math.inf])))
        self.assertTrue(math.isinf(parsers.median_inf([])))


class BenchLinesTests(unittest.TestCase):
    def test_lines_as_printed_by_e12_4c_bench_are_parsed_and_the_detail_line_is_ignored(self):
        text = ("CA156-DETAIL threads=1 e11 avec=0.5000 sans=0.4000 ; e12 avec=3.1000 sans=3.0000 (s par an)\n"
                "CA156 threads=1 e11_s_per_year=0.10000 e12_s_per_year=0.11000 j2_earth=true test_masses=10000\n"
                "CA157 threads=6 warp_years_per_s=5 achieved_years_per_s=3.1234 moons=12 test_masses=10000\n")
        (r,) = parsers.parse_contract(text, "CA156")
        self.assertEqual((r["threads"], r["j2_earth"], r["e12_s_per_year"]), ("1", "true", "0.11000"))
        (r,) = parsers.parse_contract(text, "CA157")
        self.assertEqual((r["achieved_years_per_s"], r["moons"]), ("3.1234", "12"))


if __name__ == "__main__":
    unittest.main()
