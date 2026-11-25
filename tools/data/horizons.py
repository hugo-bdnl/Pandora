"""Client JPL Horizons (API https://ssd.jpl.nasa.gov/api/horizons.api) pour l'extraction au build.

Réseau : uniquement au build / outillage, jamais à l'exécution du produit (EF-01). Débit : requêtes séquentielles,
au plus une par `min_interval_s` (point ouvert O-4 : le JPL ne publie aucune limite, `docs/physics/masses-tests-donnees.md`
§ 6 ; défaut prudent 1 s). Un cache disque rend les relances reproductibles et reprenables sans nouvelle requête.
"""

from __future__ import annotations

import hashlib
import http.client
import json
import re
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, Optional

API_URL = "https://ssd.jpl.nasa.gov/api/horizons.api"
USER_AGENT = "pandora-data-extraction/1 (build tooling, sequential requests)"
J2000_JD = 2451545.0
SECONDS_PER_DAY = 86400.0

# Paramètres communs (docs/physics/validation.md § Extraction Horizons).
BASE_PARAMS = {
    "format": "json",
    "EPHEM_TYPE": "'VECTORS'",
    "CENTER": "'500@0'",
    "REF_SYSTEM": "'ICRF'",
    "REF_PLANE": "'FRAME'",
    "VEC_TABLE": "'2'",
    "VEC_CORR": "'NONE'",
    "OUT_UNITS": "'KM-S'",
    "TIME_TYPE": "'TDB'",
    "CSV_FORMAT": "'YES'",
}


class HorizonsError(RuntimeError):
    """Réponse Horizons inutilisable (cible ambiguë, erreur, tableau absent)."""


@dataclass(frozen=True)
class Row:
    jd_tdb: float
    calendar: str
    km: tuple[float, ...]  # x y z vx vy vz en km et km/s, tels que lus
    text: tuple[str, ...]  # les six champs texte d'origine

    @property
    def state_si(self) -> list[float]:
        """Position (m) et vitesse (m/s) : une seule multiplication par 1000, arrondie une fois (validation.md)."""
        return [v * 1000.0 for v in self.km]

    @property
    def t_tdb_s(self) -> float:
        return jd_to_tdb_s(self.jd_tdb)


@dataclass(frozen=True)
class Table:
    target: str
    source: str  # « {source: DE441} » ou « {source: JPL#48} » : valeur déclarée par Horizons
    rows: tuple[Row, ...]
    url: str
    fetched_utc: str
    result: str = ""  # texte complet de la réponse (en-tête de la solution : EPOCH=, forces non gravitationnelles)
    api_version: str = ""  # `signature.version` de l'API Horizons (ADR-0019 : consigné dans l'index)


def jd_to_tdb_s(jd_tdb: float) -> float:
    return (jd_tdb - J2000_JD) * SECONDS_PER_DAY


def request_url(command: str, centre: str = "", **time_params: str) -> str:
    """URL de requête ; `centre` (ex. « 500@5 ») remplace `CENTER` (défaut : « 500@0 », URL inchangée donc cache valide)."""
    params = dict(BASE_PARAMS)
    params["COMMAND"] = f"'{command}'"
    if centre:
        params["CENTER"] = f"'{centre}'"
    for key, value in time_params.items():
        params[key] = f"'{value}'"
    return API_URL + "?" + urllib.parse.urlencode(params)


def url_for_range(command: str, first_jd: float, last_jd: float, step: str = "1 d", centre: str = "") -> str:
    return request_url(
        command,
        centre,
        START_TIME=f"JD {first_jd:.1f}",
        STOP_TIME=f"JD {last_jd:.1f}",
        STEP_SIZE=step,
    )


# Mesuré le 2026-10-28 : au-delà de 80 époques, `TLIST` est tronqué SANS erreur (101 demandées, 80 renvoyées), alors que la
# documentation annonce 10 000. Le client refuse donc plus de 80 époques et les appelants vérifient les lignes reçues.
TLIST_MAX = 80


def url_for_list(command: str, jds: list[float]) -> str:
    if len(jds) > TLIST_MAX:
        raise ValueError(f"TLIST limité à {TLIST_MAX} époques (troncature silencieuse d'Horizons), {len(jds)} demandées")
    return request_url(command, TLIST=" ".join(f"{jd:.1f}" for jd in jds))


_SOURCE = re.compile(r"Target body name:\s*(.*?)\s*\{source:\s*([^}]*)\}")
_CENTRE = re.compile(r"Center body name:\s*(.*?)\s*\{source:\s*([^}]*)\}")


def parse_centre(result: str) -> tuple[str, str]:
    """Nom du centre et source déclarée par Horizons pour ce centre (« Center body name: ... {source: ...} »)."""
    match = _CENTRE.search(result)
    if match is None:
        raise HorizonsError("ligne « Center body name ... {source: ...} » absente")
    return match.group(1), match.group(2)


def parse_result(result: str) -> tuple[str, str, tuple[Row, ...]]:
    """Cible, source déclarée et lignes du tableau `$$SOE`...`$$EOE` (CSV)."""
    start, stop = result.find("$$SOE"), result.find("$$EOE")
    if start < 0 or stop < start:
        raise HorizonsError("pas de tableau d'états : " + " ".join(result[:400].split()))
    header = _SOURCE.search(result)
    if header is None:
        raise HorizonsError("ligne « Target body name ... {source: ...} » absente")
    rows = []
    for line in result[start + 5 : stop].strip().splitlines():
        fields = [f.strip() for f in line.split(",")]
        if len(fields) < 8:
            raise HorizonsError("ligne CSV invalide : " + line[:120])
        texts = tuple(fields[2:8])
        rows.append(Row(float(fields[0]), fields[1], tuple(float(t) for t in texts), texts))
    return header.group(1), header.group(2), tuple(rows)


Transport = Callable[[str], str]


def _http_get(url: str) -> str:
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=120) as response:  # noqa: S310 (URL construite ici, https)
        return response.read().decode("utf-8")


class Client:
    """Requêtes séquentielles limitées en débit, avec reprise sur erreur transitoire et cache disque."""

    def __init__(
        self,
        cache_dir: Optional[Path] = None,
        min_interval_s: float = 1.0,
        retries: int = 5,
        transport: Transport = _http_get,
        sleep: Callable[[float], None] = time.sleep,
        clock: Callable[[], float] = time.monotonic,
    ) -> None:
        self.cache_dir = cache_dir
        self.min_interval_s = min_interval_s
        self.retries = retries
        self._transport = transport
        self._sleep = sleep
        self._clock = clock
        self._last = None  # type: Optional[float]
        self.network_requests = 0

    def _cache_path(self, url: str) -> Optional[Path]:
        if self.cache_dir is None:
            return None
        return self.cache_dir / (hashlib.sha256(url.encode()).hexdigest()[:40] + ".json")

    def _throttle(self) -> None:
        if self._last is not None:
            wait = self.min_interval_s - (self._clock() - self._last)
            if wait > 0:
                self._sleep(wait)
        self._last = self._clock()

    def get_json(self, url: str, check: Optional[Callable[[dict], None]] = None) -> tuple[dict, str]:
        """Réponse JSON de l'API et date UTC de la requête (celle du cache en cas de rejeu).

        `check` valide la réponse (il lève `HorizonsError`) : une réponse invalide n'entre jamais dans le cache, et une
        entrée de cache illisible (JSON ou UTF-8 invalide, clé absente) ou invalide est refaite, jamais fatale.
        """
        path = self._cache_path(url)
        if path is not None and path.is_file():
            try:
                cached = json.loads(path.read_text(encoding="utf-8"))
                response, fetched = cached["response"], cached["fetched_utc"]
                if check is not None:
                    check(response)
                return response, fetched
            except (OSError, ValueError, KeyError, TypeError, HorizonsError):
                pass  # entrée illisible, incomplète ou invalide (écriture interrompue, disque) : refaite ci-dessous
        delay = 2.0
        for attempt in range(self.retries + 1):
            self._throttle()
            try:
                self.network_requests += 1
                response = json.loads(self._transport(url))
                break
            except urllib.error.HTTPError as error:
                transient = error.code in (429, 500, 502, 503, 504)
                if not transient or attempt == self.retries:
                    raise HorizonsError(f"HTTP {error.code} pour {url[:160]}") from error
            except (urllib.error.URLError, http.client.HTTPException, ConnectionError, TimeoutError, json.JSONDecodeError) as error:
                if attempt == self.retries:
                    raise HorizonsError(f"échec réseau pour {url[:160]} : {error}") from error
            self._sleep(delay)
            delay = min(delay * 2.0, 60.0)
        if check is not None:
            check(response)
        fetched = datetime.now(timezone.utc).strftime("%Y-%m-%d")
        if path is not None:
            path.parent.mkdir(parents=True, exist_ok=True)
            tmp = path.with_suffix(".tmp")
            tmp.write_text(json.dumps({"fetched_utc": fetched, "url": url, "response": response}), encoding="utf-8")
            tmp.replace(path)
        return response, fetched

    def table(self, url: str) -> Table:
        def check(response: dict) -> None:
            if "result" not in response:
                raise HorizonsError("réponse sans « result » : " + str(response)[:200])
            parse_result(response["result"])

        response, fetched = self.get_json(url, check)
        target, source, rows = parse_result(response["result"])
        signature = response.get("signature")
        version = str(signature.get("version", "")) if isinstance(signature, dict) else ""
        return Table(target, source, rows, url, fetched, response["result"], version)


_EPOCH = re.compile(r"EPOCH=\s*([0-9.]+)")
_NONGRAV_START = re.compile(r"non-gravitational force model")
_NONGRAV_END = re.compile(r"comments|Standard model|\*{20}")
_NONGRAV_VALUE = re.compile(r"(AMRAT|A1|A2|A3)=\s*([-+]?(?:[0-9]+[.]?[0-9]*|[.][0-9]+)(?:[Ee][-+]?[0-9]+)?)")


def solution_epoch_jd(result: str) -> float:
    """Époque `E_sol` de la solution d'orbite (ligne `EPOCH=` de l'en-tête, JD TDB) : Horizons intègre de `E_sol` à la
    première date demandée (docs/physics/masses-tests-donnees.md § 3.6)."""
    match = _EPOCH.search(result)
    if match is None:
        raise HorizonsError("ligne EPOCH= absente de l'en-tête de la solution")
    return float(match.group(1))


_NONGRAV_END_ALL = re.compile(r"comments|\*{20}")
_NONGRAV_KEY = re.compile(
    r"\b(AMRAT|A1|A2|A3|DT|ALN|NK|NM|NN|R0)=\s*([-+]?(?:[0-9]+[.]?[0-9]*|[.][0-9]+)(?:[Ee][-+]?[0-9]+)?)"
)
_MODEL_KEYS = ("ALN", "NK", "NM", "NN", "R0")


def nongravitational_model(result: str) -> Optional[dict]:
    """Paramètres non gravitationnels de l'en-tête (bloc « non-gravitational force model »), valeurs d'Horizons telles
    quelles, unités dans les noms : `AMRAT` m^2/kg, `A1`-`A3` au/j^2, `DT` j (comètes), et pour la fonction g(r) de
    Marsden `g(r) = ALN (r/R0)^-NM (1 + (r/R0)^NN)^-NK` : `ALN`, `NK`, `NM`, `NN`, `R0` (au). `None` si l'en-tête n'a pas
    ce bloc ; `model` vaut `None` si une des cinq constantes manque. Un coefficient absent du bloc vaut 0."""
    start = _NONGRAV_START.search(result)
    if start is None:
        return None
    tail = result[start.end() :]
    end = _NONGRAV_END_ALL.search(tail)
    block = tail[: end.start()] if end else tail
    found: dict[str, float] = {}
    for key, value in _NONGRAV_KEY.findall(block):
        found.setdefault(key, float(value))
    model = None
    if all(k in found for k in _MODEL_KEYS):
        model = {"aln": found["ALN"], "nk": found["NK"], "nm": found["NM"], "nn": found["NN"], "r0_au": found["R0"]}
    return {
        "amrat_m2_per_kg": found.get("AMRAT", 0.0), "a1_au_per_d2": found.get("A1", 0.0),
        "a2_au_per_d2": found.get("A2", 0.0), "a3_au_per_d2": found.get("A3", 0.0),
        "dt_d": found.get("DT"), "model": model,
    }


def nongravitational(result: str) -> bool:
    """Vrai si AMRAT, A1, A2 ou A3 est non nul dans le bloc « non-gravitational force model » de l'en-tête."""
    start = _NONGRAV_START.search(result)
    if start is None:
        return False
    tail = result[start.end() :]
    end = _NONGRAV_END.search(tail)
    block = tail[: end.start()] if end else tail
    return any(float(v) != 0.0 for _, v in _NONGRAV_VALUE.findall(block))
