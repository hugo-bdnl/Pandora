import io
import unittest
from contextlib import redirect_stderr, redirect_stdout

from agent_metrics import cli, csvio, gitlots, metrics
from agent_metrics.tests import helpers as h


def row(lot, **kw):
    base = {c: None for c in metrics.COLUMNS}
    base.update(lot=lot, appels_agents=1, note="agents : x x1")
    base.update(kw)
    return base


class CsvTest(unittest.TestCase):
    def test_none_becomes_empty_and_roundtrips(self):
        path = h.tmpdir() / "out" / "m.csv"
        csvio.update(path, [row("a")])
        rows = csvio.read_rows(path)
        self.assertEqual((rows[0]["lot"], rows[0]["defauts_majeurs"], rows[0]["appels_agents"]), ("a", "", "1"))

    def test_replace_in_place_append_new_keep_others(self):
        path = h.tmpdir() / "m.csv"
        csvio.update(path, [row("a"), row("b")])
        csvio.update(path, [row("c"), row("a", appels_agents=9)])
        got = [(r["lot"], r["appels_agents"]) for r in csvio.read_rows(path)]
        self.assertEqual(got, [("a", "9"), ("b", "1"), ("c", "1")])

    def test_idempotent(self):
        path = h.tmpdir() / "m.csv"
        first = csvio.update(path, [row("a")])
        self.assertEqual(csvio.update(path, [row("a")]), first)
        self.assertEqual(path.read_text(encoding="utf-8"), first)

    def test_foreign_header_refused_and_file_untouched(self):
        path = h.tmpdir() / "m.csv"
        path.write_text("lot,autre\nx,1\n", encoding="utf-8")
        with self.assertRaises(csvio.CsvError):
            csvio.update(path, [row("a")])
        self.assertEqual(path.read_text(encoding="utf-8"), "lot,autre\nx,1\n")

    def test_note_with_comma_is_quoted(self):
        text = csvio.render([{k: str(v or "") for k, v in row("a", note="agents : a x1, b x2").items()}])
        self.assertIn('"agents : a x1, b x2"', text)


@unittest.skipUnless(h.git_available(), "git requis")
class GitLotsTest(unittest.TestCase):
    def setUp(self):
        self.root = h.tmpdir()
        h.init_repo(self.root)
        self.base = h.commit(self.root, "base", 0)

    def test_auto_lots_claim_commits_once_and_skip_empty_branches(self):
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-un")
        c1 = h.commit(self.root, "f1", 10)
        c2 = h.commit(self.root, "f2", 20)
        h.run_git(self.root, "branch", "feat/e1.2-vide")  # même sommet que « un », nom plus grand : rien de propre
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-deux")
        c3 = h.commit(self.root, "f3", 30)
        lots, empty = gitlots.auto_lots(self.root, "main", "feat/e1.2-*")
        self.assertEqual([(s.name, s.first, s.last) for s in lots], [("e1.2-un", c1, c2), ("e1.2-deux", c3, c3)])
        self.assertEqual(empty, ["feat/e1.2-vide"])

    def test_window_runs_from_parent_commit_to_last_commit(self):
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-un")
        c1 = h.commit(self.root, "f1", 10)
        c2 = h.commit(self.root, "f2", 20)
        spec = gitlots.explicit_lot(self.root, "n", "feat/e1.2-un", c1[:7], c2[:7])
        start, end = gitlots.window_of(self.root, spec)
        self.assertEqual((start, end), (h.at(0), h.at(20)))

    def test_root_commit_window_starts_at_epoch(self):
        spec = gitlots.explicit_lot(self.root, "n", "main", self.base, self.base)
        self.assertEqual(gitlots.window_of(self.root, spec)[0], gitlots.EPOCH)

    def test_unknown_revision_is_an_error(self):
        with self.assertRaises(gitlots.GitError):
            gitlots.explicit_lot(self.root, "n", "main", "deadbeef", "deadbeef")


@unittest.skipUnless(h.git_available(), "git requis")
class CliTest(unittest.TestCase):
    def setUp(self):
        self.root = h.tmpdir()
        h.init_repo(self.root)
        h.commit(self.root, "base", 0)
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-demo")
        h.commit(self.root, "f1", 10)
        h.commit(self.root, "f2", 50)
        self.projects = h.tmpdir()
        main = [
            h.assistant(20, "feat/e1.2-demo", [h.tool_use("A1", "Agent", subagent_type="physics-dev", prompt=h.SECRET)],
                        "m1", h.usage(10, 20)),
            h.assistant(30, "feat/e1.2-demo", [h.tool_use("B1", "Bash", command="cargo build --locked")], "m2", h.usage(1, 1)),
            h.result(31, "feat/e1.2-demo", "B1", "could not compile " + h.SECRET, is_error=True),
        ]
        h.write_jsonl(self.projects / "s.jsonl", main)
        h.write_agent(self.projects, "s", "pd", "physics-dev", "A1",
                      [h.assistant(25, "w", [h.tool_use("C", "Read", file_path=h.SECRET)], "p", h.usage(5, 5))])
        self.out = self.root / "measurements" / "agent-metrics-e1.2.csv"

    def run_cli(self, *extra):
        argv = ["update", "--root", str(self.root), "--projects-dir", str(self.projects), *extra]
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = cli.main(argv)
        return code, out.getvalue(), err.getvalue()

    def test_auto_mode_writes_one_line_without_any_content(self):
        code, out, err = self.run_cli()
        self.assertEqual(code, 0, err)
        text = self.out.read_text(encoding="utf-8")
        rows = csvio.read_rows(self.out)
        self.assertEqual(len(rows), 1)
        r = rows[0]
        self.assertEqual((r["lot"], r["appels_agents"], r["builds"], r["builds_echec"], r["appels_outils"]),
                         ("e1.2-demo", "1", "1", "1", "2"))
        self.assertEqual((r["jetons_agents"], r["jetons_session"]), ("10", "32"))
        self.assertNotIn(h.SECRET, text + out + err)

    def test_explicit_lot_equals_auto_row_and_rerun_is_idempotent(self):
        self.run_cli()
        auto = self.out.read_text(encoding="utf-8")
        shas = h.run_git(self.root, "rev-list", "--reverse", "main..HEAD").split()
        code, _, err = self.run_cli("--lot", "e1.2-demo", "--branch", "feat/e1.2-demo", "--from", shas[0], "--to", shas[-1])
        self.assertEqual(code, 0, err)
        self.assertEqual(self.out.read_text(encoding="utf-8"), auto)

    def test_dry_run_prints_and_writes_nothing(self):
        code, out, _ = self.run_cli("--dry-run")
        self.assertEqual(code, 0)
        self.assertIn("e1.2-demo", out)
        self.assertFalse(self.out.exists())

    def test_output_outside_repository_is_refused(self):
        code, _, err = self.run_cli("--out", str(h.tmpdir() / "x.csv"))
        self.assertEqual(code, 2)
        self.assertIn("dans le dépôt", err)

    def test_partial_explicit_arguments_refused(self):
        code, _, err = self.run_cli("--lot", "x")
        self.assertEqual(code, 2)
        self.assertIn("vont ensemble", err)

    def test_missing_projects_dir_is_an_error(self):
        self.projects = self.projects / "absent"
        code, _, err = self.run_cli()
        self.assertEqual(code, 2)
        self.assertIn("introuvable", err)

    def test_no_branch_matches_is_an_error(self):
        code, _, err = self.run_cli("--pattern", "feat/rien-*")
        self.assertEqual(code, 2)
        self.assertIn("aucun lot", err)

    def test_default_projects_dir_encoding(self):
        p = cli.default_projects_dir(self.root)
        self.assertTrue(p.name.replace("-", "").isalnum())
        self.assertEqual(p.parent.name, "projects")


if __name__ == "__main__":
    unittest.main()
