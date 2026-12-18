"""Tableaux de CA-102 et CA-103 à partir des lignes `B4B,...` de `crates/world/tests/e12_4b_bench.rs`.

Usage (depuis `tools/`) : `python -m event_bench.cells_report SORTIE1.txt [SORTIE2.txt ...] --csv OUT.csv --md OUT.md`.
Par cellule (T0, horizon, genre, corps), la valeur retenue est le PIRE des nœuds de grille qui encadrent l'horizon
(validation.md, lecture des horizons de D70). Verdicts : PASS (écart <= seuil) ; `C7` (seuil d'ALERTE de TOL-63 dépassé, exigence
D103 tenue ou absente : écart présenté, spec 004 § 10) ; FAIL (seuil ferme ou exigence D103 dépassé) ; `info` (pas de seuil).
"""
from __future__ import annotations

import argparse
import csv
import re
import sys
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path

HORIZONS = ("1 an", "10 ans", "100 ans")
KIND_TITLES = {
    "global": "Corps du global (position barycentrique)",
    "barycentre": "Barycentres de système (position barycentrique)",
    "planete": "Décalage planétocentrique des planètes (TOL-62)",
    "lune": "Lunes, écart planétocentrique (TOL-63)",
    "lune-geo": "Lune, écart géocentrique (TOL-74)",
}


@dataclass(frozen=True)
class Cell:
    t0: str
    horizon: str
    day: int
    kind: str
    name: str
    tol: str
    err_km: float
    limit_km: float | None
    requirement_km: float | None

    @property
    def verdict(self) -> str:
        if self.requirement_km is not None and self.err_km > self.requirement_km:
            return "FAIL"
        if self.limit_km is None:
            return "info"
        if self.err_km <= self.limit_km:
            return "PASS"
        # Seuil d'alerte de TOL-63 : écart présenté (C7), pas un échec ; tous les autres seuils sont fermes.
        return "C7" if self.tol == "TOL-63" else "FAIL"

    @property
    def margin(self) -> float | None:
        if self.limit_km is None or self.err_km == 0.0:
            return None
        return self.limit_km / self.err_km


def parse(text: str) -> tuple[list[Cell], list[str]]:
    """Cellules (pire nœud par T0, horizon, genre, corps) et cellules hors plage (D70)."""
    worst: dict[tuple[str, str, str, str], Cell] = {}
    out_of_range: list[str] = []
    for line in text.splitlines():
        if line.startswith("B4B-HORS-PLAGE,"):
            out_of_range.append(line.split(",", 1)[1])
            continue
        if not line.startswith("B4B,"):
            continue
        f = line.strip().split(",")
        if len(f) != 10:
            raise ValueError(f"ligne B4B invalide : {line}")
        num = lambda s: None if s == "-" else float(s)  # noqa: E731
        cell = Cell(f[1], f[2], int(f[3]), f[4], f[5], f[6], float(f[7]), num(f[8]), num(f[9]))
        key = (cell.t0, cell.horizon, cell.kind, cell.name)
        if key not in worst or cell.err_km > worst[key].err_km:
            worst[key] = cell
    return list(worst.values()), out_of_range


def worst_over_t0(cells: list[Cell]) -> dict[tuple[str, str, str], Cell]:
    """Par (genre, corps, horizon) : la cellule la plus défavorable sur tous les T0 (rapport écart / seuil, sinon écart)."""
    best: dict[tuple[str, str, str], Cell] = {}
    for c in cells:
        key = (c.kind, c.name, c.horizon)
        score = c.err_km / c.limit_km if c.limit_km else -1.0 + c.err_km * 1e-12
        old = best.get(key)
        old_score = (old.err_km / old.limit_km if old.limit_km else -1.0 + old.err_km * 1e-12) if old else -2.0
        if old is None or score > old_score:
            best[key] = c
    return best


def fmt(v: float | None, digits: int = 3) -> str:
    return "-" if v is None else f"{v:.{digits}g}"


def markdown(cells: list[Cell], out_of_range: list[str]) -> str:
    best = worst_over_t0(cells)
    lines: list[str] = []
    for kind, title in KIND_TITLES.items():
        lines += [f"### {title}", "", "| Corps | Horizon | Pire T0 | Écart (km) | Seuil (km) | Marge | Exigence D103 (km) | Verdict |", "|---|---|---|---|---|---|---|---|"]
        names = sorted({n for (k, n, _) in best if k == kind})
        for name in names:
            for h in HORIZONS:
                c = best.get((kind, name, h))
                if c is None:
                    continue
                m = c.margin
                lines.append(f"| {name} | {h} | {c.t0} | {c.err_km:.4g} | {fmt(c.limit_km)} | {'-' if m is None else f'{m:.2f}'} | {fmt(c.requirement_km)} | {c.verdict} |")
        lines.append("")
    if out_of_range:
        lines += ["Cellules hors plage (au-delà de 2076-12-31 00:00 TDB, non mesurées, D70) : " + " ; ".join(sorted(set(out_of_range))), ""]
    counts: dict[str, int] = defaultdict(int)
    for c in cells:
        counts[c.verdict] += 1
    lines.append("Décompte des cellules (T0, horizon, genre, corps) : " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    return "\n".join(lines) + "\n"


def compact(cells: list[Cell], kind: str) -> str:
    """Un tableau d'une ligne par corps : par horizon, « écart / seuil (marge) [pire T0] » ; verdict = le pire des horizons."""
    best = worst_over_t0(cells)
    order = {"PASS": 0, "info": 0, "C7": 1, "FAIL": 2}
    lines = ["| Corps | Seuil | + 1 an | + 10 ans | + 100 ans | Verdict |", "|---|---|---|---|---|---|"]
    for name in sorted({n for (k, n, _) in best if k == kind}):
        parts, verdicts, tol = [], [], ""
        for h in HORIZONS:
            c = best.get((kind, name, h))
            if c is None:
                parts.append("n/a")
                continue
            tol = c.tol
            m = c.margin
            lim = "-" if c.limit_km is None else f"{c.limit_km:g}"
            req = "" if c.requirement_km is None else f" ; exigence {c.requirement_km:g}"
            parts.append(f"{c.err_km:.4g} / {lim}{'' if m is None else f' (x{m:.2f})'}{req} [{c.t0}]")
            verdicts.append(c.verdict)
        worst = max(verdicts, key=lambda v: order[v]) if verdicts else "n/a"
        lines.append(f"| {name} | {tol} | " + " | ".join(parts) + f" | {worst} |")
    return "\n".join(lines) + "\n"


def write_csv(path: Path, cells: list[Cell]) -> None:
    with open(path, "w", newline="", encoding="utf-8") as handle:
        w = csv.writer(handle)
        w.writerow(["t0", "horizon", "jour_pire_noeud", "genre", "corps", "tol", "ecart_km", "seuil_km", "exigence_d103_km", "marge", "verdict"])
        for c in sorted(cells, key=lambda c: (c.kind, c.name, c.t0, HORIZONS.index(c.horizon))):
            w.writerow([c.t0, c.horizon, c.day, c.kind, c.name, c.tol, f"{c.err_km:.6f}", fmt(c.limit_km, 6), fmt(c.requirement_km, 6),
                        "-" if c.margin is None else f"{c.margin:.3f}", c.verdict])


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("outputs", nargs="+", type=Path)
    parser.add_argument("--csv", type=Path, required=True)
    parser.add_argument("--md", type=Path, required=True)
    args = parser.parse_args(argv)
    text = "\n".join(p.read_text(encoding="utf-8", errors="replace") for p in args.outputs)
    cells, out_of_range = parse(text)
    if not cells:
        print("aucune ligne B4B", file=sys.stderr)
        return 2
    write_csv(args.csv, cells)
    args.md.write_text(markdown(cells, out_of_range), encoding="utf-8")
    return 1 if any(c.verdict == "FAIL" for c in cells) else 0


if __name__ == "__main__":
    if __package__ in (None, ""):
        sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    raise SystemExit(main())
