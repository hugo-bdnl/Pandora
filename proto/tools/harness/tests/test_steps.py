"""Étapes Q2, Q3, Q4 de bout en bout sur des variantes factices, et point d'entrée en ligne de commande."""
import contextlib
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from harness import agents, cli, q2, q3, q4
from harness.errors import HarnessError
from harness.report import read_checks, write_results
from harness.results import FAIL, PASS, Check

from .helpers import CATALOG, FAKE_APP, FAKE_SIM, REF, SHARED, TOOLS, fake_env, set_env
from .test_indices_agents import BUILD, HEADER, PERF
from .test_static_build import CLIPPY_OK, write

CLI_PY = TOOLS / "harness" / "cli.py"


def conformant_rs_root(root: Path) -> None:
    write(root, ".cargo/config.toml", "[term]\ncolor='auto'\n")
    write(root, "clippy.toml", CLIPPY_OK)
    write(root, "crates/sim/src/lib.rs", "#![forbid(unsafe_code)]\n")
    write(root, "crates/procgen/src/lib.rs", "#![forbid(unsafe_code)]\n")
    write(root, "crates/render/src/hal_trap.rs", "pub fn t() { unsafe {} }\n")


def tagged(exe, variant):
    return [exe[0], exe[1], f"@{variant}"]


class Q2Tests(unittest.TestCase):
    def setUp(self):
        self._old = fake_env("ok", "rs")
        self.addCleanup(set_env, **self._old)
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name) / "rs"
        conformant_rs_root(self.root)
        self.out = Path(self.tmp.name) / "acceptance-rs"

    def run_q2(self, **kw):
        return q2.run_q2("rs", self.root, SHARED, FAKE_SIM, None, FAKE_APP, FAKE_APP, self.out, skip_gates=True,
                         r1_years=100, bench_years=2, duration_scale=0.02, **kw)

    def test_conformant_variant_has_no_failure(self):
        checks = self.run_q2()
        failed = [(c.ca, c.name, c.measured, c.detail) for c in checks if c.status == FAIL]
        self.assertEqual(failed, [], failed)
        cas = {c.ca for c in checks}
        self.assertTrue({"CA-05", "CA-03", "CA-10", "CA-11", "CA-12", "CA-15", "CA-16", "CA-23", "CA-24", "CA-25", "CA-26", "CA-27"} <= cas)
        self.assertTrue((self.out / "q2.json").exists() and (self.out / "q2.md").exists())
        self.assertEqual([c.ca for c in read_checks(self.out / "q2.json")], [c.ca for c in checks])

    def test_q2_covers_drawcalls_and_conventions(self):
        self.assertEqual(q2.SCENARIOS["drawcalls"], (60, 10))
        checks = self.run_q2()
        names = [c.name for c in checks]
        self.assertTrue(any("drawcalls" in n and c.ca == "CA-28" for n, c in zip(names, checks)))
        self.assertTrue(any(n.startswith("warp par défaut du scénario drawcalls") for n in names))
        self.assertTrue(any(n.startswith("run.json.physics [path]") for n in names))
        self.assertFalse(any("hors centre" in n for n in names))  # rs : stars-offaxis.csv absent, non exigé
        for argv in self.out.glob("raw/*/argv.txt"):
            self.assertNotIn("--warp-years-per-s", argv.read_text(encoding="utf-8"))

    def test_q2_checks_offaxis_when_present(self):
        old = fake_env("ok", "rs", PANDORA_FAKE_OFFAXIS="1")  # le fake produit le fichier hors centre à la demande
        self.addCleanup(set_env, **old)
        checks = self.run_q2()
        self.assertEqual([c.status for c in checks if "hors centre" in c.name][:2], [PASS, "INFO"])
        self.assertEqual([c for c in checks if c.status == FAIL], [])

    def test_nonconformant_variant_fails_the_right_criteria(self):
        write(self.root, ".cargo/config.toml", '[build]\nrustflags=["-C","target-cpu=native"]\n')
        old = fake_env("jitter")
        self.addCleanup(set_env, **old)
        checks = self.run_q2()
        failed = {c.ca for c in checks if c.status == FAIL}
        self.assertIn("CA-05", failed)
        self.assertIn("CA-23", failed)
        self.assertNotIn("CA-24", failed)

    def test_gates_run_with_injected_runner(self):
        from harness.buildmeasure import Timed
        seen = []

        def fake(cmd, cwd, env=None):
            seen.append(cmd)
            return Timed(1.0, 0 if cmd[1] != "fmt" else 1, "fmt diff")

        checks = q2.run_gates("rs", self.root, run=fake)
        self.assertEqual([c.status for c in checks], [PASS, "SKIP", FAIL])
        self.assertEqual(seen[0], ["cargo", "nextest", "run", "--workspace", "--locked"])
        self.assertEqual(seen[2], ["cargo", "fmt", "--check"])
        slow = q2.run_gates("rs", self.root, run=lambda c, w, e=None: Timed(301.0, 0, ""))
        self.assertEqual(slow[0].status, FAIL)


class CampaignTests(unittest.TestCase):
    def setUp(self):
        self._old = fake_env("ok", "rs", PANDORA_FAKE_SPEED="100", PANDORA_FAKE_RUNTIME="1.3")
        self.addCleanup(set_env, **self._old)
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.d = Path(self.tmp.name)

    def campaign(self, only, **kw):
        return q3.run_q3(shared=SHARED, out_dir=self.d / "camp", roots={"rs": self.d, "cpp": self.d},
                         sims={v: tagged(FAKE_SIM, v) for v in ("rs", "cpp")}, apps={v: tagged(FAKE_APP, v) for v in ("rs", "cpp")},
                         only=only, reps=2, path_passes=2, rest_s=0.0, duration_scale=0.05,
                         sampler=lambda pid, name: {"vram": 2.0 ** 30, "ram": 2.0 ** 29}, **kw)

    def test_alternation_order(self):
        order = []
        q3.alternate(2, lambda v, i: order.append((v, i)))
        self.assertEqual(order, [("rs", 0), ("cpp", 0), ("rs", 1), ("cpp", 1)])

    def test_performance_steps_on_fake_variants(self):
        res = self.campaign(("ca13", "ca14", "path", "startup", "drawcalls"))
        for v in ("rs", "cpp"):
            failed = [(c.ca, c.name, c.measured) for c in res["checks"][v] if c.status == FAIL]
            self.assertEqual(failed, [], failed)
            p = res["perf"][v]
            self.assertAlmostEqual(p["yearsPerS_r1"], 100.0)
            self.assertAlmostEqual(p["yearsPerS_bench_6t"], 510.0)
            self.assertAlmostEqual(p["gpuMedianMs"], 1.8, places=3)
            self.assertAlmostEqual(p["submitMedianMs"], 1.2)
            cas = {c.ca for c in res["checks"][v]}
            self.assertTrue({"CA-13", "CA-14", "CA-20", "CA-21", "CA-28", "CA-30", "CA-31"} <= cas)
        self.assertTrue((self.d / "camp" / "campaign.json").exists())
        ts = [c for c in res["checks"]["rs"] if c.name.startswith("référence TS")][0]
        self.assertEqual(ts.status, "ALERT")  # pas de mesure TS du jour: signalé

    def test_stdout_stderr_kept_decades_and_stdev(self):
        res = self.campaign(("ca14", "path", "drawcalls"))
        for v in ("rs", "cpp"):
            for scn in ("path", "drawcalls"):
                self.assertTrue((self.d / "camp" / "raw" / f"{v}-{scn}-0" / "stdout.txt").exists())
                self.assertTrue((self.d / "camp" / "raw" / f"{v}-{scn}-0" / "stderr.txt").exists())
            dec = res["perf"][v]["gpuByDecade"]
            self.assertIn("0", dec)
            self.assertIn("total", dec["0"])
            self.assertEqual(set(res["perf"][v]["ca14"]), {"1", "2", "3", "6"})
            self.assertEqual(len(res["perf"][v]["ca14"]["6"]["yearsPerS"]), 2)

    def test_crashed_run_is_recorded_not_fatal(self):
        old = fake_env("crash", "rs")
        self.addCleanup(set_env, **old)
        res = self.campaign(("drawcalls",))
        names = [(c.ca, c.status) for c in res["checks"]["rs"]]
        self.assertIn(("CA-03", FAIL), names)

    def test_slow_variant_fails_perf_gates(self):
        old = fake_env("slow", "rs")
        self.addCleanup(set_env, **old)
        res = self.campaign(("ca13", "path"))
        failed = {c.ca for c in res["checks"]["rs"] if c.status == FAIL}
        self.assertTrue({"CA-13", "CA-20"} <= failed)


class Q4Tests(unittest.TestCase):
    def test_q4_end_to_end_and_ca40_gate(self):
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            logs = d / "log"
            logs.mkdir()
            rows = []
            for v, fails in (("rs", 1), ("cpp", 3)):
                for lot in agents.COMPARABLE_LOTS:
                    (logs / f"{v}-{lot}.jsonl").write_text("{}\n", encoding="utf-8")
                    rows.append(f"{lot},{v},a,m,2,10,{fails},5,2,0,0,1,0,1000,50,30,non,")
            metrics = d / "m.csv"
            metrics.write_text(HEADER + "\n" + "\n".join(rows) + "\n", encoding="utf-8")
            camp = d / "camp"
            camp.mkdir()
            perf = {v: {**BUILD, **PERF} for v in ("rs", "cpp")}
            (camp / "campaign.json").write_text(json.dumps({"perf": perf}), encoding="utf-8")
            for v in ("rs", "cpp"):
                write_results(camp, f"q3-{v}", [Check("CA-13", "x", PASS)])
                write_results(d / f"acc-{v}", "q2", [Check("CA-10", "x", PASS)])
            out = q4.run_q4(metrics, logs, {v: d / f"acc-{v}" / "q2.json" for v in ("rs", "cpp")}, camp, d / "res")
            dec = out["decision"]
            self.assertAlmostEqual(dec.ia, 2.8 ** 0.25, places=6)
            self.assertEqual(dec.notes["C1"], (5, 3))   # builds en échec (27+1)/(9+1) = 2.8, autres ratios 1 -> IA = 2.8^(1/4) = 1.29
            self.assertEqual(dec.elimination[0], "both-pass")
            self.assertTrue((d / "res" / "q4.json").exists())
            # CA-40 en échec: pas de décision
            (logs / "cpp-G5.jsonl").unlink()
            out2 = q4.run_q4(metrics, logs, {v: d / f"acc-{v}" / "q2.json" for v in ("rs", "cpp")}, camp, d / "res2")
            self.assertIsNone(out2["decision"])

    def test_q4_requires_measurements(self):
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            (d / "campaign.json").write_text(json.dumps({"perf": {"rs": {}, "cpp": {}}}), encoding="utf-8")
            (d / "m.csv").write_text(HEADER + "\n", encoding="utf-8")
            with self.assertRaisesRegex(HarnessError, "mesures manquantes"):
                q4.run_q4(d / "m.csv", d, {"rs": d / "a", "cpp": d / "b"}, d, d / "o")


class CliTests(unittest.TestCase):
    def test_help_and_exit_codes(self):
        cp = subprocess.run([sys.executable, str(CLI_PY), "q3", "--shared", "s", "--out", "o", "--rs-root", "a", "--cpp-root", "b",
                             "--rs-sim", "x", "--cpp-sim", "x", "--rs-app", "x", "--cpp-app", "x", "--dry-run"],
                            capture_output=True, text=True)
        self.assertEqual(cp.returncode, 0, cp.stderr)
        self.assertIn("alternance rs/cpp", cp.stdout)
        cp2 = subprocess.run([sys.executable, str(CLI_PY), "q3", "--shared", "s", "--out", "o", "--rs-root", "a", "--cpp-root", "b",
                              "--rs-sim", "x", "--cpp-sim", "x", "--rs-app", "x", "--cpp-app", "x", "--only", "bogus"],
                             capture_output=True, text=True)
        self.assertEqual(cp2.returncode, 2)
        self.assertIn("étapes inconnues", cp2.stderr)
        cp3 = subprocess.run([sys.executable, str(CLI_PY), "q9"], capture_output=True, text=True)
        self.assertEqual(cp3.returncode, 2)

    def test_q2_command_returns_1_on_failure(self):
        old = fake_env("ok", "rs")
        self.addCleanup(set_env, **old)
        with tempfile.TemporaryDirectory() as t:
            root = Path(t) / "rs"
            conformant_rs_root(root)
            write(root, ".cargo/config.toml", '[build]\nrustflags=["-Ctarget-feature=+fma"]\n')
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                rc = cli.main(["q2", "--variant", "rs", "--root", str(root), "--shared", str(SHARED), "--sim-exe", *FAKE_SIM,
                               "--out", str(Path(t) / "o"), "--skip-gates", "--r1-years", "100", "--bench-years", "2"])
            self.assertEqual(rc, 1)
            self.assertIn("D1 (rs)", buf.getvalue())


if __name__ == "__main__":
    unittest.main()
