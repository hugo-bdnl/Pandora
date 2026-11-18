import unittest

from harness.results import ALERT, FAIL, INFO, PASS, SKIP, Check
from q3 import summary


def c(ca, status):
    return Check(ca, "x", status)


class SummaryTest(unittest.TestCase):
    def test_a_ca_without_checks_is_never_pass(self):
        self.assertEqual(summary.verdict_for([])[0], summary.MISSING_V)
        self.assertEqual(summary.verdict_for([c("CA-80", INFO)])[0], summary.MISSING_V)

    def test_fail_dominates_alert_dominates_pass(self):
        self.assertEqual(summary.verdict_for([c("a", PASS), c("a", ALERT), c("a", FAIL)])[0], summary.FAIL_V)
        self.assertEqual(summary.verdict_for([c("a", PASS), c("a", ALERT)])[0], summary.ALERT_V)
        self.assertEqual(summary.verdict_for([c("a", PASS), c("a", INFO)])[0], summary.PASS_V)

    def test_a_skipped_check_prevents_a_pass(self):
        self.assertEqual(summary.verdict_for([c("a", PASS), c("a", SKIP)])[0], summary.ALERT_V)

    def test_informative_ca_is_noted_unless_it_fails(self):
        self.assertEqual(summary.verdict_for([c("CA-83", INFO), c("CA-83", SKIP)], True)[0], summary.NOTED_V)
        self.assertEqual(summary.verdict_for([c("CA-83", FAIL)], True)[0], summary.FAIL_V)

    def test_verdicts_cover_the_scope_and_exit_code_follows(self):
        checks = [c(ca, PASS) for ca, _, inf in summary.SCOPE if not inf] + [c("CA-83", INFO)]
        vs = summary.verdicts(checks)
        self.assertEqual([v.ca for v in vs], [s[0] for s in summary.SCOPE])
        self.assertEqual(summary.exit_code(vs), 0)
        self.assertEqual(summary.exit_code(summary.verdicts(checks[:-3])), 1)    # criteres non mesures
        self.assertEqual(summary.exit_code(summary.verdicts(checks + [c("CA-80", FAIL)])), 1)

    def test_rehearsal_summary_is_marked_non_official(self):
        text = summary.render_summary(summary.verdicts([]), {"Mode": "répétition"}, [c("CA-80", FAIL)], False, [])
        self.assertIn("RÉPÉTITION, NON OFFICIELLE", text)
        self.assertNotIn("mesures OFFICIELLES", text)
        official = summary.render_summary(summary.verdicts([]), {"Mode": "OFFICIEL"}, [], True, [])
        self.assertIn("mesures OFFICIELLES", official)
        self.assertNotIn("NON OFFICIELLE", official)


if __name__ == "__main__":
    unittest.main()
