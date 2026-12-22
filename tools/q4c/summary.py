"""Synthèse de la campagne 4c : un verdict par CA (mêmes règles que Q3, `q3.summary`), périmètre CA-150 à CA-159, CA-127, CA-96 et les
suivis de SUIVIS.md renvoyés à 4c."""
from __future__ import annotations

from harness.results import Check
from q3.summary import CaVerdict, exit_code, render_summary, verdict_for, verdicts_of  # noqa: F401  (réexportés : `run_q3.finish`)

# (identifiant, libellé, informatif)
SCOPE: tuple[tuple[str, str, bool], ...] = (
    ("CA-150", "ENF-01 + ENF-05 + ENF-20 simultanés, scène de référence E1.2 (26 corps, 12 lunes), ombres actives, 1 an/s, 60 s", False),
    ("CA-151", "CPU actif du fil de rendu <= 2,0 ms ; path <= 1,2 x B", False),
    ("CA-152", "path : passe planètes <= 0,05 ms par décade >= 10^8 m, contenu E1.2 ; plein écran Saturne et Jupiter consigné", False),
    ("CA-153", "ENF-03 démarrage <= 5 s (médiane de 5), lunes comprises", False),
    ("CA-154", "ENF-04 pics RAM et VRAM <= 4 Go sur 60 s, scène E1.2", False),
    ("CA-155", "sous-budget GPU « ombres » remesuré : consigné", True),
    ("CA-156", "D111 : coût des masses-tests <= 1,2 x E1.1, J2 terrestre compris", False),
    ("CA-157", "m5 : débit à 5 ans/s avec lunes : consigné", True),
    ("CA-158", "ENF-26 scène de charge par le crochet du produit : consigné, non bloquant", True),
    ("CA-159", "latence d'un événement immédiat <= 0,5 s (médiane de 20), lune comprise", False),
    ("CA-127", "sous-budget GPU « ombres » <= 2,6 ms (D117)", False),
    ("CA-96", "publication de la vue <= 0,45 ms en médiane, 26 corps", False),
    ("SUIVI-10", "suivi : coût CPU des libellés : consigné", True),
    ("SUIVI-20", "suivi : passe atmosphere au limbe : consigné, sous-budget à inscrire", True),
    ("CA-03", "volet 4c : aucune panique ni plantage sur les exécutions", False),
)
REQUIRED_STEPS: dict[str, tuple[str, ...]] = {
    "CA-150": ("probe", "ca150-scene", "ca150-tracy"), "CA-151": ("ca150-scene", "lab-path"), "CA-152": ("lab-path", "ca152-shots"),
    "CA-153": ("probe", "ca153-startup"), "CA-154": ("probe", "ca154-memory"), "CA-155": ("ca127-shadows",), "CA-156": ("ca156-testmass",),
    "CA-157": ("ca157-rate",), "CA-158": ("ca158-load",), "CA-159": ("ca159-latency",), "CA-127": ("ca127-shadows",),
    "CA-96": ("ca96-publish",), "SUIVI-10": ("suivis-render",), "SUIVI-20": ("suivis-render",),
}


def verdicts(all_checks: list[Check], steps_present: list[str] | None = None) -> list[CaVerdict]:
    return verdicts_of(SCOPE, REQUIRED_STEPS, all_checks, steps_present)
