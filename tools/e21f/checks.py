"""Contrôles propres à la campagne finale d'E2.1 (purs, testés). Seuils : spec 005 § 5 et CA-192 à CA-194.

Les seuils d'images et de débit sont ceux du banc d'entrée (`e21.checks`), rejoués tels quels sur le produit gelé ; ombres,
mémoire et démarrage réutilisent les contrôles de 4c et de Q3. Ici : fil de rendu, délai d'effet, débit estimé, surcoût des
sources secondaires, découpage du démarrage par phase.
"""
from __future__ import annotations

import re
from dataclasses import replace
from pathlib import Path

from harness import analysis
from harness.results import ALERT, FAIL, INFO, Check, verdict
from harness.stats import median

from e21 import checks as e21checks

REFERENCE_CA, TIGHT_CA = "192-REF", "192-SER"
SHADOW_CA, RENDER_CA, STARTUP_CA, MEMORY_CA, LIGHTS_CA = "192-OMBRES", "192-RENDU", "192-DEMARRAGE", "192-MEMOIRE", "192-SOURCES"
FLUIDITY_CA = "192-FLUIDITE"
LATENCY_CA, RATE_CA, PACING_CA = "CA-193", "CA-194", "CA-202"

LATENCY_MAX_S = 0.5                                   # ENF-27 (2), D151
LATENCY_CLASSES = (("star", "étoile créée"), ("planet", "planète créée"), ("modify", "astre modifié"))
RATE_FACTOR = 2.0                                     # CA-194
RATE_SCENES = (("tight", "variante serrée"), ("moon", "variante lune"))
REFERENCE_BODIES = 10                                 # astres créés de la scène de référence (§ 5)
LIGHTS_BUDGET_MS = 0.3                                # ADR-0031, non bloquant
STOP_MAX_S = 0.05                                     # CA-202 : date affichée jamais figée plus de 50 ms

# Étapes du banc d'entrée (`e21.steps.step_scene`) -> critères de la campagne finale.
SCENE_MAP = {e21checks.REFERENCE.image_ca: REFERENCE_CA, e21checks.REFERENCE.rate_ca: REFERENCE_CA,
             e21checks.TIGHT.image_ca: TIGHT_CA, e21checks.TIGHT.rate_ca: TIGHT_CA, e21checks.FLUIDITY_CA: FLUIDITY_CA}


def relabel(checks: list[Check], ca: str) -> list[Check]:
    """Tous les contrôles sous le critère `ca` ; `CA-03` (plantage, panique) reste transverse."""
    return [c if c.ca == "CA-03" else replace(c, ca=ca) for c in checks]


def relabel_scene(checks: list[Check]) -> list[Check]:
    """Images et débit d'une scène sous un seul critère (mesurés sur les mêmes images) ; les contrôles de validité, que le banc
    d'entrée répétait sur les deux, ne sont gardés qu'une fois."""
    out: list[Check] = []
    seen: set[tuple[str, str, str, str]] = set()
    for c in checks:
        moved = replace(c, ca=SCENE_MAP.get(c.ca, c.ca))
        key = (moved.ca, moved.name, moved.measured, moved.status)
        if key not in seen:
            seen.add(key)
            out.append(moved)
    return out


def render_thread_check(scene: str, medians_ms: list[float], passes: int) -> Check:
    name = f"[{scene}] CPU actif du fil de rendu, médiane des passes"
    threshold = f"<= {analysis.CPU_ACTIVE_REF_MEDIAN_MS:g} ms"
    if len(medians_ms) < passes:
        return Check(RENDER_CA, name, FAIL, f"{len(medians_ms)} passe(s)", threshold, "ENF-27", "non prouvé")
    m = median(medians_ms)
    return Check(RENDER_CA, name, verdict(m <= analysis.CPU_ACTIVE_REF_MEDIAN_MS), f"{m:.3f} ms", threshold, "ENF-27",
                 ", ".join(f"{v:.3f}" for v in medians_ms) + " ms par passe")


def pacing_checks(scene_checks: list[Check], passes: int) -> list[Check]:
    """CA-202 (D163), variante serrée : la date affichée ne recule jamais et n'est jamais figée plus de 50 ms, à chaque passe.
    Lit les relevés de fluidité du banc d'entrée."""
    rows = [c.data for c in scene_checks if c.data.get("scene") == e21checks.TIGHT.name]
    name = "[variante serrée] aucun recul de la date, arrêt le plus long, à chaque passe"
    threshold = f"0 recul et arrêt <= {1000 * STOP_MAX_S:g} ms"
    if len(rows) != passes:
        return [Check(PACING_CA, name, FAIL, f"{len(rows)} passe(s)", threshold, "D163", "non prouvé")]
    ok = all(r["backwardSteps"] == 0 and r["longestStopS"] <= STOP_MAX_S for r in rows)
    shown = ", ".join(f"{r['backwardSteps']} recul(s) / {1000 * r['longestStopS']:.0f} ms" for r in rows)
    return [Check(PACING_CA, name, verdict(ok), shown, threshold, "D163")]


def latency_checks(rows: list[dict[str, str]], trials: int) -> list[Check]:
    """CA-193 : médiane par classe, essai sans image = infini ; une classe incomplète est un FAIL."""
    out = []
    for key, label in LATENCY_CLASSES:
        got = [r for r in rows if r.get("class") == key]
        name = f"[{label}] validation -> première image modifiée, médiane de {trials}"
        threshold = f"<= {LATENCY_MAX_S:g} s"
        if len(got) != trials or len({r.get("trial") for r in got}) != trials:
            out.append(Check(LATENCY_CA, name, FAIL, f"{len(got)} essai(s)", threshold, "ENF-27", "essais manquants ou en double"))
            continue
        values = [float(r.get("seconds", "inf")) for r in got]
        m, worst = median(values), max(values)
        lost = sum(1 for v in values if v == float("inf"))
        out.append(Check(LATENCY_CA, name, verdict(m <= LATENCY_MAX_S), f"{m:.3f} s", threshold, "ENF-27",
                         f"pire {worst:.3f} s, {lost} essai(s) sans image"))
    return out


def estimate_checks(rates: list[dict[str, str]], build: list[dict[str, str]]) -> list[Check]:
    """CA-194 : estimé contre mesuré à un facteur 2 au plus ; aucun avertissement en construisant la référence."""
    out = []
    for key, label in RATE_SCENES:
        got = [r for r in rates if r.get("scene") == key]
        name = f"[{label}] débit estimé contre débit maximal mesuré"
        threshold = f"facteur <= {RATE_FACTOR:g}"
        try:
            (row,) = got
            estimated, measured = float(row["estimated"]), float(row["measured"])
            factor = max(estimated / measured, measured / estimated)
        except (ValueError, KeyError, ZeroDivisionError):
            out.append(Check(RATE_CA, name, FAIL, f"{len(got)} ligne(s)", threshold, "EF-50", "ligne absente ou illisible"))
            continue
        out.append(Check(RATE_CA, name, verdict(factor <= RATE_FACTOR), f"facteur {factor:.2f}", threshold, "EF-50",
                         f"estimé {estimated:.3f} an/s, mesuré {measured:.3f} an/s, sans rendu ni plafond"))
    warned = [r.get("body", "?") for r in build if r.get("warns") != "false"]
    complete = len(build) == REFERENCE_BODIES
    out.append(Check(RATE_CA, "construction de la scène de référence sans avertissement de ralentissement",
                     verdict(complete and not warned),
                     f"{len(build)} saisies évaluées, avertissement sur : {', '.join(warned) or 'aucune'}",
                     f"{REFERENCE_BODIES} saisies, aucun", "EF-50"))
    return out


def lights_checks(rows: list[dict[str, str]]) -> list[Check]:
    name = "surcoût GPU des sources secondaires (2 étoiles de plus que le Soleil, 1080p)"
    try:
        (row,) = rows
        delta, base, with_ms = float(row["delta_ms"]), float(row["base_ms"]), float(row["with_ms"])
    except (ValueError, KeyError):
        return [Check(LIGHTS_CA, name, FAIL, f"{len(rows)} ligne(s)", "1 ligne E21F-LIGHTS", "CA-192", "non mesuré")]
    return [Check(LIGHTS_CA, name, INFO if delta <= LIGHTS_BUDGET_MS else ALERT, f"{delta:.3f} ms ({base:.3f} -> {with_ms:.3f})",
                  f"<= {LIGHTS_BUDGET_MS:g} ms (consigné, non bloquant)", "ADR-0031")]


PHASE_LINE = re.compile(r"^\s*([0-9.]+)\s+phase\s+phase=(\S+)")
# Phases du démarrage, dans l'ordre ; la durée d'une phase va jusqu'au début de la suivante (`frame` : première image).
PHASES = ("adapter", "event_loop", "window", "renderer", "source", "sky", "frame")


def phase_durations(text: str) -> dict[str, float]:
    """Durées (s) des phases de démarrage d'un `phase.log` ; {} s'il en manque une."""
    starts: dict[str, float] = {}
    for line in text.splitlines():
        m = PHASE_LINE.match(line)
        if m and m.group(2) in PHASES:
            starts.setdefault(m.group(2), float(m.group(1)))
    if set(starts) != set(PHASES):
        return {}
    out = {name: starts[after] - starts[name] for name, after in zip(PHASES, PHASES[1:])}
    out["total"] = starts["frame"]
    return out


def median_phases(logs: list[Path]) -> dict[str, float]:
    rows = [d for d in (phase_durations(p.read_text(encoding="utf-8")) for p in logs if p.is_file()) if d]
    return {k: median([r[k] for r in rows]) for k in rows[0]} if rows else {}


def phase_checks(now: dict[str, float], before: dict[str, float]) -> list[Check]:
    """Découpage consigné, sans seuil : il dit OÙ le démarrage a changé depuis la campagne 4c n° 3."""
    if not now:
        return [Check(STARTUP_CA, "découpage du démarrage par phase (phase.log)", ALERT, "illisible", "consigné")]
    shown = ", ".join(f"{k} {now[k]:.3f}" + (f" ({now[k] - before[k]:+.3f})" if k in before else "") for k in now)
    return [Check(STARTUP_CA, "découpage du démarrage par phase, s (écart à la campagne 4c n° 3)", INFO, shown, "consigné",
                  detail="renderer : pipelines et shaders ; source : données et monde ; sky : catalogue d'étoiles")]


