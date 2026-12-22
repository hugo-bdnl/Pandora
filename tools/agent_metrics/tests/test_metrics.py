import unittest
from pathlib import Path

from agent_metrics import metrics, transcripts
from agent_metrics.tests import helpers as h

BR = "feat/e1.2-x"


def build_corpus(projects: Path) -> metrics.Corpus:
    mains, agents = transcripts.discover(projects)
    return metrics.Corpus([transcripts.parse_file(p) for p in mains],
                          [(af, transcripts.parse_file(af.path)) for af in agents])


def make_projects() -> Path:
    """Fenêtre du lot : minutes 10 (exclu) à 60 (inclus), branche BR."""
    p = h.tmpdir()
    main = [
        # avant la fenêtre : ignoré
        h.assistant(5, BR, [h.tool_use("old", "Bash", command="cargo build --locked")], "m0", h.usage(100, 100)),
        h.result(5.1, BR, "old", "ok"),
        # dans la fenêtre : un même message écrit sur deux lignes (blocs différents, même usage)
        h.assistant(20, BR, [h.tool_use("A1", "Agent", subagent_type="physics-dev", description="d", prompt=h.SECRET)],
                    "m1", h.usage(10, 20, 30, 1000)),
        h.assistant(20.1, BR, [h.tool_use("A2", "Agent", subagent_type="reviewer", prompt="p"),
                               h.tool_use("A3", "Agent", subagent_type="astrophysicist", prompt="p")],
                    "m1", h.usage(10, 25, 30, 1000)),
        h.result(20.2, BR, "A1", "async_launched"),
        h.result(20.3, BR, "A2", "async_launched"),
        h.result(20.4, BR, "A3", "Error: classifier", is_error=True),  # lancement refusé : pas un appel
        h.assistant(30, BR, [h.tool_use("B1", "Bash", command="cargo nextest run -p x --locked"),
                             h.tool_use("B2", "Bash", command="cd x && cargo build -p y --locked"),
                             h.tool_use("B3", "Bash", command="cargo clippy --workspace"),
                             h.tool_use("B4", "Bash", command="ls -la"),
                             h.tool_use("M1", "mcp__ccd_turn__wrap_up"),
                             h.tool_use("S1", "SendMessage", to="a", message="m")],
                    "m2", h.usage(1, 2, 3, 4)),
        h.result(30.1, BR, "B1", f"Summary [1s] 10 tests run: 9 passed, 1 failed\n{h.SECRET}", is_error=True),
        h.result(30.2, BR, "B2", "error: could not compile `y`", is_error=True),
        h.result(30.3, BR, "B3", "Finished", is_error=False),
        h.result(30.4, BR, "B4", "x"),
        # autre branche, même fenêtre : ignoré
        h.assistant(40, "main", [h.tool_use("O1", "Bash", command="cargo build")], "m3", h.usage(500, 500)),
        # après la fenêtre : ignoré
        h.assistant(70, BR, [h.tool_use("L1", "Bash", command="cargo build")], "m4", h.usage(900, 900)),
    ]
    h.write_jsonl(p / "s1.jsonl", main)
    # sous-agent lancé depuis BR mais exécuté dans un worktree (autre branche dans ses propres enregistrements)
    h.write_agent(p, "s1", "pd123456789", "physics-dev", "A1", [
        h.assistant(21, "worktree-agent-1", [h.tool_use("C1", "Bash", command="cargo test -p z"),
                                             h.tool_use("C2", "Read", file_path="f")], "p1", h.usage(100, 200, 300, 5000)),
        h.result(21.1, "worktree-agent-1", "C1", "test result: FAILED. 1 passed; 1 failed", is_error=True),
        h.assistant(22, "worktree-agent-1", [], "p2", h.usage(50, 50, 0, 7000)),
    ])
    h.write_agent(p, "s1", "rv", "reviewer", "A2", [
        h.assistant(25, "worktree-agent-2", [h.tool_use("H1", "SubagentHandback",
                                                        message="Verdict : 0 bloquant, 1 majeur, 2 mineurs.")],
                    "r1", h.usage(10, 10, 10, 10)),
    ])
    return p


WIN = metrics.LotWindow("e1.2-x", (BR,), h.at(10), h.at(60), "abc1234")


class ComputeRowTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.row = metrics.compute_row(WIN, build_corpus(make_projects()))

    def test_agent_calls_exclude_refused_launch(self):
        self.assertEqual(self.row["appels_agents"], 2)  # A1, A2 ; A3 en erreur écarté
        self.assertEqual(self.row["appels_continuation"], 1)

    def test_tool_calls_exclude_plumbing_and_outside_window_or_branch(self):
        # main : B1 B2 B3 B4 = 4 ; sous-agents : C1 C2 = 2 ; M1 (mcp__ccd_), S1, Agent exclus
        self.assertEqual(self.row["appels_outils"], 6)

    def test_builds_and_failures(self):
        self.assertEqual(self.row["builds"], 4)          # B1 B2 B3 + C1
        self.assertEqual(self.row["builds_echec"], 1)    # B2 seul : B1 et C1 sont des échecs de TESTS
        self.assertEqual(self.row["runs_tests_echec"], 2)  # B1 (nextest), C1 (libtest)

    def test_tokens_dedupe_message_ids_and_split_session_from_agents(self):
        # session : m1 (une fois : 10+20/25 max=25, +30) = 65, m2 = 1+2+3 = 6 -> 71
        self.assertEqual(self.row["jetons_session"], 10 + 25 + 30 + 1 + 2 + 3)
        # agents : p1 = 600, p2 = 100, r1 = 30 -> 730 ; cache lu : 5000 + 7000 + 10
        self.assertEqual(self.row["jetons_agents"], 600 + 100 + 30)
        self.assertEqual(self.row["jetons_cache_lecture_agents"], 12010)

    def test_worktree_subagent_follows_launcher_branch(self):
        # branche « worktree-agent-* » hors motif : repli sur la branche du lanceur ; autre lot : rien
        other = metrics.LotWindow("autre", ("feat/e1.2-autre",), h.at(10), h.at(60), "x")
        row = metrics.compute_row(other, build_corpus(make_projects()))
        self.assertEqual((row["appels_agents"], row["jetons_agents"], row["builds"]), (0, 0, 0))

    def test_parallel_lots_subagent_in_distinct_worktree_counts_on_its_own_branch(self):
        """B1 : un agent lancé depuis le lot A, qui travaille dans un worktree distinct sur la branche du lot B, compte pour B."""
        p = h.tmpdir()
        A, B = "feat/e1.2-a", "feat/e1.2-b"
        h.write_jsonl(p / "s.jsonl", [
            h.assistant(20, A, [h.tool_use("L1", "Agent", subagent_type="render-dev", prompt="p")], "m1", h.usage(1, 1)),
        ])
        h.write_agent(p, "s", "rd", "render-dev", "L1", [
            h.assistant(21, B, [h.tool_use("C1", "Bash", command="cargo build -p r")], "r1", h.usage(100, 100), cwd=h.WORKTREE_CWD),
            h.assistant(22, A, [h.tool_use("C2", "Bash", command="cargo test -p q")], "r2", h.usage(10, 10)),
        ])
        corpus = build_corpus(p)
        wa = metrics.LotWindow("a", (A,), h.at(10), h.at(60), "x")
        wb = metrics.LotWindow("b", (B,), h.at(10), h.at(60), "x")
        ra, rb = metrics.compute_row(wa, corpus), metrics.compute_row(wb, corpus)
        self.assertEqual((ra["builds"], ra["jetons_agents"], ra["appels_agents"]), (1, 20, 1))
        self.assertEqual((rb["builds"], rb["jetons_agents"], rb["appels_agents"]), (1, 200, 0))

    def test_checkout_changed_while_subagent_runs_in_same_directory_keeps_launcher_lot(self):
        """N1 : même répertoire que le lanceur = lot du lanceur, même si gitBranch change pendant l'exécution."""
        p = h.tmpdir()
        A, B = "feat/e1.2-a", "feat/e1.2-b"
        h.write_jsonl(p / "s.jsonl", [
            h.assistant(20, A, [h.tool_use("L1", "Agent", subagent_type="qa-engineer", prompt="p")], "m1", h.usage(1, 1)),
        ])
        h.write_agent(p, "s", "qa", "qa-engineer", "L1", [
            h.assistant(21, A, [h.tool_use("C1", "Bash", command="cargo build")], "r1", h.usage(100, 100)),
            h.assistant(30, B, [h.tool_use("C2", "Bash", command="cargo test")], "r2", h.usage(10, 10)),  # checkout changé
        ])
        corpus = build_corpus(p)
        ra = metrics.compute_row(metrics.LotWindow("a", (A,), h.at(10), h.at(60), "x"), corpus)
        rb = metrics.compute_row(metrics.LotWindow("b", (B,), h.at(10), h.at(60), "x"), corpus)
        self.assertEqual((ra["builds"], ra["jetons_agents"]), (2, 220))
        self.assertEqual((rb["builds"], rb["jetons_agents"]), (0, 0))

    def test_agent_launched_from_other_lot_before_is_not_pulled_by_records_on_this_branch(self):
        """N1 : un agent lancé depuis une branche hors lot (E1.1) mais dont les enregistrements portent la branche du lot."""
        p = h.tmpdir()
        h.write_jsonl(p / "s.jsonl", [
            h.assistant(5, "feat/e1.1-suite", [h.tool_use("L1", "Agent", subagent_type="qa-engineer", prompt="p")], "m1", h.usage(1)),
        ])
        h.write_agent(p, "s", "qa", "qa-engineer", "L1", [h.assistant(25, BR, [], "r1", h.usage(100, 100))])
        self.assertEqual(metrics.compute_row(WIN, build_corpus(p))["jetons_agents"], 0)

    def test_review_follows_the_commit_it_cites_not_the_checkout(self):
        p = h.tmpdir()
        sha_a, sha_b = "a" * 40, "b" * 40
        h.write_jsonl(p / "s.jsonl", [
            h.assistant(70, "feat/e1.2-b", [h.tool_use("R1", "Agent", subagent_type="reviewer", prompt=f"relis {sha_a[:7]} et pas ce texte")], "m1", h.usage(1)),
        ])
        h.write_agent(p, "s", "rv", "reviewer", "R1", [
            h.assistant(75, "feat/e1.2-b", [h.tool_use("H", "SubagentHandback", message="Verdict : 0 bloquant, 0 majeur, 1 mineur")], "r", h.usage(7)),
        ])
        corpus = build_corpus(p)
        known = frozenset({sha_a, sha_b})
        lot_a = metrics.LotWindow("a", ("feat/e1.2-a",), h.at(10), h.at(60), "x", review_end=h.at(100),
                                  commits=frozenset({sha_a}), known_commits=known)
        lot_b = metrics.LotWindow("b", ("feat/e1.2-b",), h.at(10), h.at(60), "x", review_end=h.at(100),
                                  commits=frozenset({sha_b}), known_commits=known)
        ra, rb = metrics.compute_row(lot_a, corpus), metrics.compute_row(lot_b, corpus)
        self.assertEqual((ra["revues"], ra["appels_agents"], ra["jetons_agents"]), (1, 1, 7))
        self.assertEqual((rb["revues"], rb["appels_agents"], rb["jetons_agents"]), (0, 0, 0))

    def test_the_base_of_a_reviewed_range_is_not_the_reviewed_commit(self):
        a, b = "a" * 40, "b" * 40
        for sep in ("..", "..."):
            self.assertEqual(transcripts.HEX_RE.findall(f"git diff {a[:7]}{sep}{b[:7]}`, une fois"), [b[:7]])
        self.assertEqual(transcripts.HEX_RE.findall(f"relis {a[:7]}. Fin"), [a[:7]])
        self.assertEqual(transcripts.HEX_RE.findall(f"git diff {a[:7]}...HEAD"), [])

    def test_reviewer_records_are_bounded_by_review_end(self):
        p = h.tmpdir()
        h.write_jsonl(p / "s.jsonl", [h.assistant(50, BR, [h.tool_use("R1", "Agent", subagent_type="reviewer", prompt="p")], "m1", h.usage(1))])
        h.write_agent(p, "s", "rv", "reviewer", "R1", [
            h.assistant(70, BR, [], "r1", h.usage(10)), h.assistant(120, BR, [], "r2", h.usage(100))])
        late = metrics.LotWindow("e1.2-x", (BR,), h.at(10), h.at(60), "x", review_end=h.at(100))
        self.assertEqual(metrics.compute_row(late, build_corpus(p))["jetons_agents"], 10)
        self.assertEqual(metrics.compute_row(WIN, build_corpus(p))["jetons_agents"], 0)

    def test_review_launched_after_last_commit_is_attached_until_review_end(self):
        p = h.tmpdir()
        h.write_jsonl(p / "s.jsonl", [
            h.assistant(70, BR, [h.tool_use("R1", "Agent", subagent_type="reviewer", prompt="p")], "m1", h.usage(1)),
        ])
        h.write_agent(p, "s", "rv", "reviewer", "R1", [
            h.assistant(75, BR, [h.tool_use("H", "SubagentHandback", message="Verdict : 0 bloquant, 0 majeur, 1 mineur")],
                        "r", h.usage(1)),
        ])
        corpus = build_corpus(p)
        self.assertEqual(metrics.compute_row(WIN, corpus)["revues"], 0)
        late = metrics.LotWindow("e1.2-x", (BR,), h.at(10), h.at(60), "x", review_end=h.at(100))
        self.assertEqual(metrics.compute_row(late, corpus)["revues"], 1)
        early = metrics.LotWindow("e1.2-x", (BR,), h.at(10), h.at(60), "x", review_end=h.at(65))
        self.assertEqual(metrics.compute_row(early, corpus)["revues"], 0)

    def test_labels_are_sanitized_against_formula_injection(self):
        p = h.tmpdir()
        h.write_jsonl(p / "s.jsonl", [
            h.assistant(20, BR, [h.tool_use("A", "Agent", subagent_type="=HYPERLINK(1)", prompt="p")], "m1", h.usage(1)),
        ])
        h.write_agent(p, "s", "x", "=cmd|calc", "A", [h.assistant(21, BR, [], "r", h.usage(5, 5))])
        row = metrics.compute_row(WIN, build_corpus(p))
        self.assertEqual(row["agent_principal"], "inconnu")
        self.assertEqual(row["note"], "agents : inconnu x1")
        self.assertEqual([metrics.safe_label(v) for v in ("a-b_9", "", "x" * 41, "a b", None)],
                         ["a-b_9", "inconnu", "inconnu", "inconnu", "inconnu"])

    def test_alias_branches_and_renamed_branch_warning(self):
        corpus = build_corpus(make_projects())
        renamed = metrics.LotWindow("e1.2-x", ("feat/e1.2-nouveau",), h.at(10), h.at(60), "x")
        row = metrics.compute_row(renamed, corpus)
        self.assertEqual(row["builds"], 0)
        warn = metrics.branch_warning(renamed, row)
        self.assertIn(BR, warn)
        self.assertIn("feat/e1.2-nouveau", warn)
        aliased = metrics.LotWindow("e1.2-x", ("feat/e1.2-nouveau", BR), h.at(10), h.at(60), "x")
        row2 = metrics.compute_row(aliased, corpus)
        self.assertEqual(row2["builds"], 4)
        self.assertIsNone(metrics.branch_warning(aliased, row2))

    def test_excluded_agent_is_dropped_and_quantified(self):
        corpus = build_corpus(make_projects())
        by_type = metrics.LotWindow("e1.2-x", (BR,), h.at(10), h.at(60), "x", exclude=("physics-dev",))
        r = metrics.compute_row(by_type, corpus)
        self.assertEqual((r["appels_agents"], r["jetons_agents"], r["builds"]), (1, 30, 3))  # reste le reviewer
        self.assertTrue(r["note"].endswith(" ; exclus : physics-dev (700 jetons, 1 appel)"), r["note"])
        self.assertEqual(r["_exclusions"], {"physics-dev": (700, 1)})
        by_id = metrics.LotWindow("e1.2-x", (BR,), h.at(10), h.at(60), "x", exclude=("pd123456",))
        self.assertEqual(metrics.compute_row(by_id, corpus)["appels_agents"], 1)
        short = metrics.LotWindow("e1.2-x", (BR,), h.at(10), h.at(60), "x", exclude=("pd",))  # < 8 car. : type seulement
        self.assertEqual(metrics.compute_row(short, corpus)["appels_agents"], 2)

    def test_exclusion_that_removes_nothing_is_visible_and_not_noted(self):
        r = metrics.compute_row(metrics.LotWindow("e1.2-x", (BR,), h.at(10), h.at(60), "x", exclude=("ui-dev",)),
                                build_corpus(make_projects()))
        self.assertEqual(r["_exclusions"], {"ui-dev": (0, 0)})
        self.assertNotIn("exclus", r["note"])

    def test_empty_window_gives_no_warning(self):
        empty = metrics.LotWindow("v", (BR,), h.at(1000), h.at(1001), "x")
        self.assertIsNone(metrics.branch_warning(empty, metrics.compute_row(empty, build_corpus(make_projects()))))

    def test_reviewer_declared_counts(self):
        r = self.row
        self.assertEqual((r["revues"], r["revues_classees"]), (1, 1))
        self.assertEqual((r["defauts_bloquants"], r["defauts_majeurs"], r["defauts_mineurs"]), (0, 1, 2))

    def test_principal_agent_excludes_reviewer(self):
        self.assertEqual(self.row["agent_principal"], "physics-dev")

    def test_note_has_only_agent_types_and_no_content(self):
        self.assertEqual(self.row["note"], "agents : physics-dev x1, reviewer x1")
        self.assertNotIn(h.SECRET, str(self.row))

    def test_no_reviewer_gives_empty_defects_not_zero(self):
        p = h.tmpdir()
        h.write_jsonl(p / "s.jsonl", [h.assistant(20, BR, [h.tool_use("x", "Bash", command="ls")], "m", h.usage(1, 1))])
        row = metrics.compute_row(WIN, build_corpus(p))
        self.assertEqual(row["revues"], 0)
        self.assertIsNone(row["defauts_bloquants"])
        self.assertEqual(row["agent_principal"], "orchestrateur")

    def test_no_branch_filter_uses_window_only(self):
        w = metrics.LotWindow("sans-branche", None, h.at(10), h.at(60), "x")
        row = metrics.compute_row(w, build_corpus(make_projects()))
        self.assertEqual(row["builds"], 4 + 1)  # + le build de la branche « main » à la minute 40

    def test_window_start_is_exclusive_and_end_inclusive(self):
        p = h.tmpdir()
        h.write_jsonl(p / "s.jsonl", [
            h.assistant(10, BR, [h.tool_use("a", "Bash", command="cargo build")], "m1", h.usage(1)),
            h.assistant(60, BR, [h.tool_use("b", "Bash", command="cargo build")], "m2", h.usage(2)),
        ])
        row = metrics.compute_row(WIN, build_corpus(p))
        self.assertEqual((row["builds"], row["jetons_session"]), (1, 2))

    def test_unreadable_lines_are_counted_not_fatal(self):
        p = h.tmpdir()
        h.write_jsonl(p / "s.jsonl", [h.assistant(20, BR, [], "m", h.usage(1))], raw_extra=["{pas du json", "[1,2]"])
        row = metrics.compute_row(WIN, build_corpus(p))
        self.assertEqual(row["lignes_ignorees"], 2)

    def test_orphan_reviewer_uses_report_time_and_own_branch(self):
        p = h.tmpdir()
        h.write_agent(p, "s", "rv", "reviewer", None, [
            h.assistant(30, BR, [h.tool_use("H", "SubagentHandback", message="DEFAUTS : bloquants=1 majeurs=0 mineurs=0")],
                        "r", h.usage(1)),
        ])
        row = metrics.compute_row(WIN, build_corpus(p))
        self.assertEqual((row["revues"], row["defauts_bloquants"]), (1, 1))


if __name__ == "__main__":
    unittest.main()
