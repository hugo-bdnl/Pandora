"""Jeu de masses-tests sur disque (ADR-0019) : `index.json` étendu + `<année>.bin`, vérification, génération du jeu complet
dans `full.tmp/` puis renommage en `full/`, manifeste versionné, contrôle « l'échantillon est un sous-ensemble bit à bit ».

Emplacements (depuis la racine du dépôt) : échantillon versionné `data/testmasses/` ; jeu complet ignoré par git
`data/testmasses/full/` (écrit dans `data/testmasses/full.tmp/` d'abord) ; manifeste `tools/data/manifests/testmasses-full.json`.
"""

from __future__ import annotations

import json
import math
import re
import shutil
from pathlib import Path

from . import tmformat
from .horizons import jd_to_tdb_s
from .testmasses import (
    COMET_FIRST_JD, COMET_STEP_D, FIRST_TESTMASS_ID, FIRST_YEAR, LAST_YEAR, Fetched, year_epochs,
)

INDEX_FORMAT = "pandora-testmasses-index"
INDEX_VERSION = 3  # 2 : ajoute set, recipe_version, horizons_api_version, solution_epoch_jd_tdb, files (ADR-0019) ;
# 3 : `nongravitational` devient `null` ou les paramètres de l'en-tête Horizons (A1, A2, A3, AMRAT, DT, ALN, NK, NM, NN, R0)
MANIFEST_FORMAT = "pandora-testmasses-manifest"
RECIPE_VERSION = 2  # recette en jambes avant/arrière de masses-tests-donnees.md § 3.6 ; 2 : paramètres non gravitationnels extraits
SETS = ("full", "sample")
SAMPLE_DIR = Path("data") / "testmasses"
FULL_DIR = SAMPLE_DIR / "full"
FULL_TMP_DIR = SAMPLE_DIR / "full.tmp"
MANIFEST_PATH = Path("tools") / "data" / "manifests" / "testmasses-full.json"
NEWLINE = chr(10)


class DatasetError(RuntimeError):
    """Jeu incohérent (empreinte, ids, schéma, sous-ensemble)."""


def index_document(fetched: list[Fetched], list_info: dict, source_ids: dict, set_name: str, files: dict) -> dict:
    versions = {f.api_version for f in fetched}
    if len(versions) > 1:
        raise DatasetError(f"versions de l'API Horizons différentes : {sorted(versions)}")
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
            "extracted_utc": f.extracted_utc, "source": source_ids["horizons"], "nongravitational": c.nongrav,
            "solution_epoch_jd_tdb": f.e_sol_jd,
            "windows": [[jd_to_tdb_s(a), jd_to_tdb_s(b)] for a, b in f.windows], "gm_m3_per_s2": gm,
        })
    return {
        "format": INDEX_FORMAT, "version": INDEX_VERSION, "set": set_name, "recipe_version": RECIPE_VERSION,
        "horizons_api_version": versions.pop() if versions else "",
        "list": {**list_info, "source": source_ids["sbdb"], "total": len(objects)},
        "extraction": {"extracted_utc": max((f.extracted_utc for f in fetched), default="1970-01-01"),
                       "source": source_ids["horizons"]},
        "epochs": {
            "asteroid_rule": "une epoque par an, le 2 juillet a 00:00 TDB, de 1976 a 2076 (masses-tests-donnees.md 3.2)",
            "comet_origin_tdb_s": jd_to_tdb_s(COMET_FIRST_JD), "comet_step_s": COMET_STEP_D * 86400.0,
        },
        "files": files,
        "objects": objects,
    }


def write_lines(path: Path, head: dict, key: str, items: list[dict]) -> None:
    """JSON lisible en revue : un objet par ligne. Écriture par fichier temporaire puis renommage."""
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = ["{"] + [f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}," for k, v in head.items()]
    lines.append(f'  "{key}": [')
    lines.append(",\n".join("    " + json.dumps(i, ensure_ascii=False) for i in items))
    lines += ["  ]", "}"]
    tmp = path.with_suffix(".tmp")
    tmp.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    tmp.replace(path)


def year_objects(fetched: list[Fetched], year: int, source_id: int) -> list[tmformat.ObjectStates]:
    out = []
    for k, f in enumerate(fetched):
        epochs = year_epochs(f, year)
        if epochs:
            states = tuple((jd_to_tdb_s(jd), *state) for jd, state in epochs)
            out.append(tmformat.ObjectStates(FIRST_TESTMASS_ID + k, source_id, states))
    return out


def write_dataset(fetched: list[Fetched], out_dir: Path, list_info: dict, source_ids: dict, set_name: str) -> dict:
    """Écrit `index.json` et les 101 `<année>.bin` dans `out_dir` ; renvoie le document d'index.

    Déterministe : mêmes `fetched` -> mêmes octets, donc mêmes SHA-256 (ADR-0019 point 6)."""
    if set_name not in SETS:
        raise ValueError(f"set « {set_name} » inconnu (full ou sample)")
    out_dir.mkdir(parents=True, exist_ok=True)
    files = {}
    for year in range(FIRST_YEAR, LAST_YEAR + 1):
        data = tmformat.encode_year(year, RECIPE_VERSION, year_objects(fetched, year, source_ids["horizons"]))
        tmp = out_dir / f"{year}.bin.tmp"
        tmp.write_bytes(data)
        tmp.replace(out_dir / f"{year}.bin")
        files[str(year)] = tmformat.sha256_hex(data)
    document = index_document(fetched, list_info, source_ids, set_name, files)
    head = {k: v for k, v in document.items() if k != "objects"}
    write_lines(out_dir / "index.json", head, "objects", document["objects"])
    return document


def _read_index(directory: Path) -> dict:
    try:
        index = json.loads((directory / "index.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise DatasetError(f"{directory / 'index.json'} illisible : {error}") from error
    if index.get("format") != INDEX_FORMAT or index.get("version") != INDEX_VERSION:
        raise DatasetError(f"{directory}: format ou version d'index inattendus")
    return index


_HEX64 = re.compile(r"[0-9a-f]{64}")
_ISO_DATE = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}")
FIRST_ID, END_ID = FIRST_TESTMASS_ID, 1 << 32  # ids des masses-tests : [2^20, 2^32), comme le Rust


def _finite(value: object) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value)


def check_index_rules(index: dict, where: str) -> None:
    """Rejoue les règles de `load_index_of` (crates/data/src/testmasses.rs) : un jeu que `verify` accepte, le Rust l'accepte."""

    def fail(message: str) -> None:
        raise DatasetError(f"{where}: {message}")

    if index.get("format") != INDEX_FORMAT or index.get("version") != INDEX_VERSION:
        fail("format ou version d'index inattendus")
    if not isinstance(index.get("recipe_version"), int) or index["recipe_version"] < 1:
        fail("version de recette manquante")
    if not index.get("horizons_api_version"):
        fail("horizons_api_version vide")
    try:
        lst, extraction, epochs = index["list"], index["extraction"], index["epochs"]
        dates = (lst["queried_utc"], extraction["extracted_utc"])
        if not all(isinstance(d, str) and _ISO_DATE.fullmatch(d) for d in dates):
            fail("dates de liste ou d'extraction invalides")
        if not lst["sbq_signature_version"] or not epochs["asteroid_rule"]:
            fail("version de la requête de liste ou règle des astéroïdes vide")
        if not (_finite(epochs["comet_origin_tdb_s"]) and _finite(epochs["comet_step_s"]) and epochs["comet_step_s"] > 0):
            fail("grille des comètes invalide")
        objects, files = index["objects"], index["files"]
    except KeyError as error:
        fail(f"champ absent : {error}")
    if lst["total"] != len(objects):
        fail("effectif annoncé différent du nombre d'objets")
    wanted = {str(y) for y in range(FIRST_YEAR, LAST_YEAR + 1)}
    if set(files) != wanted:
        fail(f"`files` doit contenir exactement les années {FIRST_YEAR} à {LAST_YEAR} sous forme canonique")
    if not all(isinstance(v, str) and _HEX64.fullmatch(v.lower()) for v in files.values()):
        fail("empreinte de `files` invalide")
    previous = -1
    for o in objects:
        _check_entry(o, fail)
        if o["id"] <= previous:
            fail("ids non strictement croissants")
        previous = o["id"]
    for designation in REFERENCE_DESIGNATIONS:
        found = [o for o in objects if o["designation"] == designation]
        if not found:
            fail(f"objet de référence {designation} absent du jeu (exigé pour TOL-39)")
        if found[0]["nongravitational"] is None:
            fail(f"objet de référence {designation} sans paramètres non gravitationnels (A) (exigé pour TOL-39)")


# Comme `REFERENCE_DESIGNATIONS` de testmasses.rs : Halley, Encke, Apophis, avec leurs paramètres A. Les tests de format
# vident ce tuple pour utiliser de petits jeux ; ne jamais le modifier en production.
REFERENCE_DESIGNATIONS: tuple[str, ...] = ("1P", "2P", "99942")

_NONGRAV_FIELDS = ("amrat_m2_per_kg", "a1_au_per_d2", "a2_au_per_d2", "a3_au_per_d2")
_MODEL_FIELDS = ("aln", "nk", "nm", "nn", "r0_au")


def check_nongravitational(value: object, name: str, fail) -> None:
    """`null` (pas de modèle dans l'en-tête) ou les coefficients Horizons, tous finis ; si le modèle de g(r) est
    présent, R0 > 0 (division) et les cinq constantes finies."""
    if value is None:
        return
    if not isinstance(value, dict) or set(value) != {*_NONGRAV_FIELDS, "dt_d", "model"}:
        fail(f"objet {name} : paramètres non gravitationnels de schéma inattendu")
    if not all(_finite(value[k]) for k in _NONGRAV_FIELDS):
        fail(f"objet {name} : coefficient non gravitationnel non fini")
    if value["dt_d"] is not None and not _finite(value["dt_d"]):
        fail(f"objet {name} : DT non fini")
    model = value["model"]
    if model is not None:
        if not isinstance(model, dict) or set(model) != set(_MODEL_FIELDS) or not all(_finite(model[k]) for k in _MODEL_FIELDS):
            fail(f"objet {name} : modèle g(r) de schéma inattendu ou non fini")
        if not model["r0_au"] > 0:
            fail(f"objet {name} : R0 doit être > 0")
        if min(model["nk"], model["nm"], model["nn"]) < 0:
            fail(f"objet {name} : NK, NM et NN doivent être >= 0 (borne de TOL-39)")


def _check_entry(o: dict, fail) -> None:
    try:
        name = o["designation"]
        if not (isinstance(o["id"], int) and FIRST_ID <= o["id"] < END_ID):
            fail(f"objet {name} : id hors de la plage des masses-tests")
        if o["kind"] not in ("asteroid", "comet"):
            fail(f"objet {name} : kind inconnu")
        if not all(o[k] for k in ("designation", "name", "population", "horizons_command")):
            fail(f"objet {name} : champ vide")
        if not str(o["horizons_source"]).startswith("JPL#"):
            fail(f"objet {name} : source Horizons autre que JPL#")
        if not (isinstance(o["extracted_utc"], str) and _ISO_DATE.fullmatch(o["extracted_utc"])):
            fail(f"objet {name} : date d'extraction invalide")
        if o["h_mag"] is not None and not _finite(o["h_mag"]):
            fail(f"objet {name} : H non finie")
        if not _finite(o["solution_epoch_jd_tdb"]):
            fail(f"objet {name} : E_sol non finie")
        if not isinstance(o["source"], int):
            fail(f"objet {name} : source invalide")
        check_nongravitational(o["nongravitational"], name, fail)
        for w in o["windows"]:
            if len(w) != 2 or not (_finite(w[0]) and _finite(w[1]) and w[0] <= w[1]):
                fail(f"objet {name} : fenêtre de rencontre invalide")
        gm = o["gm_m3_per_s2"]
        if gm is not None and not (_finite(gm["value"]) and gm["value"] > 0 and gm["origin"]):
            fail(f"objet {name} : GM invalide")
    except (KeyError, TypeError) as error:
        fail(f"objet {o.get('designation', '?')} : champ absent ou de mauvais type ({error!r})")


def verify_dataset(directory: Path, expected_set: str) -> dict:
    """Relit tout le jeu : empreintes de `files`, en-têtes, ids et sources de la table = index, 101 années."""
    index = _read_index(directory)
    if index.get("set") != expected_set:
        raise DatasetError(f"{directory}: set « {index.get('set')} » au lieu de « {expected_set} »")
    check_index_rules(index, str(directory))
    wanted = [str(y) for y in range(FIRST_YEAR, LAST_YEAR + 1)]
    ids = [o["id"] for o in index["objects"]]
    sources = {o["source"] for o in index["objects"]}
    if len(sources) > 1:
        raise DatasetError(f"{directory}: plusieurs sources dans l'index")
    total_bytes = 0
    for year in wanted:
        path = directory / f"{year}.bin"
        try:
            data = path.read_bytes()
        except OSError as error:
            raise DatasetError(f"{year}.bin absent ou illisible : {error}") from error
        if tmformat.sha256_hex(data) != index["files"][year]:
            raise DatasetError(f"{year}.bin : empreinte différente de `files` de l'index")
        try:
            decoded = tmformat.decode_year(data)
        except tmformat.FormatError as error:
            raise DatasetError(f"{year}.bin : {error}") from error
        if decoded.year != int(year) or decoded.recipe_version != index["recipe_version"]:
            raise DatasetError(f"{year}.bin : année ou version de recette différente de l'index")
        if [o.id for o in decoded.objects] != ids or {o.source for o in decoded.objects} != sources:
            raise DatasetError(f"{year}.bin : id ou source différents de l'index")
        total_bytes += len(data)
    return {"objects": len(ids), "years": len(wanted), "bytes": total_bytes}


def manifest_document(directory: Path) -> dict:
    index = _read_index(directory)
    return {
        "format": MANIFEST_FORMAT, "version": 1, "set": "full", "recipe_version": index["recipe_version"],
        "generated_utc": index["extraction"]["extracted_utc"],  # date de requête la plus récente : reproductible
        "horizons_api_version": index["horizons_api_version"],
        "objects": len(index["objects"]), "years": len(index["files"]),
        "index_sha256": tmformat.sha256_hex((directory / "index.json").read_bytes()),
        "files": dict(index["files"]),
    }


def verify_against_manifest(directory: Path, manifest_path: Path) -> None:
    """Le jeu `full/` est celui que décrit le manifeste versionné (empreintes de l'index et de chaque `.bin`)."""
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise DatasetError(f"manifeste {manifest_path} illisible : {error}") from error
    verify_dataset(directory, "full")
    actual = manifest_document(directory)
    for key in ("recipe_version", "objects", "years", "index_sha256", "files", "horizons_api_version"):
        if actual[key] != manifest.get(key):
            raise DatasetError(f"le jeu {directory} diffère du manifeste sur « {key} »")


def _write_manifest(root: Path, directory: Path) -> dict:
    manifest = manifest_document(directory)
    path = root / MANIFEST_PATH
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(manifest, indent=1) + NEWLINE, encoding="utf-8", newline="\n")
    tmp.replace(path)
    return manifest


def _rename(src: Path, dst: Path) -> None:
    """Seul point de renommage de répertoire de `write_full` (les tests y simulent un échec)."""
    src.replace(dst)


def write_full(
    fetched: list[Fetched], root: Path, list_info: dict, source_ids: dict, exclusions: list[str] | None = None
) -> dict:
    """Jeu complet : écrit dans `full.tmp/`, vérifie, puis remplace `full/` (jamais de jeu partiel nommé `full`) et met à
    jour le manifeste. En cas d'échec, `full/` et le manifeste ne sont pas touchés ; `full.tmp/` reste pour diagnostic."""
    tmp, final = root / FULL_TMP_DIR, root / FULL_DIR
    old = final.with_name(final.name + ".old")
    if not final.exists() and old.exists():
        _rename(old, final)  # un lancement précédent a échoué entre les deux renommages : on rend d'abord le dernier jeu valide
    if tmp.exists():
        shutil.rmtree(tmp)
    write_dataset(fetched, tmp, list_info, source_ids, "full")
    if exclusions:
        (tmp / "exclusions.txt").write_text(NEWLINE.join(exclusions) + NEWLINE, encoding="utf-8", newline=chr(10))
    verify_dataset(tmp, "full")
    if old.exists():
        shutil.rmtree(old)
    if final.exists():
        _rename(final, old)
    try:
        _rename(tmp, final)
    except OSError:
        if old.exists() and not final.exists():
            _rename(old, final)  # antivirus, indexeur : le dernier jeu valide reste `full/`
        raise
    if old.exists():
        shutil.rmtree(old)
    return _write_manifest(root, final)


def write_sample(fetched: list[Fetched], root: Path, list_info: dict, source_ids: dict, exclusions: list[str]) -> dict:
    """Échantillon versionné dans `data/testmasses/` ; supprime les anciens `<année>.json` (ADR-0019)."""
    directory = root / SAMPLE_DIR
    document = write_dataset(fetched, directory, list_info, source_ids, "sample")
    for old in directory.glob("[0-9][0-9][0-9][0-9].json"):
        old.unlink()
    if exclusions:
        (directory / "exclusions.txt").write_text(NEWLINE.join(exclusions) + NEWLINE, encoding="utf-8", newline="\n")
    verify_dataset(directory, "sample")
    return document


def check_sample_subset(sample_dir: Path, full_dir: Path) -> dict:
    """L'échantillon est un sous-ensemble bit à bit du jeu complet : mêmes objets (appariés par désignation, les ids
    diffèrent), mêmes fenêtres et `E_sol`, et pour chaque année les mêmes 56 octets par état."""
    sample, full = _read_index(sample_dir), _read_index(full_dir)
    by_designation = {o["designation"]: o for o in full["objects"]}
    pairs = []
    for o in sample["objects"]:
        twin = by_designation.get(o["designation"])
        if twin is None:
            raise DatasetError(f"{o['designation']} : absent du jeu complet")
        for key in ("horizons_command", "horizons_source", "windows", "solution_epoch_jd_tdb", "nongravitational"):
            if o[key] != twin[key]:
                raise DatasetError(f"{o['designation']} : « {key} » diffère ({o[key]} / {twin[key]})")
        pairs.append((o["designation"], o["id"], twin["id"]))
    for year in sample["files"]:
        mine = {o.id: o for o in tmformat.decode_year((sample_dir / f"{year}.bin").read_bytes()).objects}
        theirs = {o.id: o for o in tmformat.decode_year((full_dir / f"{year}.bin").read_bytes()).objects}
        for designation, sample_id, full_id in pairs:
            if _packed(mine[sample_id]) != _packed(theirs[full_id]):
                raise DatasetError(f"{designation} : états de {year} différents entre l'échantillon et le jeu complet")
    return {"objects": len(pairs), "years": len(sample["files"])}


def _packed(obj: tmformat.ObjectStates) -> bytes:
    return tmformat.pack_states(obj.states)
