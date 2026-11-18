import hashlib
import json
import os
import tempfile
import unittest
from pathlib import Path

from package import make_portable as mp
from data import tmdataset
from data.tests.test_tmdataset import LIST_INFO, SOURCE_IDS, dataset, without_reference_requirement
from harness.tests.helpers import rm


def fake_run_factory(root: Path, tree_default="pandora-app\n└── clap\n", tree_prof="pandora-app\n└── tracy-client v0.19.0\n",
                     exe=b"stub", demo="ok"):
    """`demo` : "ok" (fichier + résumé valides), "no-file", "fail" (code de sortie 1, rechargement), "bad-sha", "bad-set"."""
    calls = []

    def run(cmd, cwd):
        calls.append(cmd)
        if "game" in cmd and "demo" in cmd:
            if demo == "fail":
                raise mp.PackageError("cargo run: code 1: la partie ne se recharge pas à l'identique (hachage D7 différent)")
            save = Path(cmd[cmd.index("--out") + 1])
            body = b"save-bytes"
            if demo != "no-file":
                save.parent.mkdir(parents=True, exist_ok=True)
                save.write_bytes(body)
            return json.dumps({"schema": "pandora-game-demo/1", "file": str(save), "bytes": len(body),
                               "file_sha256": "0" * 64 if demo == "bad-sha" else hashlib.sha256(body).hexdigest(),
                               "test_mass_set": "sample" if demo == "bad-set" else "full", "present_tdb_s": 1.0,
                               "state_hash": "ab" * 32, "warnings": []})
        if cmd[:2] == ["cargo", "tree"]:
            return tree_prof if "profiling" in cmd else tree_default
        out = root / "target" / "release" / mp.EXE
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(exe)
        return ""
    return run, calls


class PackageCase(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.out = Path(tempfile.mkdtemp(prefix="harness-test-"))
        self.addCleanup(rm, self.root)
        self.addCleanup(rm, self.out)
        (self.root / "assets" / "textures").mkdir(parents=True)
        (self.root / "assets" / "textures" / "a.webp").write_bytes(b"x")
        (self.root / "assets" / "LICENSES.md").write_text(
            "| File | Content | Licence |\n|---|---|---|\n| `assets/textures/a.webp` | tex | CC BY 4.0 |\n", encoding="utf-8")
        (self.root / "data").mkdir()
        (self.root / "data" / "sources.json").write_text("{}", encoding="utf-8")
        (self.root / "data" / "bodies").mkdir()
        (self.root / "data" / "ephemeris").mkdir()
        self.verified = []
        self.noverify = lambda full, manifest: self.verified.append((full, manifest))   # jeu complet : tests dédiés plus bas


class PortableTest(PackageCase):
    def test_builds_expected_layout_and_zip(self):
        run, calls = fake_run_factory(self.root)
        folder = mp.make_portable(self.root, self.out, "9.9.9", run=run, verify_full=self.noverify)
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
            mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)

    def test_positive_control_failure_is_detected(self):
        run, _ = fake_run_factory(self.root, tree_prof="pandora-app\n")
        with self.assertRaisesRegex(mp.PackageError, "contrôle positif"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)

    def test_tracy_string_in_exe_fails(self):   # m10
        run, _ = fake_run_factory(self.root, exe=b"abc Tracy_client def")
        with self.assertRaisesRegex(mp.PackageError, "tracy"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)

    def test_unlisted_asset_fails(self):
        (self.root / "assets" / "textures" / "b.webp").write_bytes(b"y")
        run, _ = fake_run_factory(self.root)
        with self.assertRaisesRegex(mp.PackageError, "b.webp"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)

    def test_empty_licence_column_fails(self):   # m8
        (self.root / "assets" / "LICENSES.md").write_text("| `assets/textures/a.webp` | tex |  |\n", encoding="utf-8")
        run, _ = fake_run_factory(self.root)
        with self.assertRaisesRegex(mp.PackageError, "a.webp"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)

    def test_glob_covers_its_segment_only(self):   # W1 : convention ENF-14
        (self.root / "assets" / "textures" / "b.webp").write_bytes(b"y")
        (self.root / "assets" / "LICENSES.md").write_text("| `assets/textures/*.webp` | tex | CC BY 4.0 |\n", encoding="utf-8")
        self.assertEqual(mp.missing_licenses(self.root / "assets"), [])
        (self.root / "assets" / "textures" / "sub").mkdir()
        (self.root / "assets" / "textures" / "sub" / "c.webp").write_bytes(b"z")
        self.assertEqual(mp.missing_licenses(self.root / "assets"), ["textures/sub/c.webp"])

    def test_path_relative_to_assets_is_not_an_entry(self):   # W1 : chemins depuis la racine du dépôt
        (self.root / "assets" / "LICENSES.md").write_text("| `textures/a.webp` | tex | CC BY 4.0 |\n", encoding="utf-8")
        self.assertEqual(mp.missing_licenses(self.root / "assets"), ["textures/a.webp"])

    def test_path_only_mentioned_in_prose_is_not_a_licence(self):   # m8
        (self.root / "assets" / "LICENSES.md").write_text("voir `assets/textures/a.webp` plus bas\n", encoding="utf-8")
        run, _ = fake_run_factory(self.root)
        with self.assertRaises(mp.PackageError):
            mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)

    def test_missing_data_gives_skeleton_without_zip(self):   # M9
        rm(self.root / "data")
        run, _ = fake_run_factory(self.root)
        with self.assertRaisesRegex(mp.PackageError, "data"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)
        folder = mp.make_portable(self.root, self.out, "1.0.0", allow_missing_data=True, run=run, verify_full=self.noverify)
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
                mp.make_portable(self.root, self.out, v, run=run, verify_full=self.noverify)
        self.assertTrue(victim.exists())

    def test_out_under_assets_or_data_rejected(self):   # M8
        run, _ = fake_run_factory(self.root)
        for sub in ("assets", "data"):
            with self.assertRaisesRegex(mp.PackageError, "refusé"):
                mp.make_portable(self.root, self.root / sub / "out", "1.0.0", run=run, verify_full=self.noverify)

    def test_symlink_in_assets_rejected(self):   # m9
        try:
            os.symlink(self.root / "data", self.root / "assets" / "lnk", target_is_directory=True)
        except (OSError, NotImplementedError):
            self.skipTest("création de lien symbolique impossible sur ce poste")
        run, _ = fake_run_factory(self.root)
        with self.assertRaisesRegex(mp.PackageError, "liens symboliques"):
            mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)

    def test_verify_full_is_called_on_source_and_on_the_copy_with_the_versioned_manifest(self):
        run, _ = fake_run_factory(self.root)
        folder = mp.make_portable(self.root, self.out, "1.0.0", zip_it=False, run=run, verify_full=self.noverify)
        manifest = self.root / tmdataset.MANIFEST_PATH
        self.assertEqual(self.verified, [(self.root / "data" / "testmasses" / "full", manifest),
                                         (folder / "data" / "testmasses" / "full", manifest)])

    def test_missing_required_data_entries_fail(self):
        run, _ = fake_run_factory(self.root)
        for name in mp.REQUIRED_DATA:
            victim = self.root / "data" / name
            saved = victim.read_bytes() if victim.is_file() else None
            rm(victim) if victim.is_dir() else victim.unlink()
            with self.assertRaisesRegex(mp.PackageError, name):
                mp.make_portable(self.root, self.out, "1.0.0", run=run, verify_full=self.noverify)
            victim.write_bytes(saved) if saved is not None else victim.mkdir()

    def test_copy_has_full_but_not_the_sample_and_keeps_core_data(self):
        tm = self.root / "data" / "testmasses"
        (tm / "full").mkdir(parents=True)
        (tm / "full" / "index.json").write_text("{}", encoding="utf-8")
        for stray in ("index.json", "2000.bin", "exclusions.txt"):
            (tm / stray).write_bytes(b"sample")
        for tmpdir in ("full.tmp", "full.old"):
            (tm / tmpdir).mkdir()
            (tm / tmpdir / "x").write_bytes(b"x")
        run, _ = fake_run_factory(self.root)
        folder = mp.make_portable(self.root, self.out, "1.0.0", zip_it=False, run=run, verify_full=self.noverify)
        self.assertEqual(sorted(p.name for p in (folder / "data" / "testmasses").iterdir()), ["full"])
        self.assertTrue((folder / "data" / "testmasses" / "full" / "index.json").is_file())
        for name in mp.REQUIRED_DATA:
            self.assertTrue((folder / "data" / name).exists(), name)

    def test_lab_binary_in_folder_is_rejected(self):
        run, _ = fake_run_factory(self.root)
        folder = mp.make_portable(self.root, self.out, "1.0.0", zip_it=False, run=run, verify_full=self.noverify)
        (folder / "assets" / "pandora-lab.exe").write_bytes(b"")
        with self.assertRaisesRegex(mp.PackageError, "mesure"):
            mp.verify_layout(folder)


class DemoGameTest(PackageCase):   # U4k, k3 (W-13, étape 2c)
    def _build(self, **kw):
        run, calls = fake_run_factory(self.root, **kw)
        try:
            return mp.make_portable(self.root, self.out, "1.0.0", zip_it=False, run=run, verify_full=self.noverify)
        finally:
            self.calls = calls

    def test_make_portable_generates_and_checks_the_demo_game(self):
        folder = self._build()
        demo = [c for c in self.calls if "game" in c and "demo" in c]
        self.assertEqual(len(demo), 1)
        cmd = demo[0]
        self.assertEqual(cmd[:6], ["cargo", "run", "--release", "--locked", "-p", "pandora-sim-cli"])
        self.assertEqual(cmd[cmd.index("--set") + 1], "full")
        self.assertEqual(Path(cmd[cmd.index("--out") + 1]), self.root.joinpath(*mp.DEMO_SAVE))
        self.assertLess(self.calls.index(cmd), [i for i, c in enumerate(self.calls) if c[1] == "build"][0])
        self.assertEqual((folder.joinpath(*mp.DEMO_SAVE)).read_bytes(), b"save-bytes")
        self.assertEqual({p.name for p in folder.iterdir()}, {mp.EXE, "data", "assets"})

    def test_reload_failure_stops_the_packaging(self):
        with self.assertRaisesRegex(mp.PackageError, "recharge"):
            self._build(demo="fail")
        self.assertFalse([c for c in self.calls if c[1] == "build"])
        self.assertEqual(list(self.out.iterdir()), [])

    def test_missing_demo_file_stops_the_packaging(self):
        with self.assertRaisesRegex(mp.PackageError, "partie de démo absente"):
            self._build(demo="no-file")
        self.assertFalse([c for c in self.calls if c[1] == "build"])

    def test_stale_demo_file_is_not_accepted(self):
        stale = self.root.joinpath(*mp.DEMO_SAVE)
        stale.parent.mkdir(parents=True)
        stale.write_bytes(b"old")
        with self.assertRaisesRegex(mp.PackageError, "partie de démo absente"):
            self._build(demo="no-file")

    def test_summary_mismatch_stops_the_packaging(self):
        with self.assertRaisesRegex(mp.PackageError, "SHA-256"):
            self._build(demo="bad-sha")
        with self.assertRaisesRegex(mp.PackageError, "jeu de masses-tests"):
            self._build(demo="bad-set")

    def test_unreadable_summary_is_rejected(self):
        save = self.root.joinpath(*mp.DEMO_SAVE)
        save.parent.mkdir(parents=True)
        save.write_bytes(b"x")
        for text in ("", "pas du json", "{}", '{"schema": "autre/1"}'):
            with self.assertRaises(mp.PackageError, msg=text):
                mp.check_demo_game(save, text)


class FullSetGateTest(PackageCase):
    """ADR-0019 point 5 : vérification réelle (tmdataset.verify_against_manifest), sans simulation du contrôle."""

    def setUp(self):
        super().setUp()
        without_reference_requirement(self)
        self.run_fn, self.calls = fake_run_factory(self.root)
        self.full = self.root / "data" / "testmasses" / "full"

    def _generate_full(self):
        tmdataset.write_full(dataset(), self.root, LIST_INFO, SOURCE_IDS)

    def _build(self):
        return mp.make_portable(self.root, self.out, "1.0.0", zip_it=False, run=self.run_fn)

    def test_full_absent_fails_before_any_build_and_names_the_cause(self):
        with self.assertRaisesRegex(mp.PackageError, "jeu complet.*absent"):
            self._build()
        self.assertEqual(self.calls, [])
        self.assertEqual(list(self.out.iterdir()), [])

    def test_sample_alone_is_not_a_fallback(self):
        tm = self.root / "data" / "testmasses"
        tmdataset.write_dataset(dataset(), tm, LIST_INFO, SOURCE_IDS, "sample")
        with self.assertRaisesRegex(mp.PackageError, "absent"):
            self._build()

    def test_full_without_versioned_manifest_fails(self):
        self._generate_full()
        (self.root / tmdataset.MANIFEST_PATH).unlink()
        with self.assertRaisesRegex(mp.PackageError, "manifeste"):
            self._build()

    def test_full_from_another_generation_differs_from_manifest(self):
        self._generate_full()
        manifest = self.root / tmdataset.MANIFEST_PATH
        kept = manifest.read_text(encoding="utf-8")
        rm(self.full)
        tmdataset.write_full(dataset(("433", "99942", "1P", "4179")), self.root, LIST_INFO, SOURCE_IDS)   # autre jeu, valide
        manifest.write_text(kept, encoding="utf-8")   # le manifeste versionné décrit l'ancienne génération
        with self.assertRaisesRegex(mp.PackageError, "diffère du manifeste"):
            self._build()
        self.assertEqual(self.calls, [])

    def test_manifest_with_wrong_object_count_year_or_sha_fails(self):
        import json
        self._generate_full()
        manifest = self.root / tmdataset.MANIFEST_PATH
        good = json.loads(manifest.read_text(encoding="utf-8"))
        edits = {"objects": lambda m: m.update(objects=10000), "years": lambda m: m.update(years=100),
                 "index_sha256": lambda m: m.update(index_sha256="0" * 64),
                 "files": lambda m: m["files"].update({"2000": "0" * 64})}
        for key, edit in edits.items():
            m = json.loads(json.dumps(good))
            edit(m)
            manifest.write_text(json.dumps(m), encoding="utf-8")
            with self.assertRaisesRegex(mp.PackageError, "manifeste", msg=key):
                self._build()
        self.assertEqual(self.calls, [])

    def test_tampered_bin_fails(self):
        self._generate_full()
        (self.full / "2000.bin").write_bytes(b"x")
        with self.assertRaisesRegex(mp.PackageError, "2000.bin|manifeste"):
            self._build()

    def test_missing_bin_fails(self):
        self._generate_full()
        (self.full / "2000.bin").unlink()
        with self.assertRaises(mp.PackageError):
            self._build()

    def test_conforming_full_builds_and_the_copy_is_identical(self):
        self._generate_full()
        (self.root / "data" / "testmasses" / "index.json").write_text("sample", encoding="utf-8")   # échantillon : exclu
        folder = self._build()
        copied = folder / "data" / "testmasses"
        self.assertEqual([p.name for p in copied.iterdir()], ["full"])
        tmdataset.verify_against_manifest(copied / "full", self.root / tmdataset.MANIFEST_PATH)
        self.assertEqual({p.name: p.read_bytes() for p in copied.joinpath("full").iterdir()},
                         {p.name: p.read_bytes() for p in self.full.iterdir()})

    def test_cli_exit_code_is_1_when_full_is_missing(self):
        import contextlib
        import io
        err = io.StringIO()
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
            rc = mp.main(["--root", str(self.root), "--out", str(self.out), "--version", "1.0.0", "--no-zip"])
        self.assertEqual(rc, 1)
        self.assertIn("jeu complet", err.getvalue())


if __name__ == "__main__":
    unittest.main()
