"""Formats lus par le harnais : `frames.csv` et `run.json` de `pandora` / `pandora-lab` (écrits par `app::metrics`).

Porté de proto (spec 002 § 4.4) avec les écarts E1.1 : un seul binaire (plus de `variant`), temps CPU actif séparé des
attentes (spec 003 § 5.2), mode de présentation demandé / obtenu (CA-14), indicateur `profiling` (ADR-0017 point 6).
Les formats sont décrits dans tools/README.md.
"""
from __future__ import annotations

import csv
import json
import math
import re
from pathlib import Path
from typing import Any

from .errors import ContractViolation

RUN_SCHEMA = "pandora-run/2"
FRAMES_REQUIRED = ["frame", "t_wall_s", "cpu_frame_ms", "cpu_active_ms", "cpu_wait_ms", "cpu_submit_ms", "gpu_total_ms",
                   "sim_t_tdb_s", "sim_clamped", "cam_altitude_m"]
# colonnes qui peuvent être négatives
SIGNED = ("sim_t_tdb_s", "cam_altitude_m")
RUN_KEYS = ["build", "profiling", "gitCommit", "adapter", "driver", "presentModeRequested", "presentModeObtained",
            "resolution", "validation", "warmupS", "durationS", "scenario"]
VALIDATION_KEYS = ["requested", "layerActive", "errors", "warnings", "firstMessages"]
MARK_FIRST, MARK_DONE = "PANDORA_FIRST_FRAME", "PANDORA_DONE"


def _need(cond: bool, msg: str) -> None:
    if not cond:
        raise ContractViolation(msg)


def _is_int(v: Any, lo: int = 0) -> bool:
    return isinstance(v, int) and not isinstance(v, bool) and v >= lo


def _is_num(v: Any) -> bool:
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)


def read_csv(path: str | Path) -> tuple[list[str], list[dict[str, str]]]:
    try:
        with open(path, encoding="utf-8", newline="") as fh:
            rd = csv.DictReader(fh)
            rows = list(rd)
            return list(rd.fieldnames or []), rows
    except OSError as exc:
        raise ContractViolation(f"CSV illisible: {path} ({exc})") from exc


def load_frames(path: str | Path) -> dict[str, list[float]]:
    """Charge et valide frames.csv. Colonnes requises + gpu_<passe>_ms (toute passe : R1 à R3 en ajoutent)."""
    header, rows = read_csv(path)
    missing = [c for c in FRAMES_REQUIRED if c not in header]
    _need(not missing, f"frames.csv: colonnes manquantes {missing}")
    gpu = [c for c in header if re.fullmatch(r"gpu_.+_ms", c) and c != "gpu_total_ms"]
    _need(len(rows) >= 2, "frames.csv: moins de 2 frames")
    cols: dict[str, list[float]] = {c: [] for c in FRAMES_REQUIRED + gpu}
    for i, r in enumerate(rows):
        _need(None not in r, f"frames.csv ligne {i + 2}: champs en trop")
        for c in cols:
            raw = (r.get(c) or "").strip()
            if c == "sim_clamped":
                _need(raw.lower() in ("0", "1", "true", "false"), f"frames.csv ligne {i + 2}: sim_clamped invalide ({raw!r})")
                cols[c].append(1.0 if raw.lower() in ("1", "true") else 0.0)
                continue
            try:
                x = float(raw)
            except ValueError as exc:
                raise ContractViolation(f"frames.csv ligne {i + 2}: {c} absent ou non numérique ({raw!r})") from exc
            _need(math.isfinite(x), f"frames.csv ligne {i + 2}: {c} non fini")
            _need(c in SIGNED or x >= 0, f"frames.csv ligne {i + 2}: {c} négatif")
            _need(c != "frame" or x == int(x), f"frames.csv ligne {i + 2}: numéro de frame non entier ({raw!r})")
            cols[c].append(x)
    tw, fr = cols["t_wall_s"], cols["frame"]
    _need(all(b > a for a, b in zip(tw, tw[1:])), "frames.csv: t_wall_s non strictement croissant")
    _need(all(b == a + 1 for a, b in zip(fr, fr[1:])), "frames.csv: numéros de frame non consécutifs")
    return cols


def validate_run_json(d: dict) -> dict:
    """run.json (champs supplémentaires tolérés : physics, snapshotStats, presentFallbackReason, lastPhase…)."""
    _need(isinstance(d, dict), "run.json: objet attendu")
    _need(d.get("schema") == RUN_SCHEMA, f"run.json: schema != {RUN_SCHEMA}")
    missing = [k for k in RUN_KEYS if k not in d]
    _need(not missing, f"run.json: clés manquantes {missing}")
    _need(d["build"] in ("debug", "release"), "run.json: build doit être debug|release")
    _need(isinstance(d["profiling"], bool), "run.json: profiling doit être booléen")
    _need(isinstance(d["gitCommit"], str) and d["gitCommit"], "run.json: gitCommit manquant")
    for k in ("presentModeRequested", "presentModeObtained"):
        _need(isinstance(d[k], str) and d[k], f"run.json: {k} doit être une chaîne non vide")
    if d["presentModeRequested"] != d["presentModeObtained"]:  # CA-14 : repli journalisé
        why = d.get("presentFallbackReason")
        _need(isinstance(why, str) and why, "run.json: mode obtenu != demandé sans presentFallbackReason (CA-14)")
    res = d["resolution"]
    _need(isinstance(res, list) and len(res) == 2 and all(_is_int(x, 1) for x in res), "run.json: resolution = [largeur, hauteur]")
    v = d["validation"]
    _need(isinstance(v, dict), "run.json: validation doit être un objet")
    vmiss = [k for k in VALIDATION_KEYS if k not in v]
    _need(not vmiss, f"run.json: validation.{vmiss} manquant")
    _need(all(isinstance(v[k], bool) for k in ("requested", "layerActive")), "run.json: validation.requested/layerActive booléens")
    _need(_is_int(v["errors"]) and _is_int(v["warnings"]), "run.json: validation.errors/warnings entiers >= 0")
    _need(isinstance(v["firstMessages"], list), "run.json: validation.firstMessages doit être une liste")
    _need(all(_is_num(d[k]) and d[k] >= 0 for k in ("warmupS", "durationS")), "run.json: warmupS/durationS invalides")
    _need(d["scenario"] is None or isinstance(d["scenario"], str), "run.json: scenario = chaîne ou null (produit)")
    return d


def load_outputs(out_dir: str | Path) -> tuple[dict, dict[str, list[float]]]:
    """Charge et valide run.json et frames.csv d'un dossier de sortie (`--metrics DIR` ou `--out DIR`)."""
    d = Path(out_dir)
    try:
        run = json.loads((d / "run.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ContractViolation(f"run.json illisible ({exc})") from exc
    return validate_run_json(run), load_frames(d / "frames.csv")
