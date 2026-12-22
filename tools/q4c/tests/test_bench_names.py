"""Contrôle statique (aucune compilation) : chaque banc ou test que la campagne lance par son nom existe dans les sources, et les
variables d'environnement qu'elle pose sont celles que ces bancs lisent. Si un nom change, nextest dirait « aucun test » (code 4) et la
mesure disparaîtrait sans bruit : ce test l'attrape avant la campagne."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def source(rel: str) -> str:
    return (ROOT / rel).read_text(encoding="utf-8")


class BenchNamesTest(unittest.TestCase):
    def assert_fn(self, rel: str, name: str):
        self.assertRegex(source(rel), rf"fn {name}\b", f"{rel} : fn {name}")

    def test_render_benches_exist_and_are_ignored_measures(self):
        for rel, fn, env in (("crates/render/tests/shadows_cost.rs", "shadows_pass_cost", ("PANDORA_2A_PERF", "PANDORA_2A_PERF_S", "PANDORA_2B_ASSETS")),
                             ("crates/render/tests/e12_2b_cost.rs", "e12_2b_cost", ("PANDORA_2B_PERF", "PANDORA_2B_PERF_S")),
                             ("crates/render/tests/e12_2c_cost.rs", "e12_2c_cost", ("PANDORA_2C_PERF", "PANDORA_2C_PERF_S")),
                             ("crates/render/tests/e12_3x_earth_atmosphere.rs", "e12_3x_cost", ("PANDORA_E12_3X_COST_S",))):
            text = source(rel)
            self.assertRegex(text, rf"#\[ignore[^\n]*\]\s*fn {fn}\b", rel)
            for var in env:
                self.assertIn(var, text, f"{rel} : variable {var}")

    def test_label_cost_test_is_a_plain_test_of_pandora_app(self):
        text = source("crates/app/tests/e12_3c_labels.rs")
        self.assertRegex(text, r"#\[test\]\s*fn indicative_cpu_cost_of_labels_and_grouping_per_frame\b")
        self.assertIn("coût des libellés :", text)

    def test_world_benches_exist(self):
        self.assert_fn("crates/world/tests/e12_1e_publish_members.rs", "ca96_view_publish_median_with_26_bodies")
        self.assert_fn("crates/world/tests/e12_1d_throughput.rs", "e12_1d_throughput_one_thread")
        self.assert_fn("crates/world/tests/e12_1d_throughput.rs", "e12_1d_throughput_six_threads")
        self.assertTrue((ROOT / "crates/world/tests/p6f_ca45_latency.rs").is_file())
        text = source("crates/world/tests/p6f_ca45_latency.rs")
        for var in ("PANDORA_CA45_OUT_DIR", "PANDORA_CA45_MACHINE", "PANDORA_CA45_T0_YEAR"):
            self.assertIn(var, text)
        self.assert_fn("crates/world/tests/p6f_ca45_latency.rs", "ca45_immediate_event_latency_at_one_year_per_second")
        self.assertIn('Self::Moon => "Lune"', text)     # la classe lue par checks.KNOWN_CLASSES
        # le filtre de CA-159 ne doit pas lancer la décomposition (même binaire)
        from q4c import steps
        self.assertIn("ca45_immediate_event_latency_at_one_year_per_second", steps.LATENCY_FILTER)

    def test_the_four_c_benches_exist_and_are_ignored(self):
        text = source("crates/world/tests/e12_4c_bench.rs")
        for fn in ("ca156_test_mass_cost_e11_against_product", "ca157_rate_at_5_years_per_s_one_thread", "ca157_rate_at_5_years_per_s_six_threads"):
            self.assertRegex(text, rf"#\[ignore[^\n]*\]\s*fn {fn}\b")

    def test_printed_formats_are_those_the_parsers_read(self):
        self.assertIn("surcoût médian des {} passes", re.sub(r"\{[^}]*\}", "{}", source("crates/render/tests/e12_2c_cost.rs")))
        self.assertIn("CA96 (NON OFFICIELLE) objets=", source("crates/world/tests/e12_1e_publish_members.rs"))
        self.assertIn("THROUGHPUT threads=", source("crates/world/tests/e12_1d_throughput.rs"))
        self.assertIn("atmosphère GPU, {name} : médiane", source("crates/render/tests/e12_3x_earth_atmosphere.rs"))

    def test_the_load_scene_option_exists_in_the_product_cli(self):
        self.assertIn("pub load_scene: bool", source("crates/app/src/cli.rs"))

    def test_the_contract_lines_printed_by_the_benches_match_the_parser(self):
        """Points d'instrumentation I-2 et I-3 (livrés, e12_4c_bench.rs) : les bancs impriment `CA156 ...` et `CA157 ...` avec les clés que lit
        `parsers.parse_contract` ; un fichier qui imprime ces lignes doit exister."""
        from q4c import parsers
        for tag, keys in (("CA156", ("threads", "e11_s_per_year", "e12_s_per_year", "j2_earth", "test_masses", "rounds", "ratio_min", "ratio_max", "invalid_rounds")),
                          ("CA157", ("threads", "warp_years_per_s", "achieved_years_per_s", "moons", "test_masses"))):
            found = False
            for p in (ROOT / "crates/world/tests").glob("*.rs"):
                text = p.read_text(encoding="utf-8")
                if f"{tag} threads=" in text:
                    found = True
                    for key in keys:
                        self.assertIn(f"{key}=", text, f"{p.name} : {tag} sans {key}")
                    self.assertTrue(parsers.CONTRACT_LINE.pattern)
            self.assertTrue(found, f"aucun banc de crates/world/tests n'imprime {tag}")


if __name__ == "__main__":
    unittest.main()
