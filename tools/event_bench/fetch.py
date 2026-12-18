"""Extraction Horizons des fenêtres de CA-104 (réseau : au build seulement, jamais à l'exécution du produit).

Paramètres : ceux de `docs/physics/validation.md` (« Extraction Horizons » et « Extraction Horizons des sous-systèmes ») :
`EPHEM_TYPE='VECTORS'`, `REF_SYSTEM='ICRF'`, `REF_PLANE='FRAME'`, `VEC_TABLE='2'`, `VEC_CORR='NONE'`, `OUT_UNITS='KM-S'`,
`TIME_TYPE='TDB'`, `CSV_FORMAT='YES'`. Soleil, Terre, Lune : `500@0` (DE441) ; Jupiter et ses lunes : barycentre `5` en `500@0`
(DE441) PLUS le décalage `599` / `501`..`504` en `500@5` (JUP365), jamais `599@0` (interdit par validation.md : source
différente du barycentre DE441). Une requête par corps et par fenêtre, séquentielles (une par seconde au plus).

Sortie : `<out>/<fenêtre>.csv` au format commun de `track` (m, m/s), avec en commentaires : URL de chaque requête, source déclarée par
Horizons pour chaque corps, version de l'API, date de la requête (UTC). Usage, depuis `tools/` :

    python -m event_bench.fetch --out ../measurements/q4-e1.2/horizons [--cache ../.cache/horizons-4b] [--only NOM ...]
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

from data.horizons import Client, Table, request_url

from . import track, windows
from .windows import Window

# (nom du corps, COMMAND, CENTER, nom du barycentre à ajouter ou None)
EARTH_QUERIES = (("Sun", "10", "500@0", None), ("Earth", "399", "500@0", None), ("Moon", "301", "500@0", None))
JUPITER_QUERIES = (
    ("Sun", "10", "500@0", None),
    ("barycentre5", "5", "500@0", None),
    ("Jupiter", "599", "500@5", "barycentre5"),
    ("Io", "501", "500@5", "barycentre5"),
    ("Europa", "502", "500@5", "barycentre5"),
    ("Ganymede", "503", "500@5", "barycentre5"),
    ("Callisto", "504", "500@5", "barycentre5"),
)


def window_url(window: Window, command: str, centre: str) -> str:
    return request_url(command, centre, START_TIME=window.start, STOP_TIME=window.stop, STEP_SIZE=window.step_label)


def track_of(name: str, table: Table, window: Window) -> track.Track:
    """`Table` Horizons -> `Track` (m, m/s) ; instants en secondes TDB, arrondis à la milliseconde (JD à 9 décimales)."""
    expected = (window.stop_tdb_s - window.start_tdb_s) // window.step_s + 1
    if len(table.rows) != expected:
        raise ValueError(f"{name} / {window.name} : {len(table.rows)} lignes reçues, {expected} attendues")
    times = tuple(round(r.t_tdb_s, 3) for r in table.rows)
    want = tuple(float(window.start_tdb_s + i * window.step_s) for i in range(expected))
    if any(abs(a - b) > 0.002 for a, b in zip(times, want)):
        raise ValueError(f"{name} / {window.name} : grille des instants différente de la demande")
    pos = tuple((r.state_si[0], r.state_si[1], r.state_si[2]) for r in table.rows)
    vel = tuple((r.state_si[3], r.state_si[4], r.state_si[5]) for r in table.rows)
    return track.Track(name, want, pos, vel)


def fetch_window(client: Client, window: Window) -> tuple[dict[str, track.Track], list[str]]:
    """Trajectoires de la fenêtre (corps barycentriques) et lignes de commentaire de provenance."""
    queries = EARTH_QUERIES if window.group == "earth" else JUPITER_QUERIES
    raw: dict[str, track.Track] = {}
    notes = [f"fenêtre {window.name} : {window.start} à {window.stop} TDB, pas {window.step_label} ({window.note})"]
    for name, command, centre, _ in queries:
        url = window_url(window, command, centre)
        table = client.table(url)
        raw[name] = track_of(name, table, window)
        notes.append(f"{name} : COMMAND={command} CENTER={centre} ; cible « {table.target} » source {{{table.source}}} ; "
                     f"API {table.api_version} ; requête du {table.fetched_utc} (UTC) ; {url}")
    out: dict[str, track.Track] = {}
    for name, command, centre, base in queries:
        if name.startswith("barycentre"):
            continue
        out[name] = track.combine(name, raw[base], raw[name]) if base else raw[name]
    return out, notes


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--cache", type=Path, default=None, help="cache des réponses brutes (reprise sans nouvelle requête)")
    parser.add_argument("--only", nargs="*", default=None, help="noms de fenêtres (défaut : toutes)")
    args = parser.parse_args(argv)
    args.out.mkdir(parents=True, exist_ok=True)
    client = Client(cache_dir=args.cache, min_interval_s=1.0)
    for window in windows.WINDOWS:
        if args.only and window.name not in args.only:
            continue
        tracks, notes = fetch_window(client, window)
        track.write_csv(args.out / f"{window.name}.csv", tracks, tuple(notes))
        print(f"{window.name} : {len(next(iter(tracks.values())).t)} instants, {len(tracks)} corps", file=sys.stderr)
    print(f"{client.network_requests} requêtes réseau", file=sys.stderr)
    return 0


if __name__ == "__main__":
    if __package__ in (None, ""):
        sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    raise SystemExit(main())
