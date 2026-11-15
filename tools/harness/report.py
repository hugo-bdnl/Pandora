"""Écriture des résultats d'une étape (JSON complet + tableau Markdown à coller dans le rapport de validation)."""
from __future__ import annotations

import json
from pathlib import Path

from .errors import HarnessError
from .results import Check, any_fail, to_jsonable, to_markdown


def write_results(out_dir: str | Path, stem: str, checks: list[Check], extra: dict | None = None) -> Path:
    d = Path(out_dir)
    d.mkdir(parents=True, exist_ok=True)
    payload = {"checks": to_jsonable(checks), "failed": any_fail(checks), **(extra or {})}
    (d / f"{stem}.json").write_text(json.dumps(payload, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
    (d / f"{stem}.md").write_text(to_markdown(checks), encoding="utf-8")
    return d / f"{stem}.json"


def read_checks(path: str | Path) -> list[Check]:
    try:
        d = json.loads(Path(path).read_text(encoding="utf-8"))
        return [Check(**c) for c in d["checks"]]
    except (OSError, ValueError, KeyError, TypeError) as exc:
        raise HarnessError(f"résultats illisibles: {path} ({exc})") from exc
