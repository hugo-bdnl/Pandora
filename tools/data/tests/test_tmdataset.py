import contextlib
import io
import json
import tempfile
import unittest
from unittest import mock
from pathlib import Path

from .. import cli, horizons, testmasses, tmdataset, tmformat
from ..testmasses import Candidate, Fetched

SOURCE_IDS = {"horizons": 1, "sbdb": 2}
NONGRAV_PARAMS = {
    "amrat_m2_per_kg": 0.0, "a1_au_per_d2": 4.0e-9, "a2_au_per_d2": 3.0e-10, "a3_au_per_d2": 0.0, "dt_d": 0.0,
    "model": {"aln": 0.1112620426, "nk": 4.6142, "nm": 2.15, "nn": 5.093, "r0_au": 2.808},
}
LIST_INFO = {"queried_utc": "2026-10-20", "sbq_signature_version": "1.0"}


def without_reference_requirement(test: unittest.TestCase) -> None:
    """Petits jeux de test sans 1P, 2P et Apophis avec paramètres A : l'exigence a ses propres tests (ReferenceObjectsTests).
    Le patch est retiré à la fin de chaque test (addCleanup) ; réutilisé par tools/package/test_make_portable.py."""
    patcher = mock.patch.object(tmdataset, "REFERENCE_DESIGNATIONS", ())
    patcher.start()
    test.addCleanup(patcher.stop)


def make_fetched(designation: str, kind: str, windows: list[tuple[float, float]], seed: float) -> Fetched:
    candidate = Candidate(designation, f"{designation} name", "pha" if kind == "asteroid" else "comet", kind, 12.5, False, None)
    grid = testmasses.asteroid_epoch_jds() if kind == "asteroid" else testmasses.comet_epoch_jds()
    days = [w0 + k for w0, w1 in windows for k in range(int(w1 - w0) + 1)]
    jds = sorted(set(grid) | set(days))
    epochs = [(jd, [seed + jd * 1e-3 + k for k in range(6)]) for jd in jds]
    return Fetched(candidate, "JPL#220", "2026-10-28", epochs, windows, 2459215.5, 3, "1.2")


def dataset(designations: tuple[str, ...] = ("433", "99942", "1P")) -> list[Fetched]:
    windows = {"99942": [(2462238.5, 2462242.5)]}
    return [
        make_fetched(d, "comet" if d.endswith("P") else "asteroid", windows.get(d, []), float(i))
        for i, d in enumerate(designations)
    ]


def tree_bytes(directory: Path) -> dict[str, bytes]:
    return {p.name: p.read_bytes() for p in sorted(directory.iterdir()) if p.is_file()}


class WriteDatasetTests(unittest.TestCase):
    def setUp(self) -> None:
        without_reference_requirement(self)

    def test_index_and_year_files_follow_adr_0019(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            tmdataset.write_dataset(dataset(), out, LIST_INFO, SOURCE_IDS, "sample")
            index = json.loads((out / "index.json").read_text(encoding="utf-8"))
            self.assertEqual(
                (index["set"], index["recipe_version"], index["horizons_api_version"]),
                ("sample", tmdataset.RECIPE_VERSION, "1.2"),
            )
            self.assertEqual(index["format"], "pandora-testmasses-index")
            self.assertEqual(index["version"], 3)
            self.assertEqual(sorted(index["files"]), [str(y) for y in range(1976, 2077)])
            self.assertEqual(index["objects"][1]["solution_epoch_jd_tdb"], 2459215.5)
            self.assertEqual([o["id"] for o in index["objects"]], [1 << 20, (1 << 20) + 1, (1 << 20) + 2])
            self.assertEqual(sorted(p.name for p in out.glob("*.json")), ["index.json"])
            for year, digest in index["files"].items():
                self.assertEqual(tmformat.sha256_hex((out / f"{year}.bin").read_bytes()), digest)
            apophis_2029 = tmformat.decode_year((out / "2029.bin").read_bytes()).objects[1]
            self.assertEqual(apophis_2029.id, (1 << 20) + 1)
            self.assertEqual(apophis_2029.source, SOURCE_IDS["horizons"])
            self.assertEqual(len(apophis_2029.states), 5 + 1 + 2)  # fenêtre, E_2029, E_2028 et E_2030 imposées
            self.assertEqual(apophis_2029.states[0][0], horizons.jd_to_tdb_s(testmasses.jd_july_2(2028)))

    def test_the_index_carries_the_non_gravitational_parameters_of_the_header(self) -> None:
        fetched = dataset()
        fetched[2].candidate.nongrav = NONGRAV_PARAMS
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            tmdataset.write_dataset(fetched, out, LIST_INFO, SOURCE_IDS, "sample")
            index = json.loads((out / "index.json").read_text(encoding="utf-8"))
            self.assertEqual([o["nongravitational"] for o in index["objects"]], [None, None, NONGRAV_PARAMS])
            tmdataset.verify_dataset(out, "sample")

    def test_same_input_gives_the_same_bytes(self) -> None:
        with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b:
            tmdataset.write_dataset(dataset(), Path(a), LIST_INFO, SOURCE_IDS, "full")
            tmdataset.write_dataset(dataset(), Path(b), LIST_INFO, SOURCE_IDS, "full")
            self.assertEqual(tree_bytes(Path(a)), tree_bytes(Path(b)))

    def test_a_bad_set_name_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(ValueError):
            tmdataset.write_dataset(dataset(), Path(tmp), LIST_INFO, SOURCE_IDS, "partial")


class VerifyTests(unittest.TestCase):
    def setUp(self) -> None:
        without_reference_requirement(self)
        self._tmp = tempfile.TemporaryDirectory()
        self.out = Path(self._tmp.name)
        tmdataset.write_dataset(dataset(), self.out, LIST_INFO, SOURCE_IDS, "sample")

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_a_consistent_dataset_passes(self) -> None:
        summary = tmdataset.verify_dataset(self.out, "sample")
        self.assertEqual((summary["objects"], summary["years"]), (3, 101))

    def test_each_inconsistency_is_reported(self) -> None:
        path = self.out / "2029.bin"
        good = path.read_bytes()
        path.write_bytes(good[:-1] + bytes([good[-1] ^ 1]))
        with self.assertRaisesRegex(tmdataset.DatasetError, "2029"):
            tmdataset.verify_dataset(self.out, "sample")
        path.write_bytes(good)
        tmdataset.verify_dataset(self.out, "sample")
        with self.assertRaisesRegex(tmdataset.DatasetError, "set"):
            tmdataset.verify_dataset(self.out, "full")
        (self.out / "2030.bin").unlink()
        with self.assertRaisesRegex(tmdataset.DatasetError, "2030"):
            tmdataset.verify_dataset(self.out, "sample")

    def test_a_year_file_from_another_generation_is_refused_even_if_valid(self) -> None:
        other = dataset()
        other[0].epochs[0][1][0] += 1.0
        with tempfile.TemporaryDirectory() as tmp:
            tmdataset.write_dataset(other, Path(tmp), LIST_INFO, SOURCE_IDS, "sample")
            (self.out / "1976.bin").write_bytes((Path(tmp) / "1976.bin").read_bytes())
        with self.assertRaisesRegex(tmdataset.DatasetError, "1976"):
            tmdataset.verify_dataset(self.out, "sample")

    def test_ids_must_match_the_index(self) -> None:
        index = json.loads((self.out / "index.json").read_text(encoding="utf-8"))
        index["objects"][0]["id"] += 5
        (self.out / "index.json").write_text(json.dumps(index), encoding="utf-8")
        with self.assertRaisesRegex(tmdataset.DatasetError, "id"):
            tmdataset.verify_dataset(self.out, "sample")


class IndexRulesParityTests(unittest.TestCase):
    """`verify` rejoue les règles du chargeur Rust (testmasses.rs) : éviter « 14 h d'extraction, verify OK, Rust refuse »."""

    def setUp(self) -> None:
        without_reference_requirement(self)

    def _mutations(self):
        def top(key, value):
            return lambda i: i.__setitem__(key, value)

        def nested(group, key, value):
            return lambda i: i[group].__setitem__(key, value)

        def obj(key, value, k=0):
            return lambda i: i["objects"][k].__setitem__(key, value)

        def file_key(old, new):
            def apply(i):
                i["files"][new] = i["files"].pop(old)
            return apply

        return {
            "api vide": top("horizons_api_version", ""),
            "recette 0": top("recipe_version", 0),
            "version d'index": top("version", 1),
            "date de liste": nested("list", "queried_utc", "bientot"),
            "date d'extraction": nested("extraction", "extracted_utc", "2026-1-1"),
            "signature sbq vide": nested("list", "sbq_signature_version", ""),
            "pas des comètes": nested("epochs", "comet_step_s", 0.0),
            "source non JPL": obj("horizons_source", "ORX_merged_DE424"),
            "date objet": obj("extracted_utc", "x"),
            "champ vide": obj("population", ""),
            "kind": obj("kind", "planet"),
            "id hors plage": obj("id", 5),
            "E_sol absent": lambda i: i["objects"][0].pop("solution_epoch_jd_tdb"),
            "fenêtre inversée": obj("windows", [[2.0, 1.0]]),
            "paramètres non gravitationnels incomplets": obj("nongravitational", {"a1_au_per_d2": 0.0}),
            "A2 non fini": obj("nongravitational", {**NONGRAV_PARAMS, "a2_au_per_d2": float("nan")}),
            "R0 nul": obj("nongravitational", {**NONGRAV_PARAMS, "model": {**NONGRAV_PARAMS["model"], "r0_au": 0.0}}),
            **{
                f"{key.upper()} négatif": obj(
                    "nongravitational", {**NONGRAV_PARAMS, "model": {**NONGRAV_PARAMS["model"], key: -1.0}}
                )
                for key in ("nk", "nm", "nn")
            },
            "GM invalide": obj("gm_m3_per_s2", {"value": -1.0, "source": 2, "origin": "x"}),
            "année +2029": file_key("2029", "+2029"),
            "année 02029": file_key("2029", "02029"),
            "année 2077": file_key("2076", "2077"),
            "année manquante": lambda i: i["files"].pop("2029"),
            "empreinte non hexadécimale": lambda i: i["files"].__setitem__("2029", "zz" * 32),
        }

    def test_each_rule_of_the_rust_loader_is_enforced_by_verify(self) -> None:
        for what, mutate in self._mutations().items():
            with self.subTest(what), tempfile.TemporaryDirectory() as tmp:
                out = Path(tmp)
                tmdataset.write_dataset(dataset(), out, LIST_INFO, SOURCE_IDS, "sample")
                index = json.loads((out / "index.json").read_text(encoding="utf-8"))
                mutate(index)
                (out / "index.json").write_text(json.dumps(index), encoding="utf-8")
                with self.assertRaises(tmdataset.DatasetError):
                    tmdataset.verify_dataset(out, "sample")


class ReferenceObjectsTests(unittest.TestCase):
    """1P, 2P et Apophis sont exigés avec leurs paramètres A (TOL-39), comme dans le chargeur Rust."""

    def _write(self, designations: tuple[str, ...], with_params: bool, out: Path) -> None:
        fetched = dataset(designations)
        if with_params:
            for f in fetched:
                f.candidate.nongrav = NONGRAV_PARAMS
        tmdataset.write_dataset(fetched, out, LIST_INFO, SOURCE_IDS, "sample")

    def test_a_complete_set_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            self._write(("1P", "2P", "99942"), True, Path(tmp))
            self.assertEqual(tmdataset.verify_dataset(Path(tmp), "sample")["objects"], 3)

    def test_a_missing_object_or_missing_a_parameters_is_refused(self) -> None:
        for designations, with_params, needle in [
            (("1P", "99942"), True, "2P absent"),
            (("2P", "99942"), True, "1P absent"),
            (("1P", "2P"), True, "99942 absent"),
            (("1P", "2P", "99942"), False, "sans paramètres"),
        ]:
            with self.subTest(needle), tempfile.TemporaryDirectory() as tmp:
                self._write(designations, with_params, Path(tmp))
                with self.assertRaisesRegex(tmdataset.DatasetError, needle):
                    tmdataset.verify_dataset(Path(tmp), "sample")


class PromoteTests(unittest.TestCase):
    def setUp(self) -> None:
        without_reference_requirement(self)

    def test_a_failure_between_the_two_renames_restores_the_previous_full_set(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            tmdataset.write_full(dataset(), root, LIST_INFO, SOURCE_IDS)
            full = root / "data" / "testmasses" / "full"
            before = tree_bytes(full)
            real = tmdataset._rename

            def failing(src: Path, dst: Path) -> None:
                if src.name == "full.tmp":
                    raise PermissionError("antivirus")
                real(src, dst)

            tmdataset._rename = failing
            try:
                with self.assertRaises(PermissionError):
                    tmdataset.write_full(dataset(("1", "2")), root, LIST_INFO, SOURCE_IDS)
            finally:
                tmdataset._rename = real
            self.assertEqual(tree_bytes(full), before)
            self.assertFalse((root / "data" / "testmasses" / "full.old").exists())

    def test_a_leftover_full_old_without_full_is_restored_at_the_next_start(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            tmdataset.write_full(dataset(), root, LIST_INFO, SOURCE_IDS)
            base = root / "data" / "testmasses"
            before = tree_bytes(base / "full")
            (base / "full").rename(base / "full.old")  # crash simulé entre les deux renommages
            broken = dataset(("1", "2"))
            broken[0].epochs[5] = (broken[0].epochs[5][0] + 0.25, broken[0].epochs[5][1])
            with self.assertRaises(tmformat.FormatError):
                tmdataset.write_full(broken, root, LIST_INFO, SOURCE_IDS)
            self.assertEqual(tree_bytes(base / "full"), before)
            self.assertFalse((base / "full.old").exists())


    def test_a_verified_temporary_set_replaces_full_and_the_manifest_is_written(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "data" / "testmasses" / "full").mkdir(parents=True)
            (root / "data" / "testmasses" / "full" / "old.txt").write_text("ancien")
            manifest = tmdataset.write_full(dataset(), root, LIST_INFO, SOURCE_IDS, ["9 : exclu"])
            full = root / "data" / "testmasses" / "full"
            self.assertFalse((full / "old.txt").exists())
            self.assertEqual((full / "exclusions.txt").read_text(encoding="utf-8"), "9 : exclu" + chr(10))
            self.assertFalse((root / "data" / "testmasses" / "full.tmp").exists())
            self.assertEqual(tmdataset.verify_dataset(full, "full")["objects"], 3)
            written = json.loads((root / tmdataset.MANIFEST_PATH).read_text(encoding="utf-8"))
            self.assertEqual(written, manifest)
            self.assertEqual(written["index_sha256"], tmformat.sha256_hex((full / "index.json").read_bytes()))
            self.assertEqual(len(written["files"]), 101)
            self.assertEqual((written["recipe_version"], written["objects"]), (tmdataset.RECIPE_VERSION, 3))
            tmdataset.verify_against_manifest(full, root / tmdataset.MANIFEST_PATH)
            (full / "2000.bin").write_bytes(b"x")
            with self.assertRaises(tmdataset.DatasetError):
                tmdataset.verify_against_manifest(full, root / tmdataset.MANIFEST_PATH)

    def test_a_failed_verification_never_leaves_a_set_named_full(self) -> None:
        broken = dataset()
        broken[0].epochs[5] = (broken[0].epochs[5][0] + 0.25, broken[0].epochs[5][1])  # pas un 00:00 TDB
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with self.assertRaises((tmformat.FormatError, tmdataset.DatasetError)):
                tmdataset.write_full(broken, root, LIST_INFO, SOURCE_IDS)
            self.assertFalse((root / "data" / "testmasses" / "full").exists())
            self.assertFalse((root / tmdataset.MANIFEST_PATH).exists())

    def test_the_sample_replaces_the_old_json_year_files(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            directory = root / "data" / "testmasses"
            directory.mkdir(parents=True)
            (directory / "2029.json").write_text("{}")
            (directory / "exclusions.txt").write_text("keep")
            tmdataset.write_sample(dataset(), root, LIST_INFO, SOURCE_IDS, ["x : y"])
            self.assertFalse((directory / "2029.json").exists())
            self.assertTrue((directory / "2029.bin").exists())
            self.assertEqual((directory / "exclusions.txt").read_text(encoding="utf-8"), "x : y\n")


class SubsetTests(unittest.TestCase):
    def _write(self, fetched: list[Fetched], name: str, set_name: str, root: Path) -> Path:
        out = root / name
        tmdataset.write_dataset(fetched, out, LIST_INFO, SOURCE_IDS, set_name)
        return out

    def test_a_sample_that_is_a_bitwise_subset_of_the_full_set_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            full = self._write(dataset(("1", "433", "99942", "1P", "2")), "full", "full", Path(tmp))
            # l'échantillon renumérote (ids 2^20..) et ne garde que 3 objets : comparaison par désignation
            sample = self._write(
                [make_fetched("99942", "asteroid", [(2462238.5, 2462242.5)], 2.0), make_fetched("1P", "comet", [], 3.0)],
                "sample", "sample", Path(tmp),
            )
            report = tmdataset.check_sample_subset(sample, full)
            self.assertEqual(report["objects"], 2)

    def test_any_difference_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            full = self._write(dataset(("1", "433", "99942", "1P", "2")), "full", "full", root)
            different = make_fetched("433", "asteroid", [], 1.0)
            different.epochs[10][1][4] += 1e-9
            sample = self._write([different], "sample", "sample", root)
            with self.assertRaisesRegex(tmdataset.DatasetError, "433"):
                tmdataset.check_sample_subset(sample, full)
            absent = self._write([make_fetched("999", "asteroid", [], 0.0)], "sample2", "sample", root)
            with self.assertRaisesRegex(tmdataset.DatasetError, "999"):
                tmdataset.check_sample_subset(absent, full)


class CliTests(unittest.TestCase):
    def test_offline_mode_fails_loudly_on_a_cache_miss_instead_of_excluding_objects(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "data").mkdir()
            (root / "data" / "sources.json").write_text(
                json.dumps([{"key": "jpl-horizons", "id": 1}, {"key": "jpl-sbdb", "id": 2}]), encoding="utf-8"
            )
            with self.assertRaises(cli.OfflineMiss):
                cli.main(["testmasses", "--sample", "--offline", "--root", str(root)])

    def test_per_population_without_sample_is_refused(self) -> None:
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertEqual(cli.main(["testmasses", "--per-population", "3"]), 2)
        self.assertIn("--sample", err.getvalue())

    def test_dump_prints_a_bin_file_as_text(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            tmdataset.write_dataset(dataset(), out, LIST_INFO, SOURCE_IDS, "sample")
            buffer = io.StringIO()
            with contextlib.redirect_stdout(buffer):
                code = cli.main(["dump", str(out / "2029.bin"), "--object", str((1 << 20) + 1)])
            self.assertEqual(code, 0)
            text = buffer.getvalue()
            self.assertIn("year 2029", text)
            self.assertIn(f"object {(1 << 20) + 1}  source 1  states 8", text)
            self.assertNotIn(f"object {1 << 20}  ", text)

    def test_dump_of_a_corrupted_file_fails_with_a_clear_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "x.bin"
            path.write_bytes(b"not a bin file at all" * 10)
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                self.assertEqual(cli.main(["dump", str(path)]), 2)
            self.assertIn("magie", err.getvalue())


if __name__ == "__main__":
    unittest.main()
