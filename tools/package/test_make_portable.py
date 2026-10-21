import os
import tempfile
import unittest
from pathlib import Path

from package import make_portable as mp
from harness.tests.helpers import rm


def fake_run_factory(root: Path, tree_default="pandora-app\n└── clap\n", tree_prof="pandora-app\n└── tracy-client v0.19.0\n",
                     exe=b"stub"):
    calls = []

    def run(cmd, cwd):
        calls.append(cmd)
        if cmd[:2] == ["cargo", "tree"]:
            return tree_prof if "profiling" in cmd else tree_default
        out = root / "target" / "release" / mp.EXE
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(exe)
        return ""
    return run, calls


class PortableTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.out = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, self.root)
        self.addCleanup(rm, self.out)
        (self.root / "assets" / "textures").mkdir(parents=True)
        (self.root / "assets" / "textures" / "a.webp").write_bytes(b"x")
        (self.root / "assets" / "LICENSES.md").write_text(
            "| File | Content | Licence |\n|---|---|---|\n| `textures/a.webp` | tex | CC BY 4.0 |\n", encoding="utf-8")
        (self.root / "data").mkdir()
        (self.root / "data" / "sources.json").write_text("{}", encoding="utf-8")

    def test_builds_expected_layout_and_zip(self):
        run, calls = fake_run_factory(self.root)
        folder = mp.make_portable(self.root, self.out, "9.9.9", run=run)
        self.assertEqual({p.name for p in folder.iterdir()}, {mp.EXE, "data", "assets"})
        self.assertTrue((self.out / "Pandora-9.9.9.zip").is_file())
        build = [c for c in calls if c[1] == "build"][0]
        self.assertIn("--release", build)
        self.assertNotIn("profiling", build)
        self.assertEqual(build[build.index("--target-dir") + 1], str(self.root / "target"))   # M2
        self.assertFalse((folder / "user").exists())

    def test_tracy_in_delivered_tree_fails(self):
        run, _ = fake_run_factory(self.root, tree_default="pandora-app\n└── tracy-client v0.19.0\n")
        with self.assertRaisesRegex(mp.PackageError, "tracy-client présent"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run)

    def test_positive_control_failure_is_detected(self):
        run, _ = fake_run_factory(self.root, tree_prof="pandora-app\n")
        with self.assertRaisesRegex(mp.PackageError, "contrôle positif"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run)

    def test_tracy_string_in_exe_fails(self):   # m10
        run, _ = fake_run_factory(self.root, exe=b"abc Tracy_client def")
        with self.assertRaisesRegex(mp.PackageError, "tracy"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run)

    def test_unlisted_asset_fails(self):
        (self.root / "assets" / "textures" / "b.webp").write_bytes(b"y")
        run, _ = fake_run_factory(self.root)
        with self.assertRaisesRegex(mp.PackageError, "b.webp"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run)

    def test_empty_licence_column_fails(self):   # m8
        (self.root / "assets" / "LICENSES.md").write_text("| `textures/a.webp` | tex |  |\n", encoding="utf-8")
        run, _ = fake_run_factory(self.root)
        with self.assertRaisesRegex(mp.PackageError, "a.webp"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run)

    def test_path_only_mentioned_in_prose_is_not_a_licence(self):   # m8
        (self.root / "assets" / "LICENSES.md").write_text("voir `textures/a.webp` plus bas\n", encoding="utf-8")
        run, _ = fake_run_factory(self.root)
        with self.assertRaises(mp.PackageError):
            mp.make_portable(self.root, self.out, "1.0.0", run=run)

    def test_missing_data_gives_skeleton_without_zip(self):   # M9
        rm(self.root / "data")
        run, _ = fake_run_factory(self.root)
        with self.assertRaisesRegex(mp.PackageError, "data"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run)
        folder = mp.make_portable(self.root, self.out, "1.0.0", allow_missing_data=True, run=run)
        self.assertTrue(folder.name.endswith("-squelette"))
        self.assertTrue((folder / "data").is_dir())
        self.assertEqual(list(self.out.glob("*.zip")), [])

    def test_missing_data_warns_on_stderr(self):   # M9
        import contextlib
        import io
        rm(self.root / "data")
        (self.root / "target" / "release").mkdir(parents=True)
        err = io.StringIO()
        orig = mp._run
        mp._run = lambda cmd, cwd: (fake_run_factory(self.root)[0])(cmd, cwd)
        try:
            with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
                rc = mp.main(["--root", str(self.root), "--out", str(self.out), "--version", "1.0.0", "--allow-missing-data"])
        finally:
            mp._run = orig
        self.assertEqual(rc, 0)
        self.assertIn("SQUELETTE", err.getvalue())

    def test_malicious_version_rejected(self):   # M8
        run, _ = fake_run_factory(self.root)
        victim = self.out / "keep"
        victim.mkdir()
        for v in ("1/../../..", "..", "1.0", "1.0.0/x", ""):
            with self.assertRaisesRegex(mp.PackageError, "version invalide"):
                mp.make_portable(self.root, self.out, v, run=run)
        self.assertTrue(victim.exists())

    def test_out_under_assets_or_data_rejected(self):   # M8
        run, _ = fake_run_factory(self.root)
        for sub in ("assets", "data"):
            with self.assertRaisesRegex(mp.PackageError, "refusé"):
                mp.make_portable(self.root, self.root / sub / "out", "1.0.0", run=run)

    def test_symlink_in_assets_rejected(self):   # m9
        try:
            os.symlink(self.root / "data", self.root / "assets" / "lnk", target_is_directory=True)
        except (OSError, NotImplementedError):
            self.skipTest("création de lien symbolique impossible sur ce poste")
        run, _ = fake_run_factory(self.root)
        with self.assertRaisesRegex(mp.PackageError, "liens symboliques"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run)

    def test_lab_binary_in_folder_is_rejected(self):
        run, _ = fake_run_factory(self.root)
        folder = mp.make_portable(self.root, self.out, "1.0.0", zip_it=False, run=run)
        (folder / "assets" / "pandora-lab.exe").write_bytes(b"")
        with self.assertRaisesRegex(mp.PackageError, "mesure"):
            mp.verify_layout(folder)


if __name__ == "__main__":
    unittest.main()
