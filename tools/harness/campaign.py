"""Dossier de campagne : une étape = `<campagne>/steps/<étape>/{measure.json, measure.md, campaign.json}`.

Correction H2 du prototype : `q4.py::run_q4` ne lisait que la racine (`campaign.json`, `q3-<variante>.json`) alors que Q3
rangeait ses résultats sous `steps/`. `load_campaign` lit les deux dispositions et fusionne les étapes.
"""
from __future__ import annotations

import json
from pathlib import Path

from .errors import HarnessError
from .report import read_checks, write_results
from .results import Check


def ensure_new_step(campaign_dir: str | Path, step: str) -> Path:
    """M10 : une étape existante n'est jamais écrasée (appeler AVANT la mesure)."""
    d = Path(campaign_dir) / "steps" / step
    if d.exists():
        raise HarnessError(f"étape déjà présente, refus d'écraser: {d} (choisir un autre --step-name)")
    return d


def write_step(campaign_dir: str | Path, step: str, checks: list[Check], perf: dict | None = None) -> Path:
    d = ensure_new_step(campaign_dir, step)
    write_results(d, "measure", checks, {"step": step, "perf": perf or {}})
    (d / "campaign.json").write_text(json.dumps({"perf": perf or {}}, indent=2, ensure_ascii=False), encoding="utf-8")
    return d


def load_campaign(campaign_dir: str | Path) -> dict:
    """{"perf": {...fusion...}, "checks": [Check...], "steps": [noms]}. Racine d'abord, puis steps/* par ordre alphabétique
    (une clé de perf déjà présente est écrasée par l'étape suivante : la dernière mesure d'une même grandeur gagne)."""
    root = Path(campaign_dir)
    dirs = [root] + sorted(p for p in (root / "steps").glob("*") if p.is_dir())
    perf: dict = {}
    checks: list[Check] = []
    steps: list[str] = []
    warnings: list[str] = []
    for p in sorted((root / "steps").glob("*")) if (root / "steps").is_dir() else []:
        if not p.is_dir():
            warnings.append(f"fichier ignoré sous steps/: {p.name}")
        elif not ((p / "campaign.json").exists() or (p / "measure.json").exists()):
            warnings.append(f"sous-dossier ignoré (ni campaign.json ni measure.json): {p.name}")
    for d in dirs:
        cj, mj = d / "campaign.json", d / "measure.json"
        if cj.exists():
            try:
                perf.update(json.loads(cj.read_text(encoding="utf-8")).get("perf", {}))
            except ValueError as exc:
                raise HarnessError(f"{cj}: JSON invalide ({exc})") from exc
        if mj.exists():
            checks += read_checks(mj)
            steps.append(d.name if d != root else ".")
    if not steps and not perf:
        raise HarnessError(f"{root}: aucune étape trouvée (ni campaign.json/measure.json à la racine, ni steps/*/)")
    return {"perf": perf, "checks": checks, "steps": steps, "warnings": warnings}
