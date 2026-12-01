"""Extraction Horizons des sous-systèmes d'E1.2 (lot 0c) : `data/ephemeris-subsystems/<année>.json` + manifeste.

Recette : `docs/physics/validation.md` § « Extraction Horizons des sous-systèmes » (mêmes paramètres que E1.1, une requête par
corps pour toute la plage 1976-01-01 à 2076-12-31, `CENTER='500@b'` du barycentre b du système ; jamais `500@0` pour une
planète ou une lune). Construction de `docs/physics/lunes-et-aplatissement.md` § 4.1, par système S, à chaque époque :

1. `mu_P' = mu_P + sum_f mu_f` et `w_P' = (mu_P w_P + sum_f mu_f w_f) / mu_P'` (somme dans l'ordre des numéros NAIF) ;
2. `mu_S = mu_P' + sum_m mu_m` et `c = (mu_P' w_P' + sum_m mu_m w_m) / mu_S` ;
3. `rho_k = w_k - c` (position et vitesse) pour k = planète effective et membres ; ce sont les états stockés.

Mars (`500@4`, Phobos et Déimos repliés) : aucun état n'est stocké (`representation = barycentre_state`) ; la planète
effective est à l'état DE441 du barycentre `4` (§ 4.1 : `w_P' = 0`). Le vecteur `w` de Horizons porte le reflet de Phobos (7,65 h)
et n'est pas utilisé (revue du lot 1d : il devenait une erreur permanente de vitesse, 3,3 km à + 1 an). Arithmétique : flottants IEEE binaire64 de Python, ordre des opérations fixé ci-dessus
(reproductible bit à bit). Les repliées ne sont pas stockées : l'en-tête de chaque fichier en donne la liste, les GM, la
source déclarée par Horizons et la date d'extraction.
"""

from __future__ import annotations

import hashlib
import json
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

from .ephemeris import FIRST_YEAR, LAST_YEAR, calendar_label, days_in_year, jd_of_jan_1
from .horizons import API_URL, BASE_PARAMS, Client, jd_to_tdb_s, parse_centre, url_for_range
from .moonspec import SYSTEMS, System, all_requests, gm_si

FORMAT = "pandora-ephemeris-subsystems"
VERSION = 1
MANIFEST_FORMAT = "pandora-ephemeris-subsystems-manifest"
OUT_DIR = Path("data") / "ephemeris-subsystems"
MANIFEST_NAME = "manifest.json"
State = list  # [x, y, z, vx, vy, vz] en m et m/s


@dataclass(frozen=True)
class Series:
    """Réponse Horizons d'un corps pour toute la plage : états `w` (m, m/s) depuis le centre, jour par jour."""

    command: str
    centre: str
    role: str  # « member » (stocké) ou « folded » (replié, non stocké)
    target: str
    centre_name: str
    horizons_source: str  # source déclarée pour le corps
    centre_source: str  # source déclarée pour le centre
    api_version: str
    extracted_utc: str
    states: list


def fetch_series(client: Client, command: str, centre: str, role: str, first_year: int, last_year: int) -> Series:
    """Une seule requête pour toute la plage ; grille vérifiée ligne par ligne ; états convertis en SI aussitôt."""
    first_jd, last_jd = jd_of_jan_1(first_year), jd_of_jan_1(last_year + 1) - 1.0
    table = client.table(url_for_range(command, first_jd, last_jd, centre=centre))
    expected = int(last_jd - first_jd) + 1
    if len(table.rows) != expected:
        raise ValueError(f"{command}@{centre} : {len(table.rows)} lignes, {expected} attendues")
    states = []
    for k, row in enumerate(table.rows):
        jd = first_jd + k
        if row.jd_tdb != jd or row.calendar != calendar_label(jd):
            raise ValueError(f"{command}@{centre} : ligne {k} = {row.jd_tdb} {row.calendar}, attendu JD {jd}")
        states.append(row.state_si)
    centre_name, centre_source = parse_centre(table.result)
    return Series(command, centre, role, table.target, centre_name, table.source, centre_source, table.api_version,
                  table.fetched_utc, states)


def _weighted(mus: list[float], vectors: list[State], total: float) -> State:
    """`(sum_i mu_i v_i) / total` composante par composante, somme de gauche à droite (ordre fixé)."""
    out = []
    for c in range(6):
        acc = mus[0] * vectors[0][c]
        for mu, vec in zip(mus[1:], vectors[1:]):
            acc += mu * vec[c]
        out.append(acc / total)
    return out


def effective_planet(mu_p: float, w_p: State, folded: list[tuple[float, State]]) -> tuple[float, State]:
    """Étape 1 : `(mu_P', w_P')`. Sans repliée, la planète garde exactement son état Horizons."""
    if not folded:
        return mu_p, list(w_p)
    mus = [mu_p] + [m for m, _ in folded]
    total = mus[0]
    for m in mus[1:]:
        total += m
    return total, _weighted(mus, [w_p] + [v for _, v in folded], total)


def recentre(mu_p_eff: float, w_p_eff: State, members: list[tuple[float, State]]) -> tuple[float, list[State]]:
    """Étapes 2 et 3 : `(mu_S, [rho_P', rho_m...])`."""
    mus = [mu_p_eff] + [m for m, _ in members]
    total = mus[0]
    for m in mus[1:]:
        total += m
    centroid = _weighted(mus, [w_p_eff] + [v for _, v in members], total)
    return total, [[a - b for a, b in zip(v, centroid)] for v in [w_p_eff] + [v for _, v in members]]


def system_gms(system: System, mars_gm_m3_per_s2: float | None = None) -> dict[str, float]:
    """GM (m^3 s^-2) de la planète, des membres et des repliées d'un système, par numéro NAIF.

    Mars : le GM dynamique est `GM4` de `header.440` (constantes.md, m1), passé par `mars_gm_m3_per_s2` ; le GM d'affichage
    [MAR099] de la spec n'est pas un GM dynamique."""
    gms = {system.planet.horizons_id: gm_si(system.planet.gm_km3)}
    if system.barycentre_state and mars_gm_m3_per_s2 is not None:
        gms[system.planet.horizons_id] = mars_gm_m3_per_s2
    gms.update({m.horizons_id: gm_si(m.gm_km3) for m in system.members})
    gms.update({f.horizons_id: gm_si(f.gm_km3) for f in system.folded})
    return gms


def system_states(system: System, series: dict[str, Series], gms: dict[str, float], node: int) -> list[State]:
    """États stockés au nœud `node` : `[rho_P', rho_m1, ...]` (Mars : aucun, l'état est celui du barycentre)."""
    if system.barycentre_state:
        return []
    w_p = series[system.planet.horizons_id].states[node]
    folded = [(gms[f.horizons_id], series[f.horizons_id].states[node]) for f in system.folded]
    mu_eff, w_eff = effective_planet(gms[system.planet.horizons_id], w_p, folded)
    members = [(gms[m.horizons_id], series[m.horizons_id].states[node]) for m in system.members]
    return recentre(mu_eff, w_eff, members)[1]


def stored_ids(system: System) -> list[str]:
    if system.barycentre_state:
        return []
    return [system.planet.horizons_id] + [m.horizons_id for m in system.members]


def build_frames(system: System, series: dict[str, Series], count: int) -> dict[str, list[State]]:
    """`rho` de chaque corps stocké pour les `count` nœuds de la plage."""
    gms = system_gms(system)
    ids = stored_ids(system)
    frames: dict[str, list[State]] = {hid: [] for hid in ids}
    for node in range(count):
        for hid, state in zip(ids, system_states(system, series, gms, node)):
            frames[hid].append(state)
    return frames


def _system_header(system: System, series: dict[str, Series], mars_gm: float) -> dict:
    gms = system_gms(system, mars_gm)
    folded = []
    for f in system.folded:
        s = series[f.horizons_id]
        folded.append({"horizons_id": f.horizons_id, "target": s.target, "gm_m3_per_s2": gms[f.horizons_id],
                       "horizons_source": s.horizons_source, "extracted_utc": s.extracted_utc})
    mu_eff = gms[system.planet.horizons_id]
    for f in system.folded:
        mu_eff += gms[f.horizons_id]
    mu_system = mu_eff
    for m in system.members:
        mu_system += gms[m.horizons_id]
    return {
        "barycentre_horizons_id": system.barycentre,
        "centre": system.centre,
        "planet_horizons_id": system.planet.horizons_id,
        "member_horizons_ids": [m.horizons_id for m in system.members],
        "representation": "barycentre_state" if system.barycentre_state else "centroid_rho",
        "planet_gm_m3_per_s2": gms[system.planet.horizons_id],
        "planet_effective_gm_m3_per_s2": mu_eff,
        "system_gm_m3_per_s2": mu_system,
        "folded": folded,
    }


def year_document(year: int, base_year: int, series: dict[str, Series], frames: dict[str, list[State]],
                  headers: list[dict], request: dict, source_id: int) -> dict:
    first = int(jd_of_jan_1(year) - jd_of_jan_1(base_year))
    count = days_in_year(year)
    entries = []
    for system in SYSTEMS:
        for hid in stored_ids(system):
            s = series[hid]
            entries.append({
                "horizons_id": hid, "target": s.target, "system": system.barycentre, "centre": s.centre,
                "centre_name": s.centre_name, "horizons_source": s.horizons_source, "centre_source": s.centre_source,
                "source": source_id, "extracted_utc": s.extracted_utc, "states": frames[hid][first : first + count],
            })
    return {
        "format": FORMAT, "version": VERSION, "year": year, "frame": "ICRF", "time_scale": "TDB",
        "units": "m et m/s (km et km/s de Horizons multiplies par 1000)",
        "construction": "docs/physics/lunes-et-aplatissement.md 4.1 : rho_k = w_k - c (centroide du systeme simulé) ; "
                        "Mars : aucun etat stocke, la planete effective (Phobos et Deimos replies) est a l'etat DE441 du barycentre 4",
        "request": request, "first_epoch_tdb_s": jd_to_tdb_s(jd_of_jan_1(year)), "step_s": 86400.0, "count": count,
        "systems": headers, "bodies": entries,
    }


def write_year(document: dict, path: Path) -> bytes:
    """Écrit le fichier (même mise en page que `ephemeris.write_year`) et renvoie ses octets."""
    out = ["{"]
    for key, value in document.items():
        if key != "bodies":
            out.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    out.append('  "bodies": [')
    blocks = []
    for body in document["bodies"]:
        head = {k: v for k, v in body.items() if k != "states"}
        head_text = json.dumps(head, ensure_ascii=False)[:-1]
        states = ",\n".join("      " + json.dumps(s) for s in body["states"])
        blocks.append(f'    {head_text}, "states": [\n{states}\n    ]}}')
    out.append(",\n".join(blocks))
    out.append("  ]")
    out.append("}")
    data = ("\n".join(out) + "\n").encode("utf-8")
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_bytes(data)
    tmp.replace(path)
    return data


def request_description() -> dict:
    params = {k: v for k, v in BASE_PARAMS.items() if k not in ("format", "CENTER")}
    return {"url": API_URL, "params": params,
            "centre": "CENTER='500@b' (b = barycentre du systeme), jamais '500@0' pour une planete ou une lune",
            "time": "START_TIME/STOP_TIME en JD, STEP_SIZE='1 d', une requete par corps pour toute la plage"}


def input_hashes(root: Path, cache: Path) -> dict[str, str]:
    """SHA-256 des entrées lues par `moons-bodies` : `subsystems.json`, `header.440`, `pck00011.tpc` (celles qui existent)."""
    paths = {"data/bodies/subsystems.json": root / "data" / "bodies" / "subsystems.json",
             "header.440": cache / "header.440", "pck00011.tpc": cache / "pck00011.tpc"}
    # fins de ligne normalisées (LF) : même empreinte sous Windows et Linux (les fichiers sont versionnés en LF)
    return {name: hashlib.sha256(p.read_bytes().replace(b"\r\n", b"\n")).hexdigest() for name, p in paths.items() if p.is_file()}


def update_manifest_inputs(manifest_path: Path, hashes: dict[str, str]) -> bool:
    """Met à jour `inputs` d'un manifeste existant (appelé par `moons-bodies`) ; renvoie vrai si le manifeste existe."""
    if not manifest_path.is_file():
        return False
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    manifest["inputs_sha256"] = hashes
    manifest_path.write_bytes((json.dumps(manifest, ensure_ascii=False, indent=1) + "\n").encode("utf-8"))
    return True


def states_at(client: Client, jd: float, first_year: int = FIRST_YEAR, last_year: int = LAST_YEAR) -> dict[str, list]:
    """`w` (m, m/s, requêtes `500@b`) de chaque corps de la recette au nœud `jd` de la grille (depuis le cache)."""
    node = jd - jd_of_jan_1(first_year)
    if node != int(node):
        raise ValueError(f"JD {jd} n'est pas un nœud de la grille journalière")
    out = {}
    for command, centre, role in all_requests():
        out[command] = fetch_series(client, command, centre, role, first_year, last_year).states[int(node)]
    return out


def manifest_document(first_year: int, last_year: int, series: dict[str, Series], hashes: dict[int, str],
                      headers: list[dict], inputs: dict[str, str]) -> dict:
    """Manifeste : sources déclarées par corps et par centre, version d'API, empreintes SHA-256 des fichiers."""
    bodies = [{"horizons_id": s.command, "role": s.role, "target": s.target, "centre": s.centre,
               "centre_name": s.centre_name, "horizons_source": s.horizons_source, "centre_source": s.centre_source,
               "api_version": s.api_version, "extracted_utc": s.extracted_utc} for s in series.values()]
    return {"format": MANIFEST_FORMAT, "version": VERSION, "first_year": first_year, "last_year": last_year,
            "request": request_description(), "systems": headers, "bodies": bodies,
            "files_sha256": {str(y): h for y, h in sorted(hashes.items())}, "inputs_sha256": inputs}


def build_all(client: Client, out_dir: Path, source_id: int, mars_gm_m3_per_s2: float, first_year: int = FIRST_YEAR, last_year: int = LAST_YEAR,
              log: Callable[[str], None] = print, inputs: dict[str, str] | None = None) -> dict:
    """Interroge Horizons (ou le cache), écrit un fichier par année et le manifeste. Renvoie le manifeste.

    `mars_gm_m3_per_s2` : `GM4` de header.440 en SI. `source_id` : `id` de `jpl-horizons` dans data/sources.json (canal des états ; la source déclarée par Horizons pour
    chaque corps et chaque centre est dans l'en-tête et le manifeste)."""
    series: dict[str, Series] = {}
    for command, centre, role in all_requests():
        series[command] = fetch_series(client, command, centre, role, first_year, last_year)
        s = series[command]
        log(f"{command}@{centre} ({role}) : {len(s.states)} jours, source {s.horizons_source}, centre {s.centre_source}")
    count = int(jd_of_jan_1(last_year + 1) - jd_of_jan_1(first_year))
    frames: dict[str, list[State]] = {}
    headers = []
    for system in SYSTEMS:
        frames.update(build_frames(system, series, count))
        headers.append(_system_header(system, series, mars_gm_m3_per_s2))
    request = request_description()
    hashes: dict[int, str] = {}
    for year in range(first_year, last_year + 1):
        doc = year_document(year, first_year, series, frames, headers, request, source_id)
        hashes[year] = hashlib.sha256(write_year(doc, out_dir / f"{year}.json")).hexdigest()
    manifest = manifest_document(first_year, last_year, series, hashes, headers, inputs or {})
    (out_dir / MANIFEST_NAME).write_bytes((json.dumps(manifest, ensure_ascii=False, indent=1) + "\n").encode("utf-8"))
    return manifest

