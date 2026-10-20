"""Statistiques élémentaires (pas de dépendance autre que la bibliothèque standard)."""
from __future__ import annotations

import math
import statistics
from collections.abc import Sequence

from .errors import HarnessError


def _nonempty(xs: Sequence[float], what: str) -> None:
    if len(xs) == 0:
        raise HarnessError(f"{what}: série vide")


def median(xs: Sequence[float]) -> float:
    _nonempty(xs, "median")
    return float(statistics.median(xs))


def percentile_nearest_rank(xs: Sequence[float], q: float) -> float:
    """Percentile par rang le plus proche (méthode « nearest rank » : valeur d'indice ceil(q*n)).

    Choix conservateur pour un seuil de p99 : jamais interpolé vers le bas.
    """
    _nonempty(xs, "percentile")
    if not 0.0 < q <= 1.0:
        raise HarnessError(f"percentile: q hors de ]0;1] ({q})")
    s = sorted(xs)
    rank = max(1, math.ceil(q * len(s)))
    return float(s[rank - 1])


def geometric_mean(xs: Sequence[float]) -> float:
    _nonempty(xs, "geometric_mean")
    if any(not (x > 0.0) or math.isinf(x) or math.isnan(x) for x in xs):
        raise HarnessError(f"geometric_mean: valeurs strictement positives et finies requises ({list(xs)})")
    return math.exp(sum(math.log(x) for x in xs) / len(xs))


def stdev(xs: Sequence[float]) -> float:
    """Écart-type d'échantillon (n-1) ; 0 pour une seule valeur."""
    _nonempty(xs, "stdev")
    return float(statistics.stdev(xs)) if len(xs) > 1 else 0.0
