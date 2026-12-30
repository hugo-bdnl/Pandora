"""Synthèse de la campagne finale d'E2.2a : un verdict par seuil de CA-254 (règles de `q3.summary`)."""
from __future__ import annotations

from harness.results import Check
from q3.summary import CaVerdict, exit_code, render_summary, verdicts_of  # noqa: F401  (réexportés : `run_q3.finish`)

from e21f import checks as e21fchecks

from . import checks

SCOPE: tuple[tuple[str, str, bool], ...] = (
    (e21fchecks.REFERENCE_CA, "ENF-27 référence : >= 60 i/s, p99 <= 25 ms, >= 1 an/s, à chaque passe", False),
    (e21fchecks.TIGHT_CA, "ENF-27 variante serrée : >= 60 i/s, p99 <= 25 ms, >= 0,1 an/s, à chaque passe", False),
    (e21fchecks.RENDER_CA, "fil de rendu <= 2,0 ms, les deux scènes", False),
    (e21fchecks.LATENCY_CA, "ENF-27 (2) : effet d'une création ou modification <= 0,5 s, médiane de 20", False),
    (e21fchecks.PACING_CA, "D163, variante serrée : date affichée sans recul ni arrêt de plus de 50 ms", False),
    (e21fchecks.FLUIDITY_CA, "fluidité de la date affichée", False),
    (checks.ADVANCE_CA, "CA-254 pendant une avance : >= 60 i/s en médiane, aucune image > 25 ms due à la physique", False),
    (checks.RESTES_CA, "CA-254 débits autour d'un reste : consignés", True),
    ("CA-03", "aucune panique ni plantage sur les exécutions", False),
)
REQUIRED_STEPS: dict[str, tuple[str, ...]] = {
    e21fchecks.REFERENCE_CA: ("probe", "e21-reference"), e21fchecks.TIGHT_CA: ("probe", "e21-tight"),
    e21fchecks.RENDER_CA: ("e21-reference", "e21-tight"), e21fchecks.LATENCY_CA: ("ca193-delai",),
    e21fchecks.PACING_CA: ("probe", "e21-tight"), e21fchecks.FLUIDITY_CA: ("probe", "e21-reference", "e21-tight"),
    checks.ADVANCE_CA: ("probe", "e22-avance"), checks.RESTES_CA: ("e22-restes",),
}


def verdicts(all_checks: list[Check], steps_present: list[str] | None = None) -> list[CaVerdict]:
    return verdicts_of(SCOPE, REQUIRED_STEPS, all_checks, steps_present)
