"""Synthèse de la campagne finale d'E2.1 : un verdict par seuil (règles de `q3.summary` : INVALIDE, puis FAIL, puis À TRANCHER,
puis PASS ; jamais PASS faute de contrôle ou d'étape)."""
from __future__ import annotations

from harness.results import Check
from q3.summary import CaVerdict, exit_code, render_summary, verdicts_of  # noqa: F401  (réexportés : `run_q3.finish`)

from . import checks

SCOPE: tuple[tuple[str, str, bool], ...] = (
    (checks.REFERENCE_CA, "CA-192 référence : >= 60 i/s, p99 <= 25 ms, >= 1 an/s, à chaque passe, mêmes images", False),
    (checks.TIGHT_CA, "CA-192 variante serrée : >= 60 i/s, p99 <= 25 ms, >= 0,1 an/s, à chaque passe", False),
    (checks.SHADOW_CA, "CA-192 : ombres <= 2,6 ms (D117)", False),
    (checks.RENDER_CA, "CA-192 : fil de rendu <= 2,0 ms, les deux scènes", False),
    (checks.STARTUP_CA, "CA-192 : démarrage <= 5 s (médiane de 5, à chaud)", False),
    (checks.MEMORY_CA, "CA-192 : mémoire vive et vidéo <= 4 Go chacune", False),
    (checks.LIGHTS_CA, "CA-192 : surcoût GPU des sources secondaires contre 0,3 ms : consigné, non bloquant", True),
    (checks.LATENCY_CA, "ENF-27 (2) : effet d'une création ou modification <= 0,5 s, médiane de 20", False),
    (checks.RATE_CA, "EF-50 : débit estimé à un facteur 2 du mesuré ; aucun avertissement sur la référence", False),
    (checks.PACING_CA, "D163, variante serrée : date affichée sans recul ni arrêt de plus de 50 ms", False),
    (checks.FLUIDITY_CA, "hors D151 : fluidité de la date affichée (reculs, images périmées)", False),
    ("CA-03", "aucune panique ni plantage sur les exécutions", False),
)
REQUIRED_STEPS: dict[str, tuple[str, ...]] = {
    checks.REFERENCE_CA: ("probe", "e21-reference"), checks.TIGHT_CA: ("probe", "e21-tight"), checks.SHADOW_CA: ("ca127-shadows",),
    checks.RENDER_CA: ("e21-reference", "e21-tight"), checks.STARTUP_CA: ("probe", "demarrage"), checks.MEMORY_CA: ("probe", "memoire"),
    checks.LIGHTS_CA: ("sources",), checks.LATENCY_CA: ("ca193-delai",), checks.RATE_CA: ("ca194-debit",),
    checks.FLUIDITY_CA: ("probe", "e21-reference", "e21-tight"), checks.PACING_CA: ("probe", "e21-tight"),
}


def verdicts(all_checks: list[Check], steps_present: list[str] | None = None) -> list[CaVerdict]:
    return verdicts_of(SCOPE, REQUIRED_STEPS, all_checks, steps_present)
