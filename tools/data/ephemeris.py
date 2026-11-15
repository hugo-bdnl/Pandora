"""Grille journalière Horizons des 14 corps, `data/ephemeris/<année>.json` (ADR-0004, ADR-0018, EF-01).

Plage : 1976-01-01 00:00 TDB (JD 2442778,5) à 2076-12-31 00:00 TDB (JD 2479668,5), 36 891 nœuds (validation.md § Plage
de T0). Une requête Horizons par corps et par période (36 891 lignes, ~7 s), séquentielles.
"""

from __future__ import annotations

import json
from datetime import date
from pathlib import Path
from typing import Callable, Optional

from . import bodies as bodies_mod
from .horizons import API_URL, BASE_PARAMS, Client, Row, Table, jd_to_tdb_s, url_for_range

FIRST_YEAR = 1976
LAST_YEAR = 2076
# Une seule requête par corps pour toute la plage : Horizons calcule les petits corps (Cérès, Pallas, Vesta : « JPL#… »)
# à partir de la requête (écarts mesurés le 2026-10-27 : jusqu'à 295 m entre deux plages de requête différentes), donc
# découper en périodes créerait des raccords. Les corps DE441 sont insensibles à la plage (égalité bit à bit mesurée).
CHUNK_YEARS = LAST_YEAR - FIRST_YEAR + 1
FORMAT = "pandora-ephemeris"
VERSION = 1
_MONTHS = ("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")
_J2000_ORDINAL = date(2000, 1, 1).toordinal()


def jd_of_jan_1(year: int) -> float:
    """JD (00:00) du 1er janvier de `year`, calendrier grégorien (JD 2451544,5 = 2000-01-01 00:00)."""
    return 2451544.5 + (date(year, 1, 1).toordinal() - _J2000_ORDINAL)


def days_in_year(year: int) -> int:
    return date(year + 1, 1, 1).toordinal() - date(year, 1, 1).toordinal()


def calendar_label(jd: float) -> str:
    """Étiquette de date des lignes Horizons pour un JD demi-entier : « A.D. 1976-Jan-01 00:00:00.0000 »."""
    d = date.fromordinal(_J2000_ORDINAL + int(jd - 2451544.5))
    return f"A.D. {d.year:04d}-{_MONTHS[d.month - 1]}-{d.day:02d} 00:00:00.0000"


def chunk_ranges(first_year: int = FIRST_YEAR, last_year: int = LAST_YEAR) -> list[tuple[int, int]]:
    """Périodes (année de début, année de fin incluse) de CHUNK_YEARS ans."""
    out = []
    year = first_year
    while year <= last_year:
        end = min(year + CHUNK_YEARS - 1, last_year)
        out.append((year, end))
        year = end + 1
    return out


def fetch_body(
    client: Client, command: str, first_year: int = FIRST_YEAR, last_year: int = LAST_YEAR
) -> tuple[list[Row], str, str, str]:
    """Lignes journalières d'un corps, source déclarée par Horizons, cible, date d'extraction (la plus récente)."""
    rows: list[Row] = []
    sources, targets, dates = set(), set(), set()
    for start, end in chunk_ranges(first_year, last_year):
        first_jd = jd_of_jan_1(start)
        last_jd = jd_of_jan_1(end + 1) - 1.0
        table: Table = client.table(url_for_range(command, first_jd, last_jd))
        expected = int(last_jd - first_jd) + 1
        if len(table.rows) != expected:
            raise ValueError(f"{command} {start}-{end} : {len(table.rows)} lignes, {expected} attendues")
        for k, row in enumerate(table.rows):
            jd = first_jd + k
            if row.jd_tdb != jd or row.calendar != calendar_label(jd):
                raise ValueError(f"{command} : ligne {k} = {row.jd_tdb} {row.calendar}, attendu JD {jd}")
        rows.extend(table.rows)
        sources.add(table.source)
        targets.add(table.target)
        dates.add(table.fetched_utc)
    if len(sources) != 1:
        raise ValueError(f"{command} : sources Horizons différentes selon la période : {sorted(sources)}")
    return rows, sources.pop(), sorted(targets)[0], max(dates)


def year_document(year: int, per_body: list[dict], base_year: int = FIRST_YEAR) -> dict:
    """Document d'une année. `per_body` : une entrée par corps (ordre de bodies.json), lignes depuis `base_year`."""
    first = int(jd_of_jan_1(year) - jd_of_jan_1(base_year))
    count = days_in_year(year)
    entries = []
    for body in per_body:
        entries.append(
            {
                "horizons_id": body["horizons_id"],
                "name": body["name"],
                "target": body["target"],
                "horizons_source": body["horizons_source"],
                "source": body["source"],
                "extracted_utc": body["extracted_utc"],
                "states": [r.state_si for r in body["rows"][first : first + count]],
            }
        )
    params = {k: v for k, v in BASE_PARAMS.items() if k != "format"}
    return {
        "format": FORMAT,
        "version": VERSION,
        "year": year,
        "frame": "ICRF",
        "centre": "500@0 (barycentre du systeme solaire)",
        "time_scale": "TDB",
        "units": "m et m/s (km et km/s de Horizons multiplies par 1000)",
        "request": {"url": API_URL, "params": params, "time": "START_TIME/STOP_TIME en JD, STEP_SIZE='1 d'"},
        "first_epoch_tdb_s": jd_to_tdb_s(jd_of_jan_1(year)),
        "step_s": 86400.0,
        "count": count,
        "bodies": entries,
    }


def write_year(document: dict, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    out = ["{"]
    for key, value in document.items():
        if key != "bodies":
            out.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    out.append('  "bodies": [')
    blocks = []
    for body in document["bodies"]:
        head = {k: v for k, v in body.items() if k != "states"}
        head_text = json.dumps(head, ensure_ascii=False)[:-1]  # sans « } » final
        states = ",\n".join("      " + json.dumps(s) for s in body["states"])
        blocks.append(f'    {head_text}, "states": [\n{states}\n    ]}}')
    out.append(",\n".join(blocks))
    out.append("  ]")
    out.append("}")
    tmp = path.with_suffix(".tmp")
    tmp.write_text("\n".join(out) + "\n", encoding="utf-8")
    tmp.replace(path)


def build_all(
    client: Client,
    out_dir: Path,
    sources: list[dict],
    first_year: int = FIRST_YEAR,
    last_year: int = LAST_YEAR,
    log: Callable[[str], None] = print,
    specs: Optional[tuple] = None,
) -> int:
    """Interroge Horizons (ou le cache) pour les 14 corps et écrit un fichier par année. Renvoie le nombre de fichiers."""
    specs = specs or bodies_mod.BODIES
    source_id = bodies_mod.resolve_source(sources, bodies_mod.KEY_STATES)
    per_body = []
    for spec in specs:
        rows, horizons_source, target, extracted = fetch_body(client, spec.horizons_id, first_year, last_year)
        log(f"{spec.name} ({spec.horizons_id}) : {len(rows)} jours, source {horizons_source}")
        per_body.append(
            {
                "horizons_id": spec.horizons_id,
                "name": spec.name,
                "target": target,
                "horizons_source": horizons_source,
                "source": source_id,
                "extracted_utc": extracted,
                "rows": rows,
            }
        )
    for year in range(first_year, last_year + 1):
        write_year(year_document(year, per_body, first_year), out_dir / f"{year}.json")
    return last_year - first_year + 1
