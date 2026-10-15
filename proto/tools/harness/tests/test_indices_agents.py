"""Indices du § 9, grille, élimination, relevé agents (CA-40)."""
import json
import tempfile
import unittest
from pathlib import Path

from harness import agents, indices
from harness.errors import HarnessError
from harness.results import FAIL, INFO, PASS, Check

HEADER = ("Lot,Variante,Agent,Modèle,Appels,Builds,Builds en échec,Erreurs compil.,Itér. 1er vert,Défauts bloquants,"
          "Défauts majeurs,Défauts mineurs,Plantages / ASan,Jetons,Appels d'outils,Durée (min),Dépassement,Interventions")


def tot(**kw):
    base = dict(builds_failed=0, defects_blocking=0, defects_major=0, crashes=0, tokens=100, calls=10)
    base.update(kw)
    return base


BUILD = dict(cleanBuildS=10.0, incrementalS=5.0, testSuiteS=20.0)
PERF = dict(yearsPerS_r1=10.0, yearsPerS_bench=1.0, yearsPerS_bench_6t=4.0, gpuMedianMs=4.0, submitMedianMs=2.0)


class GridTests(unittest.TestCase):
    def test_c1_bands_and_boundaries(self):
        self.assertEqual(indices.notes_c1(1.5), (5, 2))
        self.assertEqual(indices.notes_c1(1.4999), (5, 3))
        self.assertEqual(indices.notes_c1(1.2), (5, 3))
        self.assertEqual(indices.notes_c1(1.19), (4, 4))
        self.assertEqual(indices.notes_c1(1.0), (4, 4))
        self.assertEqual(indices.notes_c1(1 / 1.2), (3, 5))   # 1/1.2 < IA est strict
        self.assertEqual(indices.notes_c1(1 / 1.5), (2, 5))
        self.assertEqual(indices.notes_c1(0.7), (3, 5))

    def test_c6_bands(self):
        self.assertEqual(indices.notes_c6(3.0), (5, 3))
        self.assertEqual(indices.notes_c6(1 / 1.2), (5, 3))
        self.assertEqual(indices.notes_c6(0.8), (4, 3))
        self.assertEqual(indices.notes_c6(0.5), (4, 3))
        self.assertEqual(indices.notes_c6(0.49), (3, 3))

    def test_c7_bands(self):
        self.assertEqual(indices.notes_c7(1.1), (5, 4))
        self.assertEqual(indices.notes_c7(1.0), (5, 5))
        self.assertEqual(indices.notes_c7(0.9), (4, 5))
        self.assertEqual(indices.notes_c7(0.75), (3, 5))

    def test_spec_worked_examples(self):
        """§ 9.3: conformes à l'étude -> 85/76 ; agents à parité, perf égale -> 82/84 ; agents C++ nettement meilleurs -> 78/88."""
        self.assertEqual(indices.scores((5, 2), (5, 3), (4, 5)), (85.0, 76.0))
        self.assertEqual(indices.scores(indices.notes_c1(1.0), indices.notes_c6(1.0), indices.notes_c7(1.0)), (82.0, 84.0))
        self.assertEqual(indices.scores(indices.notes_c1(1 / 1.2), (5, 3), (5, 5)), (78.0, 88.0))
        self.assertTrue(indices.verdict_from_scores(85, 76).startswith("Rust"))
        self.assertTrue(indices.verdict_from_scores(82, 84).startswith("Égalité"))
        self.assertTrue(indices.verdict_from_scores(78, 88).startswith("C++"))
        self.assertTrue(indices.verdict_from_scores(80, 85).startswith("C++"))      # écart = 5 exactement
        self.assertTrue(indices.verdict_from_scores(80, 84.9).startswith("Égalité"))


class IndexTests(unittest.TestCase):
    def test_ia_geometric_mean_with_plus_one(self):
        rs = tot(builds_failed=1, tokens=99, calls=9, defects_blocking=1)
        cpp = tot(builds_failed=3, tokens=199, calls=19, defects_blocking=2, defects_major=1, crashes=1)
        ia, parts = indices.index_ia(rs, cpp)
        self.assertAlmostEqual(parts["buildsFailed"], 2.0)
        self.assertAlmostEqual(parts["defectsBlockingMajorCrashes"], 5 / 2)
        self.assertAlmostEqual(parts["tokens"], 2.0)
        self.assertAlmostEqual(parts["calls"], 2.0)
        self.assertAlmostEqual(ia, (2 * 2.5 * 2 * 2) ** 0.25)

    def test_ia_zero_totals_are_finite(self):
        ia, _ = indices.index_ia(tot(tokens=0, calls=0), tot(tokens=0, calls=0))
        self.assertEqual(ia, 1.0)

    def test_it_ratio_cpp_over_rs(self):
        it, parts = indices.index_it(BUILD, dict(cleanBuildS=20.0, incrementalS=10.0, testSuiteS=20.0))
        self.assertAlmostEqual(it, (2 * 2 * 1) ** (1 / 3))
        with self.assertRaises(HarnessError):
            indices.index_it(BUILD, dict(cleanBuildS=0, incrementalS=1, testSuiteS=1))

    def test_ip_orientation(self):
        better_rs = dict(PERF, yearsPerS_r1=20.0, gpuMedianMs=2.0)   # débit x2, GPU deux fois plus rapide
        ip, parts = indices.index_ip(better_rs, PERF)
        self.assertAlmostEqual(parts["yearsPerS_r1"], 2.0)
        self.assertAlmostEqual(parts["invGpuMs"], 2.0)             # rs plus rapide -> indice > 1
        self.assertGreater(ip, 1.0)
        slower_submit = dict(PERF, submitMedianMs=4.0)             # rs soumet plus lentement -> indice < 1
        self.assertAlmostEqual(indices.index_ip(slower_submit, PERF)[1]["invSubmitMs"], 0.5)


class EliminationTests(unittest.TestCase):
    def test_cases(self):
        self.assertEqual(indices.elimination_outcome(set(), set())[0], "both-pass")
        self.assertEqual(indices.elimination_outcome({"CA-13"}, set())[0], "cpp")
        self.assertEqual(indices.elimination_outcome(set(), {"CA-03"})[0], "rs")
        self.assertEqual(indices.elimination_outcome({"CA-20"}, {"CA-20"})[0], "owner")
        code, text = indices.elimination_outcome({"CA-29"}, set())
        self.assertEqual(code, "owner")
        self.assertIn("Rust + ash", text)
        self.assertEqual(indices.elimination_outcome({"CA-29", "CA-20"}, set())[0], "cpp")

    def test_eliminatory_filtering(self):
        checks = [Check("CA-13", "x", FAIL), Check("CA-12", "x", FAIL), Check("CA-21", "x", FAIL), Check("CA-29", "x", FAIL),
                  Check("CA-20", "x", PASS), Check("CA-17", "x", FAIL), Check("§4.2", "x", FAIL)]
        self.assertEqual(indices.eliminatory_failures(checks, "rs"), {"CA-13", "CA-29"})
        self.assertEqual(indices.eliminatory_failures(checks, "cpp"), {"CA-13"})

    def test_decide_end_to_end(self):
        rs_t = tot(builds_failed=2, tokens=1000, calls=9)
        cpp_t = tot(builds_failed=5, tokens=1800, calls=14, defects_major=2)
        d = indices.decide(set(), set(), rs_t, cpp_t, BUILD, dict(cleanBuildS=15.0, incrementalS=8.0, testSuiteS=30.0), PERF, PERF)
        self.assertGreaterEqual(d.ia, 1.5)
        self.assertEqual(d.notes["C1"], (5, 2))
        self.assertEqual(d.notes["C7"], (5, 5))
        self.assertEqual(d.notes["C6"], (5, 3))
        self.assertEqual(d.score_rs, 86.0)   # C7 rs 5 au lieu de 4 : +5*1/5
        self.assertEqual(d.score_cpp, 76.0)
        self.assertTrue(d.verdict.startswith("Rust"))
        d2 = indices.decide({"CA-20"}, set(), rs_t, cpp_t, BUILD, BUILD, PERF, PERF)
        self.assertIn("rs écarté", d2.verdict)


class AgentMetricsTests(unittest.TestCase):
    def write_csv(self, d: Path, rows):
        p = d / "m.csv"
        p.write_text(HEADER + "\n" + "\n".join(rows) + "\n", encoding="utf-8")
        return p

    def full_rows(self, skip=None):
        out = []
        for v in ("rs", "cpp"):
            for lot in agents.COMPARABLE_LOTS:
                if (v, lot) == skip:
                    continue
                out.append(f"{lot},{v},render-dev,m,2,10,3,5,2,0,1,1,0,1000,50,30,non,aucune")
        out.append("GT,rs,render-dev,m,1,1,0,0,1,0,0,0,0,10,1,1,non,")
        out.append("**Total comparable**,rs,,,,,,,,,,,,,,,,")
        out.append("**Ratio cpp / rs**,,,,,,,,,,,,,,,,,")
        return out

    def test_read_totals_and_exclusions(self):
        with tempfile.TemporaryDirectory() as t:
            rows = agents.read_metrics(self.write_csv(Path(t), self.full_rows()))
        self.assertEqual(len(rows), 9 * 2 + 1)  # lignes Total / Ratio ignorées
        tt = agents.totals(rows, "rs")
        self.assertEqual(tt["tokens"], 9000)     # GT exclu
        self.assertEqual(tt["builds_failed"], 27)

    def test_ca40_complete_and_incomplete(self):
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            logs = d / "log"
            logs.mkdir()
            for v in ("rs", "cpp"):
                for lot in agents.COMPARABLE_LOTS:
                    (logs / f"{v}-{lot}.jsonl").write_text("{}\n", encoding="utf-8")
            rows = agents.read_metrics(self.write_csv(d, self.full_rows()))
            self.assertEqual(agents.check_complete(rows, logs)[0].status, PASS)
            (logs / "cpp-G3.jsonl").write_text("", encoding="utf-8")
            c = agents.check_complete(rows, logs)[0]
            self.assertEqual(c.status, FAIL)
            self.assertIn("G3-cpp: journal", c.detail)
            rows2 = agents.read_metrics(self.write_csv(d, self.full_rows(skip=("rs", "P2"))))
            self.assertIn("P2-rs: ligne absente", agents.check_complete(rows2, logs)[0].detail)
            bad = self.full_rows()
            bad[0] = bad[0].replace(",2,10,3,5,2,", ",2,10,,5,2,")
            rows3 = agents.read_metrics(self.write_csv(d, bad))
            self.assertIn("cellules vides ['builds_failed']", agents.check_complete(rows3, logs)[0].detail)

    def test_bad_header(self):
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "m.csv"
            p.write_text("Lot,Variante\nL0,rs\n", encoding="utf-8")
            with self.assertRaises(HarnessError):
                agents.read_metrics(p)

    def test_summarize_log_from_logged_py_format(self):
        recs = [
            {"kind": "build", "exit_code": 1, "errors": 4, "command": "cargo build"},
            {"kind": "test", "exit_code": 1, "errors": 1, "command": "cargo nextest run --workspace --locked"},
            {"kind": "run", "exit_code": 0, "errors": 0, "command": "x"},
            {"kind": "test", "exit_code": 0, "errors": 0, "command": "cargo nextest run --workspace --locked"},
        ]
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "rs-L0.jsonl"
            p.write_text("\n".join(json.dumps(r) for r in recs) + "\n", encoding="utf-8")
            s = agents.summarize_log(p, "nextest")
        self.assertEqual(s, {"builds": 3, "failed": 2, "compileErrors": 5, "itersFirstGreen": 3})


if __name__ == "__main__":
    unittest.main()
