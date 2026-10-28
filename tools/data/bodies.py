"""Les 14 corps massifs d'EF-02 : GM de l'en-tête DE440, rayons de `docs/physics/constantes.md`, `data/bodies/bodies.json`.

Aucune valeur de mémoire : le GM est lu dans `header.440` (GROUP 1040 = noms, GROUP 1041 = valeurs) pour garder tous
les chiffres du float64 (constantes.md, règle 3) ; chaque rayon cite sa source primaire ; le choix barycentre ou corps
suit constantes.md (EF-02 : Mars à Pluton = barycentre du système, GM du système).
"""

from __future__ import annotations

import json
import re
import urllib.request
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Optional

HEADER_URL = "https://ssd.jpl.nasa.gov/ftp/eph/planets/ascii/de440/header.440"
AU_M = 149_597_870_700.0  # exacte (IAU 2012 B2), AU de DE440 (constantes.md)
SECONDS_PER_DAY = 86_400.0
FORMAT = "pandora-bodies"
VERSION = 1

# Source (clé de data/sources.json) de chaque grandeur. Une clé absente de la table est une erreur (ENF-12) : pas de repli.
KEY_GM = "de440-header"
KEY_RADIUS_SUN = "iau-2015-b3"
KEY_RADIUS_PLANETS = "jpl-planetary-phys-par"
KEY_RADIUS_MOON = "jpl-satellite-phys-par"
KEY_RADIUS_SMALL = "jpl-sbdb"
KEY_STATES = "jpl-horizons"


@dataclass(frozen=True)
class BodySpec:
    object_id: int
    name: str
    category: str
    horizons_id: str  # valeur de COMMAND
    gm_names: tuple[str, ...]  # constantes de l'en-tête
    radius_km: float
    radius_key: str
    radius_origin: str
    system_barycentre: bool = False


PHYS = (
    "constantes.md § Rayons ; JPL SSD Planetary Physical Parameters (https://ssd.jpl.nasa.gov/planets/phys_par.html), "
    "Archinal et al. 2018, CMDA 130:22"
)
BODIES: tuple[BodySpec, ...] = (
    BodySpec(0, "Sun", "star", "10", ("GMS",), 695_700.0, KEY_RADIUS_SUN,
             "constantes.md § Rayons ; IAU 2015 Résolution B3 (arXiv:1510.07674), rayon solaire nominal 6,957e8 m"),
    BodySpec(1, "Mercury", "planet", "199", ("GM1",), 2439.4, KEY_RADIUS_PLANETS, PHYS + " (rayon moyen)"),
    BodySpec(2, "Venus", "planet", "299", ("GM2",), 6051.8, KEY_RADIUS_PLANETS, PHYS + " (rayon moyen)"),
    BodySpec(3, "Earth", "planet", "399", ("GMB", "EMRAT"), 6371.0084, KEY_RADIUS_PLANETS, PHYS + " (rayon moyen)"),
    BodySpec(4, "Moon", "moon", "301", ("GMB", "EMRAT"), 1737.4, KEY_RADIUS_MOON,
             "constantes.md § Rayons ; JPL SSD Planetary Satellite Physical Parameters (https://ssd.jpl.nasa.gov/sats/phys_par/)"),
    BodySpec(5, "Mars", "planet", "4", ("GM4",), 3389.50, KEY_RADIUS_PLANETS, PHYS + " (Mars seul ; GM du système)", True),
    BodySpec(6, "Jupiter", "planet", "5", ("GM5",), 69_911.0, KEY_RADIUS_PLANETS, PHYS + " (niveau 1 bar ; GM du système)", True),
    BodySpec(7, "Saturn", "planet", "6", ("GM6",), 58_232.0, KEY_RADIUS_PLANETS, PHYS + " (1 bar ; GM du système)", True),
    BodySpec(8, "Uranus", "planet", "7", ("GM7",), 25_362.0, KEY_RADIUS_PLANETS, PHYS + " (1 bar ; GM du système)", True),
    BodySpec(9, "Neptune", "planet", "8", ("GM8",), 24_622.0, KEY_RADIUS_PLANETS, PHYS + " (1 bar ; GM du système)", True),
    BodySpec(10, "Pluto", "dwarf_planet", "9", ("GM9",), 1188.3, KEY_RADIUS_PLANETS, PHYS + " (Pluton seul ; GM du système)", True),
    BodySpec(11, "Ceres", "dwarf_planet", "1;", ("MA0001",), 469.7, KEY_RADIUS_SMALL,
             "constantes.md § Rayons ; Park et al. 2016 via JPL SSD ; JPL SBDB sbdb.api?sstr=1 (diamètre 939,4 km)"),
    BodySpec(12, "Pallas", "asteroid", "2;", ("MA0002",), 256.5, KEY_RADIUS_SMALL,
             "constantes.md § Rayons ; JPL SBDB sbdb.api?sstr=2 (diamètre 513 km, Marsset et al. 2020)"),
    BodySpec(13, "Vesta", "asteroid", "4;", ("MA0004",), 261.385, KEY_RADIUS_SMALL,
             "constantes.md § Rayons ; JPL SBDB sbdb.api?sstr=4 (diamètre 522,77 km, Park et al. 2025)"),
)


def parse_header(text: str) -> dict[str, float]:
    """Constantes de `header.440` : noms (GROUP 1040) associés aux valeurs (GROUP 1041, notation Fortran `D`)."""
    groups = re.split(r"^GROUP\s+(\d+)\s*$", text, flags=re.MULTILINE)
    by_id = {groups[i]: groups[i + 1] for i in range(1, len(groups) - 1, 2)}
    names_block, values_block = by_id["1040"].split(), by_id["1041"].split()
    count = int(names_block[0])
    names = names_block[1 : 1 + count]
    values = [float(v.replace("D", "E")) for v in values_block[1 : 1 + count]]
    if len(names) != count or len(values) != count:
        raise ValueError(f"en-tête incohérent : {count} constantes, {len(names)} noms, {len(values)} valeurs")
    return dict(zip(names, values, strict=True))


def to_si(gm_au3_d2: float) -> float:
    """Conversion de constantes.md : `GM_header * AU_m^3 / 86400^2` (ordre des opérations fixé, reproductible)."""
    return (gm_au3_d2 * (AU_M * AU_M * AU_M)) / (SECONDS_PER_DAY * SECONDS_PER_DAY)


def gm_si(spec: BodySpec, constants: dict[str, float]) -> float:
    if spec.gm_names == ("GMB", "EMRAT"):
        gmb, emrat = constants["GMB"], constants["EMRAT"]
        part = gmb * emrat / (1.0 + emrat) if spec.name == "Earth" else gmb / (1.0 + emrat)
        return to_si(part)
    return to_si(constants[spec.gm_names[0]])


def resolve_source(sources: list[dict], key: str) -> int:
    """Identifiant de la source `key` dans data/sources.json ; erreur si la clé manque (aucun repli, ENF-12)."""
    by_key = {s["key"]: s["id"] for s in sources}
    if key not in by_key:
        raise KeyError(f"source « {key} » absente de data/sources.json (à ajouter par son rédacteur)")
    return by_key[key]


def build_document(constants: dict[str, float], sources: list[dict], extracted_utc: str) -> dict:
    """Document `bodies.json` ; `extracted_utc` est la date du `header.440` réellement utilisé."""

    def source(key: str) -> int:
        return resolve_source(sources, key)

    gm_source = source(KEY_GM)
    bodies = []
    for spec in BODIES:
        bodies.append(
            {
                "id": spec.object_id,
                "name": spec.name,
                "category": spec.category,
                "horizons_id": spec.horizons_id,
                "system_barycentre": spec.system_barycentre,
                "gm_m3_per_s2": {
                    "value": gm_si(spec, constants),
                    "source": gm_source,
                    "origin": f"header.440 {'+'.join(spec.gm_names)} (au^3/j^2) converti en SI",
                },
                "radius_m": {
                    "value": spec.radius_km * 1000.0,
                    "source": source(spec.radius_key),
                    "origin": spec.radius_origin,
                },
            }
        )
    document = {
        "format": FORMAT,
        "version": VERSION,
        "primary": "bodies[0] = Soleil : l'etoile primaire est en tete (modele-dynamique.md, regle 1)",
        "extracted_utc": extracted_utc,
        "gm_source_url": HEADER_URL,
        "constants": {"au_m": AU_M, "emrat": constants["EMRAT"], "denum": constants["DENUM"]},
        "bodies": bodies,
    }
    return document


def fetch_header(cache: Optional[Path] = None) -> tuple[str, str]:
    """Texte de `header.440` et sa date de téléchargement UTC (fichier `<cache>.date`, écrit avec le cache)."""
    date_file = cache.with_name(cache.name + ".date") if cache is not None else None
    if cache is not None and cache.is_file() and date_file is not None and date_file.is_file():
        return cache.read_text(encoding="utf-8"), date_file.read_text(encoding="utf-8").strip()
    request = urllib.request.Request(HEADER_URL, headers={"User-Agent": "pandora-data-extraction/1"})
    with urllib.request.urlopen(request, timeout=120) as response:  # noqa: S310
        text = response.read().decode("ascii")
    fetched = datetime.now(timezone.utc).strftime("%Y-%m-%d")
    if cache is not None and date_file is not None:
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_text(text, encoding="utf-8")
        date_file.write_text(fetched + chr(10), encoding="utf-8")
    return text, fetched


def write_document(document: dict, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = ["{"]
    for key, value in document.items():
        if key != "bodies":
            lines.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    lines.append('  "bodies": [')
    lines.append(",\n".join("    " + json.dumps(b, ensure_ascii=False) for b in document["bodies"]))
    lines.append("  ]")
    lines.append("}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
