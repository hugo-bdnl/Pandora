"""Critère « agents » : lecture de agent-metrics.csv (§ 6.2), synthèse des journaux agent-log, CA-40, totaux comparables."""
from __future__ import annotations

import csv
import json
from pathlib import Path

from .errors import HarnessError
from .results import FAIL, PASS, Check, verdict

COMPARABLE_LOTS = ("L0", "P1", "P2", "P3", "G1", "G2", "G3", "G4", "G5")  # GT-rs exclu (règle d'équité 5)
COLUMNS = {  # en-tête CSV du § 6.2 -> clé
    "Lot": "lot", "Variante": "variant", "Agent": "agent", "Modèle": "model", "Appels": "calls", "Builds": "builds",
    "Builds en échec": "builds_failed", "Erreurs compil.": "compile_errors", "Itér. 1er vert": "iters_first_green",
    "Défauts bloquants": "defects_blocking", "Défauts majeurs": "defects_major", "Défauts mineurs": "defects_minor",
    "Plantages / ASan": "crashes", "Jetons": "tokens", "Appels d'outils": "tool_calls", "Durée (min)": "duration_min",
    "Dépassement": "overrun", "Interventions": "interventions",
}
NUMERIC = ("calls", "builds", "builds_failed", "compile_errors", "iters_first_green", "defects_blocking", "defects_major",
           "defects_minor", "crashes", "tokens", "tool_calls", "duration_min")
SUMMED = ("calls", "builds", "builds_failed", "compile_errors", "defects_blocking", "defects_major", "defects_minor",
          "crashes", "tokens", "tool_calls", "duration_min")
REQUIRED_NONEMPTY = NUMERIC + ("overrun",)


def read_metrics(path: str | Path) -> list[dict]:
    """Lignes de lots (les lignes « Total » / « Ratio » du gabarit sont ignorées). Cellules vides = None."""
    try:
        with open(path, encoding="utf-8", newline="") as fh:
            rd = csv.DictReader(fh)
            unknown = [h for h in (rd.fieldnames or []) if h not in COLUMNS]
            missing = [h for h in COLUMNS if h not in (rd.fieldnames or [])]
            if missing or unknown:
                raise HarnessError(f"{path}: en-têtes incorrects (manquants {missing}, inconnus {unknown})")
            rows = []
            for r in rd:
                lot = (r["Lot"] or "").strip().strip("*")
                if not lot or lot.lower().startswith(("total", "ratio")):
                    continue
                row = {COLUMNS[k]: (v.strip() if v is not None else "") for k, v in r.items()}
                row["lot"] = lot
                for k in NUMERIC:
                    row[k] = float(row[k].replace(",", ".")) if row[k] != "" else None
                rows.append(row)
            return rows
    except OSError as exc:
        raise HarnessError(f"{path}: illisible ({exc})") from exc
    except ValueError as exc:
        raise HarnessError(f"{path}: cellule numérique invalide ({exc})") from exc


def check_complete(rows: list[dict], log_dir: str | Path, lots: tuple[str, ...] = COMPARABLE_LOTS) -> list[Check]:
    """CA-40: chaque lot comparable × variante a une ligne complète et un journal agent-log non vide."""
    problems = []
    for v in ("rs", "cpp"):
        for lot in lots:
            match = [r for r in rows if r["lot"] == lot and r["variant"] == v]
            if not match:
                problems.append(f"{lot}-{v}: ligne absente")
                continue
            if len(match) > 1:
                problems.append(f"{lot}-{v}: {len(match)} lignes")
            empty = [k for k in REQUIRED_NONEMPTY if match[0][k] in (None, "")]
            if empty:
                problems.append(f"{lot}-{v}: cellules vides {empty}")
            log = Path(log_dir) / f"{v}-{lot}.jsonl"
            if not log.exists() or log.stat().st_size == 0:
                problems.append(f"{lot}-{v}: journal {log.name} absent ou vide")
    return [Check("CA-40", "relevé agents complet (lots comparables × variantes)", verdict(not problems),
                  f"{len(problems)} problème(s)", "100 % complets", detail="; ".join(problems[:10]))]


def totals(rows: list[dict], variant: str, lots: tuple[str, ...] = COMPARABLE_LOTS) -> dict[str, float]:
    sel = [r for r in rows if r["variant"] == variant and r["lot"] in lots]
    return {k: sum((r[k] or 0.0) for r in sel) for k in SUMMED}


def summarize_log(path: str | Path, test_command_marker: str | None = None) -> dict:
    """Synthèse d'un agent-log (JSONL de logged.py) : builds, échecs, erreurs cumulées, itérations jusqu'au premier vert.

    Builds = enregistrements de type build/check/test/lint. Premier vert = rang (1-based) du premier enregistrement
    kind=test (dont la commande contient `test_command_marker` s'il est donné) de code de sortie 0 ; None si aucun.
    """
    recs = []
    try:
        for ln in Path(path).read_text(encoding="utf-8").splitlines():
            if ln.strip():
                recs.append(json.loads(ln))
    except (OSError, ValueError) as exc:
        raise HarnessError(f"{path}: journal illisible ({exc})") from exc
    counted = [r for r in recs if r.get("kind") in ("build", "check", "test", "lint")]
    first_green = None
    for i, r in enumerate(counted, start=1):
        if r.get("kind") == "test" and r.get("exit_code") == 0 and (not test_command_marker or test_command_marker in r.get("command", "")):
            first_green = i
            break
    return {"builds": len(counted), "failed": sum(1 for r in counted if r.get("exit_code") != 0),
            "compileErrors": sum(int(r.get("errors", 0) or 0) for r in counted), "itersFirstGreen": first_green}
