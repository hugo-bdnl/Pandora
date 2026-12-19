"""Gestes de la mesure « produit plein écran » sur Saturne et Jupiter (CA-152) : pur, testé.

Même pilote (`tools/q3/drive.ps1`) et mêmes coordonnées 1080p que la scène de référence : recherche de la planète par la boîte de
recherche (le produit s'y rend et la cadre), capture plein écran, maintien. Pas de saut de date par défaut : la date de départ est
celle du produit, sauf Jupiter : `SHOT_START_UTC` fixe un instant par planète (transit d'ombre de lune, voir measurements/4c/PROTOCOLE.md § 9).
"""
from __future__ import annotations

from dataclasses import dataclass

from q3 import gestures

PLANETS = (("Saturne", "saturne"), ("Jupiter", "jupiter"))     # (texte saisi dans la recherche, nom de dossier)
# Saturne : l'ombre des anneaux est toujours visible, pas de saut. Jupiter : une ombre de lune galiléenne sur le disque n'existe qu'à certains
# instants ; candidat = milieu (UTC, TDB - 69,184 s) de la fenêtre `jup-2036-01-02` du banc D103 (measurements/q4-e1.2/windows.csv,
# 1136160000 à 1136194200 s TDB depuis J2000, 9,5 h, fenêtre choisie par le détecteur sur Horizons). À valider sur la capture ; dans la
# plage des masses-tests (1976-2076). Changer cette date impose une campagne officielle complète (PROTOCOLE.md § 5) : la valider avant,
# par une répétition `--rehearsal` (non officielle).
SHOT_START_UTC: dict[str, str | None] = {"Saturne": None, "Jupiter": "2036-01-02 16:44:00"}


@dataclass(frozen=True)
class ShotTiming:
    travel_ms: int      # attente après la recherche : vol et cadrage de la planète (chauffe)
    hold_ms: int        # maintien plein écran, fenêtre mesurée
    warmup_s: float     # retirée des statistiques (démarrage du pilote + gestes + vol)
    min_window_s: float


OFFICIAL = ShotTiming(travel_ms=9_000, hold_ms=25_000, warmup_s=13.0, min_window_s=10.0)
REHEARSAL = ShotTiming(travel_ms=3_000, hold_ms=6_000, warmup_s=6.0, min_window_s=2.0)


def shot_script(timing: ShotTiming, planet: str, capture: str, start_utc: str | None = None) -> str:
    fx, fy = gestures.FOCUS_CLICK
    bx, by = gestures.SEARCH_BOX_CLICK
    vx, vy = gestures.CURSOR_OVER_VIEW
    dx, dy = gestures.DATE_FIELD_CLICK
    gx, gy = gestures.DATE_GO_CLICK
    steps = [f"click:{fx}:{fy}"]
    if start_utc:
        steps += [f"click:{dx}:{dy}", "keys:^a", f"type:{start_utc}", f"click:{gx}:{gy}", f"wait:{gestures.JUMP_WAIT_MS}"]
    steps += [f"click:{bx}:{by}", f"type:{planet}", "keys:{ENTER}", f"wait:{timing.travel_ms}", f"move:{vx}:{vy}", f"shot:{capture}",
              f"wait:{timing.hold_ms}"]
    return ";".join(steps)


def expected_duration_s(timing: ShotTiming, start_utc: str | None = None) -> float:
    ms = 2 * gestures.CLICK_MS + gestures.TYPE_MS + gestures.KEYS_MS + gestures.MOVE_MS + timing.travel_ms + timing.hold_ms
    if start_utc:
        ms += 2 * gestures.CLICK_MS + gestures.KEYS_MS + gestures.TYPE_MS + gestures.JUMP_WAIT_MS
    return ms / 1000.0
