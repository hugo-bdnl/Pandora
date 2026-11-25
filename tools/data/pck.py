"""Pôles IAU 2015 lus dans `pck00011.tpc` (NAIF, [PCK11] de constantes.md), sans valeur de mémoire.

Modèle du fichier (Archinal et al. 2018) : avec `T` en siècles juliens TDB depuis J2000,
`alpha0 = a0 + a1 T + a2 T^2 + sum_j RA_j sin(theta_j)`, `delta0 = d0 + d1 T + d2 T^2 + sum_j DEC_j cos(theta_j)`,
`theta_j = phase_j + rate_j T (+ accel_j T^2)`, `W = w0 + w1 d + w2 d^2 + sum_j PM_j sin(theta_j)` (`d` en jours). Les angles `theta_j` sont ceux de `BODY<n>_NUT_PREC_ANGLES` du
barycentre `n` du système (`BODY<n>_MAX_PHASE_DEGREE` = 1 ou 2 : 2 ou 3 nombres par angle) ; les tableaux
`BODY<id>_NUT_PREC_RA/DEC` sont alignés sur ces angles.
"""

from __future__ import annotations

import math
import re
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from typing import Optional

PCK_URL = "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc"
_ASSIGN = re.compile(r"(\w+)\s*=\s*\(([^)]*)\)")
_SCALAR = re.compile(r"^\s*(\w+)\s*=\s*([-+0-9.EeDd]+)\s*$", re.MULTILINE)


class PckError(ValueError):
    """Fichier ou variable PCK inutilisable."""


def _number(token: str) -> float:
    return float(token.replace("D", "E").replace("d", "e"))


def parse_variables(text: str) -> dict[str, list[float]]:
    """Variables numériques des blocs `\\begindata` ... `\\begintext` (la dernière définition l'emporte, comme SPICE)."""
    variables: dict[str, list[float]] = {}
    for block in re.findall(r"\\begindata(.*?)(?=\\begintext|\Z)", text, flags=re.DOTALL):
        for name, body in _ASSIGN.findall(block):
            try:
                variables[name] = [_number(t) for t in body.split()]
            except ValueError:
                continue  # variable textuelle (noms), sans intérêt ici
        for name, value in _SCALAR.findall(block):
            variables.setdefault(name, [_number(value)])
    return variables


def pole(variables: dict[str, list[float]], naif_id: int, barycentre: Optional[int]) -> dict:
    """Pôle du corps `naif_id` : polynômes et termes trigonométriques, angles réduits à ceux qui sont utilisés."""
    ra, dec = variables.get(f"BODY{naif_id}_POLE_RA"), variables.get(f"BODY{naif_id}_POLE_DEC")
    if ra is None or dec is None:
        raise PckError(f"BODY{naif_id}_POLE_RA / _DEC absents de pck00011.tpc")
    ra_terms = variables.get(f"BODY{naif_id}_NUT_PREC_RA", [])
    dec_terms = variables.get(f"BODY{naif_id}_NUT_PREC_DEC", [])
    pm = variables.get(f"BODY{naif_id}_PM")
    pm_terms = variables.get(f"BODY{naif_id}_NUT_PREC_PM", [])
    flat = variables.get(f"BODY{barycentre}_NUT_PREC_ANGLES", []) if barycentre is not None else []
    degree = int(variables.get(f"BODY{barycentre}_MAX_PHASE_DEGREE", [1])[0]) if barycentre is not None else 1
    stride = degree + 1
    if len(flat) % stride:
        raise PckError(f"BODY{barycentre}_NUT_PREC_ANGLES : {len(flat)} valeurs pour {stride} par angle")
    angles = [flat[i : i + stride] + [0.0] * (3 - stride) for i in range(0, len(flat), stride)]
    used = sorted({j for terms in (ra_terms, dec_terms, pm_terms) for j, v in enumerate(terms) if v != 0.0})
    if used and used[-1] >= len(angles):
        raise PckError(f"corps {naif_id} : terme {used[-1]} sans angle dans BODY{barycentre}_NUT_PREC_ANGLES")
    index = {j: k for k, j in enumerate(used)}
    pad = lambda poly: [*poly, 0.0, 0.0, 0.0][:3]  # noqa: E731
    return {
        "alpha0_deg_poly": pad(ra),  # deg, deg / siècle, deg / siècle^2
        "delta0_deg_poly": pad(dec),
        "angles": [
            {"phase_deg": angles[j][0], "rate_deg_per_cy": angles[j][1], "accel_deg_per_cy2": angles[j][2]}
            for j in used
        ],
        "alpha_sin_terms_deg": [[index[j], v] for j, v in enumerate(ra_terms) if v != 0.0],
        "delta_cos_terms_deg": [[index[j], v] for j, v in enumerate(dec_terms) if v != 0.0],
        # Méridien origine W = w0 + w1 d + w2 d^2 + sum_j PM_j sin(theta_j), d en jours TDB depuis J2000 (PCK : deg, deg/j).
        "pm_deg_poly": None if pm is None else pad(pm),
        "pm_sin_terms_deg": [[index[j], v] for j, v in enumerate(pm_terms) if v != 0.0],
    }


def pole_at(entry: dict, t_centuries: float) -> tuple[float, float]:
    """(alpha0, delta0) en degrés à `t_centuries` siècles juliens TDB de J2000 (contrôle des tests ; non lu au produit)."""
    t = t_centuries
    theta = [math.radians(a["phase_deg"] + a["rate_deg_per_cy"] * t + a["accel_deg_per_cy2"] * t * t)
             for a in entry["angles"]]
    a = entry["alpha0_deg_poly"]
    d = entry["delta0_deg_poly"]
    alpha = a[0] + a[1] * t + a[2] * t * t + sum(v * math.sin(theta[k]) for k, v in entry["alpha_sin_terms_deg"])
    delta = d[0] + d[1] * t + d[2] * t * t + sum(v * math.cos(theta[k]) for k, v in entry["delta_cos_terms_deg"])
    return alpha, delta


def fetch_pck(cache: Optional[Path] = None) -> tuple[str, str]:
    """Texte de `pck00011.tpc` et date de téléchargement UTC (fichier `<cache>.date`, comme `bodies.fetch_header`)."""
    date_file = cache.with_name(cache.name + ".date") if cache is not None else None
    if cache is not None and date_file is not None and cache.is_file() and date_file.is_file():
        return cache.read_text(encoding="utf-8"), date_file.read_text(encoding="utf-8").strip()
    request = urllib.request.Request(PCK_URL, headers={"User-Agent": "pandora-data-extraction/1"})
    with urllib.request.urlopen(request, timeout=120) as response:  # noqa: S310
        text = response.read().decode("ascii")
    fetched = datetime.now(timezone.utc).strftime("%Y-%m-%d")
    if cache is not None and date_file is not None:
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_text(text, encoding="utf-8")
        date_file.write_text(fetched + chr(10), encoding="utf-8")
    return text, fetched
