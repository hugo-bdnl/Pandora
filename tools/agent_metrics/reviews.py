"""Comptage des constats d'un rapport `reviewer` par sévérité (bloquant, majeur, mineur).

Les rapports sont du texte libre (français ou anglais, formats variables) : le comptage est donc PRUDENT. Un rapport
n'est classé que dans l'un de ces cas ; sinon il est NON CLASSÉ et rien n'est estimé :

1. `ligne` : une ligne canonique `DEFAUTS : bloquants=0 majeurs=1 mineurs=2` (format proposé, lisible par machine).
2. `declare` : le verdict ou les 12 premières lignes chiffrent les TROIS niveaux (« 0 bloquant, 1 majeur, 2 mineurs »,
   « aucun bloquant ni majeur, quatre mineurs »).
3. `sections` : deux niveaux au moins sont chiffrés par le rapport, et le décompte des titres et éléments (« ### Majeur »,
   puces, « **M1. » ...) retrouve exactement ces chiffres ; le niveau restant vient alors du décompte par sections.

Correspondance : bloquant / blocker -> bloquant ; majeur / major / important -> majeur ; mineur / minor -> mineur.
« À corriger » et « Suivi » ne sont pas des niveaux. Limite connue : un rapport de seconde passe qui rappelle un constat
déjà compté le compte une seconde fois.
"""
from __future__ import annotations

import re
from dataclasses import dataclass

LEVELS = {
    "bloquant": "b", "bloquants": "b", "blocker": "b", "blockers": "b",
    "majeur": "m", "majeurs": "m", "major": "m", "majors": "m", "important": "m", "importants": "m",
    "mineur": "n", "mineurs": "n", "minor": "n", "minors": "n",
}
_WORD = "|".join(sorted(LEVELS, key=len, reverse=True))
_NUMBERS = {"aucun": 0, "aucune": 0, "zero": 0, "zéro": 0, "un": 1, "une": 1, "deux": 2, "trois": 3, "quatre": 4,
            "cinq": 5, "six": 6, "sept": 7, "huit": 8, "neuf": 9, "dix": 10}
_NUM = r"\d+|" + "|".join(_NUMBERS)

FILLER = r"(?:(?:défauts?|problèmes?|points?|constats?|findings?|issues?|nouveaux?|nouveau|vrais?)\s+){0,2}"
DECLARED_RE = re.compile(rf"(?i)\b({_NUM})\s+{FILLER}({_WORD})\b")
ZERO_RE = re.compile(rf"(?i)\b(?:rien|pas|plus)\s+(?:de|d')\s*{FILLER}({_WORD})\b")
COORD_RE = re.compile(rf"(?i)\bni\s+(?:de\s+|d')?{FILLER}({_WORD})\b")
HEADER_LINES = 12
CANON_RE = re.compile(r"(?im)^[ *]*D[ÉE]FAUTS\s*:\s*bloquants\s*=\s*(\d+)[ ,;]+majeurs\s*=\s*(\d+)[ ,;]+mineurs\s*=\s*(\d+)")
# Titre de niveau : « ## Majeur », « ### Mineurs (2) », « **Bloquant** », « **Bloquant : aucun.** », « **Majeur 1. xxx** »
HEADING_RE = re.compile(rf"(?i)^\s*(?:#{{1,6}}\s*(?:\d+\.\s*)?|\*\*)({_WORD})\b(.*)$")
# Élément qui porte son niveau : « - **major** `fichier` », « 1. **minor** ... »
INLINE_LEVEL_RE = re.compile(rf"(?i)^\s*(?:[-*]|\d+\.)\s+\*\*({_WORD})\*\*")
# Élément à niveau entre parenthèses dans son titre : « ### N1 (majeur) : ... », « **M1 (majeur).** »
ID_PAREN_RE = re.compile(rf"(?i)^\s*(?:#{{1,6}}\s+|\*\*|[-*]\s+\*\*|\d+\.\s+\*\*)?[A-Za-z]{{1,3}}\d+\b[^\n(]{{0,12}}\(({_WORD})\)")
ID_BOLD_RE = re.compile(r"^\*\*[A-Za-z]{0,3}\d+[.\s:)]")
BULLET_RE = re.compile(r"^(?:\d+\.|[-*])\s+")
SUBHEAD_RE = re.compile(r"^\s*#{1,6}\s")
BOLD_ONLY_RE = re.compile(r"^\*\*[^*]+\*\*\s*:?\s*$")


@dataclass(frozen=True)
class Counts:
    blocker: int
    major: int
    minor: int
    method: str  # "declare" | "sections"

    def __add__(self, other: "Counts") -> "Counts":
        return Counts(self.blocker + other.blocker, self.major + other.major, self.minor + other.minor, "somme")


def _num(token: str) -> int:
    token = token.lower()
    return int(token) if token.isdigit() else _NUMBERS[token]


def declared_levels(text: str) -> dict[str, int]:
    """Niveaux chiffrés par le rapport lui-même dans son verdict ou ses premières lignes (« 1 bloquant et 6 importants »)."""
    lines = [ln for ln in text.splitlines() if ln.strip()]
    header = lines[:HEADER_LINES] + [ln for ln in lines[HEADER_LINES:] if re.search(r"(?i)verdict|décompte|bilan", ln)]
    found: dict[str, int] = {}
    for ln in header:
        for m in DECLARED_RE.finditer(ln):
            found.setdefault(LEVELS[m.group(2).lower()], _num(m.group(1)))
        for m in ZERO_RE.finditer(ln):
            found.setdefault(LEVELS[m.group(1).lower()], 0)
        for m in COORD_RE.finditer(ln):  # « aucun bloquant ni majeur » : le second niveau est à zéro lui aussi
            prior = ln[: m.start()]
            if re.search(rf"(?i)\b(?:aucun|rien|pas)\b[^.;]*?\b(?:{_WORD})\b[^.;]*$", prior):
                found.setdefault(LEVELS[m.group(1).lower()], 0)
    return found


def declared_counts(text: str) -> Counts | None:
    found = declared_levels(text)
    if len(found) == 3:
        return Counts(found["b"], found["m"], found["n"], "declare")
    return None


def section_counts(text: str) -> Counts | None:
    counts = {"b": 0, "m": 0, "n": 0}
    seen_level = False
    ctx: str | None = None
    style: str | None = None  # style des éléments du niveau courant : "id" (**X1.) ou "bullet" (1. / - )
    for raw in text.splitlines():
        line = raw.rstrip()
        if not line.strip():
            continue
        inline = INLINE_LEVEL_RE.match(line) or ID_PAREN_RE.match(line)
        if inline:
            counts[LEVELS[inline.group(1).lower()]] += 1
            seen_level = True
            continue
        head = HEADING_RE.match(line)
        if head:
            level, rest = LEVELS[head.group(1).lower()], head.group(2)
            seen_level = True
            ctx, style = level, None
            body = rest.strip(" *.:")  # texte après le mot de niveau, sans décoration
            if re.match(r"(?i)aucun", body) or re.match(r"(?i)none\b", body):
                ctx = None  # « Bloquant : aucun »
            elif re.match(r"\d+\b", body):
                counts[level] += 1  # « Majeur 1. titre » : un constat
            elif line.lstrip().startswith("**") and not re.search(r"\*\*\s*$", line) and re.search(r"\*\*\s*\S", rest):
                counts[level] += 1  # « **Mineur.** texte » : constat sur la ligne
            continue
        if ctx is None:
            continue
        if SUBHEAD_RE.match(line) or (BOLD_ONLY_RE.match(line.strip()) and not ID_BOLD_RE.match(line)):
            ctx, style = None, None
            continue
        if line[:1] in " \t":
            continue  # sous-élément indenté
        kind = "id" if ID_BOLD_RE.match(line) else "bullet" if BULLET_RE.match(line) else None
        if kind and style in (None, kind):
            style = kind
            counts[ctx] += 1
    if not seen_level:
        return None
    return Counts(counts["b"], counts["m"], counts["n"], "sections")


def classify(text: str) -> Counts | None:
    """Comptes d'un rapport, ou None si non classable (jamais d'estimation).

    Les trois niveaux chiffrés par le rapport font foi. À défaut, le décompte par sections n'est retenu que si deux
    niveaux au moins sont chiffrés par le rapport et que le décompte par sections les retrouve exactement : sinon,
    la structure seule (titres et puces) n'est pas jugée fiable.
    """
    canon = CANON_RE.search(text)
    if canon:
        return Counts(int(canon.group(1)), int(canon.group(2)), int(canon.group(3)), "ligne")
    declared = declared_counts(text)
    if declared:
        return declared
    levels = declared_levels(text)
    sections = section_counts(text)
    if sections is None or len(levels) < 2:
        return None
    mine = {"b": sections.blocker, "m": sections.major, "n": sections.minor}
    if all(mine[k] == v for k, v in levels.items()):
        return Counts(sections.blocker, sections.major, sections.minor, "sections")
    return None
