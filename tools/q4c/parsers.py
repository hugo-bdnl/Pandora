"""Lecture des sorties des mesures du lot 4c (pur, testé) : textes imprimés par les bancs `#[ignore]` des crates et CSV de CA-45.

Aucune valeur n'est inventée : une ligne absente donne une liste vide, et les contrôles (`checks.py`) en font un FAIL « non prouvé ».
"""
from __future__ import annotations

import csv
import io
import math
import re
from dataclasses import dataclass

# Bancs de coût des ombres (render : shadows_cost.rs, e12_2b_cost.rs, e12_2c_cost.rs) :
#   `<scène> [(description)] : surcoût médian des 3 passes +2.0874 ms (min +2.0824, max +2.0894)`
SHADOW_LINE = re.compile(r"^(?P<scene>[A-Za-z0-9_]+)\s.*?surcoût médian des (?P<passes>\d+) passes (?P<med>[+-][\d.]+) ms "
                         r"\(min (?P<min>[+-][\d.]+), max (?P<max>[+-][\d.]+)\)", re.MULTILINE)
# e12_3x_cost : `atmosphère GPU, limbe 400 km : médiane 2.6300 ms, p5 2.60, p95 2.70 (900 images)`
ATMOSPHERE_LINE = re.compile(r"atmosphère GPU, (?P<scene>.+?) : médiane (?P<med>[\d.]+) ms, p5 (?P<p5>[\d.]+), p95 (?P<p95>[\d.]+) "
                             r"\((?P<n>\d+) images\)")
# e12_3c_labels : `coût des libellés : 26 marqueurs, 20 libellés, médiane 41.2 us, p99 80.1 us par image`
LABEL_LINE = re.compile(r"coût des libellés : (?P<anchors>\d+) marqueurs, (?P<shown>\d+) libellés, médiane (?P<med>[\d.]+) us, "
                        r"p99 (?P<p99>[\d.]+) us")
# e12_1e_publish_members : `CA96 (NON OFFICIELLE) objets=.. masses_tests=.. publish médiane=0.123 ms p99=0.2 ms min=0.1 ms (seuil 0,45 ms)`
PUBLISH_LINE = re.compile(r"CA96 .*?objets=(?P<objects>\d+) masses_tests=(?P<tm>\d+) publish médiane=(?P<med>[\d.]+) ms "
                          r"p99=(?P<p99>[\d.]+) ms min=(?P<min>[\d.]+) ms")
# e12_1d_throughput : `THROUGHPUT threads=6 bloc=2.1 an/s (rondes [...]) sous-systèmes=3.0 an/s (rondes [...])`
THROUGHPUT_LINE = re.compile(r"THROUGHPUT threads=(?P<threads>\d+) bloc=(?P<block>[\d.]+) an/s .*?sous-systèmes=(?P<subs>[\d.]+) an/s")
# CONTRAT d'instrumentation (à écrire par le propriétaire du produit, voir measurements/4c/PROTOCOLE.md § 7) : une ligne par fil.
#   CA156 threads=6 e11_s_per_year=0.112 e12_s_per_year=0.126 j2_earth=true test_masses=10000
#   CA157 threads=6 warp_years_per_s=5 achieved_years_per_s=3.1 moons=12 test_masses=10000
CONTRACT_LINE = re.compile(r"^(?P<tag>CA15[67]) (?P<kv>(?:[a-z0-9_]+=\S+\s*)+)$", re.MULTILINE)


@dataclass(frozen=True)
class ShadowCost:
    scene: str
    median_ms: float
    min_ms: float
    max_ms: float
    passes: int


def parse_shadow_costs(text: str) -> list[ShadowCost]:
    return [ShadowCost(m["scene"], float(m["med"]), float(m["min"]), float(m["max"]), int(m["passes"])) for m in SHADOW_LINE.finditer(text)]


def parse_atmosphere_costs(text: str) -> list[tuple[str, float, int]]:
    """(scène, médiane ms, nombre d'images)."""
    return [(m["scene"], float(m["med"]), int(m["n"])) for m in ATMOSPHERE_LINE.finditer(text)]


def parse_label_cost(text: str) -> tuple[int, int, float, float] | None:
    """(marqueurs, libellés placés, médiane us, p99 us) ou None."""
    m = LABEL_LINE.search(text)
    return (int(m["anchors"]), int(m["shown"]), float(m["med"]), float(m["p99"])) if m else None


def parse_publish(text: str) -> dict | None:
    m = PUBLISH_LINE.search(text)
    return {"objects": int(m["objects"]), "testMasses": int(m["tm"]), "medianMs": float(m["med"]), "p99Ms": float(m["p99"]),
            "minMs": float(m["min"])} if m else None


def parse_throughput(text: str) -> dict[int, tuple[float, float]]:
    """{fils: (bloc an/s, sous-systèmes an/s)}."""
    return {int(m["threads"]): (float(m["block"]), float(m["subs"])) for m in THROUGHPUT_LINE.finditer(text)}


def parse_contract(text: str, tag: str) -> list[dict[str, str]]:
    """Lignes `CA156 ...` ou `CA157 ...` du contrat d'instrumentation : liste de dictionnaires clé -> valeur (texte)."""
    out = []
    for m in CONTRACT_LINE.finditer(text):
        if m["tag"] == tag:
            out.append(dict(kv.split("=", 1) for kv in m["kv"].split()))
    return out


UNPLAYED_OPERATIONS = {"non-joue-plage-epuisee": "plage des éphémérides épuisée avant l'essai",
                       "invalide-presentation-bloquee": "présentation bloquée pendant l'essai"}


def trials_by_class(csv_text: str) -> dict[str, list[tuple[str, float]]]:
    """(opération, latence « image exacte » en s) de chaque essai, par classe, dans l'ordre du CSV ; mêmes règles d'infini que
    `latencies_by_class`. L'opération (`spawn-body`, `non-joue-plage-epuisee`...) dit si l'essai a été joué."""
    rows = list(csv.DictReader(io.StringIO(csv_text)))
    if rows and "classe" not in rows[0]:
        raise ValueError("ca45-latency.csv : colonne `classe` absente")
    out: dict[str, list[tuple[str, float]]] = {}
    for r in rows:
        try:
            v = float((r.get("latence_exacte_s") or "").strip())
        except ValueError:
            v = math.inf
        out.setdefault(r["classe"], []).append(((r.get("operation") or "").strip(), v if math.isfinite(v) else math.inf))
    return out


def latencies_by_class(csv_text: str) -> dict[str, list[float]]:
    """Latences « image exacte » (s) par classe depuis `ca45-latency.csv`. Une latence absente, vide ou infinie compte comme infinie
    (« un essai sans image compte comme infini », protocole CA-45) : jamais écartée en silence."""
    rows = list(csv.DictReader(io.StringIO(csv_text)))
    if rows and "classe" not in rows[0]:
        raise ValueError("ca45-latency.csv : colonne `classe` absente")
    out: dict[str, list[float]] = {}
    for r in rows:
        raw = (r.get("latence_exacte_s") or "").strip()
        try:
            v = float(raw)
        except ValueError:
            v = math.inf
        out.setdefault(r["classe"], []).append(v if math.isfinite(v) else math.inf)
    return out


def median_inf(values: list[float]) -> float:
    """Médiane où l'infini est une valeur ordinaire (plus grande que tout) ; liste vide : infini ; médiane entre un fini et un
    infini : infini (jamais une moyenne qui masque un essai sans image)."""
    if not values:
        return math.inf
    s = sorted(values)
    n = len(s)
    if n % 2:
        return s[n // 2]
    a, b = s[n // 2 - 1], s[n // 2]
    return math.inf if math.isinf(a) or math.isinf(b) else (a + b) / 2.0
