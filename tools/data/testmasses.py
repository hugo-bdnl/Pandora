"""Masses-tests réelles : liste figée, états Horizons aux époques de référence, fenêtres de rencontre, fichiers de `data/`.

Règles : `docs/physics/masses-tests-donnees.md` (§ 2 liste, § 3.2 époques, § 3.4 contrôles au build). Formats : en-tête de
`crates/data/src/testmasses.rs`. Réseau : seulement ici (jamais à l'exécution) ; requêtes séquentielles, une par seconde au
plus (point ouvert O-4).

Non fait ici (voir tools/data/README.md) : la fermeture par propagation (§ 3.4 point 2) exige l'intégrateur de production
(lot P3) ; l'estimation de masse (O-3) n'est pas inventée : `gm_m3_per_s2` n'est renseigné que si SBDB publie un GM.
"""

from __future__ import annotations

import json
import math
import urllib.parse
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path
from typing import Callable, Optional

from .ephemeris import _J2000_ORDINAL, jd_of_jan_1
from .horizons import (
    TLIST_MAX, Client, HorizonsError, jd_to_tdb_s, nongravitational, solution_epoch_jd, url_for_list, url_for_range,
)

SBQ_URL = "https://ssd-api.jpl.nasa.gov/sbdb_query.api"
CAD_URL = "https://ssd-api.jpl.nasa.gov/cad.api"
FIRST_YEAR, LAST_YEAR = 1976, 2076
FIRST_TESTMASS_ID = 1 << 20  # crates/data testmasses::FIRST_TESTMASS_OBJECT_ID
COMET_FIRST_JD = 2442794.5  # 1976-01-17 00:00 TDB
COMET_STEP_D = 32
COMET_COUNT = 1153  # k = 0..1152, dernière : 2076-12-21
ENCOUNTER_AU = 0.05
MAX_CONDITION_CODE = 5
INDEX_FORMAT = "pandora-testmasses-index"
YEAR_FORMAT = "pandora-testmasses-year"
VERSION = 1
NEWLINE = chr(10)
SBQ_FIELDS = "pdes,full_name,H,condition_code,prefix,GM"


@dataclass(frozen=True)
class Population:
    name: str
    kind: str  # asteroid | comet
    target: int
    filters: dict
    exclude: tuple[str, ...] = ()
    overflow_to: Optional[str] = None  # un objet exclu est remplacé par le suivant de cette population (§ 2)


POPULATIONS: tuple[Population, ...] = (
    Population("pha", "asteroid", 976, {"sb-kind": "a", "sb-ns": "n", "sb-group": "pha"}, overflow_to="main-belt"),
    Population("neo", "asteroid", 1024, {"sb-kind": "a", "sb-ns": "n", "sb-group": "neo",
                                         "sb-cdata": '{"AND":["pha|EQ|N"]}'}),
    Population("mars-crosser", "asteroid", 300, {"sb-kind": "a", "sb-ns": "n", "sb-class": "MCA"}),
    Population("main-belt", "asteroid", 5337, {"sb-kind": "a", "sb-ns": "n", "sb-class": "IMB,MBA,OMB"},
               exclude=("1", "2", "4")),
    Population("jupiter-trojan", "asteroid", 500, {"sb-kind": "a", "sb-ns": "n", "sb-class": "TJN"}),
    Population("centaur", "asteroid", 214, {"sb-kind": "a", "sb-ns": "n", "sb-class": "CEN"}, overflow_to="main-belt"),
    Population("tno", "asteroid", 1048, {"sb-kind": "a", "sb-ns": "n", "sb-class": "TNO"}, exclude=("134340",),
               overflow_to="main-belt"),
    Population("comet", "comet", 601, {"sb-kind": "c", "sb-ns": "n", "sb-cdata": '{"AND":["prefix|EQ|P"]}'},
               overflow_to="main-belt"),
)


@dataclass
class Candidate:
    designation: str
    name: str
    population: str
    kind: str
    h_mag: Optional[float]
    nongravitational: bool
    gm_km3_s2: Optional[float]

    @property
    def command(self) -> str:
        return f"DES={self.designation};CAP;" if self.kind == "comet" else f"{self.designation};"


@dataclass
class Fetched:
    candidate: Candidate
    source: str
    extracted_utc: str
    epochs: list[tuple[float, list[float]]] = field(default_factory=list)  # (JD, état SI)
    windows: list[tuple[float, float]] = field(default_factory=list)  # en JD
    e_sol_jd: float = 0.0  # époque de la solution d'orbite (en-tête Horizons)
    requests: int = 0  # requêtes Horizons de l'objet, sonde comprise


def _num(value: Optional[str]) -> Optional[float]:
    return None if value in (None, "") else float(value)


def sbq_candidates(client: Client, pop: Population, margin: int = 60) -> tuple[list[Candidate], str]:
    """Candidats triés (H croissant, puis numéro croissant), `target + margin` au plus pour pouvoir remplacer."""
    params = {"fields": SBQ_FIELDS, "sort": "H", "limit": str(pop.target + margin + len(pop.exclude)), **pop.filters}
    response, queried = client.get_json(SBQ_URL + "?" + urllib.parse.urlencode(params), _require_data)
    columns = response["fields"]
    out = []
    for row in response["data"]:
        r = dict(zip(columns, row))
        if r["pdes"] in pop.exclude:
            continue
        if pop.kind == "asteroid" and int(r["condition_code"] or 99) > MAX_CONDITION_CODE:
            continue
        out.append(Candidate(r["pdes"], r["full_name"].strip(), pop.name, pop.kind, _num(r["H"]), False, _num(r["GM"])))
    key = lambda c: (c.h_mag if c.h_mag is not None else math.inf, _number(c.designation))
    out.sort(key=key)
    return out, queried


def _require_data(response: dict) -> None:
    if "data" not in response:
        raise HorizonsError("réponse sans « data » : " + str(response)[:200])


def _number(designation: str) -> int:
    digits = "".join(ch for ch in designation if ch.isdigit())
    return int(digits) if digits else 0


def jd_july_2(year: int) -> float:
    return jd_of_jan_1(year) + (date(year, 7, 2) - date(year, 1, 1)).days


def asteroid_epoch_jds() -> list[float]:
    return [jd_july_2(y) for y in range(FIRST_YEAR, LAST_YEAR + 1)]


def comet_epoch_jds() -> list[float]:
    return [COMET_FIRST_JD + COMET_STEP_D * k for k in range(COMET_COUNT)]


def encounter_windows(encounters_jd: list[float]) -> list[tuple[float, float]]:
    """Fenêtres journalières [⌊t⌋−1 j, ⌈t⌉+1 j] (minuits TDB) ; rencontres à moins de 2 j l'une de l'autre fusionnées."""
    windows: list[list[float]] = []
    for t in sorted(encounters_jd):
        first = math.floor(t - 0.5) + 0.5 - 1.0
        last = math.ceil(t - 0.5) + 0.5 + 1.0
        if windows and (t - windows[-1][2]) < 2.0:
            windows[-1][1] = max(windows[-1][1], last)
            windows[-1][2] = t
        else:
            windows.append([first, last, t])
    return [(w[0], w[1]) for w in windows]


def cad_encounters(client: Client, designations: set[str]) -> tuple[dict[str, list[float]], str]:
    """Rencontres < 0,05 au (planètes, Lune, astéroïdes) de 1976 à 2077 par désignation, jours juliens TDB."""
    out: dict[str, list[float]] = {}
    dates: list[str] = []
    seen = set()
    for extra in ("neo=true", "neo=false&comet=true", "neo=false&comet=false"):
        url = (f"{CAD_URL}?body=ALL&date-min={FIRST_YEAR}-01-01&date-max={LAST_YEAR + 1}-01-01&dist-max={ENCOUNTER_AU}"
               f"&{extra}&sort=date")
        response, date_utc = client.get_json(url, _require_data)
        dates.append(date_utc)
        columns = response["fields"]
        for row in response.get("data", []):
            r = dict(zip(columns, row))
            key = (r["des"], r["jd"], r["body"])
            if r["des"] in designations and key not in seen:
                seen.add(key)
                out.setdefault(r["des"], []).append(float(r["jd"]))
    return out, min(dates)


@dataclass(frozen=True)
class Request:
    """Une requête Horizons : `kind` = `step` (START/STOP/STEP) ou `list` (TLIST) ; `jds` = dates attendues en retour."""

    kind: str
    jds: tuple[float, ...]
    step: str = ""

    def url(self, command: str) -> str:
        if self.kind == "step":
            return url_for_range(command, self.jds[0], self.jds[-1], self.step)
        return url_for_list(command, list(self.jds))


def _in_any(jd: float, windows: list[tuple[float, float]]) -> bool:
    return any(a <= jd <= b for a, b in windows)


def _window_between(a: float, b: float, windows: list[tuple[float, float]]) -> bool:
    return any(w0 < b and w1 > a for w0, w1 in windows)


def plan_requests(
    grid: list[float], step: str, e_sol_jd: float, windows: list[tuple[float, float]]
) -> list[Request]:
    """Recette d'extraction de masses-tests-donnees.md § 3.6 (Horizons intègre de `E_sol` à la PREMIÈRE date demandée).

    - Jambe avant : toutes les dates de la grille `>= E_sol`, une requête dont la première date est `>= E_sol`.
    - Jambe arrière : les dates de la grille `< E_sol` hors fenêtres, en segments sans rencontre entre deux dates
      consécutives (une requête par segment).
    - Une requête (ou plusieurs de 80 jours au plus) par fenêtre, commençant à sa première date.
    """
    out: list[Request] = []
    forward = [d for d in grid if d >= e_sol_jd]
    if forward:
        out.append(_grid_request(forward, step))
    runs: list[list[float]] = []
    previous = None
    for d in (d for d in grid if d < e_sol_jd and not _in_any(d, windows)):
        contiguous = previous is not None and grid.index(previous) + 1 == grid.index(d)
        if contiguous and not _window_between(previous, d, windows):
            runs[-1].append(d)
        else:
            runs.append([d])
        previous = d
    out += [_grid_request(run, step) for run in runs]
    for w0, w1 in windows:
        days = [w0 + k for k in range(int(round(w1 - w0)) + 1)]
        out += [Request("list", tuple(days[i : i + TLIST_MAX])) for i in range(0, len(days), TLIST_MAX)]
    return out


def _grid_request(dates: list[float], step: str) -> Request:
    if len(dates) <= 5:
        return Request("list", tuple(dates))
    return Request("step", tuple(dates), step)


def fetch_object(client: Client, candidate: Candidate, encounters_jd: list[float]) -> Fetched:
    """États Horizons de l'objet selon la recette du § 3.6 : une requête de sonde pour lire `E_sol` et le drapeau non
    gravitationnel dans l'en-tête, puis `plan_requests`."""
    windows = encounter_windows(encounters_jd)
    if candidate.kind == "asteroid":
        grid, step = asteroid_epoch_jds(), "1 y"
    else:
        grid, step = comet_epoch_jds(), f"{COMET_STEP_D} d"
    probe = client.table(url_for_list(candidate.command, [grid[-1]]))
    tables = [probe]
    e_sol = solution_epoch_jd(probe.result)
    rows: dict[float, list[float]] = {}
    for request in plan_requests(grid, step, e_sol, windows):
        table = client.table(request.url(candidate.command))
        if [r.jd_tdb for r in table.rows] != list(request.jds):
            raise HorizonsError(
                f"{candidate.designation} : {len(table.rows)} lignes reçues pour {len(request.jds)} dates demandées"
            )
        tables.append(table)
        for row in table.rows:
            rows.setdefault(row.jd_tdb, row.state_si)
    sources = {t.source for t in tables}
    if len(sources) != 1:
        raise HorizonsError(f"{candidate.designation} : sources différentes {sorted(sources)}")
    source = sources.pop()
    if not source.startswith("JPL#"):
        raise HorizonsError(f"{candidate.designation} : source Horizons « {source} » autre que JPL# (§ 3.4 point 1)")
    missing = [d for d in grid if d not in rows]
    if missing:
        raise HorizonsError(f"{candidate.designation} : dates de grille sans état : {missing[:3]}")
    candidate.nongravitational = nongravitational(probe.result)
    return Fetched(
        candidate, source, max(t.fetched_utc for t in tables), sorted(rows.items()), windows, e_sol, len(tables)
    )


def _year_of_jd(jd: float) -> int:
    return date.fromordinal(_J2000_ORDINAL + int(math.floor(jd - 2451544.5))).year


def year_epochs(fetched: Fetched, year: int) -> list[tuple[float, list[float]]]:
    """Époques du fichier de `year` : celles de l'année, plus les bords (comètes : toujours ; astéroïdes : si une fenêtre
    touche l'année), voir masses-tests-donnees.md § 3.2 « Fichiers annuels »."""
    epochs = fetched.epochs
    inside = [e for e in epochs if _year_of_jd(e[0]) == year]
    touches = fetched.candidate.kind == "comet" or any(
        _year_of_jd(w0) <= year <= _year_of_jd(w1) for w0, w1 in fetched.windows
    )
    if touches:
        before = [e for e in epochs if _year_of_jd(e[0]) < year]
        after = [e for e in epochs if _year_of_jd(e[0]) > year]
        inside = ([before[-1]] if before else []) + inside + ([after[0]] if after else [])
    return inside


def index_document(fetched: list[Fetched], list_info: dict, source_ids: dict) -> dict:
    objects = []
    for k, f in enumerate(fetched):
        c = f.candidate
        gm = None
        if c.gm_km3_s2 is not None:
            gm = {"value": c.gm_km3_s2 * 1.0e9, "source": source_ids["sbdb"],
                  "origin": "SBDB sbdb_query.api, champ GM (km^3/s^2) x 1e9"}
        objects.append({
            "id": FIRST_TESTMASS_ID + k, "designation": c.designation, "name": c.name, "population": c.population,
            "kind": c.kind, "h_mag": c.h_mag, "horizons_command": c.command, "horizons_source": f.source,
            "extracted_utc": f.extracted_utc, "source": source_ids["horizons"], "nongravitational": c.nongravitational,
            "windows": [[jd_to_tdb_s(a), jd_to_tdb_s(b)] for a, b in f.windows], "gm_m3_per_s2": gm,
        })
    return {
        "format": INDEX_FORMAT, "version": VERSION,
        "list": {**list_info, "source": source_ids["sbdb"], "total": len(objects)},
        "extraction": {"extracted_utc": max((f.extracted_utc for f in fetched), default="1970-01-01"),
                       "source": source_ids["horizons"]},
        "epochs": {
            "asteroid_rule": "une epoque par an, le 2 juillet a 00:00 TDB, de 1976 a 2076 (masses-tests-donnees.md 3.2)",
            "comet_origin_tdb_s": jd_to_tdb_s(COMET_FIRST_JD), "comet_step_s": COMET_STEP_D * 86400.0,
        },
        "objects": objects,
    }


def write_lines(path: Path, head: dict, key: str, items: list[dict]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = ["{"] + [f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}," for k, v in head.items()]
    lines.append(f'  "{key}": [')
    lines.append(",\n".join("    " + json.dumps(i, ensure_ascii=False) for i in items))
    lines += ["  ]", "}"]
    tmp = path.with_suffix(".tmp")
    tmp.write_text("\n".join(lines) + "\n", encoding="utf-8")
    tmp.replace(path)


def write_dataset(fetched: list[Fetched], out_dir: Path, list_info: dict, source_ids: dict) -> int:
    document = index_document(fetched, list_info, source_ids)
    head = {k: v for k, v in document.items() if k != "objects"}
    write_lines(out_dir / "index.json", head, "objects", document["objects"])
    written = 0
    for year in range(FIRST_YEAR, LAST_YEAR + 1):
        objects = []
        for k, f in enumerate(fetched):
            epochs = year_epochs(f, year)
            if epochs:
                objects.append({"id": FIRST_TESTMASS_ID + k,
                                "epochs": [[jd_to_tdb_s(jd), *state] for jd, state in epochs]})
        write_lines(out_dir / f"{year}.json", {"format": YEAR_FORMAT, "version": VERSION, "year": year}, "objects",
                    objects)
        written += 1
    return written


def build(
    client: Client,
    out_dir: Path,
    source_ids: dict,
    per_population: Optional[int] = None,
    include: tuple[str, ...] = (),
    log: Callable[[str], None] = print,
) -> list[Fetched]:
    """Sélection (§ 2), extraction (§ 3.2), remplacement des objets exclus (§ 3.4 point 1), écriture.

    Un objet dont la source Horizons n'est pas « JPL#… » est exclu et remplacé par le suivant de sa population ; si la
    population est épuisée (populations « toutes »), le manque passe à la ceinture principale (`overflow_to`).
    """
    sbq = {p.name: sbq_candidates(client, p) for p in POPULATIONS}
    pools = {name: candidates for name, (candidates, _) in sbq.items()}
    encounters, cad_date = cad_encounters(client, {c.designation for pool in pools.values() for c in pool})
    queried_utc = min([date for _, date in sbq.values()] + [cad_date])
    fetched: list[Fetched] = []
    exclusions: list[str] = []
    taken: set[str] = set()

    def take(pop: Population, want: int) -> int:
        """Prélève `want` objets de `pop` dans l'ordre ; renvoie le manque s'il n'y a plus de candidat."""
        count = 0
        for candidate in pools[pop.name]:
            if count == want:
                break
            if candidate.designation in taken:
                continue
            try:
                f = fetch_object(client, candidate, encounters.get(candidate.designation, []))
            except HorizonsError as error:
                exclusions.append(f"{candidate.designation} ({pop.name}) : {error}")
                log(f"EXCLU {exclusions[-1]}")
                continue
            taken.add(candidate.designation)
            fetched.append(f)
            count += 1
            log(f"{pop.name:15s} {candidate.designation:>8s} {f.source:12s} {len(f.epochs)} epoques, "
                f"{len(f.windows)} fenetre(s), {f.requests} requetes")
        return want - count

    wanted = {p.name: (p.target if per_population is None else min(p.target, per_population)) for p in POPULATIONS}
    for p in POPULATIONS:
        if p.name == "main-belt":
            continue
        deficit = take(p, wanted[p.name])
        if deficit and p.overflow_to:
            wanted[p.overflow_to] += deficit
    belt = next(p for p in POPULATIONS if p.name == "main-belt")
    take(belt, wanted["main-belt"])
    for designation in include:
        if designation not in taken:
            extra = next((c for pool in pools.values() for c in pool if c.designation == designation), None)
            if extra is None:
                raise SystemExit(f"{designation} : absent des candidats SBQ (augmenter --per-population)")
            try:
                fetched.append(fetch_object(client, extra, encounters.get(designation, [])))
                taken.add(designation)
            except HorizonsError as error:
                exclusions.append(f"{designation} (include) : {error}")
                log(f"EXCLU {exclusions[-1]}")
    list_info = {"queried_utc": queried_utc, "sbq_signature_version": "1.0"}
    write_dataset(fetched, out_dir, list_info, source_ids)
    if exclusions:
        (out_dir / "exclusions.txt").write_text(NEWLINE.join(exclusions) + NEWLINE, encoding="utf-8")
    return fetched
