"""Validation des formats du § 4 (sortie `run`, `procgen`, run.json, frames.csv) et lecteurs CSV.

Formats: spec § 4 et § 4.4.
"""
from __future__ import annotations

import csv
import math
import re
from pathlib import Path
from typing import Any

from .errors import ContractViolation

SIM_SCHEMA = "pandora-state/1"
PROCGEN_SCHEMA = "pandora-procgen/1"
VARIANTS = ("rs", "cpp")
PASSES = ("atmosphere_lut", "planets", "atmosphere", "stars", "galaxy", "tonemap", "ui")
FRAMES_REQUIRED = ["frame", "t_wall_s", "cpu_frame_ms", "cpu_submit_ms", "gpu_total_ms",
                   "sim_t_tdb_s", "sim_clamped", "cam_altitude_m"]
# run.json de l'application: spec § 4.4
APP_SCHEMA = "pandora-run/1"
APP_RUN_KEYS = ["variant", "build", "gitCommit", "adapter", "driver", "presentMode", "resolution", "validation",
                "warmupS", "durationS", "scenario"]
VALIDATION_KEYS = ["requested", "layerActive", "errors", "warnings", "firstMessages"]
MARK_FIRST, MARK_DONE = "PANDORA_FIRST_FRAME", "PANDORA_DONE"
SHOT_RE = re.compile(r"^shot-?([1-6])\b.*\.png$", re.I)


def _need(cond: bool, msg: str) -> None:
    if not cond:
        raise ContractViolation(msg)


def _is_vec3(v: Any) -> bool:
    return isinstance(v, list) and len(v) == 3 and all(
        isinstance(x, (int, float)) and math.isfinite(x) for x in v)


def _check_state(s: dict, where: str) -> None:
    _need(isinstance(s.get("tTdbS"), (int, float)) and math.isfinite(s["tTdbS"]),
          f"{where}.tTdbS manquant ou non fini")
    h = s.get("stateSha256")
    _need(isinstance(h, str) and re.fullmatch(r"[0-9a-f]{64}", h) is not None, f"{where}.stateSha256 invalide")
    bodies = s.get("bodies")
    _need(isinstance(bodies, list) and bodies, f"{where}.bodies manquant")
    for b in bodies:
        _need(isinstance(b.get("id"), str), f"{where}.bodies[].id manquant")
        _need(_is_vec3(b.get("positionM")) and _is_vec3(b.get("velocityMPerS")),
              f"{where}.bodies[{b.get('id')}] positionM/velocityMPerS invalides")


def validate_sim_output(d: dict, expect_variant: str | None = None) -> dict:
    """Valide la sortie JSON de `pandora-sim run` (§ 4.2). Renvoie d."""
    _need(isinstance(d, dict), "sortie run: objet JSON attendu")
    _need(d.get("schema") == SIM_SCHEMA, f"schema != {SIM_SCHEMA}")
    _need(d.get("variant") in VARIANTS, "variant doit être rs|cpp")
    if expect_variant:
        _need(d["variant"] == expect_variant, f"variant {d['variant']} != attendu {expect_variant}")
    _need(d.get("build") in ("debug", "release"), "build doit être debug|release")
    _need(isinstance(d.get("gitCommit"), str) and d["gitCommit"], "gitCommit manquant")
    _need(isinstance(d.get("scene"), str), "scene manquant")
    _need(isinstance(d.get("eps"), (int, float)), "eps manquant")
    _need(d.get("pn") in ("on", "off"), "pn doit être on|off")
    _need(d.get("kernel") in ("pairwise", "per-target"), "kernel invalide")
    _need(isinstance(d.get("threads"), int) and d["threads"] >= 1, "threads invalide")
    _need(isinstance(d.get("samples"), list), "samples manquant")
    for i, s in enumerate(d["samples"]):
        _check_state(s, f"samples[{i}]")
    _need(isinstance(d.get("final"), dict), "final manquant")
    _check_state(d["final"], "final")
    _need(isinstance(d.get("stepCount"), int) and d["stepCount"] > 0, "stepCount invalide")
    for k in ("meanIterations", "integrationWallS", "yearsPerS"):
        _need(isinstance(d.get(k), (int, float)) and math.isfinite(d[k]) and d[k] > 0, f"{k} invalide")
    return d


def validate_procgen_output(d: dict, seed: int, regions: int, per_region: int, version: int) -> dict:
    _need(isinstance(d, dict), "sortie procgen: objet JSON attendu")
    _need(d.get("schema") == PROCGEN_SCHEMA, f"schema != {PROCGEN_SCHEMA}")
    _need(d.get("count") == regions * per_region, f"count {d.get('count')} != {regions * per_region}")
    h = d.get("paramsSha256")
    _need(isinstance(h, str) and re.fullmatch(r"[0-9a-f]{64}", h) is not None, "paramsSha256 invalide")
    gw = d.get("generationWallS")
    _need(isinstance(gw, (int, float)) and gw >= 0, "generationWallS invalide")
    for k, v in (("seed", seed), ("regions", regions), ("perRegion", per_region), ("version", version)):
        if k in d:  # « paramètres d'appel » : noms non fixés par la spec, vérifiés s'ils sont présents
            _need(d[k] == v, f"paramètre d'appel {k}={d[k]} != {v}")
    return d


def read_csv(path: str | Path) -> tuple[list[str], list[dict[str, str]]]:
    try:
        with open(path, encoding="utf-8", newline="") as fh:
            rd = csv.DictReader(fh)
            rows = list(rd)
            return list(rd.fieldnames or []), rows
    except OSError as exc:
        raise ContractViolation(f"CSV illisible: {path} ({exc})") from exc


def num(row: dict[str, str], col: str, where: str) -> float:
    try:
        return float(row[col])
    except (KeyError, TypeError, ValueError) as exc:
        raise ContractViolation(f"{where}: colonne {col} absente ou non numérique ({row.get(col)!r})") from exc


def load_frames(path: str | Path) -> dict[str, list[float]]:
    """Charge et valide frames.csv (§ 4.3). Colonnes de la spec + gpu_<passe>_ms avec passe connue."""
    header, rows = read_csv(path)
    missing = [c for c in FRAMES_REQUIRED if c not in header]
    _need(not missing, f"frames.csv: colonnes manquantes {missing}")
    gpu_cols = [c for c in header if re.fullmatch(r"gpu_(.+)_ms", c) and c != "gpu_total_ms"]
    unknown = [c for c in gpu_cols if c[4:-3] not in PASSES]
    _need(not unknown, f"frames.csv: passes GPU inconnues {unknown} (attendues parmi {PASSES})")
    _need(len(rows) >= 2, "frames.csv: moins de 2 frames")
    cols: dict[str, list[float]] = {c: [] for c in FRAMES_REQUIRED + gpu_cols}
    for i, r in enumerate(rows):
        for c in cols:
            if c == "sim_clamped":
                v = r.get(c, "").strip().lower()
                _need(v in ("0", "1", "true", "false"), f"frames.csv ligne {i + 2}: sim_clamped invalide ({v!r})")
                cols[c].append(1.0 if v in ("1", "true") else 0.0)
                continue
            x = num(r, c, f"frames.csv ligne {i + 2}")
            _need(math.isfinite(x), f"frames.csv ligne {i + 2}: {c} non fini")
            if c not in ("sim_t_tdb_s", "cam_altitude_m"):
                _need(x >= 0, f"frames.csv ligne {i + 2}: {c} négatif")
            cols[c].append(x)
    tw = cols["t_wall_s"]
    _need(all(b > a for a, b in zip(tw, tw[1:])), "frames.csv: t_wall_s non strictement croissant")
    fr = cols["frame"]
    _need(all(b == a + 1 for a, b in zip(fr, fr[1:])), "frames.csv: numéros de frame non consécutifs")
    return cols


def validate_app_run_json(d: dict) -> dict:
    """run.json de pandora-proto (§ 4.4). Champs supplémentaires tolérés."""
    _need(isinstance(d, dict), "run.json: objet attendu")
    _need(d.get("schema") == APP_SCHEMA, f"run.json: schema != {APP_SCHEMA}")
    missing = [k for k in APP_RUN_KEYS if k not in d]
    _need(not missing, f"run.json: clés manquantes {missing}")
    _need(d["variant"] in VARIANTS, "run.json: variant invalide")
    _need(d["build"] in ("debug", "release"), "run.json: build doit être debug|release")
    _need(d["presentMode"] in ("immediate", "fifo"), "run.json: presentMode invalide")
    res = d["resolution"]
    _need(isinstance(res, list) and len(res) == 2 and all(isinstance(x, int) and x > 0 for x in res),
          "run.json: resolution doit être [largeur, hauteur]")
    v = d["validation"]
    _need(isinstance(v, dict), "run.json: validation doit être un objet")
    vmiss = [k for k in VALIDATION_KEYS if k not in v]
    _need(not vmiss, f"run.json: validation.{vmiss} manquant")
    for k in ("requested", "layerActive"):
        _need(isinstance(v[k], bool), f"run.json: validation.{k} doit être booléen")
    for k in ("errors", "warnings"):
        _need(isinstance(v[k], int) and not isinstance(v[k], bool) and v[k] >= 0, f"run.json: validation.{k} doit être un entier >= 0")
    _need(isinstance(v["firstMessages"], list), "run.json: validation.firstMessages doit être une liste")
    for k in ("warmupS", "durationS"):
        _need(isinstance(d[k], (int, float)) and not isinstance(d[k], bool) and d[k] >= 0, f"run.json: {k} invalide")
    _need(isinstance(d["scenario"], str), "run.json: scenario invalide")
    return d
