"""Analyse des passes de mesure du produit et de `lab` (pur, testé) : CA-80, CA-84, CA-85, et le volet Q3 de CA-03.

Réutilise `harness.analysis` (statistiques, décades, contrôles de build). Seuils : spec 003 § 5.1, § 5.2, § 8.8 ;
exigences ENF-01, ENF-05, ENF-20 (exigences.md). Écart au harnais : `run.json` du produit porte `durationS` = 0 (pas de
scénario), donc le contrôle « durationS >= 60 » de `analysis.check_fps` ne s'applique pas ; la fenêtre mesurée de
`frames.csv` (après chauffe) fait foi.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from pathlib import Path

from harness import analysis, apprun, contracts
from harness.results import ALERT, FAIL, INFO, PASS, Check, verdict
from harness.stats import median

JULIAN_YEAR_S = 31_557_600.0          # année julienne (86 400 s x 365,25)
WARMUP_S = 10.0                       # spec 002 § 7.1 : 10 s de chauffe exclues
MIN_WINDOW_S = 60.0                   # CA-80 : 60 s de scène de référence
FRAME_LIMIT_MS = 25.0                 # ENF-20 : aucune frame > 25 ms imputable à la physique
RATE_MIN_YEARS_PER_S = 0.999          # ENF-05 : >= 1 an/s ; 0,1 % de marge d'arrondi des bornes de la fenêtre
BASE_B_MS = 0.156                     # § 5.2 : base B (T-E1, measurements/t-e1/official/summary.md)
PRODUCT_DECADE_LOW, PRODUCT_DECADE_HIGH = 8, 16   # CA-85 : 10^8 m jusqu'à 10^5 au = 1,5e16 m (EF-09b), limite du produit
LAB_DECADE_HIGH = 25                  # `lab path` parcourt [10^0 ; 10^26[ ; la décade 10^26 n'est pas parcourue (décision T-E1)
RANGE_MIN_TDB_S, RANGE_MAX_TDB_S = -757_425_600.0, 2_429_870_400.0   # plage D42 : 1976-01-01 à 2076-12-31 (crates/data/src/initial.rs, world/src/time.rs)
EXPECTED_RESOLUTION = [1920, 1080]    # ENF-01 : 1080p
DEFAULT_PRESENT_MODE = "fifo"         # mode par défaut du produit (cli.rs)


@dataclass(frozen=True)
class PassResult:
    """Une passe analysée (fenêtre après chauffe)."""

    label: str
    run: dict
    stats: dict
    years_per_s: float
    long_frames: int            # frames dont l'intervalle dépasse FRAME_LIMIT_MS
    decades: dict[int, dict]
    split_check: Check          # cpu_active + cpu_wait <= cpu_frame
    sim_start_tdb_s: float | None = None   # instant simulé de la première et de la dernière image de la fenêtre
    sim_end_tdb_s: float | None = None
    stale_frames: int | None = None        # images `sim_stale` de la fenêtre ; None : colonne absente (anciennes sorties)


def years_per_s(frames: dict[str, list[float]]) -> float:
    """Débit physique présenté (ENF-05) : temps simulé avancé / temps mural, en années juliennes par seconde."""
    t, sim = frames["t_wall_s"], frames["sim_t_tdb_s"]
    wall = t[-1] - t[0]
    if wall <= 0:
        return 0.0
    return (sim[-1] - sim[0]) / wall / JULIAN_YEAR_S


def frames_over(frames: dict[str, list[float]], limit_ms: float = FRAME_LIMIT_MS) -> int:
    """Nombre d'intervalles de frame strictement supérieurs à `limit_ms`."""
    t = frames["t_wall_s"]
    return sum(1 for a, b in zip(t, t[1:]) if (b - a) * 1000.0 > limit_ms)


def stale_in_window(frames_csv: str | Path, warmup_s: float) -> int | None:
    """Nombre d'images `sim_stale` (= 1 : l'image affiche un instant différent de l'instant voulu) dans la fenêtre mesurée (même
    coupe que `analysis.select_window`). None si la colonne est absente : les sorties d'avant son ajout restent lisibles."""
    header, rows = contracts.read_csv(frames_csv)
    if "sim_stale" not in header:
        return None
    t0 = float(rows[0]["t_wall_s"])
    flags = [(r.get("sim_stale") or "").strip().lower() for r in rows if float(r["t_wall_s"]) >= t0 + warmup_s]
    bad = [f for f in flags if f not in ("0", "1", "true", "false")]
    if bad:
        raise contracts.ContractViolation(f"frames.csv: sim_stale invalide ({bad[0]!r})")
    return sum(1 for f in flags if f in ("1", "true"))


def analyze_pass(out_dir: str | Path, label: str, warmup_s: float = WARMUP_S) -> PassResult:
    run, frames = contracts.load_outputs(out_dir)
    win = analysis.select_window(frames, warmup_s)
    sim = win["sim_t_tdb_s"]
    return PassResult(label, run, analysis.frame_stats(win), years_per_s(win), frames_over(win),
                      analysis.gpu_by_decade(win), analysis.check_cpu_split(win), sim[0], sim[-1],
                      stale_in_window(Path(out_dir) / "frames.csv", warmup_s))


def _median_of(passes: list[PassResult], key: str) -> float:
    return median([p.stats[key] for p in passes])


def _per_pass(passes: list[PassResult], fmt) -> str:
    return ", ".join(fmt(p) for p in passes)


def stability_checks(ca: str, passes: list[PassResult], expect_profiling: bool, expect_build: str = "release") -> list[Check]:
    """Le build mesuré est celui qu'on croit, sur chaque passe : arbre propre, profilage, release, 1080p, jeu Full."""
    out: list[Check] = []
    for p in passes:
        tag = f"[{p.label}] "
        out += [replace(c, ca=ca, name=tag + c.name) for c in analysis.check_run_clean(p.run, expect_profiling)]
        out.append(Check(ca, tag + "build", verdict(p.run["build"] == expect_build), p.run["build"], expect_build))
        out.append(Check(ca, tag + "résolution", verdict(list(p.run["resolution"]) == EXPECTED_RESOLUTION),
                         "x".join(map(str, p.run["resolution"])), "1920x1080", "ENF-01"))
        out.append(replace(analysis.check_test_mass_set(p.run, ca, "ENF-01"), name=tag + "jeu de masses-tests"))
    return out


def ca80_checks(passes: list[PassResult], min_passes: int = 3, min_window_s: float = MIN_WINDOW_S) -> list[Check]:
    """CA-80 : ENF-01, ENF-05, ENF-20 simultanés ; statistiques par passe, médiane des passes (spec 003 § 8)."""
    ca = "CA-80"
    n = len(passes)
    fps = [p.stats["fpsMedian"] for p in passes]
    p99 = [p.stats["frameMsP99"] for p in passes]
    rate = [p.years_per_s for p in passes]
    out = [
        Check(ca, "nombre de passes", verdict(n >= min_passes), str(n), f">= {min_passes}", "spec 003 § 8 : 3 passes"),
        Check(ca, "fenêtre mesurée par passe (après chauffe)", verdict(all(p.stats["windowS"] >= min_window_s for p in passes)),
              _per_pass(passes, lambda p: f"{p.stats['windowS']:.1f} s"), f">= {min_window_s:g} s",
              detail="`durationS` de run.json vaut 0 pour le produit (pas de scénario) : fenêtre de frames.csv"),
        Check(ca, "fps médian (médiane des passes)", verdict(median(fps) >= analysis.FPS_MIN), f"{median(fps):.1f}",
              f">= {analysis.FPS_MIN:g}", "ENF-01", _per_pass(passes, lambda p: f"{p.stats['fpsMedian']:.1f}")),
        Check(ca, "p99 du temps de frame (médiane des passes)", verdict(median(p99) <= analysis.P99_MAX_MS), f"{median(p99):.2f} ms",
              f"<= {analysis.P99_MAX_MS:g} ms", "ENF-01", _per_pass(passes, lambda p: f"{p.stats['frameMsP99']:.2f} ms")),
        Check(ca, "bornages d'horloge (toutes les passes)", verdict(all(p.stats["clampCount"] == 0 for p in passes)),
              _per_pass(passes, lambda p: f"{p.stats['clampCount']} / {p.stats['frames']} frames"), "0", "spec 003 CA-80"),
        Check(ca, "débit physique (médiane des passes)", verdict(median(rate) >= RATE_MIN_YEARS_PER_S),
              f"{median(rate):.3f} an/s", f">= {RATE_MIN_YEARS_PER_S:g} an/s", "ENF-05",
              _per_pass(passes, lambda p: f"{p.years_per_s:.3f}") + " ; un clic manqué sur le cran 1 an/s échoue ici"),
        long_frames_check(ca, passes),
        Check(ca, "temps GPU médian (consigné)", INFO, f"{_median_of(passes, 'gpuTotalMsMedian'):.3f} ms", "consigné"),
        Check(ca, "mode de présentation (défaut du produit)",
              verdict(all(p.run["presentModeRequested"] == DEFAULT_PRESENT_MODE for p in passes)),
              ", ".join(sorted({f"{p.run['presentModeRequested']} -> {p.run['presentModeObtained']}" for p in passes})),
              f"{DEFAULT_PRESENT_MODE} demandé"),
    ]
    out += [stale_frames_check(ca, passes)]
    out += [c for c in [range_check(ca, passes)] if c is not None]
    return out + [p.split_check for p in passes if p.split_check.status == FAIL]


def _year(tdb_s: float) -> str:
    return f"{2000.0 + tdb_s / JULIAN_YEAR_S:.1f}"


def range_check(ca: str, passes: list[PassResult]) -> Check | None:
    """La fenêtre de mesure à 1 an/s tient entièrement dans la plage de simulation (D42) : sinon l'horloge se fige à la borne
    (campagne officielle n° 1 : départ 2026-01-01, borne atteinte à 52,85 s, débit 0,605 an/s). None si les instants manquent."""
    known = [p for p in passes if p.sim_start_tdb_s is not None and p.sim_end_tdb_s is not None]
    if not known:
        return None
    ok = all(RANGE_MIN_TDB_S <= p.sim_start_tdb_s and p.sim_end_tdb_s < RANGE_MAX_TDB_S for p in known)
    per = _per_pass(known, lambda p: f"{_year(p.sim_start_tdb_s)} à {_year(p.sim_end_tdb_s)}")
    return Check(ca, "fenêtre mesurée dans la plage de simulation (années, par passe)", verdict(ok), per, "[1976,0 ; 2076,99[", "D42",
                 "scène : saut de date avant le cran 1 an/s (tools/q3/gestures.py) ; hors plage, l'horloge borne et le débit chute")


def stale_frames_check(ca: str, passes: list[PassResult]) -> Check:
    """Part des images `sim_stale` de la fenêtre : consignée (INFO), aucun seuil. « colonne absente » pour les anciennes sorties."""
    def one(p: PassResult) -> str:
        if p.stale_frames is None:
            return "colonne absente"
        n = p.stats["frames"]
        return f"{p.stale_frames} / {n} ({100.0 * p.stale_frames / n:.2f} %)" if n else f"{p.stale_frames} / 0"
    return Check(ca, "images sim_stale (consigné, aucun seuil)", INFO, _per_pass(passes, one), "consigné",
                 detail="sim_stale = 1 : l'image affiche un instant différent de l'instant voulu ; seuil à décider par l'owner")


def long_frames_check(ca: str, passes: list[PassResult]) -> Check:
    total = sum(p.long_frames for p in passes)
    if total == 0:
        return Check(ca, "frames > 25 ms (toutes les passes)", PASS, "0", "0", "ENF-20",
                     "aucune frame longue : rien à imputer à la physique")
    return Check(ca, "frames > 25 ms (toutes les passes)", ALERT, ", ".join(str(p.long_frames) for p in passes),
                 "0 imputable à la physique", "ENF-20",
                 "attribution à faire : trace Tracy de l'étape ca80-tracy (aucune zone Tracy sur le fil de la physique : "
                 "à examiner à la main, décision de l'orchestrateur)")


def ca84_product_checks(passes: list[PassResult]) -> list[Check]:
    """CA-84 (produit) : médiane du CPU actif du fil de rendu <= 2,0 ms ; p99 consigné."""
    stats = {"cpuActiveMsMedian": _median_of(passes, "cpuActiveMsMedian"), "cpuActiveMsP99": _median_of(passes, "cpuActiveMsP99")}
    per_pass = ", ".join(f"{p.stats['cpuActiveMsMedian']:.3f}" for p in passes) + " ms par passe"
    out = [replace(c, name="[produit] " + c.name + " (médiane des passes)", detail=per_pass)
           for c in analysis.check_cpu_active(stats, "CA-84", analysis.CPU_ACTIVE_REF_MEDIAN_MS, None)]
    out.append(Check("CA-84", "[produit] temps CPU actif, p99 (consigné)", INFO, f"{stats['cpuActiveMsP99']:.3f} ms", "consigné"))
    return out


def merge_decades(passes: list[PassResult]) -> dict[int, dict]:
    """Médiane, d'une passe à l'autre, de la médiane GPU par décade ; `frames` = minimum sur les passes (prudent) ;
    une décade absente d'une passe est absente du résultat (FAIL « non parcourue » : seuil non prouvé)."""
    if not passes:
        return {}
    common = set.intersection(*[set(p.decades) for p in passes])
    merged: dict[int, dict] = {}
    for d in sorted(common):
        rows = [p.decades[d] for p in passes]
        cols = set.intersection(*[set(r) for r in rows]) - {"frames"}
        merged[d] = {"frames": min(r["frames"] for r in rows), **{c: median([r[c] for r in rows]) for c in cols}}
    return merged


def ca85_checks(passes: list[PassResult], low: int, high: int, prefix: str) -> list[Check]:
    return [replace(c, name=f"{prefix} {c.name}") for c in analysis.check_decades(merge_decades(passes), "CA-85", low, high)]


PRODUCT_CA85_NOTE = ("consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; "
                     "cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path`")


def ca85_product_info(passes: list[PassResult], low: int, high: int) -> list[Check]:
    """Passe planètes du produit par décade : mêmes valeurs que `ca85_checks`, mais en INFO. Le verdict de CA-85 ne dépend que
    du `path` ; ces lignes restent consignées (une décade « non parcourue » ou au-dessus de 0,05 ms n'y est jamais un FAIL)."""
    out = []
    for c in analysis.check_decades(merge_decades(passes), "CA-85", low, high):
        shown = c.measured if c.status == PASS else f"{c.measured} ({c.status})"
        out.append(replace(c, name=f"[produit] {c.name} (consigné)", status=INFO, measured=shown, detail=PRODUCT_CA85_NOTE))
    return out


def ca84_path_check(passes: list[PassResult], base_b_ms: float = BASE_B_MS) -> Check:
    """CA-84 : `path` <= 1,2 x B ou hausse justifiée consignée (§ 5.2) : au-delà, ALERT (non éliminatoire)."""
    m = _median_of(passes, "cpuActiveMsMedian")
    lim = analysis.CPU_REGRESSION * base_b_ms
    return Check("CA-84", "[lab path] CPU actif, médiane contre 1,2 x B", PASS if m <= lim else ALERT, f"{m:.3f} ms",
                 f"<= {lim:.3f} ms (B = {base_b_ms:g} ms)", "spec 003 § 5.2",
                 "" if m <= lim else "hausse à justifier (D30b) ; B mise à jour par l'orchestrateur")


def process_checks(ca: str, label: str, run: apprun.AppRun, require_clean_stderr: bool = True) -> list[Check]:
    """Volet Q3 de CA-03 et sortie propre : marqueurs une fois, code 0, aucun stderr (ni panique)."""
    out = [replace(c, ca=ca, name=f"[{label}] {c.name}") for c in apprun.check_markers(run, ca)]
    if require_clean_stderr:
        err = run.stderr.strip()
        out.append(Check("CA-03", f"[{label}] stderr vide (aucune panique)", verdict(not err), "vide" if not err else "non vide",
                         "vide", detail=err[-200:]))
    return out
