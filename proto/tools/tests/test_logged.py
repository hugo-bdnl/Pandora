import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import logged  # noqa: E402

PY = sys.executable


def run(root, *, cmd, variant="rs", lot="T0", agent="qa", kind="run"):
    argv = ["--variant", variant, "--lot", lot, "--agent", agent, "--kind", kind, "--", *cmd]
    return logged.main(argv, root=root)


class AnalyzeTests(unittest.TestCase):
    def test_rustc_errors_and_warnings(self):
        text = ("warning: unused variable: `x`\n"
                "error[E0308]: mismatched types\n"
                "error: could not compile `sim` (lib) due to 1 previous error\n"
                "warning: `sim` (lib) generated 1 warning\n")
        r = logged.analyze_output(text)
        self.assertEqual(r["errors"], 1)
        self.assertEqual(r["warnings"], 1)
        self.assertEqual(r["first_error"], "error[E0308]: mismatched types")

    def test_msvc(self):
        text = ("a.cpp(3): error C2065: 'x': undeclared identifier\n"
                "a.cpp(4): warning C4100: unreferenced\n"
                "a.obj : error LNK2019: unresolved external\n"
                "fatal error C1083: cannot open include file\n")
        r = logged.analyze_output(text)
        self.assertEqual(r["errors"], 3)
        self.assertEqual(r["warnings"], 1)

    def test_test_failures(self):
        text = ("        FAIL [   0.1s] sim tests::a\n"
                "test b::c ... FAILED\n"
                "FAILED:\n"
                "  3 - foo (Failed)\n")
        self.assertEqual(logged.analyze_output(text)["errors"], 4)

    def test_clean_output(self):
        r = logged.analyze_output("Python 3.12.10\nall good\n")
        self.assertEqual(r, {"errors": 0, "warnings": 0, "first_error": ""})

    def test_first_error_truncated_and_ansi_stripped(self):
        r = logged.analyze_output("\x1b[31merror: " + "x" * 500 + "\x1b[0m\n")
        self.assertEqual(len(r["first_error"]), 300)
        self.assertTrue(r["first_error"].startswith("error: xx"))

    def test_empty(self):
        self.assertEqual(logged.analyze_output("")["errors"], 0)


class EnvTests(unittest.TestCase):
    def test_rs_sets_cargo_target_dir(self):
        root = Path("/r")
        env = logged.build_env("rs", "physics-dev", root, base={})
        self.assertEqual(env["PANDORA_AGENT"], "physics-dev")
        self.assertEqual(Path(env["CARGO_TARGET_DIR"]),
                         root / "proto" / "rs" / "target" / "physics-dev")

    def test_cpp_has_no_cargo_dir(self):
        env = logged.build_env("cpp", "a", Path("/r"), base={})
        self.assertNotIn("CARGO_TARGET_DIR", env)
        self.assertEqual(env["PANDORA_AGENT"], "a")


class MainTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.root = Path(self._tmp.name)
        self.addCleanup(self._tmp.cleanup)

    def records(self, name="rs-T0.jsonl"):
        p = self.root / "proto" / "results" / "agent-log" / name
        return [json.loads(line) for line in p.read_text(encoding="utf-8").splitlines()]

    def test_success_record(self):
        code = run(self.root, cmd=[PY, "-c", "print('hello')"])
        self.assertEqual(code, 0)
        (rec,) = self.records()
        self.assertEqual(rec["exit_code"], 0)
        self.assertEqual(rec["kind"], "run")
        self.assertEqual(rec["variant"], "rs")
        self.assertEqual(rec["lot"], "T0")
        self.assertEqual(rec["agent"], "qa")
        self.assertEqual(rec["errors"], 0)
        self.assertIsInstance(rec["duration_s"], float)
        self.assertRegex(rec["ts_start"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$")
        self.assertIn("print", rec["command"])

    def test_exit_code_propagated_and_failure_logged(self):
        code = run(self.root, kind="build",
                   cmd=[PY, "-c", "import sys; print('error[E0001]: boom'); sys.exit(7)"])
        self.assertEqual(code, 7)
        (rec,) = self.records()
        self.assertEqual(rec["exit_code"], 7)
        self.assertEqual(rec["errors"], 1)
        self.assertEqual(rec["first_error"], "error[E0001]: boom")

    def test_stderr_captured(self):
        run(self.root, cmd=[PY, "-c", "import sys; sys.stderr.write('error: on stderr\\n')"])
        self.assertEqual(self.records()[0]["errors"], 1)

    def test_missing_executable_logged(self):
        code = run(self.root, cmd=["definitely-not-a-real-binary-xyz"])
        self.assertEqual(code, 127)
        (rec,) = self.records()
        self.assertEqual(rec["exit_code"], 127)
        self.assertGreaterEqual(rec["errors"], 1)

    def test_appends_and_separate_files_per_lot(self):
        run(self.root, cmd=[PY, "-c", "pass"])
        run(self.root, cmd=[PY, "-c", "pass"])
        run(self.root, lot="T1", variant="cpp", cmd=[PY, "-c", "pass"])
        self.assertEqual(len(self.records()), 2)
        self.assertEqual(len(self.records("cpp-T1.jsonl")), 1)

    def test_env_passed_to_child(self):
        code_src = ("import os, sys; "
                    "ok = os.environ['PANDORA_AGENT'] == 'ag1' and "
                    "os.environ['CARGO_TARGET_DIR'].replace(chr(92), '/').endswith('proto/rs/target/ag1'); "
                    "sys.exit(0 if ok else 3)")
        self.assertEqual(run(self.root, agent="ag1", cmd=[PY, "-c", code_src]), 0)

    def test_cwd_defaults_to_variant_dir(self):
        vdir = self.root / "proto" / "rs"
        vdir.mkdir(parents=True)
        src = "import os, sys; sys.exit(0 if os.path.samefile(os.getcwd(), sys.argv[1]) else 4)"
        self.assertEqual(run(self.root, cmd=[PY, "-c", src, str(vdir)]), 0)

    def test_args_with_dashes_pass_through(self):
        src = "import sys; sys.exit(0 if sys.argv[1:] == ['--x', '-y'] else 5)"
        self.assertEqual(run(self.root, cmd=[PY, "-c", src, "--x", "-y"]), 0)

    def test_invalid_inputs_rejected(self):
        base = ["--variant", "rs", "--lot", "a", "--agent", "b", "--kind", "run"]
        bad_cases = [
            ["--variant", "go", "--lot", "a", "--agent", "b", "--kind", "run", "--", "x"],
            ["--variant", "rs", "--lot", "../x", "--agent", "b", "--kind", "run", "--", "x"],
            ["--variant", "rs", "--lot", "a", "--agent", "b", "--kind", "zzz", "--", "x"],
            base,
        ]
        for bad in bad_cases:
            with self.subTest(bad=bad), self.assertRaises(SystemExit) as cm:
                logged.main(bad, root=self.root)
            self.assertNotEqual(cm.exception.code, 0)
        self.assertFalse((self.root / "proto" / "results").exists())


class CliTests(unittest.TestCase):
    def test_subprocess_exit_code(self):
        script = Path(logged.__file__)
        log = logged.repo_root() / "proto" / "results" / "agent-log" / "cpp-CLI.jsonl"
        self.addCleanup(lambda: log.unlink(missing_ok=True))
        with tempfile.TemporaryDirectory() as d:
            r = subprocess.run([PY, str(script), "--variant", "cpp", "--lot", "CLI",
                                "--agent", "t", "--kind", "run", "--cwd", d,
                                "--", PY, "-c", "import sys; sys.exit(3)"])
        self.assertEqual(r.returncode, 3)
        self.assertTrue(log.exists())


if __name__ == "__main__":
    unittest.main()
