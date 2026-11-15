"""Analyse de `frames.csv` et `run.json` : statistiques et contrôles CA-10, 11, 14, 25/67, 80, 84, 85.

Seuils : spec 003 (§ 5.1, § 5.2, § 8.8). Les seuils sont des paramètres (valeurs par défaut citées), pour que chaque lot
applique les valeurs de son CA.
"""
from __future__ import annotations

import math

from .errors import ContractViolation
from .results import ALERT, FAIL, INFO, PASS, SKIP, Check, verdict
from .stats import median, percentile_nearest_rank

PLANETS_MAX_MS = 0.05           # CA-10 / CA-85
CPU_ACTIVE_MEDIAN_MS, CPU_ACTIVE_P99_MS = 1.0, 2.0   # CA-11 (sortie de T-E1)
CPU_ACTIVE_REF_MEDIAN_MS = 2.0  # CA-84 (scène de référence, proposition PO)
CPU_REGRESSION = 1.2            # § 5.2 : alerte au-delà de 1,2 x B
FPS_MIN, P99_MAX_MS = 60.0, 25.0  # CA-80
IMMEDIATE_FACTOR = 1.1          # CA-14
DECADE_LOW, DECADE_HIGH = 7, 26  # CA-10 : décades 10^7 à 10^26 m
MIN_DECADE_FRAMES = 2
MIN_WINDOW_S = 60.0             # CA-80 : 60 s de scène de référence


def select_window(frames: dict[str, list[float]], warmup_s: float) -> dict[str, list[float]]:
    """Retire `warmupS` du début (frames.csv contient la chauffe ; t_wall_s est relatif à la première frame)."""
    t = frames["t_wall_s"]
    idx = [i for i, x in enumerate(t) if x >= t[0] + warmup_s]
    if len(idx) < 2:
        raise ContractViolation("frames.csv: moins de 2 frames après la chauffe")
    return {k: [v[i] for i in idx] for k, v in frames.items()}


def frame_stats(frames: dict[str, list[float]]) -> dict:
    """fps médian, p99 et max du temps de frame (intervalle t_wall_s), CPU actif / attente / soumission, GPU, bornages."""
    t = frames["t_wall_s"]
    dt_ms = [(b - a) * 1000.0 for a, b in zip(t, t[1:])]
    gpu = sorted(c for c in frames if c.startswith("gpu_") and c.endswith("_ms") and c != "gpu_total_ms")
    return {
        "frames": len(t),
        "windowS": t[-1] - t[0],
        "fpsMedian": 1000.0 / median(dt_ms),
        "frameMsP99": percentile_nearest_rank(dt_ms, 0.99),
        "frameMsMax": max(dt_ms),
        "cpuActiveMsMedian": median(frames["cpu_active_ms"]),
        "cpuActiveMsP99": percentile_nearest_rank(frames["cpu_active_ms"], 0.99),
        "cpuWaitMsMedian": median(frames["cpu_wait_ms"]),
        "cpuFrameMsMedian": median(frames["cpu_frame_ms"]),
        "cpuSubmitMsMedian": median(frames["cpu_submit_ms"]),
        "gpuTotalMsMedian": median(frames["gpu_total_ms"]),
        "gpuPassMsMedian": {c[4:-3]: median(frames[c]) for c in gpu},
        "clampCount": int(sum(frames["sim_clamped"])),
        "altitudeMinM": min(frames["cam_altitude_m"]),
        "altitudeMaxM": max(frames["cam_altitude_m"]),
    }


def gpu_by_decade(frames: dict[str, list[float]]) -> dict[int, dict]:
    """Médianes GPU par passe et par décade d'altitude de la caméra : d = floor(log10 h), intervalle [10^d ; 10^(d+1)[ m."""
    groups: dict[int, list[int]] = {}
    for i, h in enumerate(frames["cam_altitude_m"]):
        if h > 0 and math.isfinite(h):
            groups.setdefault(math.floor(math.log10(h)), []).append(i)
    cols = sorted(c for c in frames if c.startswith("gpu_") and c.endswith("_ms"))
    return {d: {"frames": len(ix), **{c[4:-3]: median([frames[c][i] for i in ix]) for c in cols}}
            for d, ix in sorted(groups.items())}


def check_decades(decades: dict[int, dict], ca: str = "CA-10", min_decade: int = DECADE_LOW, max_decade: int = DECADE_HIGH,
                  max_ms: float = PLANETS_MAX_MS, pass_name: str = "planets") -> list[Check]:
    """CA-10 (min_decade 7) / CA-85 (min_decade 8) : médiane GPU de la passe planètes <= max_ms dans chaque décade
    [min_decade ; max_decade]. Une décade non parcourue est un FAIL (seuil non prouvé). Décades inférieures consignées."""
    out = []
    for d in range(min_decade, max_decade + 1):
        row = decades.get(d)
        name = f"passe {pass_name}, décade 10^{d} m"
        if row is None:
            out.append(Check(ca, name, FAIL, "décade non parcourue", f"<= {max_ms:g} ms"))
            continue
        if row["frames"] < MIN_DECADE_FRAMES:
            out.append(Check(ca, name, FAIL, f"{row['frames']} frame(s)", f">= {MIN_DECADE_FRAMES} frames pour être probant"))
            continue
        if pass_name not in row:
            out.append(Check(ca, name, FAIL, f"colonne gpu_{pass_name}_ms absente", f"<= {max_ms:g} ms"))
            continue
        out.append(Check(ca, f"passe {pass_name}, décade 10^{d} m", verdict(row[pass_name] <= max_ms),
                         f"{row[pass_name]:.4f} ms ({row['frames']} frames)", f"<= {max_ms:g} ms"))
    low = {d: r[pass_name] for d, r in decades.items() if d < min_decade and pass_name in r}
    if low:
        out.append(Check(ca, f"passe {pass_name}, décades inférieures (consigné)", INFO,
                         ", ".join(f"10^{d}: {v:.3f} ms" for d, v in sorted(low.items())), "sans seuil"))
    return out


def check_cpu_split(frames: dict[str, list[float]], tol_ms: float = 0.01) -> Check:
    """§ 5.2 : cpu_active_ms + cpu_wait_ms ne dépasse pas cpu_frame_ms (l'actif exclut les attentes, journalisées à part)."""
    over = sum(1 for a, w, f in zip(frames["cpu_active_ms"], frames["cpu_wait_ms"], frames["cpu_frame_ms"]) if a + w > f + tol_ms)
    return Check("§5.2", "cpu_active_ms + cpu_wait_ms <= cpu_frame_ms", verdict(over == 0), f"{over} frame(s) en défaut", "0")


def check_cpu_active(stats: dict, ca: str = "CA-11", median_max: float = CPU_ACTIVE_MEDIAN_MS,
                     p99_max: float | None = CPU_ACTIVE_P99_MS, base_b_ms: float | None = None) -> list[Check]:
    """Temps CPU actif du fil de rendu : médiane (et p99 si p99_max). Avec base B : alerte au-delà de 1,2 x B (§ 5.2)."""
    m, p = stats["cpuActiveMsMedian"], stats["cpuActiveMsP99"]
    out = [Check(ca, "temps CPU actif, médiane", verdict(m <= median_max), f"{m:.3f} ms", f"<= {median_max:g} ms")]
    if p99_max is not None:
        out.append(Check(ca, "temps CPU actif, p99", verdict(p <= p99_max), f"{p:.3f} ms", f"<= {p99_max:g} ms"))
    if base_b_ms is not None:
        ok = m <= CPU_REGRESSION * base_b_ms
        out.append(Check(ca, "non-régression contre la base B", INFO if ok else ALERT, f"{m:.3f} ms (B = {base_b_ms:.3f})",
                         f"<= {CPU_REGRESSION:g} x B", detail="" if ok else "hausse à justifier ou capture Tracy à la revue"))
    return out


def check_fps(stats: dict, ca: str = "CA-80", run: dict | None = None, min_window_s: float = MIN_WINDOW_S) -> list[Check]:
    """fps médian >= 60, p99 du temps de frame <= 25 ms, 0 bornage d'horloge ; temps GPU médian consigné ; la mesure
    couvre >= 60 s (fenêtre de frames.csv et durationS de run.json), sinon les seuils ne sont pas prouvés."""
    dur = run["durationS"] if run else None
    cover = [Check(ca, "fenêtre mesurée", verdict(stats["windowS"] >= min_window_s), f"{stats['windowS']:.1f} s", f">= {min_window_s:g} s"),
             Check(ca, "durationS de run.json", verdict(dur is not None and dur >= min_window_s),
                   "run.json non fourni" if dur is None else f"{dur:g} s", f">= {min_window_s:g} s")]
    return cover + [
        Check(ca, "fps médian", verdict(stats["fpsMedian"] >= FPS_MIN), f"{stats['fpsMedian']:.1f}", f">= {FPS_MIN:g}"),
        Check(ca, "p99 du temps de frame", verdict(stats["frameMsP99"] <= P99_MAX_MS), f"{stats['frameMsP99']:.2f} ms", f"<= {P99_MAX_MS:g} ms"),
        Check(ca, "bornages d'horloge", verdict(stats["clampCount"] == 0), str(stats["clampCount"]), "0"),
        Check(ca, "temps GPU médian (consigné)", INFO, f"{stats['gpuTotalMsMedian']:.3f} ms", "consigné"),
    ]


def check_presentation(run: dict, stats: dict, refresh_hz: float | None = None, refresh_source: str = "--refresh-hz") -> list[Check]:
    """CA-14 : mode demandé et obtenu dans run.json (repli journalisé, validé par contracts) ; en `immediate`,
    fps médian > 1,1 x fréquence de l'écran (refresh_hz fourni par l'appelant, jamais déduit ;
    refresh_source en indique la provenance : option ou run.json)."""
    req, got = run["presentModeRequested"], run["presentModeObtained"]
    out = [Check("CA-14", "mode de présentation demandé / obtenu", INFO, f"{req} / {got}", "journalisés",
                 detail=run.get("presentFallbackReason", ""))]
    if got == "immediate" and not (refresh_hz and refresh_hz > 0):
        out.append(Check("CA-14", "fps médian en immediate", FAIL, "fréquence de l'écran absente", "--refresh-hz > 0 ou displayRefreshHz de run.json",
                         detail="non prouvé : la comparaison à 1,1 x fréquence est impossible"))
    elif got == "immediate":
        lim = IMMEDIATE_FACTOR * refresh_hz
        out.append(Check("CA-14", "fps médian en immediate", verdict(stats["fpsMedian"] > lim), f"{stats['fpsMedian']:.1f}",
                         f"> {IMMEDIATE_FACTOR:g} x {refresh_hz:g} Hz = {lim:.1f}",
                         detail=f"fréquence de l'écran : {refresh_hz:g} Hz (source : {refresh_source})"))
    return out


def check_run_clean(run: dict, expect_profiling: bool = False) -> list[Check]:
    """Le build mesuré est celui qu'on croit : arbre propre (D5, pas de « -dirty »), profilage conforme (ADR-0017 point 6)."""
    return [
        Check("D5", "gitCommit sans « -dirty »", verdict(not run["gitCommit"].endswith("-dirty")), run["gitCommit"], "arbre propre"),
        Check("ADR-0017", "build avec/sans fonctionnalité profiling", verdict(run["profiling"] == expect_profiling),
              f"profiling={run['profiling']}", f"profiling={expect_profiling}"),
    ]


TEST_MASS_SET_KEY = "testMassSet"   # run.json (optionnel pour le contrat) : "Full" | "Sample" (ADR-0019 point 4)


def check_test_mass_set(run: dict | None, ca: str, enf: str = "") -> Check:
    """Mesure officielle (ENF-01, ENF-03, CA-26) : le jeu de masses-tests utilisé est consigné et doit être `Full`.
    `Sample` = FAIL ; champ absent (ou run.json non fourni) = FAIL « non prouvé » ; valeur inconnue = FAIL."""
    value = None if run is None else run.get(TEST_MASS_SET_KEY)
    where = f"{TEST_MASS_SET_KEY} de run.json"
    if run is None:
        return Check(ca, "jeu de masses-tests", FAIL, "run.json non fourni", "Full", enf, "non prouvé : aucun run.json")
    if value is None:
        return Check(ca, "jeu de masses-tests", FAIL, f"{where} absent", "Full", enf,
                     "non prouvé : l'application ne consigne pas le jeu chargé")
    if value == "Full":
        return Check(ca, "jeu de masses-tests", PASS, "Full", "Full", enf)
    if value == "Sample":
        return Check(ca, "jeu de masses-tests", FAIL, "Sample", "Full", enf,
                     "mesure officielle refusée : repli sur l'échantillon (ADR-0019 point 4)")
    return Check(ca, "jeu de masses-tests", FAIL, repr(value), "Full", enf, "valeur inconnue (attendu Full ou Sample)")


def check_run_kind(run: dict, ca: str, build: str | None, scenarios: tuple | None) -> list[Check]:
    """Le run mesuré est du bon type pour le CA : build et scénario (None dans `scenarios` = le produit, sans scénario)."""
    out = []
    if build is not None:
        out.append(Check(ca, "build du run", verdict(run["build"] == build), run["build"], build))
    if scenarios is not None:
        out.append(Check(ca, "scénario du run", verdict(run["scenario"] in scenarios), str(run["scenario"]),
                         " | ".join(str(s) for s in scenarios)))
    return out


def check_validation(run: dict, label: str = "", explicit: bool = False) -> list[Check]:
    """CA-67 : build debug exigé ; couche non demandée = SKIP (FAIL si le critère est demandé explicitement) ;
    couche demandée mais inactive = FAIL ; sinon 0 message de sévérité erreur."""
    v, tag = run["validation"], f" [{label}]" if label else ""
    if run["build"] != "debug":
        return [Check("CA-67", "build debug exigé" + tag, FAIL, run["build"], "debug", detail="validation mesurée sur le build debug")]
    if not v["requested"]:
        return [Check("CA-67", "validation demandée" + tag, FAIL if explicit else SKIP, "requested=false", "requested=true",
                      detail="non prouvé : couche de validation non demandée")]
    return [_validation_errors(run, tag)]


def _validation_errors(run: dict, tag: str) -> Check:
    v = run["validation"]
    if v["requested"] and not v["layerActive"]:
        return Check("CA-67", "couche de validation active" + tag, FAIL, "requested=true, layerActive=false", "layerActive=true",
                     detail="couche non chargée : 0 erreur n'aurait aucun sens")
    return Check("CA-67", "messages de validation de sévérité erreur" + tag, verdict(v["errors"] == 0),
                 f"{v['errors']} erreur(s), {v['warnings']} avertissement(s)", "0 erreur",
                 detail=str(v["firstMessages"][:2]) if v["errors"] else "")
