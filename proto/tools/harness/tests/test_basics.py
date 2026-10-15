import hashlib
import struct
import unittest

from harness import contracts, procgen_oracle, stats, tolerances
from harness.errors import ContractViolation, HarnessError
from harness.results import Check, to_markdown
from harness.statehash import load_json, scene_gm, state_hash

from .helpers import REF, REPO, SCENES


class StatsTests(unittest.TestCase):
    def test_median_and_percentile(self):
        self.assertEqual(stats.median([3, 1, 2]), 2)
        xs = list(range(1, 101))
        self.assertEqual(stats.percentile_nearest_rank(xs, 0.99), 99)
        self.assertEqual(stats.percentile_nearest_rank([5.0], 0.99), 5.0)

    def test_geometric_mean(self):
        self.assertAlmostEqual(stats.geometric_mean([1, 4]), 2.0)
        with self.assertRaises(HarnessError):
            stats.geometric_mean([1, 0])
        with self.assertRaises(HarnessError):
            stats.median([])


class TolerancesTests(unittest.TestCase):
    def test_snippets_still_in_tolerances_md(self):
        text = (REPO / "docs" / "physics" / "tolerances.md").read_text(encoding="utf-8")
        for tol, snippets in tolerances.SOURCE_SNIPPETS.items():
            for sn in snippets:
                self.assertIn(sn, text, f"{tol}: {sn!r} a disparu de tolerances.md (valeur recopiée à revoir)")

    def test_body_mapping_covers_scene(self):
        scene = load_json(SCENES / "r1-massive.json")
        for b in scene["bodies"]:
            self.assertIn(tolerances.tol_for_body(b["id"]), tolerances.HORIZONS_KM)
        self.assertEqual(tolerances.horizons_limit_km("mars-system", "1y"), ("TOL-01", 1.0))
        with self.assertRaises(KeyError):
            tolerances.tol_for_body("pluto-x")


class StateHashTests(unittest.TestCase):
    def test_d7_matches_ts_reference_hashes(self):
        """Le D7 du harnais reproduit les 101 hachages de la référence TS (calculés par un code indépendant)."""
        scene = load_json(SCENES / "r1-massive.json")
        gm = scene_gm(scene)
        ref = load_json(REF / "r1-100y.json")
        for s in ref["samples"]:
            self.assertEqual(state_hash(s["tTdbS"], s["bodies"], gm), s["stateSha256"])

    def test_order_mismatch_is_contract_violation(self):
        scene = load_json(SCENES / "r1-massive.json")
        ref = load_json(REF / "r1-100y.json")
        b = list(reversed(ref["samples"][0]["bodies"]))
        with self.assertRaises(ContractViolation):
            state_hash(0.0, b, scene_gm(scene))


class ProcgenOracleTests(unittest.TestCase):
    def test_mix_is_splitmix64_finalizer(self):
        # première sortie de SplitMix64 de graine 0 : mix(0 + golden ratio)
        self.assertEqual(procgen_oracle.mix(procgen_oracle.GOLDEN), 0xE220A8397B1DCDAF)

    def test_generate_properties(self):
        cell, off, lum, col = procgen_oracle.generate(42, 3, 7, 1)
        self.assertTrue(all(0.0 <= o < 2.0 ** 40 for o in off))
        self.assertTrue(0.0 <= lum < 1.0 and 0.0 <= col < 1.0)
        self.assertEqual((cell, off, lum, col), procgen_oracle.generate(42, 3, 7, 1))
        # cellule + décalage reconstituent la position à l'arrondi près
        x = cell[0] * 2.0 ** 40 + off[0]
        self.assertTrue(abs(x) < 1e21)

    def test_golden_hash_agreed_by_both_variants(self):
        h = procgen_oracle.params_sha256(42, 10, 1000, 1)
        self.assertTrue(h.startswith("85c7d43e") and h.endswith("fa27"), h)

    def test_hash_depends_on_version_and_is_stable(self):
        a = procgen_oracle.params_sha256(42, 2, 5, 1)
        self.assertEqual(a, procgen_oracle.params_sha256(42, 2, 5, 1))
        self.assertNotEqual(a, procgen_oracle.params_sha256(42, 2, 5, 2))
        # format: 8 valeurs LE de 8 octets par objet, ordre région puis index
        h = hashlib.sha256()
        for r in range(2):
            for i in range(5):
                c, o, l, k = procgen_oracle.generate(42, r, i, 1)
                h.update(struct.pack("<3q5d", *c, *o, l, k))
        self.assertEqual(a, h.hexdigest())


class ContractTests(unittest.TestCase):
    def good_state(self):
        return {"tTdbS": 1.0, "stateSha256": "0" * 64, "bodies": [{"id": "a", "positionM": [0, 0, 0], "velocityMPerS": [0, 0, 0]}]}

    def good_run(self):
        s = self.good_state()
        return {"schema": "pandora-state/1", "variant": "rs", "build": "release", "gitCommit": "abc", "scene": "r1", "eps": 1e-9,
                "pn": "on", "kernel": "pairwise", "threads": 1, "samples": [s], "final": s, "stepCount": 3,
                "meanIterations": 3.5, "integrationWallS": 0.1, "yearsPerS": 10.0}

    def test_valid(self):
        contracts.validate_sim_output(self.good_run(), "rs")

    def test_invalid_variants_of_run_output(self):
        for key, bad in (("schema", "pandora-state/0"), ("build", "dev"), ("pn", "yes"), ("kernel", "x"), ("threads", 0),
                         ("yearsPerS", float("nan")), ("stepCount", 0), ("variant", "go")):
            d = self.good_run()
            d[key] = bad
            with self.assertRaises(ContractViolation, msg=key):
                contracts.validate_sim_output(d)
        d = self.good_run()
        d["final"]["stateSha256"] = "xyz"
        with self.assertRaises(ContractViolation):
            contracts.validate_sim_output(d)
        d = self.good_run()
        del d["samples"]
        with self.assertRaises(ContractViolation):
            contracts.validate_sim_output(d)

    def test_procgen_output(self):
        d = {"schema": "pandora-procgen/1", "count": 10, "paramsSha256": "a" * 64, "generationWallS": 0.1}
        contracts.validate_procgen_output(d, 1, 2, 5, 1)
        with self.assertRaises(ContractViolation):
            contracts.validate_procgen_output({**d, "count": 9}, 1, 2, 5, 1)

    def test_markdown_escapes_pipes(self):
        self.assertIn(r"a\|b", to_markdown([Check("CA-1", "x", "PASS", detail="a|b")]))
