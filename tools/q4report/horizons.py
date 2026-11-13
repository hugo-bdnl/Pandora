"""Tableaux CA-21 à partir des lignes `Q4H` imprimées par `crates/sim/tests/q4_horizons_long.rs`.

Usage (depuis `tools/`) : `python -m q4report.horizons <sortie-brute.txt>` ; écrit des tableaux Markdown.
Une ligne de mesure : `Q4H <T0> | <horizon> | jour <d> | <corps> | <TOL-xx> | écart_km <x> | seuil_km <y|->`.
Par (T0, horizon, corps), la valeur retenue est le pire des nœuds de grille qui encadrent l'horizon.
"""
from __future__ import annotations

import re
import sys
from collections import defaultdict
from dataclasses import dataclass

LINE = re.compile(
    r"^Q4H (?P<t0>\S+) \| (?P<h>.+?) \| jour (?P<d>\d+) \| (?P<body>\w+) \| (?P<tol>TOL-\d+) \| "
    r"écart_km (?P<err>\S+) \| seuil_km (?P<seuil>\S+)\s*$"
)
OUT_OF_RANGE = re.compile(r"^Q4H (?P<t0>\S+) \| (?P<h>.+?) \| jour (?P<d>\d+) \| HORS-PLAGE")


@dataclass(frozen=True)
class Cell:
    t0: str
    horizon: str
    body: str
    tol_id: str
    err_km: float
    tol_km: float | None


def parse(text: str) -> tuple[list[Cell], list[tuple[str, str]]]:
    """Cellules (pire nœud par T0, horizon, corps) et cellules entièrement hors plage (T0, horizon)."""
    worst: dict[tuple[str, str, str], Cell] = {}
    out_of_range: set[tuple[str, str]] = set()
    for line in text.splitlines():
        m = LINE.match(line)
        if m:
            tol = None if m["seuil"] == "-" else float(m["seuil"])
            cell = Cell(m["t0"], m["h"], m["body"], m["tol"], float(m["err"]), tol)
            key = (cell.t0, cell.horizon, cell.body)
            if key not in worst or cell.err_km > worst[key].err_km:
                worst[key] = cell
            continue
        m = OUT_OF_RANGE.match(line)
        if m:
            out_of_range.add((m["t0"], m["h"]))
    measured = {(c.t0, c.horizon) for c in worst.values()}
    # Un horizon dont un nœud est hors plage mais dont l'autre est mesuré reste mesuré.
    return list(worst.values()), sorted(out_of_range - measured)


def verdict(cell: Cell) -> str:
    if cell.tol_km is None:
        return "info"
    return "TENU" if cell.err_km <= cell.tol_km else "NON TENU"


def summary_by_horizon(cells: list[Cell]) -> list[dict]:
    """Pire corps (plus grand rapport écart / seuil) par (T0, horizon) ; sans seuil : plus grand écart."""
    groups: dict[tuple[str, str], list[Cell]] = defaultdict(list)
    for c in cells:
        groups[(c.t0, c.horizon)].append(c)
    rows = []
    for (t0, h), cs in groups.items():
        with_tol = [c for c in cs if c.tol_km is not None]
        if with_tol:
            w = max(with_tol, key=lambda c: c.err_km / c.tol_km)
            ok = all(verdict(c) == "TENU" for c in with_tol)
            rows.append(dict(t0=t0, horizon=h, body=w.body, tol_id=w.tol_id, err_km=w.err_km,
                             tol_km=w.tol_km, ratio=w.err_km / w.tol_km, verdict="TENU" if ok else "NON TENU"))
        else:
            w = max(cs, key=lambda c: c.err_km)
            rows.append(dict(t0=t0, horizon=h, body=w.body, tol_id=w.tol_id, err_km=w.err_km,
                             tol_km=None, ratio=None, verdict="info"))
    return sorted(rows, key=lambda r: (r["t0"], float(r["horizon"].split()[0])))


def markdown(cells: list[Cell], out_of_range: list[tuple[str, str]]) -> str:
    lines = ["| T0 | Horizon | Pire corps (écart/seuil) | TOL | Écart (km) | Seuil (km) | Rapport | Verdict |",
             "|---|---|---|---|---|---|---|---|"]
    for r in summary_by_horizon(cells):
        seuil = "-" if r["tol_km"] is None else f"{r['tol_km']:g}"
        ratio = "-" if r["ratio"] is None else f"{r['ratio']:.3f}"
        lines.append(f"| {r['t0']} | {r['horizon']} | {r['body']} | {r['tol_id']} | {r['err_km']:.4g} "
                     f"| {seuil} | {ratio} | {r['verdict']} |")
    for t0, h in out_of_range:
        lines.append(f"| {t0} | {h} | - | - | - | - | - | NON MESURÉ (hors plage de data/ephemeris) |")
    return "\n".join(lines)


def per_body_markdown(cells: list[Cell], t0: str) -> str:
    horizons = sorted({c.horizon for c in cells if c.t0 == t0}, key=lambda h: float(h.split()[0]))
    bodies: list[str] = []
    for c in cells:
        if c.t0 == t0 and c.body not in bodies:
            bodies.append(c.body)
    index = {(c.t0, c.horizon, c.body): c for c in cells}
    head = "| Corps | TOL | " + " | ".join(f"{h} : écart / seuil (km)" for h in horizons) + " |"
    lines = [head, "|---|---|" + "---|" * len(horizons)]
    for b in bodies:
        row = [b, next(c.tol_id for c in cells if c.body == b)]
        for h in horizons:
            c = index.get((t0, h, b))
            if c is None:
                row.append("-")
            else:
                seuil = "-" if c.tol_km is None else f"{c.tol_km:g}"
                row.append(f"{c.err_km:.4g} / {seuil}")
        lines.append("| " + " | ".join(row) + " |")
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    with open(argv[1], encoding="utf-8") as f:
        cells, oor = parse(f.read())
    if not cells:
        print("aucune ligne Q4H", file=sys.stderr)
        return 1
    print(markdown(cells, oor))
    for t0 in sorted({c.t0 for c in cells}):
        print(f"\n### Par corps, T0 = {t0}\n")
        print(per_body_markdown(cells, t0))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
