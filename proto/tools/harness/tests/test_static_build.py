"""Contrôles statiques D1-D3, comptage de lignes, dépendances, `unsafe`, mesures de build (commandes factices)."""
import json
import sys
import tempfile
import unittest
from pathlib import Path

from harness import buildmeasure, loc, staticchecks
from harness.errors import HarnessError
from harness.results import FAIL, PASS


def write(root: Path, rel: str, text: str) -> None:
    p = root / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text, encoding="utf-8")


CLIPPY_OK = ('disallowed-methods = [\n' + "".join(
    f'  {{ path = "f64::{n}", reason = "D3" }},\n' for n in (*staticchecks.CLIPPY_REQUIRED, *staticchecks.CLIPPY_EXTRA)) + ']\n')


class RustStaticTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def test_flags_clean(self):
        write(self.root, ".cargo/config.toml", "[build]\n# target-cpu=native mentionné en commentaire seulement\n[term]\ncolor='auto'\n")
        write(self.root, "Cargo.toml", "[workspace]\nmembers=[]\n[profile.release]\nopt-level=3\n")
        self.assertEqual([c.status for c in staticchecks.check_rs_flags(self.root)], [PASS, PASS])

    def test_target_cpu_native_fails_d1_and_d2(self):
        write(self.root, ".cargo/config.toml", '[build]\nrustflags = ["-C", "target-cpu=native"]\n')
        d1, d2 = staticchecks.check_rs_flags(self.root)
        self.assertEqual((d1.status, d2.status), (FAIL, FAIL))
        self.assertIn("target-cpu=native", d1.detail)

    def test_target_feature_fma_fails_d1_only(self):
        write(self.root, ".cargo/config.toml", '[target.x86_64-pc-windows-msvc]\nrustflags = ["-Ctarget-feature=+fma"]\n')
        d1, d2 = staticchecks.check_rs_flags(self.root)
        self.assertEqual((d1.status, d2.status), (FAIL, PASS))

    def test_invalid_toml_fails(self):
        write(self.root, ".cargo/config.toml", "[build\n")
        self.assertEqual(staticchecks.check_rs_flags(self.root)[0].status, FAIL)

    def test_d3_clippy_and_calls(self):
        write(self.root, "clippy.toml", CLIPPY_OK)
        write(self.root, "crates/sim/src/lib.rs", "pub fn f(x: f64) -> f64 { x.sqrt() + libm::pow(x, 2.0) } // x.sin() commentaire\n")
        c1, c2 = staticchecks.check_rs_d3(self.root)
        self.assertEqual((c1.status, c2.status), (PASS, PASS))
        write(self.root, "crates/procgen/src/lib.rs", "pub fn g(x: f64) -> f64 { x.powf(1.5) }\n")
        write(self.root, "crates/sim/src/ok.rs", "pub fn h(x: f64) -> f64 { x.sin() } // qa-allow-d3 garde FMA\n")
        c1, c2 = staticchecks.check_rs_d3(self.root)
        self.assertEqual(c2.status, FAIL)
        self.assertIn("procgen/src/lib.rs:1", c2.detail)
        self.assertNotIn("ok.rs", c2.detail)

    def test_d3_incomplete_clippy(self):
        write(self.root, "clippy.toml", 'disallowed-methods = [{ path = "f64::powf" }, "f64::exp"]\n')
        write(self.root, "crates/sim/src/lib.rs", "")
        c1, _ = staticchecks.check_rs_d3(self.root)
        self.assertEqual(c1.status, FAIL)
        self.assertIn("mul_add", c1.measured)

    def test_unsafe_rules(self):
        write(self.root, "crates/sim/src/lib.rs", "#![forbid(unsafe_code)]\npub fn a() {}\n")
        write(self.root, "crates/render/src/lib.rs", "pub mod hal_trap;\n")
        write(self.root, "crates/render/src/hal_trap.rs", "pub fn t() { unsafe { } }\n")
        a, b = staticchecks.check_rs_unsafe(self.root)
        self.assertEqual((a.status, b.status), (PASS, PASS))
        write(self.root, "crates/app/src/main.rs", "fn main() {}\n")  # forbid manquant
        write(self.root, "crates/render/src/other.rs", "fn x() { unsafe { } } // unsafe en commentaire\n")
        a, b = staticchecks.check_rs_unsafe(self.root)
        self.assertEqual((a.status, b.status), (FAIL, FAIL))
        self.assertIn("app/src/main.rs", a.detail)
        self.assertIn("other.rs", b.detail)

    def test_unsafe_ignores_comments_strings_and_unsafe_code(self):
        write(self.root, "crates/sim/src/lib.rs",
              '#![forbid(unsafe_code)]\n// unsafe\n/* unsafe /* nested unsafe */ */\nfn s() -> &\'static str { "unsafe" }\n')
        self.assertEqual(loc.count_unsafe_rs(self.root)["total"], 0)


class CppStaticTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def cc(self, *cmds):
        entries = [{"directory": "x", "file": f"src/f{i}.cpp", "command": c} for i, c in enumerate(cmds)]
        p = self.root / "compile_commands.json"
        p.write_text(json.dumps(entries), encoding="utf-8")
        return p

    def test_flags_ok(self):
        p = self.cc("cl /nologo /W4 /fp:precise /c f0.cpp", "cl /fp:strict /fp:precise /c f1.cpp")
        self.assertEqual([c.status for c in staticchecks.check_cpp_flags(p)], [PASS, PASS])

    def test_fp_fast_and_missing_precise(self):
        p = self.cc("cl /fp:fast /c f0.cpp", "cl /W4 /c f1.cpp")
        d1, d2 = staticchecks.check_cpp_flags(p)
        self.assertEqual((d1.status, d2.status), (FAIL, PASS))
        self.assertIn("f1.cpp: /fp:(absent)", d1.detail)

    def test_fp_contract_and_avx2(self):
        d1, d2 = staticchecks.check_cpp_flags(self.cc("cl /fp:precise /fp:contract /arch:AVX2 /c f0.cpp"))
        self.assertEqual((d1.status, d2.status), (FAIL, FAIL))

    def test_vcpkg_sources_ignored_and_empty_fails(self):
        entries = [{"directory": "x", "file": "vcpkg_installed/x/y.cpp", "command": "cl /fp:fast"}]
        p = self.root / "cc.json"
        p.write_text(json.dumps(entries), encoding="utf-8")
        self.assertEqual(staticchecks.check_cpp_flags(p)[0].status, FAIL)  # aucune unité du projet

    def test_d3_search(self):
        write(self.root, "sim/ias15.cpp", "double f(double x){ return std::sqrt(x) + det_math::pow(x,2.0); } // std::sin(x)\n"
                                         'const char* s = "std::exp(1)";\n')
        write(self.root, "sim/det_math/pow.cpp", "double pow(double x, double y) { return x; }\n")
        self.assertEqual(staticchecks.check_cpp_d3(self.root).status, PASS)
        write(self.root, "procgen/gen.cpp", "double g(double x){ return std::cbrt(x); }\n")
        write(self.root, "sim/m.cpp", "double h(double a,double b,double c){ return fma(a,b,c) + obj.log(1); }\n")
        c = staticchecks.check_cpp_d3(self.root)
        self.assertEqual(c.status, FAIL)
        self.assertIn("gen.cpp:1", c.detail)
        self.assertIn("m.cpp:1", c.detail)
        self.assertEqual(c.measured, "2 appel(s)")


class LocAndDepsTests(unittest.TestCase):
    def test_count_loc_non_blank_same_rules_both_languages(self):
        with tempfile.TemporaryDirectory() as t:
            r = Path(t)
            write(r, "src/a.rs", "fn a() {}\n\n  \n// c\nfn b() {}\n")          # 3 non vides (commentaire compté)
            write(r, "src/a.cpp", "int a(){}\n\n// c\nint b(){}\n")               # 3
            write(r, "src/s.wgsl", "x\ny\n")
            write(r, "tests/t.rs", "t\n")
            write(r, "third_party/musl/m.cpp", "m\nm\n")
            write(r, "target/skip.rs", "zzz\n")
            write(r, "build/skip.cpp", "zzz\n")
            write(r, "CMakeLists.txt", "project()\n")
            res = loc.count_loc(r)
        self.assertEqual(res["byLanguage"], {"rust": 4, "cpp": 5, "shader": 2, "build": 1})
        self.assertEqual(res["byClass"], {"product": 8, "tests": 1, "thirdParty": 2})
        self.assertEqual(res["codeTotal"], 11)

    def test_cargo_tree_dedup(self):
        text = ("pandora-sim v0.1.0 (C:\\w\\crates\\sim-cli)\nserde v1.0.200\nserde_derive v1.0.200 (proc-macro)\n"
                "pandora-sim-core v0.1.0 (C:\\w\\crates\\sim)\nserde v1.0.200 (*)\nlibm v0.2.8\nserde v1.0.201\n")
        r = loc.count_deps_rs(text)
        self.assertEqual((r["external"], r["workspaceCrates"]), (4, 2))

    def test_vcpkg_ports(self):
        with tempfile.TemporaryDirectory() as t:
            info = Path(t) / "vcpkg" / "info"
            info.mkdir(parents=True)
            for n in ("glm_1.0.1_x64-windows.list", "glm_1.0.1_x64-windows.list", "vcpkg-cmake_1_x64-windows.list",
                      "imgui_1.91_x64-windows.list"):
                (info / n).write_text("", encoding="utf-8")
            r = loc.count_ports_vcpkg(t)
        self.assertEqual((r["ports"], r["withoutHelperPorts"]), (3, 2))

    def test_binary_sizes(self):
        with tempfile.TemporaryDirectory() as t:
            (Path(t) / "a.exe").write_bytes(b"x" * 10)
            (Path(t) / "b.dll").write_bytes(b"x" * 5)
            self.assertEqual(loc.binary_sizes(t)["totalBytes"], 15)
            (Path(t) / "app").mkdir()
            (Path(t) / "app" / "pandora-proto.exe").write_bytes(b"x" * 100)
            (Path(t) / "app" / "coords-tests.exe").write_bytes(b"x" * 1000)
            self.assertEqual(loc.binary_sizes(t)["totalBytes"], 15)
            self.assertEqual(loc.binary_sizes(t, recursive=True)["totalBytes"], 115)


class BuildMeasureTests(unittest.TestCase):
    def test_plans_are_inspectable(self):
        rs = buildmeasure.rs_plan("proto/rs", ["sim", "app"], "D:/t")
        self.assertEqual(rs.clean_project, [["cargo", "clean", "--release", "-p", "sim"], ["cargo", "clean", "--release", "-p", "app"]])
        self.assertEqual(rs.test, ["cargo", "nextest", "run", "--workspace", "--locked"])
        cpp = buildmeasure.cpp_plan("proto/cpp", "proto/cpp/build/qa-release")
        self.assertIn("--target", cpp.clean_project[0])
        self.assertEqual(cpp.build[:4], ["cmd", "/c", r".\x.cmd", "cmake"])
        self.assertEqual(cpp.test[-3:], [r".\x.cmd", "workflow", "dev"])

    def test_timed_median_and_failure(self):
        t = buildmeasure.run_timed([sys.executable, "-c", "import time; time.sleep(0.2)"], ".")
        self.assertTrue(0.15 < t.seconds < 3 and t.returncode == 0)
        res = buildmeasure.repeat_median(3, lambda i: buildmeasure.Timed(float(i + 1), 0, ""))
        self.assertEqual(res["medianS"], 2.0)
        with self.assertRaises(HarnessError):
            buildmeasure.repeat_median(2, lambda i: buildmeasure.Timed(1.0, 1, "boom"))

    def test_incremental_touches_then_restores_file(self):
        with tempfile.TemporaryDirectory() as t:
            f = Path(t) / "ias15.rs"
            f.write_bytes(b"fn main() {}\r\n")
            seen = []
            plan = buildmeasure.BuildPlan(t, [], ["build"], [], ["test"], {})

            def fake_run(cmd, cwd, env=None):
                seen.append(f.read_bytes())
                return buildmeasure.Timed(1.0, 0, "")

            res = buildmeasure.measure_incremental(plan, f, 2, run=fake_run)
            self.assertEqual(f.read_bytes(), b"fn main() {}\r\n")
            self.assertEqual(len(seen), 2)
            self.assertTrue(all(s.startswith(b"fn main() {}\r\n") and b"// qa-incremental-touch" in s for s in seen))
            self.assertNotEqual(seen[0], seen[1])
            self.assertEqual(res["medianS"], 1.0)

    def test_incremental_restores_on_failure(self):
        with tempfile.TemporaryDirectory() as t:
            f = Path(t) / "ias15.cpp"
            f.write_bytes(b"x")
            plan = buildmeasure.BuildPlan(t, [], ["build"], [], ["test"], {})
            with self.assertRaises(HarnessError):
                buildmeasure.measure_incremental(plan, f, 1, run=lambda *a, **k: buildmeasure.Timed(1.0, 1, "err"))
            self.assertEqual(f.read_bytes(), b"x")

    def test_clean_build_times_only_build_step(self):
        calls = []

        def fake_run(cmd, cwd, env=None):
            calls.append(cmd[0])
            return buildmeasure.Timed(7.0 if cmd[0] == "build" else 99.0, 0, "")

        plan = buildmeasure.BuildPlan(".", [["clean"]], ["build"], [["cleanall"]], ["test"], {})
        res = buildmeasure.measure_clean_build(plan, 2, run=fake_run)
        self.assertEqual(res["runsS"], [7.0, 7.0])
        self.assertEqual(calls, ["clean", "build", "clean", "build"])

    def test_find_integrator_unique(self):
        with tempfile.TemporaryDirectory() as t:
            write(Path(t), "crates/sim/src/ias15.rs", "")
            write(Path(t), "target/x/ias15.rs", "")
            self.assertEqual(buildmeasure.find_integrator(t, "ias15.rs").name, "ias15.rs")
            write(Path(t), "crates/other/ias15.rs", "")
            with self.assertRaises(HarnessError):
                buildmeasure.find_integrator(t, "ias15.rs")


if __name__ == "__main__":
    unittest.main()


class CppGateCommandsTests(unittest.TestCase):
    def test_cmd_lines_are_short_and_use_dot_backslash(self):
        import tempfile
        from pathlib import Path
        from harness import q2
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for i in range(400):
                (root / f"module_with_a_long_name_{i:04d}.cpp").write_text("int x;\n")
            (root / "third_party").mkdir()
            (root / "third_party" / "skip.cpp").write_text("int y;\n")
            g = q2.gate_commands("cpp", root, None)
        cmds = g["CA-01"] + g["CA-02"]
        self.assertTrue(all(c[:3] == ["cmd", "/c", r".\x.cmd"] for c in cmds))
        self.assertTrue(all(len(" ".join(c)) < 8000 for c in cmds))
        self.assertGreater(len(g["CA-02"]), 2)
        self.assertFalse(any("third_party" in a for c in cmds for a in c))
