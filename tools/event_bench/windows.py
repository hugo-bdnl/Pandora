"""Fenêtres de calcul de CA-104 : une seule définition, lue par `fetch` (Horizons) et par le banc Rust (CSV `windows.csv`).

Instants en TDB, secondes depuis J2000 (2000-01-01 12:00:00 TDB). Les fenêtres d'événements sont au pas de 2 min (les deux
trajectoires sont interpolées par Hermite cubique, erreur contrôlée par `track.hermite_error_check`) ; les balayages
(`scan-*`) au pas de 30 min servent à vérifier qu'aucun événement n'a été oublié avant « les deux premiers après ... ».

Marges : le temps de lumière Soleil -> Jupiter est de 43 min (5,2 ua), Soleil -> Terre de 8,3 min : chaque fenêtre commence au
moins 1 h avant le premier contact attendu (`ombres-eclipses.md` § 5.1).
"""
from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime, timedelta

J2000 = datetime(2000, 1, 1, 12, 0, 0)

EARTH_BODIES = ("Sun", "Earth", "Moon")
JUPITER_BODIES = ("Sun", "Jupiter", "Io", "Europa", "Ganymede", "Callisto")


@dataclass(frozen=True)
class Window:
    name: str
    group: str  # "earth" ou "jupiter"
    start: str  # "AAAA-MM-JJ HH:MM" TDB
    stop: str
    step_s: int
    note: str

    @property
    def bodies(self) -> tuple[str, ...]:
        return EARTH_BODIES if self.group == "earth" else JUPITER_BODIES

    @property
    def start_tdb_s(self) -> int:
        return tdb_s(self.start)

    @property
    def stop_tdb_s(self) -> int:
        return tdb_s(self.stop)

    @property
    def step_label(self) -> str:
        return f"{self.step_s // 60} m"


def tdb_s(calendar: str) -> int:
    """Secondes TDB depuis J2000 d'une date « AAAA-MM-JJ HH:MM » (échelle TDB, calendrier grégorien proleptique)."""
    delta = datetime.strptime(calendar, "%Y-%m-%d %H:%M") - J2000
    return delta.days * 86400 + delta.seconds


def calendar_of(t_tdb_s: float) -> str:
    """Date TDB « AAAA-MM-JJ HH:MM:SS.s » d'un instant (secondes depuis J2000)."""
    whole = int(t_tdb_s // 1)
    dt = J2000 + timedelta(seconds=whole)
    tenth = int(round((t_tdb_s - whole) * 10))
    if tenth == 10:
        dt += timedelta(seconds=1)
        tenth = 0
    return dt.strftime("%Y-%m-%d %H:%M:%S") + f".{tenth}"


# Éclipses : instants NASA (TD) de `ombres-eclipses.md` § 4 et § 5 ; fenêtre = maximum +/- 4 h (Lune : contacts U1 à U4 à +/- 1,9 h).
# Galiléens : entrées / sorties attendues de `ombres-eclipses.md` § 5.1, fenêtre = [entrée - 2,5 h, sortie + 1,5 h].
WINDOWS: tuple[Window, ...] = (
    Window("lunar-2026-03-03", "earth", "2026-03-03 07:30", "2026-03-03 16:00", 120, "TOL-75 : maximum NASA 11:34:52,1 TD"),
    Window("solar-2026-08-12", "earth", "2026-08-12 14:00", "2026-08-12 21:00", 120, "TOL-75 : maximum NASA 17:47:05 TD"),
    Window("solar-2035-09-02", "earth", "2035-09-01 22:00", "2035-09-02 06:00", 120, "TOL-64 : maximum NASA 01:56:46 TD"),
    Window("lunar-2036-02-11", "earth", "2036-02-11 17:30", "2036-02-12 03:00", 120, "TOL-64 : maximum NASA 22:13:06 TD, U1 à U4"),
    Window("jup-2036-01-01", "jupiter", "2036-01-01 15:00", "2036-01-01 21:30", 120, "Io 17:29-19:38"),
    Window("jup-2036-01-02", "jupiter", "2036-01-02 12:00", "2036-01-02 21:30", 120, "Europe 15:24-17:55, Ganymède 17:49-19:20"),
    Window("jup-2036-01-03", "jupiter", "2036-01-03 09:30", "2036-01-03 16:00", 120, "Io 11:58-14:07"),
    Window("jup-2036-01-06", "jupiter", "2036-01-06 02:00", "2036-01-06 09:00", 120, "Europe 04:42-07:13"),
    Window("jup-2036-01-09", "jupiter", "2036-01-09 19:00", "2036-01-10 01:00", 120, "Ganymède 21:50-23:21"),
    Window("jup-2037-05-27", "jupiter", "2037-05-27 01:30", "2037-05-27 08:30", 120, "Callisto 04:20-06:27"),
    Window("jup-2037-06-12", "jupiter", "2037-06-12 19:30", "2037-06-13 02:30", 120, "Callisto 22:19-00:42"),
    Window("scan-2036-01", "jupiter", "2036-01-01 00:00", "2036-01-10 12:00", 1800, "balayage des trois premières galiléennes"),
    Window("scan-2037-05", "jupiter", "2037-05-15 00:00", "2037-06-14 12:00", 1800, "balayage de Callisto"),
)


def by_name(name: str) -> Window:
    for w in WINDOWS:
        if w.name == name:
            return w
    raise KeyError(name)


def csv_text() -> str:
    """Contenu de `windows.csv`, lu par `e12_4b_bench.rs` : `nom,groupe,debut_tdb_s,fin_tdb_s,pas_s`."""
    lines = ["name,group,start_tdb_s,stop_tdb_s,step_s"]
    for w in WINDOWS:
        lines.append(f"{w.name},{w.group},{w.start_tdb_s},{w.stop_tdb_s},{w.step_s}")
    return "\n".join(lines) + "\n"
