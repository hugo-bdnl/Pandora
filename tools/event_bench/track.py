"""Trajectoires échantillonnées (position, vitesse) et interpolation de Hermite cubique.

Format CSV commun aux deux trajectoires (Horizons et Pandora) : `body,t_tdb_s,x_m,y_m,z_m,vx_mps,vy_mps,vz_mps`, repère ICRF
barycentrique, SI. Horizons : km et km/s convertis en m par une seule multiplication par 1000 (comme `data/`, validation.md).
"""
from __future__ import annotations

import bisect
import csv
from dataclasses import dataclass
from pathlib import Path

Vec = tuple[float, float, float]

HEADER = ("body", "t_tdb_s", "x_m", "y_m", "z_m", "vx_mps", "vy_mps", "vz_mps")


@dataclass(frozen=True)
class Track:
    """Une suite d'états d'un corps à des instants strictement croissants."""

    name: str
    t: tuple[float, ...]
    p: tuple[Vec, ...]
    v: tuple[Vec, ...]

    def __post_init__(self) -> None:
        if not (len(self.t) == len(self.p) == len(self.v)) or len(self.t) < 2:
            raise ValueError(f"{self.name} : au moins 2 états de même nombre")
        if any(b <= a for a, b in zip(self.t, self.t[1:])):
            raise ValueError(f"{self.name} : instants non strictement croissants")

    @property
    def t_first(self) -> float:
        return self.t[0]

    @property
    def t_last(self) -> float:
        return self.t[-1]

    def position(self, t: float) -> Vec:
        """Position à `t` (m) : Hermite cubique entre les deux états qui encadrent `t` ; hors plage : erreur."""
        if t < self.t[0] or t > self.t[-1]:
            raise ValueError(f"{self.name} : t = {t} hors de [{self.t[0]}, {self.t[-1]}]")
        k = min(max(bisect.bisect_right(self.t, t) - 1, 0), len(self.t) - 2)
        h = self.t[k + 1] - self.t[k]
        s = (t - self.t[k]) / h
        s2, s3 = s * s, s * s * s
        h00, h10, h01, h11 = 2 * s3 - 3 * s2 + 1, s3 - 2 * s2 + s, -2 * s3 + 3 * s2, s3 - s2
        p0, p1, v0, v1 = self.p[k], self.p[k + 1], self.v[k], self.v[k + 1]
        return (
            h00 * p0[0] + h10 * h * v0[0] + h01 * p1[0] + h11 * h * v1[0],
            h00 * p0[1] + h10 * h * v0[1] + h01 * p1[1] + h11 * h * v1[1],
            h00 * p0[2] + h10 * h * v0[2] + h01 * p1[2] + h11 * h * v1[2],
        )

    def decimated(self, factor: int) -> "Track":
        """Une trajectoire plus pauvre (un état sur `factor`), pour mesurer l'erreur d'interpolation."""
        keep = list(range(0, len(self.t), factor))
        if keep[-1] != len(self.t) - 1:
            keep.append(len(self.t) - 1)
        return Track(self.name, tuple(self.t[i] for i in keep), tuple(self.p[i] for i in keep), tuple(self.v[i] for i in keep))


def combine(name: str, a: Track, b: Track) -> Track:
    """Somme de deux trajectoires échantillonnées aux MÊMES instants (barycentre + position relative)."""
    if a.t != b.t:
        raise ValueError(f"{name} : instants différents ({a.name}, {b.name})")
    add = lambda x, y: (x[0] + y[0], x[1] + y[1], x[2] + y[2])  # noqa: E731
    return Track(name, a.t, tuple(add(x, y) for x, y in zip(a.p, b.p)), tuple(add(x, y) for x, y in zip(a.v, b.v)))


def read_csv(path: Path) -> dict[str, Track]:
    """Lit un fichier au format commun ; une `Track` par corps (ordre de première apparition)."""
    rows: dict[str, list[tuple[float, Vec, Vec]]] = {}
    with open(path, newline="", encoding="utf-8") as handle:
        reader = csv.reader(row for row in handle if not row.startswith("#"))
        header = tuple(next(reader))
        if header != HEADER:
            raise ValueError(f"{path} : en-tête {header} différent de {HEADER}")
        for line in reader:
            if len(line) != len(HEADER):
                raise ValueError(f"{path} : ligne de {len(line)} champs")
            v = [float(x) for x in line[1:]]
            rows.setdefault(line[0], []).append((v[0], (v[1], v[2], v[3]), (v[4], v[5], v[6])))
    out = {}
    for name, items in rows.items():
        items.sort(key=lambda r: r[0])
        out[name] = Track(name, tuple(r[0] for r in items), tuple(r[1] for r in items), tuple(r[2] for r in items))
    return out


def write_csv(path: Path, tracks: dict[str, Track], comments: tuple[str, ...] = ()) -> None:
    """Écrit au format commun (flottants en `repr`, aller-retour exact) ; `comments` : lignes `# ...` d'en-tête."""
    with open(path, "w", newline="", encoding="utf-8") as handle:
        for line in comments:
            handle.write(f"# {line}\n")
        handle.write(",".join(HEADER) + "\n")
        for name, tr in tracks.items():
            for t, p, v in zip(tr.t, tr.p, tr.v):
                handle.write(f"{name},{t!r},{p[0]!r},{p[1]!r},{p[2]!r},{v[0]!r},{v[1]!r},{v[2]!r}\n")


def hermite_error_check(track: Track, factor: int = 2) -> float:
    """Écart maximal (m) entre la position interpolée sur la trajectoire décimée et l'état échantillonné omis."""
    coarse = track.decimated(factor)
    worst = 0.0
    for t, p in zip(track.t, track.p):
        q = coarse.position(t)
        worst = max(worst, ((q[0] - p[0]) ** 2 + (q[1] - p[1]) ** 2 + (q[2] - p[2]) ** 2) ** 0.5)
    return worst
