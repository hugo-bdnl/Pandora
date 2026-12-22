"""Scène de référence pilotée dans le produit : script de gestes pour `drive.ps1` (pur, testé).

Le produit n'a pas de scénario de mesure (ADR-0017 : `lab` seul en a). La scène de référence E1 à 1 an/s (CA-80) est donc
jouée par des gestes, comme en R3 (`measurements/r3/run_1080p.sh`, mode `manoeuvre`, mêmes coordonnées 1080p, zone client en
(0, 0)) : sélection du cran « 1 an/s » de la barre du temps, chauffe, puis zoom de 400 km à 10^5 au et retour, deux
rotations, recherche « Saturne ». Avant le cran, un saut de date vers 1980-01-01 (champ de date de la barre du temps) place
la fenêtre de mesure à 1 an/s à l'intérieur de la plage de simulation. Grammaire des étapes : voir `drive.ps1`.
"""
from __future__ import annotations

from dataclasses import dataclass

# Coordonnées de la zone client 1920 x 1080 (R3, `run_1080p.sh`). À recalibrer si la disposition de l'interface change :
# la capture `warmup.png` de chaque passe montre le cran actif, et le débit mesuré (an/s) échoue si le clic a manqué.
FOCUS_CLICK = (960, 540)
SPEED_1Y_CLICK = (690, 1034)       # cran « 1 an/s » de la barre du temps
DATE_FIELD_CLICK = (860, 1055)     # champ « Aller à la date (UTC) » de la barre du temps (relevé sur warmup.png de la campagne n° 1)
DATE_GO_CLICK = (973, 1055)        # bouton « Go » à droite du champ
CURSOR_OVER_VIEW = (1260, 340)
SEARCH_BOX_CLICK = (155, 24)
SEARCH_TEXT = "Saturne"
# Saut de date AVANT le cran 1 an/s : le produit démarre le 2026-01-01 et la plage s'arrête au 2076-12-31 (D42) ; à 1 an/s
# l'horloge atteindrait la borne en 52,85 s et resterait figée (campagne n° 1 : débit 0,605 an/s, 41 % d'images bornées).
# Depuis 1980-01-01 la scène entière (~78 s à 1 an/s) finit vers 2058 : marge de ~18 ans en haut et de 4 ans en bas (1976-01-01) ;
# 1990 laissait moins de 4 ans en haut. Les masses-tests couvrent 1976-2076.
START_DATE_UTC = "1980-01-01 00:00:00"
JUMP_WAIT_MS = 1_000               # attente après « Go » avant une recherche (Jupiter, `q4c.shots`) : la saisie dans la boîte de recherche ne dépend pas de la fin du saut
# Attente après « Go » avant le clic sur le cran 1 an/s de la scène. Le saut reconstruit le monde (masses-tests et lunes de la 4c) et dure
# 2,60 à 2,65 s entre l'appui sur « Go » et l'image de la nouvelle date (7 passes de la campagne n° 1 : 2,597 ; 2,604 ; 2,600 ; 2,608 ; 2,642 ; 2,649 s,
# `sim_stale` de la première image périmée à la première image à la nouvelle date). Avec 1,0 s, le clic tombait 1,1 à 1,2 s AVANT la fin du saut et
# le cran n'a pas pris (campagne n° 1 : horloge à 1 s/s sur toutes les passes). Entre l'appui sur « Go » et l'appui sur le cran il s'écoule
# 0,06 + 0,40 (fin de clic) + attente + 0,15 (pointeur) s ; avec 4,0 s : 4,61 s, soit 1,96 s (74 %) de marge sur le pire saut mesuré.
# Pas de condition observable depuis le pilote : `frames.csv` n'est écrit qu'à la sortie du produit, qui n'a pas de canal vers le harnais ;
# le contrôle a posteriori est `product.cran_checks` (passe INVALIDE si l'horloge ne dépasse pas 10 s/s) et l'arrêt anticipé de la campagne.
SCENE_JUMP_WAIT_MS = 4_000
START_YEAR = 1980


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


def reference_scene_script(t: SceneTiming, warmup_shot: str | None = None, jump: bool = True) -> str:
    """Script `drive.ps1 -Do` de la scène de référence. `warmup_shot` : chemin de la capture prise pendant la chauffe.
    `jump=False` : sans saut de date, pour la scène de charge (`--load-scene` démarre déjà en 1980 ; un saut reconstruirait le monde
    du jeu de données SANS la scène de charge)."""
    fx, fy = FOCUS_CLICK
    sx, sy = SPEED_1Y_CLICK
    vx, vy = CURSOR_OVER_VIEW
    bx, by = SEARCH_BOX_CLICK
    dx, dy = DATE_FIELD_CLICK
    gx, gy = DATE_GO_CLICK
    steps = [f"click:{fx}:{fy}"]
    if jump:
        steps += [f"click:{dx}:{dy}", "keys:^a", f"type:{START_DATE_UTC}", f"click:{gx}:{gy}", f"wait:{SCENE_JUMP_WAIT_MS}"]
    steps += [f"click:{sx}:{sy}", f"move:{vx}:{vy}"]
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


def seconds_before_notch(jump: bool = True) -> float:
    """Durée (s) du script avant l'appui sur le cran 1 an/s : jusque-là l'horloge court à 1 s/s (pas à 1 an/s)."""
    ms = CLICK_MS + (2 * CLICK_MS + KEYS_MS + TYPE_MS + SCENE_JUMP_WAIT_MS if jump else 0) + 150
    return ms / 1000.0


def expected_duration_s(t: SceneTiming, jump: bool = True) -> float:
    """Durée du script (s), hors démarrage de PowerShell : sert à vérifier qu'il couvre chauffe + 60 s."""
    ms = 5 * CLICK_MS + MOVE_MS + KEYS_MS + TYPE_MS + SCENE_JUMP_WAIT_MS + t.warmup_wait_ms
    if not jump:
        ms -= 2 * CLICK_MS + KEYS_MS + TYPE_MS + SCENE_JUMP_WAIT_MS   # ni champ de date, ni « Go », ni saisie, ni attente
    ms += t.notches_near * t.notch_in_ms + 2 * t.notches_far * t.notch_out_ms
    ms += 2 * t.drag_steps * DRAG_STEP_MS + CLICK_MS + TYPE_MS + KEYS_MS + t.search_wait_ms + t.tail_wait_ms
    return ms / 1000.0
