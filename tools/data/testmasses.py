"""Masses-tests réelles : liste figée, états Horizons aux époques de référence, fenêtres de rencontre, fichiers de `data/`.

Règles : `docs/physics/masses-tests-donnees.md` (§ 2 liste, § 3.2 époques, § 3.4 contrôles au build). Formats : en-tête de
`crates/data/src/testmasses.rs`. Réseau : seulement ici (jamais à l'exécution) ; requêtes séquentielles, une par seconde au
plus (point ouvert O-4).

Non fait ici (voir tools/data/README.md) : la fermeture par propagation (§ 3.4 point 2) exige l'intégrateur de production
(lot P3) ; l'estimation de masse (O-3) n'est pas inventée : `gm_m3_per_s2` n'est renseigné que si SBDB publie un GM.
"""

from __future__ import annotations

import math
import urllib.parse
from dataclasses import dataclass, field
from datetime import date
from typing import Callable, Optional

from .ephemeris import _J2000_ORDINAL, jd_of_jan_1
from .horizons import (
    TLIST_MAX, Client, HorizonsError, Table, jd_to_tdb_s, nongravitational, nongravitational_model, solution_epoch_jd,
    url_for_list, url_for_range,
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
SBQ_FIELDS = "pdes,full_name,H,condition_code,prefix,GM"


# CA-26, décision owner D59 (R3) : objets dont les dates antérieures à `E_sol` sont demandées UNE PAR REQUÊTE (§ 3.6 : l'état
# stocké est celui de la requête directe). Le segment d'arrière unique ajoute à chaque date l'aller-retour d'Horizons de
# `E_sol` au début du segment : jusqu'à 8,8 km mesurés (arbitrage-ca26-fermeture.md § 2.3, 244P 8,80 km, 345P 5,29 km,
# 360P 3,37 km, 321P 1,87 km, 5786 4,32 km) sur la fermeture des paires qui encadrent `E_sol`. 242643 relève de la même
# classe d'après la position de sa paire fermée (2455379.5 -> 2455468.5). 137052 (re-résolu par JPL, JPL#319 servi pour
# JPL#318 stocké) n'y est pas : il reste tel quel et signalé (arbitrage § 7). Une solution qui changerait pour un de ces
# objets interrompt l'extraction (`SolutionChangedError`) au lieu de l'exclure.
DIRECT_BACK_LEG: tuple[str, ...] = ("244P", "345P", "360P", "321P", "5786", "242643")


class SolutionChangedError(RuntimeError):
    """La solution JPL servie pour un objet de `DIRECT_BACK_LEG` n'est plus celle de ses autres réponses : arrêt (jamais
    d'objet à deux solutions, jamais d'exclusion silencieuse d'un objet de la liste figée)."""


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
    nongrav: Optional[dict] = None  # paramètres non gravitationnels de l'en-tête (`nongravitational_model`)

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
    requests: int = 0  # requêtes Horizons de l'objet (une sonde d'une date si aucune fenêtre ne porte l'en-tête)
    api_version: str = ""  # `signature.version` de l'API Horizons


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


def _window_days(w0: float, w1: float) -> list[float]:
    return [w0 + k for k in range(int(round(w1 - w0)) + 1)]


def _window_requests(w0: float, w1: float, e_sol_jd: float, direct_back: bool = False) -> list[Request]:
    """Jours d'une fenêtre, en requêtes de 80 dates au plus. Une fenêtre à cheval sur `E_sol` est coupée en
    [w0, dernier jour < E_sol] (requête commençant à w0) et [premier jour >= E_sol, w1] (jambe directe, sans aller-retour)."""
    days = _window_days(w0, w1)
    parts = [[d for d in days if d < e_sol_jd], [d for d in days if d >= e_sol_jd]]
    if direct_back:  # jours antérieurs à E_sol : un jour par requête
        before = [Request("list", (d,)) for d in parts[0]]
        return before + [Request("list", tuple(parts[1][i : i + TLIST_MAX])) for i in range(0, len(parts[1]), TLIST_MAX)]
    return [Request("list", tuple(p[i : i + TLIST_MAX])) for p in parts for i in range(0, len(p), TLIST_MAX)]


def plan_requests(
    grid: list[float], step: str, e_sol_jd: float, windows: list[tuple[float, float]], direct_back: bool = False
) -> list[Request]:
    """Recette d'extraction de masses-tests-donnees.md § 3.6 (Horizons intègre de `E_sol` à la PREMIÈRE date demandée).

    - Jambe avant : toutes les dates de la grille `>= E_sol`, une requête dont la première date est `>= E_sol`.
    - Jambe arrière : les dates de la grille `< E_sol` hors fenêtres, en segments sans rencontre entre deux dates
      consécutives (une requête par segment) ; avec `direct_back` (`DIRECT_BACK_LEG`), une requête PAR DATE.
    - Fenêtres : voir `_window_requests` (coupées à `E_sol` si elles le chevauchent).
    """
    out: list[Request] = []
    forward = [d for d in grid if d >= e_sol_jd]
    if forward:
        out.append(_grid_request(forward, step))
    runs: list[list[float]] = []
    previous = None  # (position dans la grille, date) de la dernière date retenue
    for position, d in enumerate(grid):
        if d >= e_sol_jd or _in_any(d, windows):
            continue
        contiguous = previous is not None and previous[0] + 1 == position
        if contiguous and not _window_between(previous[1], d, windows):
            runs[-1].append(d)
        else:
            runs.append([d])
        previous = (position, d)
    if direct_back:
        out += [Request("list", (d,)) for run in runs for d in run]
    else:
        out += [_grid_request(run, step) for run in runs]
    for w0, w1 in windows:
        out += _window_requests(w0, w1, e_sol_jd, direct_back)
    return out


def _grid_request(dates: list[float], step: str) -> Request:
    if len(dates) <= 5:
        return Request("list", tuple(dates))
    return Request("step", tuple(dates), step)


def fetch_object(client: Client, candidate: Candidate, encounters_jd: list[float]) -> Fetched:
    """États Horizons de l'objet selon la recette du § 3.6.

    `E_sol` et le drapeau non gravitationnel se lisent dans l'en-tête de la PREMIÈRE réponse. Avec une fenêtre de
    rencontre, la première requête est la première requête de fenêtre (utile et indépendante de `E_sol` : elle commence
    toujours à son premier jour) : aucune requête de sonde. Sans fenêtre, aucune requête du plan n'est indépendante de
    `E_sol` (la jambe avant commence à la première date `>= E_sol`) : une requête d'une seule date (la dernière de la grille,
    gardée comme ligne de données) lit l'en-tête. Prédire `E_sol` n'est pas possible : l'époque de SBDB (2461200.5 le
    2026-10-28 pour 99942, 433, 15, 911) n'est pas celle de la solution qu'utilise Horizons (2459215.5, 2453311.5,
    2457933.5, 2458516.5).
    """
    windows = encounter_windows(encounters_jd)
    if candidate.kind == "asteroid":
        grid, step = asteroid_epoch_jds(), "1 y"
    else:
        grid, step = comet_epoch_jds(), f"{COMET_STEP_D} d"
    done: dict[str, Table] = {}

    def get(request: Request) -> Table:
        url = request.url(candidate.command)
        if url not in done:
            table = client.table(url)
            if [r.jd_tdb for r in table.rows] != list(request.jds):
                raise HorizonsError(
                    f"{candidate.designation} : {len(table.rows)} lignes reçues pour {len(request.jds)} dates demandées"
                )
            done[url] = table
        return done[url]

    # La première requête de la première fenêtre commence à son premier jour quel que soit E_sol. Elle n'est perdue que si la
    # fenêtre chevauche E_sol (le plan la coupe alors en deux requêtes) : une requête de plus, rare.
    if windows:
        header = get(Request("list", tuple(_window_days(*windows[0])[:TLIST_MAX])))
    else:
        header = get(Request("list", (grid[-1],)))
    e_sol = solution_epoch_jd(header.result)
    rows: dict[float, list[float]] = {}
    direct = candidate.designation in DIRECT_BACK_LEG
    for request in plan_requests(grid, step, e_sol, windows, direct):
        for row in get(request).rows:
            rows.setdefault(row.jd_tdb, row.state_si)
    tables = list(done.values())
    sources = {t.source for t in tables}
    if direct:
        epochs = {solution_epoch_jd(t.result) for t in tables}
        if len(sources) != 1 or len(epochs) != 1:
            raise SolutionChangedError(
                f"{candidate.designation} : plusieurs solutions JPL dans les réponses ({sorted(sources)}, E_sol {sorted(epochs)})"
            )
    if len(sources) != 1:
        raise HorizonsError(f"{candidate.designation} : sources différentes {sorted(sources)}")
    source = sources.pop()
    if not source.startswith("JPL#"):
        raise HorizonsError(f"{candidate.designation} : source Horizons « {source} » autre que JPL# (§ 3.4 point 1)")
    versions = {t.api_version for t in tables}
    if len(versions) != 1:
        raise HorizonsError(f"{candidate.designation} : versions de l'API Horizons différentes {sorted(versions)}")
    missing = [d for d in grid if d not in rows]
    if missing:
        raise HorizonsError(f"{candidate.designation} : dates de grille sans état : {missing[:3]}")
    candidate.nongravitational = nongravitational(header.result)
    candidate.nongrav = nongravitational_model(header.result)
    return Fetched(
        candidate, source, max(t.fetched_utc for t in tables), sorted(rows.items()), windows, e_sol, len(tables),
        versions.pop(),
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


@dataclass
class Selection:
    fetched: list[Fetched]
    list_info: dict  # `queried_utc` et `sbq_signature_version` de la liste figée
    exclusions: list[str]


def build(
    client: Client,
    per_population: Optional[int] = None,
    include: tuple[str, ...] = (),
    log: Callable[[str], None] = print,
) -> Selection:
    """Sélection (§ 2), extraction (§ 3.2), remplacement des objets exclus (§ 3.4 point 1). L'écriture (`.bin` et index,
    ADR-0019) est celle de `tmdataset`.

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
    return Selection(fetched, {"queried_utc": queried_utc, "sbq_signature_version": "1.0"}, exclusions)
