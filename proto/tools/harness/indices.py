"""Indices de décision (spec § 9) : IA, IT, IP, notes C1/C6/C7, scores recalculés, verdict, élimination.

Les notes non remplacées (C2, C3, C4, C5, C8, C9) sont celles de la grille de l'étude (etude-plateforme-native.md § 2.5,
colonnes R-W et C-V). Auto-vérification: mesures conformes à l'étude -> 85 / 76 (test).
"""
from __future__ import annotations

from dataclasses import dataclass, field

from .errors import HarnessError
from .results import FAIL, Check
from .stats import geometric_mean

WEIGHTS = {"C1": 20, "C2": 15, "C3": 10, "C4": 15, "C5": 10, "C6": 10, "C7": 5, "C8": 5, "C9": 10}
STUDY_NOTES = {  # (rs, cpp) ; C1, C6, C7 sont remplacées par les indices
    "C1": (5, 2), "C2": (3, 5), "C3": (4, 4), "C4": (5, 3), "C5": (4, 5), "C6": (5, 3), "C7": (4, 5), "C8": (5, 5), "C9": (3, 5),
}
ELIMINATORY = {"CA-01", "CA-02", "CA-03", "CA-04", "CA-05", "CA-10", "CA-11", "CA-13", "CA-14", "CA-15", "CA-16", "CA-20",
               "CA-22", "CA-23", "CA-24", "CA-25", "CA-26", "CA-29", "CA-30", "CA-31"}


def _pos(x: float, name: str) -> float:
    if not (x > 0.0):
        raise HarnessError(f"{name}: valeur strictement positive requise ({x})")
    return float(x)


def index_ia(totals_rs: dict, totals_cpp: dict) -> tuple[float, dict]:
    """Moyenne géométrique de (total cpp + 1) / (total rs + 1) sur 4 totaux des lots comparables."""
    def defects(t: dict) -> float:
        return t["defects_blocking"] + t["defects_major"] + t["crashes"]

    parts = {
        "buildsFailed": (totals_cpp["builds_failed"] + 1) / (totals_rs["builds_failed"] + 1),
        "defectsBlockingMajorCrashes": (defects(totals_cpp) + 1) / (defects(totals_rs) + 1),
        "tokens": (totals_cpp["tokens"] + 1) / (totals_rs["tokens"] + 1),
        "calls": (totals_cpp["calls"] + 1) / (totals_rs["calls"] + 1),
    }
    return geometric_mean(list(parts.values())), parts


def index_it(rs: dict, cpp: dict) -> tuple[float, dict]:
    """Moyenne géométrique de cpp / rs sur: build propre, build incrémental, durée de la suite de tests (secondes, médianes)."""
    parts = {k: _pos(cpp[k], f"cpp.{k}") / _pos(rs[k], f"rs.{k}") for k in ("cleanBuildS", "incrementalS", "testSuiteS")}
    return geometric_mean(list(parts.values())), parts


def index_ip(rs: dict, cpp: dict) -> tuple[float, dict]:
    """Moyenne géométrique de rs / cpp: débits (r1, bench mono-fil, bench 6 fils) et inverses des temps GPU et de soumission."""
    parts = {
        "yearsPerS_r1": _pos(rs["yearsPerS_r1"], "rs.r1") / _pos(cpp["yearsPerS_r1"], "cpp.r1"),
        "yearsPerS_bench": _pos(rs["yearsPerS_bench"], "rs.bench") / _pos(cpp["yearsPerS_bench"], "cpp.bench"),
        "yearsPerS_bench_6t": _pos(rs["yearsPerS_bench_6t"], "rs.6t") / _pos(cpp["yearsPerS_bench_6t"], "cpp.6t"),
        "invGpuMs": _pos(cpp["gpuMedianMs"], "cpp.gpu") / _pos(rs["gpuMedianMs"], "rs.gpu"),
        "invSubmitMs": _pos(cpp["submitMedianMs"], "cpp.submit") / _pos(rs["submitMedianMs"], "rs.submit"),
    }
    return geometric_mean(list(parts.values())), parts


def notes_c1(ia: float) -> tuple[int, int]:
    if ia >= 1.5:
        return 5, 2
    if ia >= 1.2:
        return 5, 3
    if ia > 1 / 1.2:
        return 4, 4
    if ia > 1 / 1.5:
        return 3, 5
    return 2, 5


def notes_c6(it: float) -> tuple[int, int]:
    if it >= 1 / 1.2:
        return 5, 3
    if it >= 1 / 2:
        return 4, 3
    return 3, 3


def notes_c7(ip: float) -> tuple[int, int]:
    if ip >= 1.1:
        return 5, 4
    if ip > 0.9:
        return 5, 5
    if ip > 0.75:
        return 4, 5
    return 3, 5


def scores(c1: tuple[int, int], c6: tuple[int, int], c7: tuple[int, int]) -> tuple[float, float]:
    notes = dict(STUDY_NOTES)
    notes.update({"C1": c1, "C6": c6, "C7": c7})
    rs = sum(notes[c][0] * w for c, w in WEIGHTS.items()) / 5
    cpp = sum(notes[c][1] * w for c, w in WEIGHTS.items()) / 5
    return rs, cpp


def verdict_from_scores(rs: float, cpp: float) -> str:
    if rs >= cpp + 5:
        return "Rust gagne"
    if cpp >= rs + 5:
        return "C++ gagne"
    return "Égalité (la recommandation de l'étude s'applique: Rust)"


def eliminatory_failures(checks: list[Check], variant: str) -> set[str]:
    """CA éliminatoires en échec. CA-29 ne concerne que rs."""
    out = {c.ca for c in checks if c.status == FAIL and c.ca in ELIMINATORY}
    if variant != "rs":
        out.discard("CA-29")
    return out


def elimination_outcome(fail_rs: set[str], fail_cpp: set[str]) -> tuple[str, str]:
    """(code, texte) selon § 9.1. code: 'both-pass' | 'rs' | 'cpp' | 'owner'."""
    if not fail_rs and not fail_cpp:
        return "both-pass", "Les deux variantes passent: départage § 9.2"
    if fail_rs == {"CA-29"} and not fail_cpp:
        return "owner", "Échec de CA-29 seul: Rust + wgpu non retenu tel quel; retour owner (C++ / Rust + ash sur étude / Rust + wgpu sans trappe)"
    if fail_rs and fail_cpp:
        return "owner", f"Les deux échouent (rs {sorted(fail_rs)}, cpp {sorted(fail_cpp)}): analyse solution-architect puis retour owner"
    return ("cpp", f"rs écarté ({sorted(fail_rs)}); cpp retenu") if fail_rs else ("rs", f"cpp écarté ({sorted(fail_cpp)}); rs retenu")


@dataclass
class Decision:
    elimination: tuple[str, str]
    ia: float | None = None
    it: float | None = None
    ip: float | None = None
    notes: dict = field(default_factory=dict)
    score_rs: float | None = None
    score_cpp: float | None = None
    verdict: str = ""
    parts: dict = field(default_factory=dict)


def decide(fail_rs: set[str], fail_cpp: set[str], totals_rs: dict, totals_cpp: dict, build_rs: dict, build_cpp: dict,
           perf_rs: dict, perf_cpp: dict) -> Decision:
    """Élimination (§ 9.1) puis, si les deux passent, indices et grille (§ 9.2, 9.3). Les indices sont calculés dans tous les cas (informatifs)."""
    code, text = elimination_outcome(fail_rs, fail_cpp)
    ia, pa = index_ia(totals_rs, totals_cpp)
    it, pt = index_it(build_rs, build_cpp)
    ip, pp = index_ip(perf_rs, perf_cpp)
    c1, c6, c7 = notes_c1(ia), notes_c6(it), notes_c7(ip)
    srs, scpp = scores(c1, c6, c7)
    verdict = verdict_from_scores(srs, scpp) if code == "both-pass" else f"{text} (scores indicatifs {srs:g} / {scpp:g})"
    return Decision((code, text), ia, it, ip, {"C1": c1, "C6": c6, "C7": c7}, srs, scpp, verdict,
                    {"IA": pa, "IT": pt, "IP": pp})
