"""Écriture idempotente du relevé : une ligne par lot, remplacée si le lot existe, ajoutée sinon."""
from __future__ import annotations

import csv
import io
from pathlib import Path

from .metrics import COLUMNS


class CsvError(RuntimeError):
    pass


def _cell(value) -> str:
    return "" if value is None else str(value)


def read_rows(path: Path) -> list[dict]:
    if not path.exists():
        return []
    with path.open(encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        if reader.fieldnames != COLUMNS:
            raise CsvError(f"{path} : en-tête différent de celui de l'outil ; fichier laissé intact")
        return list(reader)


def merge(existing: list[dict], new_rows: list[dict]) -> list[dict]:
    """Remplace les lignes de même lot en gardant leur place ; ajoute les nouvelles à la fin ; garde les autres."""
    fresh = {r["lot"]: {k: _cell(r.get(k)) for k in COLUMNS} for r in new_rows}
    out = [fresh.pop(r["lot"]) if r["lot"] in fresh else r for r in existing]
    out.extend(fresh.values())
    return out


def render(rows: list[dict]) -> str:
    buf = io.StringIO()
    writer = csv.DictWriter(buf, fieldnames=COLUMNS, lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return buf.getvalue()


def update(path: Path, new_rows: list[dict]) -> str:
    text = render(merge(read_rows(path), new_rows))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="")
    return text
