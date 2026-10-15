"""Tolérances citées de docs/physics/tolerances.md (aucune valeur sans identifiant TOL-xx).

Statut P = provisoire dans la source. Les valeurs ci-dessous sont recopiées de la version du 2026-10-13 du fichier.
Un test du harnais relit tolerances.md et vérifie que chaque seuil recopié y figure encore.
"""
from __future__ import annotations

# Écart de position barycentrique max contre Horizons, km : (+1 an, +10 ans, +100 ans)
HORIZONS_KM: dict[str, tuple[float, float, float]] = {
    "TOL-01": (1.0, 10.0, 100.0),      # Mercure, Vénus, Terre, Mars
    "TOL-02": (1.0, 50.0, 500.0),      # Jupiter, Saturne, Uranus
    "TOL-03": (1.0, 50.0, 3000.0),     # Neptune, Pluton
    "TOL-04": (60.0, 600.0, 5000.0),   # Lune
    "TOL-05": (3.0, 60.0, 6000.0),     # Cérès, Pallas, Vesta
    "TOL-06": (1.0, 3.0, 100.0),       # Soleil
}

# Identifiant de corps de la scène (sans suffixe « -system ») -> TOL-xx
BODY_TOL: dict[str, str] = {
    "mercury": "TOL-01", "venus": "TOL-01", "earth": "TOL-01", "mars": "TOL-01",
    "jupiter": "TOL-02", "saturn": "TOL-02", "uranus": "TOL-02",
    "neptune": "TOL-03", "pluto": "TOL-03",
    "moon": "TOL-04",
    "ceres": "TOL-05", "pallas": "TOL-05", "vesta": "TOL-05",
    "sun": "TOL-06",
}
HORIZONS_COL = {"1y": 0, "10y": 1, "100y": 2}

# TOL-20 : simulateur contre REBOUND / fidélité du portage contre le TS (CA-11)
TOL20_POS_M_1Y = 1.0
TOL20_POS_M_100Y = 1000.0

# Seuils numériques recopiés (pour le test de non-dérive contre tolerances.md) : id -> chaînes attendues dans le fichier
SOURCE_SNIPPETS: dict[str, tuple[str, ...]] = {
    "TOL-01": ("| TOL-01 |", "| 1 | 10 | 100 |"),
    "TOL-02": ("| TOL-02 |", "| 1 | 50 | 500 |"),
    "TOL-03": ("| TOL-03 |", "| 1 | 50 | 3 000 |"),
    "TOL-04": ("| TOL-04 |", "| 60 | 600 | 5 000 |"),
    "TOL-05": ("| TOL-05 |", "| 3 | 60 | 6 000 |"),
    "TOL-06": ("| TOL-06 |", "| 1 | 3 | 100 |"),
    "TOL-20": ("| TOL-20 |", "1 m à + 1 an ; 1 km à + 100 ans"),
}


def tol_for_body(body_id: str) -> str:
    key = body_id.removesuffix("-system")
    try:
        return BODY_TOL[key]
    except KeyError as exc:
        raise KeyError(f"aucun TOL-xx pour le corps {body_id!r} (docs/physics/tolerances.md)") from exc


def horizons_limit_km(body_id: str, span: str) -> tuple[str, float]:
    tol = tol_for_body(body_id)
    return tol, HORIZONS_KM[tol][HORIZONS_COL[span]]
