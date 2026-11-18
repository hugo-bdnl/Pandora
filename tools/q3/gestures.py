"""Scène de référence pilotée dans le produit : script de gestes pour `drive.ps1` (pur, testé).

Le produit n'a pas de scénario de mesure (ADR-0017 : `lab` seul en a). La scène de référence E1 à 1 an/s (CA-80) est donc
jouée par des gestes, comme en R3 (`measurements/r3/run_1080p.sh`, mode `manoeuvre`, mêmes coordonnées 1080p, zone client en
(0, 0)) : sélection du cran « 1 an/s » de la barre du temps, chauffe, puis zoom de 400 km à 10^5 au et retour, deux
rotations, recherche « Saturne ». Grammaire des étapes : voir `drive.ps1`.
"""
from __future__ import annotations

from dataclasses import dataclass

# Coordonnées de la zone client 1920 x 1080 (R3, `run_1080p.sh`). À recalibrer si la disposition de l'interface change :
# la capture `warmup.png` de chaque passe montre le cran actif, et le débit mesuré (an/s) échoue si le clic a manqué.
FOCUS_CLICK = (960, 540)
SPEED_1Y_CLICK = (690, 1034)       # cran « 1 an/s » de la barre du temps
CURSOR_OVER_VIEW = (1260, 340)
SEARCH_BOX_CLICK = (155, 24)
SEARCH_TEXT = "Saturne"


@dataclass(frozen=True)
class SceneTiming:
    """Durées de la scène. `official` : celles de la campagne ; `rehearsal` : version courte pour la répétition."""

    warmup_wait_ms: int       # attente après le clic « 1 an/s » (la chauffe de 10 s est retirée des statistiques)
    notches_near: int         # crans de molette vers la surface (400 km)
    notches_far: int          # crans de molette de 400 km à 10^5 au, puis retour
    notch_in_ms: int
    notch_out_ms: int
    drag_steps: int
    search_wait_ms: int
    tail_wait_ms: int
    shot_at_warmup: bool = True


OFFICIAL = SceneTiming(warmup_wait_ms=12_000, notches_near=10, notches_far=100, notch_in_ms=120, notch_out_ms=150,
                       drag_steps=60, search_wait_ms=7_000, tail_wait_ms=20_000)
REHEARSAL = SceneTiming(warmup_wait_ms=3_000, notches_near=10, notches_far=100, notch_in_ms=20, notch_out_ms=25,
                        drag_steps=20, search_wait_ms=1_500, tail_wait_ms=1_000)

# Surcoûts fixes du pilote (ms) par geste, mesurés sur drive.ps1 (click : 150 + 60 + 400 ; move : 300 ; type/keys : 300).
CLICK_MS, MOVE_MS, TYPE_MS, KEYS_MS, DRAG_STEP_MS = 610, 300, 300, 300, 16


def reference_scene_script(t: SceneTiming, warmup_shot: str | None = None) -> str:
    """Script `drive.ps1 -Do` de la scène de référence. `warmup_shot` : chemin de la capture prise pendant la chauffe."""
    fx, fy = FOCUS_CLICK
    sx, sy = SPEED_1Y_CLICK
    vx, vy = CURSOR_OVER_VIEW
    bx, by = SEARCH_BOX_CLICK
    steps = [f"click:{fx}:{fy}", f"click:{sx}:{sy}", f"move:{vx}:{vy}"]
    if warmup_shot and t.shot_at_warmup:
        steps.append(f"wait:{max(500, t.warmup_wait_ms // 3)}")
        steps.append(f"shot:{warmup_shot}")
        steps.append(f"wait:{t.warmup_wait_ms - max(500, t.warmup_wait_ms // 3)}")
    else:
        steps.append(f"wait:{t.warmup_wait_ms}")
    steps += [
        f"wheel:{t.notches_near}:{t.notch_in_ms}",
        f"wheel:{-t.notches_far}:{t.notch_out_ms}",
        f"wheel:{t.notches_far}:{t.notch_out_ms}",
        f"drag:{vx}:{vy}:500:{t.drag_steps}",
        f"drag:{vx}:{vy}:-500:{t.drag_steps}",
        f"click:{bx}:{by}",
        f"type:{SEARCH_TEXT}",
        "keys:{ENTER}",
        f"wait:{t.search_wait_ms}",
        f"wait:{t.tail_wait_ms}",
    ]
    return ";".join(steps)


def expected_duration_s(t: SceneTiming) -> float:
    """Durée du script (s), hors démarrage de PowerShell : sert à vérifier qu'il couvre chauffe + 60 s."""
    ms = 3 * CLICK_MS + MOVE_MS + t.warmup_wait_ms
    ms += t.notches_near * t.notch_in_ms + 2 * t.notches_far * t.notch_out_ms
    ms += 2 * t.drag_steps * DRAG_STEP_MS + CLICK_MS + TYPE_MS + KEYS_MS + t.search_wait_ms + t.tail_wait_ms
    return ms / 1000.0
