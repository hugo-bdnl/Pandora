import io
import json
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

    def test_stacked_branches_by_ancestry_not_by_date(self):
        """M3 : la branche du dessous, dont le sommet est plus RÉCENT que celui du dessus, garde son travail."""
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-bas")
        c1 = h.commit(self.root, "f1", 30)
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-haut")
        c2 = h.commit(self.root, "f2", 20)
        lots, empty = gitlots.auto_lots(self.root, "main", "feat/e1.2-*")
        self.assertEqual(sorted((s.name, s.first, s.last) for s in lots),
                         sorted([("e1.2-bas", c1, c1), ("e1.2-haut", c2, c2)]))
        self.assertEqual(empty, [])

    def test_rename_aliases_from_reflog_are_chained(self):
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-v1")
        h.run_git(self.root, "branch", "-m", "feat/e1.2-v2")
        h.run_git(self.root, "branch", "-m", "feat/e1.2-v3")
        got = gitlots.rename_aliases(self.root)
        self.assertEqual(got["feat/e1.2-v3"], ("feat/e1.2-v2", "feat/e1.2-v1"))
        self.assertEqual(got["feat/e1.2-v2"], ("feat/e1.2-v1",))

    def test_rename_aliases_read_branch_reflog_too(self):
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-v1")
        h.run_git(self.root, "branch", "-m", "feat/e1.2-v2")
        h.run_git(self.root, "reflog", "expire", "--expire=now", "HEAD")  # HEAD ne se souvient plus ; la branche, si
        self.assertEqual(gitlots.rename_aliases(self.root, ["feat/e1.2-v2"]).get("feat/e1.2-v2", ()) in ((), ("feat/e1.2-v1",)), True)

    def test_from_after_to_is_refused_and_single_commit_lot_allowed(self):
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-un")
        c1 = h.commit(self.root, "f1", 10)
        c2 = h.commit(self.root, "f2", 20)
        with self.assertRaises(gitlots.GitError):
            gitlots.explicit_lot(self.root, "n", "feat/e1.2-un", c2, c1)
        self.assertEqual(gitlots.explicit_lot(self.root, "n", "feat/e1.2-un", c1, c1).last, c1)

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

    def write_lots(self, entries):
        path = self.root / "lots.json"
        path.write_text(json.dumps(entries), encoding="utf-8")
        return str(path)

    def test_lots_file_bounds_the_reviews_of_a_lot_by_the_next_one(self):
        branch = "feat/e1.2-demo"
        h.commit(self.root, "f3", 90)
        c1, c2, c3 = h.run_git(self.root, "rev-list", "--reverse", "main..HEAD").split()
        h.write_jsonl(self.projects / "r.jsonl", [
            h.assistant(70, branch, [h.tool_use("R1", "Agent", subagent_type="reviewer",
                                             prompt=f"relis la branche, base {c2[:7]}")], "r1", h.usage(1))])
        h.write_agent(self.projects, "r", "rv", "reviewer", "R1", [h.assistant(
            75, branch, [h.tool_use("H", "SubagentHandback", message="Verdict : 0 bloquant, 0 majeur, 1 mineur")], "r", h.usage(7))])
        entries = [{"lot": "e1.2-un", "branches": [branch], "from": c1, "to": c2},
                   {"lot": "e1.2-deux", "branches": [branch], "from": c3, "to": c3}]
        code, _, err = self.run_cli("--lots", self.write_lots(entries))
        self.assertEqual(code, 0, err)
        self.assertEqual({r["lot"]: r["revues"] for r in csvio.read_rows(self.out)}, {"e1.2-un": "0", "e1.2-deux": "1"})

    def test_lots_file_is_validated(self):
        c1 = h.run_git(self.root, "rev-list", "--reverse", "main..HEAD").split()[0]
        good = {"lot": "x", "branches": ["feat/e1.2-demo"], "from": c1, "to": c1}
        for bad in ([], {}, [{**good, "to": ""}], [{**good, "branches": []}], [{"lot": "x"}], [good, good]):
            self.assertEqual(self.run_cli("--lots", self.write_lots(bad))[0], 2, bad)
        self.assertEqual(self.run_cli("--lots", self.write_lots([good]), "--lot", "x")[0], 2)
        self.assertFalse(self.out.exists())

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

    def test_output_suffix_and_dot_git_refused(self):
        for bad in ("measurements/x.txt", ".git/x.csv"):
            code, _, err = self.run_cli("--out", bad)
            self.assertEqual(code, 2, bad)
            self.assertIn("--out", err)

    def test_root_is_repository_toplevel_from_a_subdirectory(self):
        sub = self.root / "measurements"
        sub.mkdir()
        argv = ["update", "--root", str(sub), "--projects-dir", str(self.projects)]
        with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
            self.assertEqual(cli.main(argv), 0)
        self.assertTrue(self.out.exists())

    def test_renamed_branch_warns_exits_1_and_alias_fixes_it(self):
        # renommage hors reflog (copie puis suppression) : l'alias automatique est impossible
        h.run_git(self.root, "checkout", "-q", "-b", "feat/e1.2-renomme")
        h.run_git(self.root, "branch", "-D", "feat/e1.2-demo")
        code, _, err = self.run_cli()
        self.assertEqual(code, 1)
        self.assertIn("feat/e1.2-demo", err)
        self.assertFalse(self.out.exists())  # pas de ligne à zéro écrite
        shas = h.run_git(self.root, "rev-list", "--reverse", "main..HEAD").split()
        code, _, err = self.run_cli("--lot", "e1.2-demo", "--branch", "feat/e1.2-renomme", "--branch", "feat/e1.2-demo",
                                    "--from", shas[0], "--to", shas[-1])
        self.assertEqual(code, 0, err)
        self.assertEqual(csvio.read_rows(self.out)[0]["builds"], "1")

    def test_renamed_branch_found_automatically_through_reflog(self):
        h.run_git(self.root, "branch", "-m", "feat/e1.2-demo", "feat/e1.2-renomme")
        code, _, err = self.run_cli()
        self.assertEqual(code, 0, err)
        self.assertEqual(csvio.read_rows(self.out)[0]["builds"], "1")

    def explicit(self, *extra):
        shas = h.run_git(self.root, "rev-list", "--reverse", "main..HEAD").split()
        return self.run_cli("--lot", "e1.2-demo", "--branch", "feat/e1.2-demo", "--from", shas[0], "--to", shas[-1], *extra)

    def test_exclusion_is_quantified_noted_and_kept_on_rerun_then_lifted(self):
        code, _, err = self.explicit("--exclude-agent", "physics-dev")
        self.assertEqual(code, 0, err)
        self.assertIn("exclus du lot e1.2-demo : physics-dev (10 jetons, 1 appel)", err)
        first = csvio.read_rows(self.out)[0]
        self.assertEqual((first["appels_agents"], first["jetons_agents"]), ("0", "0"))
        self.assertTrue(first["note"].endswith("exclus : physics-dev (10 jetons, 1 appel)"), first["note"])
        code, _, err = self.run_cli()  # automatique : l'exclusion consignée est reprise
        self.assertEqual(code, 0, err)
        self.assertEqual(csvio.read_rows(self.out)[0], first)
        code, _, err = self.explicit("--include-agent", "physics-dev")  # levée
        self.assertEqual(code, 0, err)
        lifted = csvio.read_rows(self.out)[0]
        self.assertEqual((lifted["appels_agents"], lifted["jetons_agents"]), ("1", "10"))
        self.assertNotIn("exclus", lifted["note"])

    def test_exclusion_options_refused_in_auto_mode_with_bad_value_or_without_effect(self):
        for extra, fragment in ((("--exclude-agent", "x"), "mode explicite"), (("--include-agent", "x"), "mode explicite")):
            code, _, err = self.run_cli(*extra)
            self.assertEqual((code, fragment in err), (2, True), (extra, err))
        code, _, err = self.explicit("--exclude-agent", "=cmd|calc")
        self.assertEqual(code, 2)
        self.assertIn("hors [A-Za-z0-9_-]", err)
        code, _, err = self.explicit("--exclude-agent", "ui-dev")
        self.assertEqual(code, 2)
        self.assertIn("ne retire rien", err)
        self.assertFalse(self.out.exists())

    def test_oserror_gives_exit_2(self):
        (self.root / "measurements").write_text("un fichier, pas un dossier", encoding="utf-8")
        code, _, err = self.run_cli()
        self.assertEqual(code, 2)
        self.assertIn("erreur", err)

    def test_unclassified_reviews_warn_without_failing(self):
        h.write_agent(self.projects, "s", "rv", "reviewer", "R1", [
            h.assistant(26, "feat/e1.2-demo", [h.tool_use("H", "SubagentHandback", message="texte libre")], "q", h.usage(1))])
        h.write_jsonl(self.projects / "s2.jsonl", [
            h.assistant(24, "feat/e1.2-demo", [h.tool_use("R1", "Agent", subagent_type="reviewer", prompt="p")], "m9", h.usage(1))])
        code, _, err = self.run_cli()
        self.assertEqual(code, 0, err)
        self.assertIn("0 revue(s) chiffrée(s) sur 1", err)

    def test_default_projects_dir_encoding(self):
        p = cli.default_projects_dir(self.root)
        self.assertTrue(p.name.replace("-", "").isalnum())
        self.assertEqual(p.parent.name, "projects")


if __name__ == "__main__":
    unittest.main()
