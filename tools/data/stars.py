"""Extraction et fusion du catalogue d'étoiles : Gaia DR3 (G <= 10) complété par Hipparcos 1997 (ADR-0025, plan R3a).

Règles : `docs/physics/catalogue-etoiles.md` § 3 à § 5 (fusion positionnelle à 3", V de Johnson, distances, J2016,0).
Réseau au build seulement : requêtes ADQL asynchrones, réponses brutes conservées dans `<cache>/stars/` (relancer ne refait
aucune requête). Même cache, mêmes octets : les dates de requête viennent du cache, jamais de l'horloge du rejeu.
"""

from __future__ import annotations

import bisect
import csv
import hashlib
import io
import json
import math
import statistics
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, NamedTuple, Optional, Sequence

from . import starformat
from .starformat import Star

GAIA_TAP_URL = "https://gea.esac.esa.int/tap-server/tap"
USER_AGENT = "pandora-data-extraction/1 (build tooling, sequential requests)"

# Requêtes exactes (consignées telles quelles dans stars.json).
GAIA_QUERY = (
    "SELECT source_id, ra, dec, parallax, parallax_error, pmra, pmdec, phot_g_mean_mag, bp_rp "
    "FROM gaiadr3.gaia_source WHERE phot_g_mean_mag <= 10"
)
GAIA_COUNT_QUERY = "SELECT COUNT(*) AS n FROM gaiadr3.gaia_source WHERE phot_g_mean_mag <= 10"
# `public.hipparcos` de l'archive Gaia = Hipparcos 1997 (ESA SP-1200, champs H1 à H60) ; TAPVizieR `I/239/hip_main` injoignable.
HIPPARCOS_QUERY = (
    "SELECT hip, ra, de, rahms, dedms, vmag, hpmag, plx, e_plx, pmra, pmde, b_v "
    "FROM public.hipparcos WHERE vmag <= 10 OR (vmag IS NULL AND hpmag <= 10)"
)
HIPPARCOS_COUNT_QUERY = (
    "SELECT COUNT(*) AS n FROM public.hipparcos WHERE vmag <= 10 OR (vmag IS NULL AND hpmag <= 10)"
)
HIPPARCOS_NOTE = (
    "Hipparcos 1997 (ESA SP-1200) lu dans la copie `public.hipparcos` de l'archive Gaia ESA, car TAPVizieR "
    "(https://tapvizier.cds.unistra.fr/TAPVizieR/tap, table I/239/hip_main) n'a pas répondu le 2026-11-15 (connexion "
    "expirée). Mêmes comptes que `I/239/hip_main` (catalogue-etoiles.md § 4) : 118 218 entrées, 108 003 de V <= 10."
)

MATCH_RADIUS_RAD = math.radians(3.0 / 3600.0)  # règles 3, 4 bis et 6 : 3 secondes d'arc
HIP_EPOCH_YEARS_TO_J2016 = 2016.0 - 1991.25
MAS_PER_DEG = 3.6e6
HP_ALWAYS_KEEP = 3.0  # règle 4 : Hp <= 3, Hipparcos gagne
HP_REMOVE_ALL_NEAR = 6.0  # règle 4 bis
MAG_TOLERANCE = 1.0  # règle 3 : |G - G_prédit| <= 1
PARALLAX_SNR_MIN = 5.0  # § 5 : d = 1/plx si plx/sigma >= 5

# [PHOT] Tables 5.8 à 5.10 (constante, x, x^2, x^3), relues le 2026-11-15 sur la documentation Gaia DR3 § 5.5.1.
G_MINUS_V_COEFFS = (-0.02704, 0.01424, -0.2156, 0.01426)  # x = BP - RP, -0,5 < x < 5,0, sigma 0,03017
G_MINUS_V_DOMAIN = (-0.5, 5.0)
G_MINUS_HP_COEFFS = (-0.02392, -0.4069, 0.04569, -0.0452)  # x = B - V, -0,25 < x < 1,9, sigma 0,02417
G_MINUS_HP_DOMAIN = (-0.25, 1.9)

# Les 20 étoiles les plus brillantes (catalogue-etoiles.md § 4), numéros HIP.
BRIGHTEST_HIP = (32349, 30438, 69673, 71683, 91262, 24608, 24436, 37279, 7588, 27989,
                 68702, 97649, 60718, 21421, 65474, 80763, 37826, 113368, 62434, 102098)

SOURCE_KEYS = {"gaia": "gaia-dr3", "hipparcos": "hipparcos-1997"}


class ExtractionError(RuntimeError):
    """Réponse d'archive inutilisable, comptes incohérents ou règle de contrôle violée."""


class FetchResult(NamedTuple):
    text: str
    job_url: Optional[str]


Fetcher = Callable[[str, str], FetchResult]  # (url TAP, requête ADQL) -> réponse CSV


class GaiaRow(NamedTuple):
    source_id: int
    ra_deg: float  # J2016,0
    dec_deg: float
    parallax: Optional[float]
    parallax_error: Optional[float]
    pmra: Optional[float]
    pmdec: Optional[float]
    g: float
    bp_rp: Optional[float]


class HipRow(NamedTuple):
    hip: int
    ra_deg: float  # ICRS, J1991,25
    dec_deg: float
    v: Optional[float]
    hp: Optional[float]
    plx: Optional[float]
    e_plx: Optional[float]
    pmra: Optional[float]
    pmde: Optional[float]
    b_v: Optional[float]


class Fusion(NamedTuple):
    gaia: tuple[GaiaRow, ...]
    hip: tuple[HipRow, ...]
    counts: dict


class Photometry(NamedTuple):
    v_mag: float
    colour: float
    out_of_domain: bool


class Catalogue(NamedTuple):
    stars: tuple[Star, ...]
    counts: dict


# ---------------------------------------------------------------------------------------------------------------- photométrie

def _poly(coeffs: Sequence[float], x: float) -> float:
    return sum(c * x**k for k, c in enumerate(coeffs))


def g_minus_v(bp_rp: float) -> float:
    return _poly(G_MINUS_V_COEFFS, bp_rp)


def g_minus_hp(b_v: float) -> float:
    return _poly(G_MINUS_HP_COEFFS, b_v)


def _clamp(x: float, domain: tuple[float, float]) -> float:
    return min(max(x, domain[0]), domain[1])


def v_from_g_bp_rp(g: float, bp_rp: float) -> Photometry:
    """V = G - f(x) ; hors domaine, x est ramené au bord et le drapeau est posé (§ 4 bis)."""
    x = _clamp(bp_rp, G_MINUS_V_DOMAIN)
    return Photometry(g - g_minus_v(x), x, x != bp_rp)


# ---------------------------------------------------------------------------------------------------------------- conversion

def _opt(text: Optional[str]) -> Optional[float]:
    if text is None or text.strip() == "" or text.strip().lower() in ("nan", "null"):
        return None
    value = float(text)
    return value if math.isfinite(value) else None


def _sexagesimal_deg(text: str, hours: bool) -> float:
    fields = text.split()
    if len(fields) != 3:
        raise ExtractionError(f"position sexagésimale illisible : {text!r}")
    negative = fields[0].startswith("-")
    value = abs(float(fields[0])) + float(fields[1]) / 60.0 + float(fields[2]) / 3600.0
    value = value * 15.0 if hours else value
    return -value if negative else value


def parse_count(text: str) -> int:
    lines = [ln for ln in text.strip().splitlines() if ln.strip()]
    if len(lines) != 2:
        raise ExtractionError(f"réponse de comptage inattendue : {text[:120]!r}")
    return int(lines[1])


def _dict_reader(text: str, columns: Sequence[str]) -> csv.DictReader:
    reader = csv.DictReader(io.StringIO(text))
    missing = [c for c in columns if c not in (reader.fieldnames or [])]
    if missing:
        raise ExtractionError(f"colonnes absentes de la réponse : {missing}")
    return reader


def parse_gaia_csv(text: str) -> tuple[GaiaRow, ...]:
    rows = []
    for r in _dict_reader(text, ("source_id", "ra", "dec", "parallax", "parallax_error", "pmra", "pmdec",
                                 "phot_g_mean_mag", "bp_rp")):
        ra, dec, g = _opt(r["ra"]), _opt(r["dec"]), _opt(r["phot_g_mean_mag"])
        if ra is None or dec is None or g is None:
            raise ExtractionError(f"Gaia {r['source_id']} : position ou G absente")
        rows.append(GaiaRow(int(r["source_id"]), ra, dec, _opt(r["parallax"]), _opt(r["parallax_error"]),
                            _opt(r["pmra"]), _opt(r["pmdec"]), g, _opt(r["bp_rp"])))
    return tuple(rows)


def parse_hipparcos_csv(text: str) -> tuple[HipRow, ...]:
    """Position en degrés (H8, H9) ; pour les entrées qui n'en ont pas, position sexagésimale H3, H4 (précision 0,15")."""
    rows = []
    for r in _dict_reader(text, ("hip", "ra", "de", "rahms", "dedms", "vmag", "hpmag", "plx", "e_plx", "pmra", "pmde", "b_v")):
        ra, dec = _opt(r["ra"]), _opt(r["de"])
        if ra is None or dec is None:
            if not r["rahms"].strip() or not r["dedms"].strip():
                raise ExtractionError(f"HIP {r['hip']} : aucune position")
            ra, dec = _sexagesimal_deg(r["rahms"], True), _sexagesimal_deg(r["dedms"], False)
        rows.append(HipRow(int(r["hip"]), ra, dec, _opt(r["vmag"]), _opt(r["hpmag"]), _opt(r["plx"]), _opt(r["e_plx"]),
                           _opt(r["pmra"]), _opt(r["pmde"]), _opt(r["b_v"])))
    return tuple(rows)


def propagate_hipparcos(row: HipRow) -> tuple[float, float]:
    """(ra, dec) en radians à J2016,0 : propagation linéaire en (alpha, delta) sur 24,75 ans (§ 5 ; sans mouvement propre, aucune)."""
    ra_deg, dec_deg = row.ra_deg, row.dec_deg
    if row.pmra is not None and row.pmde is not None:
        dt = HIP_EPOCH_YEARS_TO_J2016
        ra_deg = (ra_deg + row.pmra * dt / MAS_PER_DEG / math.cos(math.radians(dec_deg))) % 360.0
        dec_deg = dec_deg + row.pmde * dt / MAS_PER_DEG
        if abs(dec_deg) > 90.0:
            raise ExtractionError(f"HIP {row.hip} : déclinaison {dec_deg} après propagation")
    return math.radians(ra_deg), math.radians(dec_deg)


def _good_parallax(plx: Optional[float], error: Optional[float]) -> bool:
    return plx is not None and error is not None and plx > 0.0 and error > 0.0 and plx / error >= PARALLAX_SNR_MIN


def _pm_and_flag(pmra: Optional[float], pmde: Optional[float]) -> tuple[float, float, int]:
    if pmra is None or pmde is None:
        return 0.0, 0.0, starformat.FLAG_PM_ABSENT
    return starformat.f32(pmra), starformat.f32(pmde), 0


def _distance_and_flag(plx: Optional[float], error: Optional[float]) -> tuple[float, int]:
    if _good_parallax(plx, error):
        return starformat.f32(1000.0 / plx), 0
    return math.nan, starformat.FLAG_DISTANCE_ESTIMATED  # remplacée par `estimate_distances`


def gaia_star(row: GaiaRow) -> Star:
    """Étoile Gaia ; distance estimée laissée à NaN (drapeau posé) jusqu'à `estimate_distances`."""
    flags = 0
    if row.bp_rp is None:
        v, colour, colour_type, flags = row.g, math.nan, starformat.COLOUR_NONE, flags | starformat.FLAG_COLOUR_ABSENT
    else:
        photometry = v_from_g_bp_rp(row.g, row.bp_rp)
        v, colour, colour_type = photometry.v_mag, starformat.f32(photometry.colour), starformat.COLOUR_BP_RP
        flags |= starformat.FLAG_COLOUR_OUT_OF_DOMAIN if photometry.out_of_domain else 0
    pm_ra, pm_dec, pm_flag = _pm_and_flag(row.pmra, row.pmdec)
    distance, distance_flag = _distance_and_flag(row.parallax, row.parallax_error)
    return Star(row.source_id, 0, starformat.CATALOGUE_GAIA, flags | pm_flag | distance_flag, colour_type,
                math.radians(row.ra_deg), math.radians(row.dec_deg), pm_ra, pm_dec, distance, starformat.f32(v),
                starformat.f32(row.g), colour)


def hip_star(row: HipRow) -> Star:
    ra, dec = propagate_hipparcos(row)
    v = row.v if row.v is not None else row.hp
    if v is None:
        raise ExtractionError(f"HIP {row.hip} : ni V ni Hp")
    if row.b_v is None:
        flags, colour_type, colour = starformat.FLAG_COLOUR_ABSENT, starformat.COLOUR_NONE, math.nan
    else:
        flags, colour_type, colour = 0, starformat.COLOUR_B_V, starformat.f32(row.b_v)
    pm_ra, pm_dec, pm_flag = _pm_and_flag(row.pmra, row.pmde)
    distance, distance_flag = _distance_and_flag(row.plx, row.e_plx)
    return Star(0, row.hip, starformat.CATALOGUE_HIPPARCOS, flags | pm_flag | distance_flag, colour_type, ra, dec,
                pm_ra, pm_dec, distance, starformat.f32(v), math.nan, colour)


# ---------------------------------------------------------------------------------------------------------------- distances

def _bin_of(star: Star) -> int:
    """Tranche de 1 mag en V, la seule magnitude commune aux deux catalogues (§ 5.1)."""
    return math.floor(star.v_mag)


def _median_table(stars: Sequence[Star]) -> dict[int, float]:
    """Médiane des distances mesurées (plx/sigma >= 5) par tranche de V, sur l'union des deux catalogues (§ 5.1) : la médiane
    des seules étoiles Hipparcos est biaisée vers le proche (troncature plx/sigma >= 5 avec sigma ~ 1 mas)."""
    by_bin: dict[int, list[float]] = {}
    for s in stars:
        if not s.flags & starformat.FLAG_DISTANCE_ESTIMATED:
            by_bin.setdefault(_bin_of(s), []).append(s.distance_pc)
    return {key: statistics.median(sorted(values)) for key, values in by_bin.items()}


def _lookup(table: dict[int, float], key: int) -> tuple[float, bool]:
    """Médiane de la tranche ; tranche vide : tranche voisine (la plus proche, la plus brillante à égalité)."""
    if key in table:
        return table[key], False
    if not table:
        raise ExtractionError("aucune distance mesurée")
    nearest = min(table, key=lambda k: (abs(k - key), k))
    return table[nearest], True


def estimate_distances(stars: Sequence[Star]) -> list[Star]:
    """Distance absente ou incertaine : médiane des étoiles de la même tranche de 1 mag en V, tous catalogues confondus,
    ayant plx/sigma >= 5 (§ 5.1). Le drapeau « distance estimée » reste posé."""
    table = _median_table(stars)
    return [s._replace(distance_pc=starformat.f32(_lookup(table, _bin_of(s))[0]))
            if s.flags & starformat.FLAG_DISTANCE_ESTIMATED else s for s in stars]


def count_distance_fallbacks(stars: Sequence[Star]) -> int:
    table = _median_table(stars)
    return sum(1 for s in stars if s.flags & starformat.FLAG_DISTANCE_ESTIMATED and _lookup(table, _bin_of(s))[1])


# ---------------------------------------------------------------------------------------------------------------- fusion

def angular_separation(ra1: float, dec1: float, ra2: float, dec2: float) -> float:
    """Haversine, radians."""
    a = math.sin((dec2 - dec1) / 2.0) ** 2 + math.cos(dec1) * math.cos(dec2) * math.sin((ra2 - ra1) / 2.0) ** 2
    return 2.0 * math.asin(min(1.0, math.sqrt(a)))


class SkyIndex:
    """Recherche de voisins par tranche de déclinaison (bissection) ; l'écart en ascension droite est testé ensuite."""

    def __init__(self, positions: Sequence[tuple[float, float]]) -> None:
        self._positions = positions
        order = sorted(range(len(positions)), key=lambda i: positions[i][1])
        self._order = order
        self._decs = [positions[i][1] for i in order]

    def within(self, ra: float, dec: float, radius: float = MATCH_RADIUS_RAD) -> list[tuple[float, int]]:
        lo, hi = bisect.bisect_left(self._decs, dec - radius), bisect.bisect_right(self._decs, dec + radius)
        found = []
        for k in range(lo, hi):
            i = self._order[k]
            separation = angular_separation(ra, dec, *self._positions[i])
            if separation <= radius:
                found.append((separation, i))
        return sorted(found)


def _counterpart(row: HipRow, near: list[tuple[float, int]], gaia: Sequence[GaiaRow]) -> tuple[Optional[int], bool]:
    """Plus proche source Gaia à 3" dont G est à 1 mag de G_prédit = Hp + f(B - V) (règle 3). Sans Hp ou sans B - V, la
    magnitude n'est pas testée (booléen vrai)."""
    testable = row.hp is not None and row.b_v is not None
    predicted = row.hp + g_minus_hp(_clamp(row.b_v, G_MINUS_HP_DOMAIN)) if testable else 0.0
    for _separation, i in near:
        if not testable or abs(gaia[i].g - predicted) <= MAG_TOLERANCE:
            return i, not testable
    return None, False


def fuse(gaia_rows: Sequence[GaiaRow], hip_rows: Sequence[HipRow]) -> Fusion:
    """Règles 3, 4, 4 bis et 6 de catalogue-etoiles.md § 4. Gaia est la base ; chaque candidat Hipparcos est gardé ou ignoré."""
    index = SkyIndex([(math.radians(g.ra_deg), math.radians(g.dec_deg)) for g in gaia_rows])
    removed: dict[int, str] = {}
    kept: list[tuple[HipRow, list[tuple[float, int]]]] = []
    c = dict.fromkeys(("hipparcos_candidates", "hipparcos_with_counterpart", "counterpart_without_magnitude_test",
                       "hipparcos_kept_without_counterpart", "hipparcos_kept_hp_le_3",
                       "hipparcos_kept_counterpart_without_parallax", "hipparcos_ignored_gaia_kept"), 0)
    for row in hip_rows:
        c["hipparcos_candidates"] += 1
        near = index.within(*propagate_hipparcos(row))
        match, untested = _counterpart(row, near, gaia_rows)
        hp_or_v = row.hp if row.hp is not None else row.v
        if match is None:
            c["hipparcos_kept_without_counterpart"] += 1
            kept.append((row, near))
            continue
        c["hipparcos_with_counterpart"] += 1
        c["counterpart_without_magnitude_test"] += untested
        if hp_or_v <= HP_ALWAYS_KEEP:
            c["hipparcos_kept_hp_le_3"] += 1
        elif gaia_rows[match].parallax is None:
            c["hipparcos_kept_counterpart_without_parallax"] += 1
        else:
            c["hipparcos_ignored_gaia_kept"] += 1
            continue
        removed.setdefault(match, "counterpart")
        kept.append((row, near))
    for row, near in kept:  # 4 bis (Hp <= 6) puis règle 6 (toutes les autres), sans condition de magnitude
        hp_or_v = row.hp if row.hp is not None else row.v
        reason = "rule_4bis" if hp_or_v <= HP_REMOVE_ALL_NEAR else "rule_6"
        for _separation, i in near:
            removed.setdefault(i, reason)
    by_reason = {r: sum(1 for v in removed.values() if v == r) for r in ("counterpart", "rule_4bis", "rule_6")}
    counts = {
        "gaia_input": len(gaia_rows), **c, "hipparcos_kept": len(kept),
        "gaia_removed_counterpart": by_reason["counterpart"], "gaia_removed_rule_4bis": by_reason["rule_4bis"],
        "gaia_removed_rule_6": by_reason["rule_6"], "gaia_removed_total": len(removed),
        "gaia_kept": len(gaia_rows) - len(removed),
    }
    return Fusion(tuple(g for i, g in enumerate(gaia_rows) if i not in removed), tuple(r for r, _ in kept), counts)


def _positions(rows: Sequence) -> list[tuple[float, float]]:
    if rows and isinstance(rows[0], HipRow):
        return [propagate_hipparcos(r) for r in rows]
    return [(math.radians(r.ra_deg), math.radians(r.dec_deg)) for r in rows]


def close_pairs(gaia_rows: Sequence[GaiaRow], hip_rows: Sequence[HipRow]) -> list[tuple[int, int, float]]:
    """Paires (source Gaia, HIP, écart en radians) à 3" ou moins à J2016,0, sans condition de magnitude (règle 6)."""
    index = SkyIndex(_positions(gaia_rows))
    return [(gaia_rows[i].source_id, row.hip, sep)
            for row, pos in zip(hip_rows, _positions(hip_rows)) for sep, i in index.within(*pos)]


def _star_pairs(a: Sequence[Star], b: Sequence[Star], same: bool = False) -> int:
    index = SkyIndex([(s.ra_rad, s.dec_rad) for s in b])
    total = sum(1 for s in a for _ in index.within(s.ra_rad, s.dec_rad))
    return (total - len(a)) // 2 if same else total


def check_ca63(stars: Sequence[Star]) -> list[str]:
    """Contrôles CA-63 sur un catalogue : 20 plus brillantes présentes (HIP, provenance Hipparcos), aucun doublon
    Gaia - Hipparcos à 3", Gaia respectant G <= 10. Liste vide si tout est conforme."""
    problems = []
    hip_ids = {s.hip_id for s in stars if s.catalogue == starformat.CATALOGUE_HIPPARCOS}
    problems += [f"HIP {n} absente du catalogue (provenance Hipparcos 1997 exigée)" for n in BRIGHTEST_HIP if n not in hip_ids]
    gaia = [s for s in stars if s.catalogue == starformat.CATALOGUE_GAIA]
    hips = [s for s in stars if s.catalogue == starformat.CATALOGUE_HIPPARCOS]
    index = SkyIndex([(s.ra_rad, s.dec_rad) for s in gaia])
    for h in hips:
        for sep, i in index.within(h.ra_rad, h.dec_rad):
            problems.append(f"doublon : Gaia {gaia[i].gaia_id} et HIP {h.hip_id} à {math.degrees(sep) * 3600.0:.2f}\"")
    problems += [f"Gaia {s.gaia_id} : G = {s.g_mag} > {starformat.G_LIMIT}" for s in gaia if not s.g_mag <= starformat.G_LIMIT]
    return problems


# ---------------------------------------------------------------------------------------------------------------- catalogue

def build_catalogue(gaia_rows: Sequence[GaiaRow], hip_rows: Sequence[HipRow]) -> Catalogue:
    fusion = fuse(gaia_rows, hip_rows)
    merged = [gaia_star(r) for r in fusion.gaia] + [hip_star(r) for r in fusion.hip]
    fallbacks = count_distance_fallbacks(merged)
    ordered = starformat.sort_stars(estimate_distances(merged))
    gaia = [s for s in ordered if s.catalogue == starformat.CATALOGUE_GAIA]
    hips = [s for s in ordered if s.catalogue == starformat.CATALOGUE_HIPPARCOS]
    flags = {name: sum(1 for s in ordered if s.flags & bit) for name, bit in (
        ("colour_absent", starformat.FLAG_COLOUR_ABSENT), ("colour_out_of_domain", starformat.FLAG_COLOUR_OUT_OF_DOMAIN),
        ("distance_estimated", starformat.FLAG_DISTANCE_ESTIMATED), ("proper_motion_absent", starformat.FLAG_PM_ABSENT))}
    counts = {
        **fusion.counts, "total": len(ordered), "gaia": len(gaia), "hipparcos": len(hips), "flags": flags,
        "distance_estimates_from_neighbour_bin": fallbacks,
        "hipparcos_v_taken_from_hp": sum(1 for r in fusion.hip if r.v is None),
        "pairs_within_3_arcsec": {
            "gaia_hipparcos": _star_pairs(gaia, hips), "hipparcos_hipparcos": _star_pairs(hips, hips, True),
            "gaia_gaia": _star_pairs(gaia, gaia, True)},
    }
    return Catalogue(tuple(ordered), counts)


# ---------------------------------------------------------------------------------------------------------------- réseau et cache

class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):  # type: ignore[no-untyped-def]
        return None


def _open(request: urllib.request.Request, timeout: float = 300.0, redirect: bool = True):  # type: ignore[no-untyped-def]
    opener = urllib.request.build_opener() if redirect else urllib.request.build_opener(_NoRedirect)
    return opener.open(request, timeout=timeout)


def _get_text(url: str, retries: int = 4, sleep: Callable[[float], None] = time.sleep) -> str:
    delay = 2.0
    for attempt in range(retries + 1):
        try:
            with _open(urllib.request.Request(url, headers={"User-Agent": USER_AGENT})) as response:
                return response.read().decode("utf-8")
        except (urllib.error.URLError, ConnectionError, TimeoutError) as error:
            if attempt == retries:
                raise ExtractionError(f"échec réseau pour {url[:160]} : {error}") from error
            sleep(delay)
            delay *= 2.0
    raise AssertionError("inatteignable")


SYNC_MAXREC = 1_000_000  # le serveur coupe sinon à 50 000 lignes ; la requête de comptage détecte toute troncature
SYNC_TIMEOUT_S = 900.0


def tap_sync(tap_url: str, query: str, retries: int = 2, sleep: Callable[[float], None] = time.sleep) -> FetchResult:
    """Requête ADQL synchrone (`/sync`, CSV, `MAXREC` explicite). Défaut : les jobs asynchrones de l'archive Gaia sont restés
    en phase EXECUTING le 2026-11-15 (comptage de 118 218 lignes, plus de 5 minutes), alors que `/sync` rend 482 106 lignes en 34 s."""
    body = urllib.parse.urlencode({"REQUEST": "doQuery", "LANG": "ADQL", "FORMAT": "csv", "MAXREC": SYNC_MAXREC,
                                   "QUERY": query}).encode()
    delay = 10.0
    for attempt in range(retries + 1):
        try:
            request = urllib.request.Request(tap_url + "/sync", data=body, headers={"User-Agent": USER_AGENT})
            with _open(request, timeout=SYNC_TIMEOUT_S) as response:
                text = response.read().decode("utf-8")
            if text.lstrip().startswith("<?xml") or text.lstrip().startswith("<VOTABLE"):
                raise ExtractionError("réponse d'erreur VOTable : " + " ".join(text.split())[:300])
            return FetchResult(text, None)
        except (urllib.error.URLError, ConnectionError, TimeoutError) as error:
            if attempt == retries:
                raise ExtractionError(f"échec réseau pour la requête TAP : {error}") from error
            sleep(delay)
            delay *= 2.0
    raise AssertionError("inatteignable")


def tap_async(tap_url: str, query: str, poll_s: float = 3.0, timeout_s: float = 3600.0,
              sleep: Callable[[float], None] = time.sleep) -> FetchResult:
    """Requête ADQL asynchrone (UWS) : création du job, attente de COMPLETED, lecture du résultat CSV, suppression du job."""
    body = urllib.parse.urlencode({"REQUEST": "doQuery", "LANG": "ADQL", "FORMAT": "csv", "PHASE": "RUN", "QUERY": query}).encode()
    request = urllib.request.Request(tap_url + "/async", data=body, headers={"User-Agent": USER_AGENT})
    try:
        with _open(request, redirect=False) as response:
            job_url = response.headers.get("Location") or response.geturl()
    except urllib.error.HTTPError as error:
        if error.code not in (301, 302, 303) or not error.headers.get("Location"):
            raise ExtractionError(f"HTTP {error.code} à la création du job TAP") from error
        job_url = error.headers["Location"]
    except (urllib.error.URLError, ConnectionError, TimeoutError) as error:
        raise ExtractionError(f"échec réseau à la création du job TAP : {error}") from error
    job_url = job_url.rstrip("/")
    waited = 0.0
    while True:
        phase = _get_text(job_url + "/phase").strip()
        if phase == "COMPLETED":
            break
        if phase in ("ERROR", "ABORTED"):
            raise ExtractionError(f"job TAP {job_url} : {phase} : {' '.join(_get_text(job_url + '/error').split())[:400]}")
        if waited > timeout_s:
            raise ExtractionError(f"job TAP {job_url} : délai dépassé en phase {phase}")
        sleep(poll_s)
        waited += poll_s
    text = _get_text(job_url + "/results/result")
    try:  # courtoisie : le job anonyme est supprimé ; un échec ici est sans conséquence sur les données
        delete = urllib.request.Request(job_url, data=urllib.parse.urlencode({"ACTION": "DELETE"}).encode(),
                                        headers={"User-Agent": USER_AGENT})
        _open(delete, timeout=60.0).close()
    except (urllib.error.URLError, ConnectionError, TimeoutError):
        pass
    return FetchResult(text, job_url)


def _utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


class RawTable(NamedTuple):
    name: str
    text: str
    meta: dict


def _count_rows(text: str) -> int:
    return sum(1 for _ in csv.reader(io.StringIO(text))) - 1


def cached_query(cache_dir: Path, name: str, tap_url: str, query: str, fetcher: Fetcher,
                 now_utc: Callable[[], str]) -> RawTable:
    """Réponse brute `<name>.csv` + `<name>.meta.json` (requête, URL, job, date UTC, SHA-256). Entrée de cache illisible,
    de requête différente ou d'empreinte fausse : refaite (jamais fatale)."""
    csv_path, meta_path = cache_dir / f"{name}.csv", cache_dir / f"{name}.meta.json"
    try:
        meta = json.loads(meta_path.read_text(encoding="utf-8"))
        data = csv_path.read_bytes()
        if meta["query"] == query and meta["tap_url"] == tap_url and meta["sha256"] == hashlib.sha256(data).hexdigest():
            return RawTable(name, data.decode("utf-8"), meta)
    except (OSError, ValueError, KeyError, TypeError):
        pass
    retrieved = now_utc()
    result = fetcher(tap_url, query)
    data = result.text.encode("utf-8")
    meta = {"name": name, "tap_url": tap_url, "query": query, "job_url": result.job_url, "retrieved_utc": retrieved,
            "sha256": hashlib.sha256(data).hexdigest(), "rows": _count_rows(result.text)}
    cache_dir.mkdir(parents=True, exist_ok=True)
    _write_atomic(csv_path, data)
    _write_atomic(meta_path, (json.dumps(meta, indent=1, ensure_ascii=False) + "\n").encode("utf-8"))
    return RawTable(name, result.text, meta)


def _write_atomic(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_bytes(data)
    tmp.replace(path)


# ---------------------------------------------------------------------------------------------------------------- manifeste

BIN_PATH = Path("data") / "stars" / "stars.bin"
MANIFEST_PATH = Path("data") / "stars" / "stars.json"


def _source_entry(key: str, catalogue: str, table: str, rows: RawTable, count: RawTable, extra: dict) -> dict:
    return {
        "source_key": key, "catalogue": catalogue, "table": table, "tap_url": rows.meta["tap_url"],
        "query": rows.meta["query"], "count_query": count.meta["query"], "retrieved_utc": rows.meta["retrieved_utc"],
        "count_retrieved_utc": count.meta["retrieved_utc"], "job_url": rows.meta["job_url"], "rows": rows.meta["rows"],
        "raw_file": f".cache/stars/{rows.name}.csv", "raw_sha256": rows.meta["sha256"], **extra,
    }


def build_manifest(gaia: RawTable, gaia_count: RawTable, hip: RawTable, hip_count: RawTable, catalogue: Catalogue,
                   data: bytes) -> dict:
    decoded = starformat.decode(data)
    return {
        "schema": 1,
        "format": {"magic": "PANDSTAR", "version": starformat.FORMAT_VERSION, "recipe_version": starformat.RECIPE_VERSION,
                   "header_bytes": starformat.HEADER_SIZE, "record_bytes": starformat.RECORD_SIZE,
                   "epoch": "J2016.0", "epoch_tdb_s": starformat.STAR_EPOCH_TDB_S, "g_limit": starformat.G_LIMIT,
                   "adr": "ADR-0025"},
        "sources": {
            SOURCE_KEYS["gaia"]: _source_entry(
                SOURCE_KEYS["gaia"], "Gaia DR3", "gaiadr3.gaia_source", gaia, gaia_count,
                {"licence": "CC BY-NC 3.0 IGO (D31)"}),
            SOURCE_KEYS["hipparcos"]: _source_entry(
                SOURCE_KEYS["hipparcos"], "Hipparcos 1997 (ESA SP-1200)", "public.hipparcos", hip, hip_count,
                {"licence": "CC BY-NC 3.0 IGO, crédit : ESA", "note": HIPPARCOS_NOTE}),
        },
        "relations": {
            "reference": "Gaia DR3 documentation § 5.5.1, Tables 5.8 à 5.10 (https://gea.esac.esa.int/archive/documentation/GDR3/"
                         "Data_processing/chap_cu5pho/cu5pho_sec_photSystem/cu5pho_ssec_photRelations.html)",
            "v_from_g": {"formula": "V = G - f(x), x = BP - RP, f = c0 + c1 x + c2 x^2 + c3 x^3",
                         "coefficients": list(G_MINUS_V_COEFFS), "domain": list(G_MINUS_V_DOMAIN), "sigma_mag": 0.03017},
            "g_minus_hp": {"formula": "G - Hp = c0 + c1 x + c2 x^2 + c3 x^3, x = B - V (appariement seulement)",
                           "coefficients": list(G_MINUS_HP_COEFFS), "domain": list(G_MINUS_HP_DOMAIN), "sigma_mag": 0.02417},
        },
        "fusion_rules": {
            "match_radius_arcsec": 3.0, "magnitude_tolerance_mag": MAG_TOLERANCE, "hipparcos_always_kept_hp_le": HP_ALWAYS_KEEP,
            "remove_all_gaia_near_hp_le": HP_REMOVE_ALL_NEAR, "parallax_snr_min": PARALLAX_SNR_MIN,
            "hipparcos_epoch_years_to_j2016": HIP_EPOCH_YEARS_TO_J2016,
            "distance_estimate": "médiane de la tranche de 1 mag en V, union des étoiles mesurées des deux catalogues, plx/sigma >= 5",
        },
        "counts": catalogue.counts,
        "stars_bin": {"path": BIN_PATH.as_posix(), "bytes": len(data), "stars": len(decoded.stars),
                      "gaia": decoded.gaia_count, "hipparcos": decoded.hip_count,
                      "file_sha256": starformat.sha256_hex(data), "payload_sha256": decoded.payload_sha256},
    }


def manifest_text(document: dict) -> str:
    return json.dumps(document, indent=1, ensure_ascii=False) + "\n"


def verify_files(bin_path: Path, manifest_path: Path) -> list[str]:
    """Cohérence de `stars.bin` avec son en-tête et `stars.json`, puis contrôles CA-63. Liste vide = conforme."""
    try:
        data = bin_path.read_bytes()
        decoded = starformat.decode(data)
        document = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, ValueError, starformat.FormatError) as error:
        return [f"lecture : {error}"]
    problems = []
    entry = document.get("stars_bin", {})
    for field, actual in (("file_sha256", starformat.sha256_hex(data)), ("payload_sha256", decoded.payload_sha256),
                          ("bytes", len(data)), ("stars", len(decoded.stars)), ("gaia", decoded.gaia_count),
                          ("hipparcos", decoded.hip_count)):
        if entry.get(field) != actual:
            problems.append(f"stars.json {field} = {entry.get(field)!r}, fichier : {actual!r}")
    return problems + check_ca63(decoded.stars)


def count_sexagesimal_positions(text: str) -> int:
    """Entrées Hipparcos sans position en degrés (H8, H9) : position lue en H3, H4."""
    return sum(1 for r in csv.DictReader(io.StringIO(text)) if not r["ra"].strip() or not r["de"].strip())


def extract(root: Path, cache: Path, fetcher: Fetcher, now_utc: Callable[[], str] = _utc_now, strict: bool = True) -> dict:
    """Requêtes (ou cache), fusion, écriture de `data/stars/stars.bin` et `stars.json`. Retourne le manifeste.
    `strict` : refuse d'écrire si un contrôle CA-63 échoue (désactivé seulement par les tests à lignes synthétiques)."""
    cache_dir = cache / "stars"
    tables = {name: cached_query(cache_dir, name, GAIA_TAP_URL, query, fetcher, now_utc) for name, query in (
        ("gaia-dr3-count", GAIA_COUNT_QUERY), ("gaia-dr3-g10", GAIA_QUERY),
        ("hipparcos-count", HIPPARCOS_COUNT_QUERY), ("hipparcos-v10", HIPPARCOS_QUERY))}
    for rows_name, count_name in (("gaia-dr3-g10", "gaia-dr3-count"), ("hipparcos-v10", "hipparcos-count")):
        expected, received = parse_count(tables[count_name].text), tables[rows_name].meta["rows"]
        if expected != received:
            raise ExtractionError(f"{rows_name} : {received} lignes reçues, {expected} annoncées par la requête de comptage")
    built = build_catalogue(parse_gaia_csv(tables["gaia-dr3-g10"].text), parse_hipparcos_csv(tables["hipparcos-v10"].text))
    catalogue = Catalogue(built.stars, {**built.counts, "hipparcos_position_from_sexagesimal":
                                        count_sexagesimal_positions(tables["hipparcos-v10"].text)})
    data = starformat.encode(catalogue.stars)
    problems = check_ca63(catalogue.stars) if strict else []
    if problems:
        raise ExtractionError("contrôles CA-63 en échec :\n  " + "\n  ".join(problems[:20]))
    document = build_manifest(tables["gaia-dr3-g10"], tables["gaia-dr3-count"], tables["hipparcos-v10"],
                              tables["hipparcos-count"], catalogue, data)
    _write_atomic(root / BIN_PATH, data)
    _write_atomic(root / MANIFEST_PATH, manifest_text(document).encode("utf-8"))
    return document
