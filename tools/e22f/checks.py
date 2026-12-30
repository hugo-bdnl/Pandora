"""Contrôles propres à la campagne finale d'E2.2a (CA-254, spec 006 § 5). Fonctions pures, testées.

Pendant une avance la date affichée est figée, puis saute à la date demandée (ADR-0033 § 5) : la fenêtre de mesure est la suite
d'images à date constante qui précède le saut. Images : écart entre deux débuts d'image (`t_wall_s`).
"""
from __future__ import annotations

from harness import analysis
from harness.results import ALERT, FAIL, INFO, PASS, Check, verdict
from harness.stats import median

ADVANCE_CA, RESTES_CA = "254-AVANCE", "254-RESTES"
JULIAN_YEAR_S = 31_557_600.0
ADVANCE_YEARS = 10_000.0
LONG_FRAME_S = 0.025                                   # CA-254 : aucune image > 25 ms due à la physique
FPS_MIN = analysis.FPS_MIN                             # 60 i/s
MIN_WINDOW_S, REHEARSAL_MIN_WINDOW_S = 60.0, 5.0       # une avance de 10 000 ans dure environ 3 min (CA-226)
REST_CASES = ("reference", "destroyed", "remnant", "remnant-close")


def advance_window(t_wall_s: list[float], sim_tdb_s: list[float]) -> tuple[int, int, float] | None:
    """(première image, image du saut, saut en années) : le plus grand saut vers l'avant et les images à date constante
    qui le précèdent. None : aucun saut d'au moins la moitié de l'avance demandée."""
    if len(sim_tdb_s) < 3:
        return None
    end = max(range(1, len(sim_tdb_s)), key=lambda i: sim_tdb_s[i] - sim_tdb_s[i - 1])
    jump_years = (sim_tdb_s[end] - sim_tdb_s[end - 1]) / JULIAN_YEAR_S
    if jump_years < ADVANCE_YEARS / 2:
        return None
    start = end - 1
    while start > 0 and sim_tdb_s[start - 1] == sim_tdb_s[end - 1]:
        start -= 1
    return start, end, jump_years


def advance_checks(label: str, t_wall_s: list[float], sim_tdb_s: list[float], min_window_s: float) -> list[Check]:
    window = advance_window(t_wall_s, sim_tdb_s)
    if window is None:
        return [Check(ADVANCE_CA, f"[{label}] avance lancée et menée au bout", FAIL, "aucun saut de date",
                      f"saut d'environ {ADVANCE_YEARS:g} ans", "validité", "geste raté (coordonnées) ou avance non terminée")]
    start, end, jump_years = window
    # La dernière image (celle du saut) reçoit la publication de l'état d'arrivée : elle compte.
    intervals = [b - a for a, b in zip(t_wall_s[start:end], t_wall_s[start + 1:end + 1])]
    span = t_wall_s[end] - t_wall_s[start]
    fps = 1.0 / median(intervals)
    long = [x for x in intervals if x > LONG_FRAME_S]
    return [
        Check(ADVANCE_CA, f"[{label}] date demandée atteinte", verdict(abs(jump_years - ADVANCE_YEARS) <= 1.0),
              f"{jump_years:.2f} ans", f"{ADVANCE_YEARS:g} ans", "validité"),
        Check(ADVANCE_CA, f"[{label}] fenêtre d'avance mesurée", verdict(span >= min_window_s), f"{span:.1f} s",
              f">= {min_window_s:g} s", "validité"),
        Check(ADVANCE_CA, f"[{label}] images pendant l'avance, médiane", verdict(fps >= FPS_MIN), f"{fps:.1f} i/s",
              f">= {FPS_MIN:g} i/s", "ENF-01"),
        # Une image longue n'est pas forcément due à la physique : attribution à la main (profil), jamais un PASS d'office.
        Check(ADVANCE_CA, f"[{label}] images > 25 ms pendant l'avance", ALERT if long else PASS,
              f"{len(long)} sur {len(intervals)}, pire {1000 * max(intervals):.1f} ms", "aucune due à la physique", "ENF-20",
              "à attribuer à la main" if long else ""),
    ]


def rest_checks(rows: list[dict]) -> list[Check]:
    """Débits autour d'un reste : consignés, sans seuil ; un cas absent ou en double est un échec."""
    out = []
    for case in REST_CASES:
        found = [r for r in rows if r.get("case") == case]
        name = f"débit, cas {case}"
        if len(found) != 1:
            out.append(Check(RESTES_CA, name, FAIL, f"{len(found)} relevé(s)", "1", "KA4", "non mesuré"))
            continue
        out.append(Check(RESTES_CA, name, INFO, f"{float(found[0]['measured']):.4f} an/s, {found[0]['bodies']} objets",
                         "consigné", "KA4"))
    return out
