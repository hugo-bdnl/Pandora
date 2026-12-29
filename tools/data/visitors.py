"""Visiteurs interstellaires réels : `data/visitors/visitors.json` et les états de contrôle des tests (EF-38).

Autorité : `docs/physics/evenements-astres.md` § 3.1. La solution (A1 à A3, sigma, DT, loi g(r)) vient de la SBDB en
pleine précision, les états de Horizons (ICRF barycentrique, TDB, 1er janvier 00:00 de chaque année de 1976 à 2076).
Si la SBDB ou Horizons servent une autre solution que celle de la doc, l'extraction s'arrête : les constantes de la doc
ne s'adaptent jamais en silence.
"""

from __future__ import annotations

import json
from pathlib import Path

from .ephemeris import jd_of_jan_1
from .horizons import TLIST_MAX, Client, request_url, url_for_list

SBDB_URL = "https://ssd-api.jpl.nasa.gov/sbdb.api"
DATA_PATH = Path("data") / "visitors" / "visitors.json"
FIXTURE_PATH = Path("crates") / "world" / "tests" / "fixtures" / "visitors" / "horizons.json"
FIRST_YEAR, LAST_YEAR = 1976, 2076
FORMAT, VERSION = "pandora-visitors", 1
# § 3.1 : passage (JD TDB et distance en m, calculés sur Horizons), taux affiché `s` (km/an), A1 (au/j^2), solution.
VISITORS = (
    {"key": "1I", "name": "1I/ʻOumuamua", "command": "DES=1I;", "sbdb": "1I", "solution": "16",
     "a1": 2.790193364334668e-7, "a2": 1.441264159911234e-8, "a3": 1.57392261588653e-8, "dt": 0.0,
     "passage_jd": 2458005.994585, "passage_km": 38304585.9, "rate_km_per_year": 200000.0},
    {"key": "2I", "name": "2I/Borisov", "command": "DES=C/2019 Q4;", "sbdb": "2I", "solution": "54",
     "a1": 4.859588264027485e-8, "a2": 1.879898690951361e-8, "a3": 2.835503220128475e-9, "dt": -65.13009704907404,
     "passage_jd": 2458826.053623, "passage_km": 300171607.2, "rate_km_per_year": 20000.0},
    {"key": "3I", "name": "3I/ATLAS", "command": "DES=C/2025 N1;", "sbdb": "3I", "solution": "55",
     "a1": 4.618075728659534e-8, "a2": -9.559184898971008e-9, "a3": -8.294590264785863e-9, "dt": 28.46530795960495,
     "passage_jd": 2460977.982345, "passage_km": 202921926.6, "rate_km_per_year": 30000.0},
)


class SolutionChangedError(RuntimeError):
    """La solution servie n'est plus celle de `evenements-astres.md` § 3.1."""


def solution_of(response: dict, spec: dict) -> dict:
    """Solution JPL d'une réponse SBDB `full-prec=1`, vérifiée contre la doc."""
    orbit = response["orbit"]
    values = {m["name"]: float(m["value"]) for m in orbit["model_pars"]}
    sigmas = {m["name"]: float(m["sigma"]) for m in orbit["model_pars"] if m.get("sigma")}
    got = (str(orbit["orbit_id"]), values["A1"], values["A2"], values["A3"], values.get("DT", 0.0))
    expected = (spec["solution"], spec["a1"], spec["a2"], spec["a3"], spec["dt"])
    if got != expected:
        raise SolutionChangedError(
            f"{spec['key']} : solution servie {got}, attendue {expected} (docs/physics/evenements-astres.md § 3.1)"
        )
    return {
        "number": int(orbit["orbit_id"]),
        "date_utc": orbit["soln_date"],
        "first_observation": orbit["first_obs"],
        "last_observation": orbit["last_obs"],
        "a1_au_per_d2": values["A1"], "a2_au_per_d2": values["A2"], "a3_au_per_d2": values["A3"],
        "sigma_a1_au_per_d2": sigmas["A1"], "sigma_a2_au_per_d2": sigmas["A2"], "sigma_a3_au_per_d2": sigmas["A3"],
        "dt_d": values.get("DT", 0.0),
        "aln": values["ALN"], "nm": values["NM"], "nn": values.get("NN", 0.0), "nk": values["NK"],
        "r0_au": values["R0"],
    }


def _states(client: Client, spec: dict, jds: list[float]) -> tuple[list[list[float]], str]:
    states, dates = [], []
    for start in range(0, len(jds), TLIST_MAX):
        chunk = jds[start : start + TLIST_MAX]
        table = client.table(url_for_list(spec["command"], chunk))
        if [r.jd_tdb for r in table.rows] != chunk:
            raise ValueError(f"{spec['key']} : époques rendues différentes des époques demandées")
        if table.source != f"JPL#{spec['solution']}":
            raise SolutionChangedError(f"{spec['key']} : Horizons sert {table.source}, attendu JPL#{spec['solution']}")
        states.extend(r.state_si for r in table.rows)
        dates.append(table.fetched_utc)
    return states, max(dates)


def fixture_jds(spec: dict) -> list[float]:
    """Départ (nœud 00:00 TDB, environ un an avant le passage), puis passage + 30 j, + 1 an et + 10 ans."""
    tp = spec["passage_jd"]
    return [round(tp - 365.25) + 0.5] + [float(f"{tp + d:.1f}") for d in (30.0, 365.25, 3652.5)]


def build(client: Client, source_ids: dict) -> tuple[dict, dict]:
    """Document de données et états de contrôle des tests."""
    jds = [jd_of_jan_1(y) for y in range(FIRST_YEAR, LAST_YEAR + 1)]
    document = {"format": FORMAT, "version": VERSION, "frame": "ICRF", "centre": "500@0", "time_scale": "TDB",
                "first_year": FIRST_YEAR, "visitors": []}
    fixture = {"format": "pandora-visitors-control", "units": "m et m/s, ICRF barycentrique, TDB", "visitors": []}
    for spec in VISITORS:
        url = f"{SBDB_URL}?sstr={spec['sbdb']}&full-prec=1"
        response, solution_date = client.get_json(url, lambda r: solution_of(r, spec) and None)
        states, states_date = _states(client, spec, jds)
        document["visitors"].append({
            "key": spec["key"], "name": spec["name"], "horizons_command": spec["command"],
            "states_source": source_ids["horizons"], "solution_source": source_ids["sbdb"],
            "extracted_utc": max(solution_date, states_date),
            "solution": solution_of(response, spec),
            "passage": {"jd_tdb": spec["passage_jd"], "distance_m": spec["passage_km"] * 1000.0},
            "uncertainty_rate_km_per_year": spec["rate_km_per_year"],
            "states": states,
        })
        control, _ = _states(client, spec, fixture_jds(spec))
        # État héliocentrique à l'instant de passage de la doc : le zéro de r·v de Horizons s'en déduit.
        near = client.table(request_url(spec["command"], "500@10", TLIST=f"{spec['passage_jd']:.6f}"))
        fixture["visitors"].append({"key": spec["key"], "jd_tdb": fixture_jds(spec), "states": control,
                                    "passage_jd_tdb": near.rows[0].jd_tdb,
                                    "passage_heliocentric_state": near.rows[0].state_si})
    return document, fixture


def write(document: dict, path: Path) -> None:
    """Un état par ligne : lisible en revue, sans indentation des nombres."""
    path.parent.mkdir(parents=True, exist_ok=True)
    marks = {}
    for k, visitor in enumerate(document["visitors"]):
        marks[f"@states{k}@"] = ",\n".join("        " + json.dumps(s) for s in visitor["states"])
    slim = dict(document, visitors=[dict(v, states=f"@states{k}@") for k, v in enumerate(document["visitors"])])
    text = json.dumps(slim, ensure_ascii=False, indent=2)
    for mark, rows in marks.items():
        text = text.replace(f'"{mark}"', "[\n" + rows + "\n      ]")
    path.write_text(text + "\n", encoding="utf-8", newline="\n")
