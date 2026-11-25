import unittest

from agent_metrics import reviews as r


def triple(c):
    return None if c is None else (c.blocker, c.major, c.minor, c.method)


class ClassifyTest(unittest.TestCase):
    def test_canonical_line(self):
        self.assertEqual(triple(r.classify("Revue\nDEFAUTS : bloquants=1 majeurs=2 mineurs=3\n...")), (1, 2, 3, "ligne"))
        self.assertEqual(triple(r.classify("**DÉFAUTS : bloquants=0, majeurs=0, mineurs=0**")), (0, 0, 0, "ligne"))

    def test_declared_triple_french_and_english(self):
        self.assertEqual(triple(r.classify("**Verdict : 0 bloquant, 1 majeur, 2 mineurs.**")), (0, 1, 2, "declare"))
        self.assertEqual(triple(r.classify("Verdict: 1 blocker, 2 major, 0 minor")), (1, 2, 0, "declare"))

    def test_declared_with_number_words_and_fillers(self):
        txt = "J'ai trouvé un problème bloquant, deux constats majeurs et quatre mineurs."
        self.assertEqual(triple(r.classify(txt)), (1, 2, 4, "declare"))

    def test_zero_forms_and_coordination(self):
        txt = "Verdict : rien de bloquant ni de majeur. Trois mineurs ci-dessous."
        self.assertEqual(triple(r.classify(txt)), (0, 0, 3, "declare"))
        self.assertEqual(triple(r.classify("Aucun bloquant, aucun majeur, cinq mineurs.")), (0, 0, 5, "declare"))

    def test_important_counts_as_major(self):
        self.assertEqual(triple(r.classify("Verdict : 1 bloquant et 6 points importants, 5 mineurs.")), (1, 6, 5, "declare"))

    def test_partial_declaration_confirmed_by_sections(self):
        txt = "Verdict : aucun bloquant, 2 majeurs.\n## Majeur\n1. **a**\n2. **b**\n## Mineur\n- x\n- y\n- z\n"
        self.assertEqual(triple(r.classify(txt)), (0, 2, 3, "sections"))

    def test_partial_declaration_contradicted_by_sections_is_unclassified(self):
        txt = "Verdict : aucun bloquant, 2 majeurs.\n## Majeur\n1. **a**\n## Mineur\n- x\n"
        self.assertIsNone(r.classify(txt))

    def test_single_level_declared_is_unclassified(self):
        self.assertIsNone(r.classify("Verdict : aucun bloquant. Quelques points à corriger."))

    def test_free_text_and_empty_are_unclassified_not_zero(self):
        self.assertIsNone(r.classify("La revue est terminée, le code est propre."))
        self.assertIsNone(r.classify(""))
        self.assertIsNone(r.classify("## Verdict : non bloquant\nTout va bien."))

    def test_sections_alone_are_not_trusted(self):
        txt = "## Bloquant\n1. **a**\n## Majeur\n1. **b**\n## Mineur\n1. **c**\n"
        self.assertIsNone(r.classify(txt))

    def test_to_fix_and_follow_up_are_not_levels(self):
        self.assertIsNone(r.classify("Verdict : 4 points à corriger, 6 suivis."))


class SectionCountTest(unittest.TestCase):
    def test_headings_and_items(self):
        txt = "### Bloquant\n**B1. titre**\n- **Où :** x\n- **Scénario :** y\n### Majeur\n1. a\n2. b\n### Mineur\n- c\n"
        c = r.section_counts(txt)
        self.assertEqual((c.blocker, c.major, c.minor), (1, 2, 1))

    def test_sublist_items_are_not_findings_when_ids_are_bold(self):
        txt = "## Majeur\n**M1. a**\n- **Où :** f\n**M2. b**\n- **Pourquoi :** g\n"
        self.assertEqual(r.section_counts(txt).major, 2)

    def test_none_marker_and_indented_subitems(self):
        txt = "**Bloquant : aucun.**\n**Mineur**\n1. un\n   - sous-point\n2. deux\n"
        c = r.section_counts(txt)
        self.assertEqual((c.blocker, c.minor), (0, 2))

    def test_inline_levels(self):
        txt = "Findings\n- **major** `a.md:1` : x\n- **minor** `b.md:2` : y\n1. **minor** z\n"
        c = r.section_counts(txt)
        self.assertEqual((c.blocker, c.major, c.minor), (0, 1, 2))

    def test_level_in_parentheses_of_id_heading(self):
        c = r.section_counts("### N1 (majeur) : titre\n**M2 (mineur).** texte\n")
        self.assertEqual((c.major, c.minor), (1, 1))

    def test_heading_with_number_is_one_finding_and_other_heading_closes_context(self):
        txt = "**Majeur 1. a**\n**Majeur 2. b**\n## Vérifications\n1. ok\n2. ok\n"
        self.assertEqual(r.section_counts(txt).major, 2)

    def test_no_level_marker_gives_none(self):
        self.assertIsNone(r.section_counts("rien\n1. a\n2. b\n"))


class CountsTest(unittest.TestCase):
    def test_sum(self):
        a, b = r.Counts(1, 2, 3, "x"), r.Counts(0, 1, 1, "y")
        s = a + b
        self.assertEqual((s.blocker, s.major, s.minor), (1, 3, 4))


if __name__ == "__main__":
    unittest.main()
