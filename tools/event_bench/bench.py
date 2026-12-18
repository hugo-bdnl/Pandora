"""Banc CA-104 : applique `detect` à un dossier de trajectoires (Horizons ou Pandora) et compare deux dossiers.

Un dossier contient un CSV par fenêtre de `windows.WINDOWS` (format commun de `track`). Les corps barycentriques sont
`Sun, Earth, Moon` (fenêtres Terre) et `Sun, Jupiter, Io, Europa, Ganymede, Callisto` (fenêtres Jupiter).
"""
from __future__ import annotations

import math
from dataclasses import dataclass
from pathlib import Path

from . import detect, track, windows
from .geometry import JupiterShadow, MoonEarthSun
from .windows import Window

EARTH_MARGIN_START_S = 900.0  # 15 min : temps de lumière Soleil-Terre (8,3 min) et de la Lune
EARTH_MARGIN_STOP_S = 300.0
JUPITER_MARGIN_START_S = 3000.0  # 50 min : temps de lumière Soleil-Jupiter (43 min)
SCAN_MARGIN_START_S = 3600.0
GALILEANS = ("Io", "Europa", "Ganymede", "Callisto")


@dataclass(frozen=True)
class Analysis:
    """Résultats de détection d'un dossier : éclipses par fenêtre, transits par (fenêtre, lune)."""

    lunar: dict[str, detect.LunarEclipse]
    solar: dict[str, detect.SolarEclipse]
    transits: dict[tuple[str, str], list[detect.Transit]]


def load_window(directory: Path, window: Window) -> dict[str, track.Track]:
    return track.read_csv(directory / f"{window.name}.csv")


def analyse(directory: Path, names: tuple[str, ...] | None = None) -> Analysis:
    lunar: dict[str, detect.LunarEclipse] = {}
    solar: dict[str, detect.SolarEclipse] = {}
    found: dict[tuple[str, str], list[detect.Transit]] = {}
    for w in windows.WINDOWS:
        if names is not None and w.name not in names:
            continue
        tr = load_window(directory, w)
        if w.group == "earth":
            geo = MoonEarthSun(tr["Sun"], tr["Earth"], tr["Moon"])
            t0, t1 = w.start_tdb_s + EARTH_MARGIN_START_S, w.stop_tdb_s - EARTH_MARGIN_STOP_S
            if w.name.startswith("lunar"):
                lunar[w.name] = detect.lunar_eclipse(geo, t0, t1)
            else:
                solar[w.name] = detect.solar_eclipse(geo, t0, t1)
        else:
            margin = SCAN_MARGIN_START_S if w.name.startswith("scan") else JUPITER_MARGIN_START_S
            step = 300.0 if w.name.startswith("scan") else 60.0
            for moon in GALILEANS:
                shadow = JupiterShadow(tr["Sun"], tr["Jupiter"], tr[moon])
                found[(w.name, moon)] = detect.transits(shadow, w.start_tdb_s + margin, w.stop_tdb_s, step)
    return Analysis(lunar, solar, found)


def first_transits(analysis: Analysis, scan: str, moon: str, after_s: float, count: int = 2,
                   max_impact: float = 1.0) -> list[detect.Transit]:
    """Les `count` premiers transits de `moon` après `after_s` (entrée >= after_s) de paramètre d'impact <= `max_impact`."""
    items = [t for t in analysis.transits[(scan, moon)] if t.entry_s >= after_s and t.impact <= max_impact]
    return sorted(items, key=lambda t: t.entry_s)[:count]


def deg(rad: float) -> float:
    return math.degrees(rad)


def umbra_penumbra_deg(eclipse: detect.LunarEclipse) -> tuple[float, float]:
    """Rayons angulaires (degrés) de l'ombre et de la pénombre au maximum, vus du centre de la Terre à la distance de la Lune
    (la grandeur que la page NASA appelle `U. Radius` et `P. Radius`)."""
    g = eclipse.at_maximum
    return deg(g["umbra_m"] / g["moon_distance_m"]), deg(g["penumbra_m"] / g["moon_distance_m"])
