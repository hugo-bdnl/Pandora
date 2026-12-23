"""Synthèse du banc d'entrée d'E2.1 : un verdict par seuil de CA-169 et par scène (mêmes règles que Q3, `q3.summary` : INVALIDE, puis
FAIL, puis À TRANCHER, puis PASS ; jamais PASS faute de contrôle ou d'étape)."""
from __future__ import annotations

from harness.results import Check
from q3 import summary as q3summary
from q3.summary import CaVerdict, exit_code, verdicts_of  # noqa: F401  (réexportés : `run_q3.finish`)

from . import checks

SCOPE: tuple[tuple[str, str, bool], ...] = (
    (checks.REFERENCE.image_ca, "CA-169 référence : médiane >= 60 i/s et p99 <= 25 ms, à chaque passe", False),
    (checks.REFERENCE.rate_ca, "CA-169 référence : débit >= 1 an/s, à chaque passe, mêmes images", False),
    (checks.TIGHT.image_ca, "CA-169 variante serrée : médiane >= 60 i/s et p99 <= 25 ms, à chaque passe", False),
    (checks.TIGHT.rate_ca, "CA-169 variante serrée : débit >= 0,1 an/s, à chaque passe, mêmes images", False),
    (checks.FLUIDITY_CA, "hors D151 : fluidité de la date affichée (reculs, images périmées), à chaque passe des deux scènes", False),
    (checks.COST_CA, "CA-169 : coût d'un pas, pour calibrer le débit estimé : consigné, sans seuil", True),
    ("CA-03", "aucune panique ni plantage sur les exécutions", False),
)
REQUIRED_STEPS: dict[str, tuple[str, ...]] = {
    checks.REFERENCE.image_ca: ("probe", "e21-reference"), checks.REFERENCE.rate_ca: ("probe", "e21-reference"),
    checks.TIGHT.image_ca: ("probe", "e21-tight"), checks.TIGHT.rate_ca: ("probe", "e21-tight"), checks.COST_CA: ("e21-cost",),
    checks.FLUIDITY_CA: ("probe", "e21-reference", "e21-tight"),
}


def verdicts(all_checks: list[Check], steps_present: list[str] | None = None) -> list[CaVerdict]:
    return verdicts_of(SCOPE, REQUIRED_STEPS, all_checks, steps_present)


def render_summary(vs: list[CaVerdict], header: dict, all_checks: list[Check], official: bool, notes: list[str], reason: str = "",
                   title: str = "CA-169") -> str:
    """Synthèse de Q3, plus la fluidité de chaque passe (affichée même sans alerte)."""
    text = q3summary.render_summary(vs, header, all_checks, official, notes, reason, title)
    lines = ["", "## Fluidité de la date affichée, par passe (hors seuils D151)", ""]
    rows = [c for c in all_checks if c.ca == checks.FLUIDITY_CA and "changesPerS" in c.data]
    if not rows:
        return text + "\n".join([*lines, "Non relevée.", ""])
    lines += ["| Scène | Passe | Changements de date par seconde | Arrêt le plus long | Reculs | Plus grand recul | Images périmées | Verdict |",
              "|---|---|---|---|---|---|---|---|"]
    for c in rows:
        d = c.data
        lines.append(f"| {d['scene']} | {d['passe']} | {d['changesPerS']:.1f} | {d['longestStopS']:.2f} s | {d['backwardSteps']} | "
                     f"{d['largestBackwardDays']:.2f} j | {100 * d['staleShare']:.1f} % | {c.status} |")
    return text + "\n".join([*lines, ""])
