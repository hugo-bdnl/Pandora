import unittest
from datetime import timezone

from agent_metrics import transcripts as t
from agent_metrics.tests import helpers as h


class BuildDetectionTest(unittest.TestCase):
    def test_compilations_are_builds(self):
        for cmd in ("cargo build --locked", "cargo nextest run -p x", "cargo clippy --workspace --all-targets",
                    "cd a && cargo test -p b", "CARGO_BUILD_JOBS=6 cargo check", "cargo +nightly doc", "echo x; cargo bench",
                    "(cargo build)", "cargo.exe build"):
            self.assertTrue(t.is_build_command(cmd), cmd)

    def test_other_commands_are_not(self):
        for cmd in ("cargo fmt --check", "cargo deny check", "cargo tree -e features", "cargo run -p pandora-app",
                    "echo cargo build", "python tools/harness/cli.py build", "ls cargo-build", "mycargo build"):
            self.assertFalse(t.is_build_command(cmd), cmd)

    def test_work_tool_filter(self):
        self.assertTrue(t.is_work_tool("Bash"))
        for name in ("Agent", "Task", "SendMessage", "SubagentHandback", "mcp__ccd_turn__wrap_up"):
            self.assertFalse(t.is_work_tool(name), name)


class ParseFileTest(unittest.TestCase):
    def parse(self, records, extra=None):
        p = h.tmpdir() / "s.jsonl"
        h.write_jsonl(p, records, raw_extra=extra)
        return t.parse_file(p)

    def test_usage_same_message_id_counts_once_with_max(self):
        fd = self.parse([
            h.assistant(1, "b", [], "m", h.usage(5, 10)),
            h.assistant(1.1, "b", [], "m", h.usage(5, 40)),
            h.assistant(2, "b", [], "n", h.usage(1, 1)),
        ])
        self.assertEqual([u.fresh for u in fd.usages], [45, 2])

    def test_missing_id_lines_are_distinct(self):
        r1, r2 = h.assistant(1, "b", [], "x", h.usage(1)), h.assistant(2, "b", [], "x", h.usage(1))
        del r1["message"]["id"], r2["message"]["id"]
        self.assertEqual(len(self.parse([r1, r2]).usages), 2)

    def test_result_flags_without_keeping_text(self):
        fd = self.parse([
            h.assistant(1, "b", [h.tool_use("a", "Bash", command="cargo build")], "m"),
            h.result(2, "b", "a", "error[E0308]: mismatched\n" + h.SECRET, is_error=True),
        ])
        res = fd.results["a"]
        self.assertTrue(res.is_error and res.compile_failed and not res.tests_failed)
        self.assertNotIn(h.SECRET, repr(fd.results) + repr(fd.calls))

    def test_nextest_summary_with_zero_failed_is_not_a_failure(self):
        fd = self.parse([
            h.assistant(1, "b", [h.tool_use("a", "Bash", command="cargo nextest run")], "m"),
            h.result(2, "b", "a", "Summary [ 3s] 521 tests run: 521 passed, 0 failed, 3 skipped"),
        ])
        self.assertFalse(fd.results["a"].tests_failed)

    def test_results_of_unknown_calls_ignored(self):
        fd = self.parse([h.result(1, "b", "inconnu", "x")])
        self.assertEqual(fd.results, {})

    def test_bad_lines_and_naive_timestamps(self):
        naive = h.assistant(1, "b", [], "m", h.usage(9))
        naive["timestamp"] = "2026-11-20T08:00:00"  # sans fuseau
        fd = self.parse([naive], extra=["pas json", "42"])
        self.assertEqual(fd.skipped_lines, 2)
        self.assertEqual(fd.usages, [])

    def test_reports_prefer_handbacks_over_last_text(self):
        fd = self.parse([
            h.assistant(1, "b", [h.tool_use("h", "SubagentHandback", message="rapport")], "m", text="texte"),
        ])
        self.assertEqual([x for _, x in fd.reports], ["rapport"])
        fd = self.parse([h.assistant(1, "b", [], "m", text="seul texte")])
        self.assertEqual([x for _, x in fd.reports], ["seul texte"])

    def test_timestamps_are_utc_aware(self):
        fd = self.parse([h.assistant(1, "b", [h.tool_use("a", "Bash", command="ls")], "m")])
        self.assertEqual(fd.calls[0].ts.tzinfo.utcoffset(None), timezone.utc.utcoffset(None))


class DiscoverTest(unittest.TestCase):
    def test_sessions_and_subagents_with_meta(self):
        p = h.tmpdir()
        h.write_jsonl(p / "s1.jsonl", [])
        h.write_agent(p, "s1", "a1", "reviewer", "tu1", [])
        (p / "s1" / "subagents" / "agent-a2.jsonl").write_text("", encoding="utf-8")  # sans meta
        mains, agents = t.discover(p)
        self.assertEqual([m.name for m in mains], ["s1.jsonl"])
        got = {a.path.name: (a.agent_type, a.tool_use_id) for a in agents}
        self.assertEqual(got, {"agent-a1.jsonl": ("reviewer", "tu1"), "agent-a2.jsonl": ("inconnu", None)})

    def test_corrupt_meta_is_tolerated(self):
        p = h.tmpdir()
        path = h.write_agent(p, "s1", "a1", "x", "t", [])
        path.with_suffix(".meta.json").write_text("{pas json", encoding="utf-8")
        _, agents = t.discover(p)
        self.assertEqual(agents[0].agent_type, "inconnu")

    def test_missing_directory(self):
        self.assertEqual(t.discover(h.tmpdir() / "absent"), ([], []))


if __name__ == "__main__":
    unittest.main()
