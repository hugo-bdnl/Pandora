"""Comparaison d'états : contre la référence TS (CA-11, CA-12), contre Horizons (CA-10, TOL-01..06), cohérence des hachages."""
from __future__ import annotations

import math

from . import tolerances as T
from .errors import ContractViolation
from .results import ALERT, FAIL, INFO, PASS, Check, verdict
from .statehash import scene_gm, state_hash

JULIAN_YEAR_S = 365.25 * 86400.0


def _dist(a: list[float], b: list[float]) -> float:
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)))


def _by_id(sample: dict) -> dict[str, dict]:
    return {b["id"]: b for b in sample["bodies"]}


def position_errors_m(sample: dict, ref_sample: dict) -> dict[str, float]:
    """Écart de position par corps. Les instants doivent être identiques (sinon violation de contrat)."""
    if sample["tTdbS"] != ref_sample["tTdbS"]:
        raise ContractViolation(f"instants différents: {sample['tTdbS']!r} contre {ref_sample['tTdbS']!r}")
    a, b = _by_id(sample), _by_id(ref_sample)
    if list(a) != list(b):
        raise ContractViolation(f"corps différents: {list(a)} contre {list(b)}")
    return {k: _dist(a[k]["positionM"], b[k]["positionM"]) for k in a}


def sample_at_year(samples: list[dict], t0: float, year: float) -> dict:
    t = t0 + year * JULIAN_YEAR_S
    for s in samples:
        if s["tTdbS"] == t:
            return s
    raise ContractViolation(f"aucun échantillon à t = t0 + {year} an ({t!r}); utiliser --sample-years 1")


def check_vs_ts(run: dict, ts_ref: dict, t0_tdb_s: float) -> list[Check]:
    """CA-11 : écart max par corps à + 1 an (<= 1 m) et + 100 ans (<= 1 km, alerte si > 1 m), TOL-20."""
    out: list[Check] = []
    refs = {round((s["tTdbS"] - t0_tdb_s) / JULIAN_YEAR_S): s for s in ts_ref["samples"]}
    curve = []
    for rs in run["samples"]:
        yr = round((rs["tTdbS"] - t0_tdb_s) / JULIAN_YEAR_S)
        if yr in refs and abs(rs["tTdbS"] - refs[yr]["tTdbS"]) == 0:
            curve.append((yr, max(position_errors_m(rs, refs[yr]).values())))
    for year, limit, label in ((1, T.TOL20_POS_M_1Y, "+1 an"), (100, T.TOL20_POS_M_100Y, "+100 ans")):
        if year not in refs:
            out.append(Check("CA-11", f"écart position max vs TS {label}", FAIL, "", f"<= {limit:g} m", "TOL-20",
                             "référence TS sans cet instant"))
            continue
        try:
            errs = position_errors_m(sample_at_year(run["samples"], t0_tdb_s, year), refs[year])
        except ContractViolation as exc:
            out.append(Check("CA-11", f"écart position max vs TS {label}", FAIL, "", f"<= {limit:g} m", "TOL-20", str(exc)))
            continue
        worst = max(errs, key=errs.get)
        out.append(Check("CA-11", f"écart position max vs TS {label}", verdict(errs[worst] <= limit),
                         f"{errs[worst]:.6g} m ({worst})", f"<= {limit:g} m", "TOL-20",
                         data={"perBody": errs}))
        if year == 100 and limit >= errs[worst] > T.TOL20_POS_M_1Y:
            out.append(Check("CA-11", "alerte astrophysicist: écart > 1 m à +100 ans", ALERT,
                             f"{errs[worst]:.6g} m", "alerte > 1 m", "TOL-20", "revue astrophysicist, non éliminatoire"))
    if curve:
        yr, e = max(curve, key=lambda c: c[1])
        out.append(Check("CA-11", "écart max sur toute la courbe annuelle (informatif)", INFO, f"{e:.6g} m (an {yr})"))
    return out


def check_cost_vs_ts(run: dict, ts_ref: dict, years: float, rel: float = 0.05) -> list[Check]:
    """CA-12 : pas par an et itérations moyennes à +-5 % du TS (informatif ; hors bornes -> ALERT, revue astrophysicist)."""
    out = []
    for name, got, ref in (("pas par an", run["stepCount"] / years, ts_ref["stepsPerYearMean"]),
                           ("itérations moyennes", run["meanIterations"], ts_ref["meanIterations"])):
        dev = got / ref - 1.0
        out.append(Check("CA-12", name, INFO if abs(dev) <= rel else ALERT, f"{got:.6g} (TS {ref:.6g}, {dev:+.2%})",
                         f"+-{rel:.0%}", "", "" if abs(dev) <= rel else "hors bornes: revue astrophysicist"))
    return out


def check_hashes(run: dict, scene: dict) -> Check:
    """Cohérence interne : stateSha256 de chaque échantillon = D7 recalculé depuis les corps publiés."""
    gm = scene_gm(scene)
    bad = []
    for i, s in enumerate(run["samples"] + [run["final"]]):
        try:
            h = state_hash(s["tTdbS"], s["bodies"], gm)
        except ContractViolation as exc:
            return Check("D7", "hachage d'état", FAIL, "", "D7", "", str(exc))
        if h != s["stateSha256"]:
            bad.append(i)
    return Check("D7", "stateSha256 = SHA-256 recalculé (D7)", verdict(not bad),
                 f"{len(bad)} échantillon(s) incohérent(s)" if bad else "tous cohérents", "égalité", "",
                 f"indices {bad[:5]}" if bad else "")


def check_vs_horizons(sample: dict, fixture: dict, span: str = "1y") -> list[Check]:
    """CA-10 (Horizons) : écart de position barycentrique max par groupe de corps, TOL-01..06 (colonne `span`)."""
    sim = _by_id(sample)
    groups: dict[str, list[tuple[str, float]]] = {}
    for hb in fixture["bodies"]:
        sid = hb["id"].removesuffix("-system")
        if sid not in sim:
            return [Check("CA-10", "Horizons", FAIL, "", "", "", f"corps {sid} absent de la sortie")]
        ref = [x * 1000.0 for x in hb["positionKm"]]  # km -> m, une multiplication
        err_km = _dist(sim[sid]["positionM"], ref) / 1000.0
        tol, _ = T.horizons_limit_km(sid, span)
        groups.setdefault(tol, []).append((sid, err_km))
    out = []
    for tol in sorted(groups):
        worst_id, worst = max(groups[tol], key=lambda p: p[1])
        limit = T.HORIZONS_KM[tol][T.HORIZONS_COL[span]]
        out.append(Check("CA-10", f"Horizons {span} {', '.join(i for i, _ in groups[tol])}", verdict(worst <= limit),
                         f"{worst:.6g} km ({worst_id})", f"<= {limit:g} km", tol))
    return out


def compare_hash_series(a: list[dict], b: list[dict]) -> tuple[bool, str]:
    """Deux séries d'échantillons : mêmes instants et mêmes hachages à chaque indice."""
    if len(a) != len(b):
        return False, f"{len(a)} échantillons contre {len(b)}"
    for i, (x, y) in enumerate(zip(a, b)):
        if x["tTdbS"] != y["tTdbS"] or x["stateSha256"] != y["stateSha256"]:
            return False, f"premier écart à l'échantillon {i} (t={x['tTdbS']})"
    return True, f"{len(a)} échantillons identiques"
