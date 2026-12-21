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
BASE_B_MS = 0.369                     # § 5.2 : base B, mise à jour 2026-11-20 (hausse R2 justifiée, D30b) :
                                      # measurements/q3/official-n3-6110994/attribution.md ; T-E1 : 0,156 ms
PRODUCT_DECADE_LOW, PRODUCT_DECADE_HIGH = 8, 16   # CA-85 : 10^8 m jusqu'à 10^5 au = 1,5e16 m (EF-09b), limite du produit
LAB_DECADE_HIGH = 25                  # `lab path` parcourt [10^0 ; 10^26[ ; la décade 10^26 n'est pas parcourue (décision T-E1)
RANGE_MIN_TDB_S, RANGE_MAX_TDB_S = -757_425_600.0, 2_429_870_400.0   # plage D42 : 1976-01-01 à 2076-12-31 (crates/data/src/initial.rs, world/src/time.rs)
JUMP_MIN_S = 0.25 * JULIAN_YEAR_S     # |écart de sim_t_tdb_s| entre deux images au-delà duquel c'est une discontinuité (saut ou recul de
                                      # date) ; la gigue observée d'une image à l'autre reste sous 2,6e6 s (~0,08 an), à 1 an/s
CRAN_ACTIVE_MIN_S_PER_S = 10.0        # horloge affichée plus rapide que 10 s/s : le cran 1 an/s est actif. Cran non pris : l'horloge cible court à
                                      # 1 s/s (campagne 4c n° 1 : 0,99999 à 1,00002 s/s sur 7 passes) ; un monde en retard, cran actif, reste au-dessus
                                      # de 10^5 s/s (scène de charge : 5,6e6 s/s)
CRAN_MEDIAN_HALF = 4                 # demi-largeur (images) de la médiane qui borne chaque fenêtre
CRAN_PROBE_S = 0.5                    # durée de chacune des deux fenêtres consécutives qui détectent le changement de vitesse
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
    jumps: int = 0                         # discontinuités de date trouvées dans la fenêtre après chauffe (saut ou recul)
    trimmed_s: float = 0.0                 # durée retirée du début de la fenêtre (jusqu'à la dernière discontinuité)
    cran_wall_s: float | None = None       # instant (s après la première image) où l'horloge affichée passe au-dessus de CRAN_ACTIVE_MIN_S_PER_S ;
                                           # None : aucun changement de vitesse vu après la dernière discontinuité (cran non pris)


def years_per_s(frames: dict[str, list[float]]) -> float:
    """Débit physique présenté (ENF-05) : pente, par moindres carrés, du temps simulé affiché contre le temps mural, en
    années juliennes par seconde. La pente, et non l'écart entre première et dernière image, rend le débit insensible
    au retard ponctuel d'une image de bord (image périmée : jusqu'à ~25 j de retard, soit 0,1 % sur 60 s, la marge du seuil)."""
    t, sim = frames["t_wall_s"], frames["sim_t_tdb_s"]
    n = len(t)
    if n < 2 or t[-1] - t[0] <= 0:
        return 0.0
    t_mean, s_mean = sum(t) / n, sum(sim) / n
    var = sum((x - t_mean) ** 2 for x in t)
    if var <= 0:
        return 0.0
    cov = sum((x - t_mean) * (y - s_mean) for x, y in zip(t, sim))
    return cov / var / JULIAN_YEAR_S


def last_discontinuity(sim: list[float], limit_s: float = JUMP_MIN_S) -> tuple[int, int | None]:
    """(nombre de discontinuités, indice de la première image qui suit la dernière). Une discontinuité est un écart
    |sim[i] - sim[i-1]| > limit_s, dans les deux sens (saut de date ou recul) ; la gigue sub-annuelle n'en est pas une."""
    idx = [i for i in range(1, len(sim)) if abs(sim[i] - sim[i - 1]) > limit_s]
    return len(idx), (idx[-1] if idx else None)


def speed_step_index(t: list[float], sim: list[float], start: int = 0, min_rate: float = CRAN_ACTIVE_MIN_S_PER_S,
                     span_s: float = CRAN_PROBE_S) -> int | None:
    """Indice de la première image à partir de laquelle l'horloge affichée court à plus de `min_rate` s/s, ou None. Deux fenêtres
    consécutives de `span_s` doivent toutes deux dépasser `min_rate`, et chaque borne est la médiane de 9 images voisines : une image
    isolée à l'instant décalé (jusqu'à 2,6e6 s d'écart, D93 ; 1e5 s sur la trace synthétique des tests) ne déclenche rien. L'indice est celui du
    début de la première fenêtre, au plus `span_s` avant le clic réel."""
    n = len(t)

    def at(k: int) -> float:
        return median(sim[max(0, k - CRAN_MEDIAN_HALF):k + CRAN_MEDIAN_HALF + 1])

    def end_of(i: int, from_j: int) -> int:
        j = max(i, from_j)
        while j < n and t[j] - t[i] < span_s:
            j += 1
        return j

    j1 = j2 = start
    for i in range(start, n):
        j1 = end_of(i, j1)
        if j1 >= n:
            return None
        j2 = end_of(j1, j2)
        if j2 >= n:
            return None
        s0, s1, s2 = at(i), at(j1), at(j2)
        if (s1 - s0) / (t[j1] - t[i]) > min_rate and (s2 - s1) / (t[j2] - t[j1]) > min_rate:
            return i
    return None


def frames_over(frames: dict[str, list[float]], limit_ms: float = FRAME_LIMIT_MS) -> int:
    """Nombre d'intervalles de frame strictement supérieurs à `limit_ms`."""
    t = frames["t_wall_s"]
    return sum(1 for a, b in zip(t, t[1:]) if (b - a) * 1000.0 > limit_ms)


def stale_in_window(frames_csv: str | Path, warmup_s: float, from_wall_s: float | None = None) -> int | None:
    """Nombre d'images `sim_stale` (= 1 : l'image affiche un instant différent de l'instant voulu) dans la fenêtre mesurée (même
    coupe que `analysis.select_window`, puis `from_wall_s` : début après la dernière discontinuité). None si la colonne est absente : les sorties d'avant son ajout restent lisibles."""
    header, rows = contracts.read_csv(frames_csv)
    if "sim_stale" not in header:
        return None
    t0 = float(rows[0]["t_wall_s"])
    start = t0 + warmup_s if from_wall_s is None else max(t0 + warmup_s, from_wall_s)
    flags = [(r.get("sim_stale") or "").strip().lower() for r in rows if float(r["t_wall_s"]) >= start]
    bad = [f for f in flags if f not in ("0", "1", "true", "false")]
    if bad:
        raise contracts.ContractViolation(f"frames.csv: sim_stale invalide ({bad[0]!r})")
    return sum(1 for f in flags if f in ("1", "true"))


def analyze_pass(out_dir: str | Path, label: str, warmup_s: float = WARMUP_S, cran_warmup_s: float | None = None) -> PassResult:
    """Passe analysée. La fenêtre commence après la chauffe ET après la dernière discontinuité de `sim_t_tdb_s` (saut de date de la
    scène) : le débit et la plage ne portent que sur la portion continue. Le nombre de discontinuités et la durée retirée sont
    conservés (`jumps`, `trimmed_s`) pour que `ca80_checks` les signale ; rien n'est retiré en silence.

    `cran_warmup_s` (passes pilotées par la scène, qui sélectionnent le cran 1 an/s par un clic) : la fenêtre commence aussi
    `cran_warmup_s` après le changement de vitesse observé dans `frames.csv` (`speed_step_index`), pour ne pas mêler la chauffe à
    1 s/s au débit. Cran jamais vu : la fenêtre n'est pas coupée, `cran_wall_s` reste None et `cran_active` rend faux (passe invalide)."""
    run, frames = contracts.load_outputs(out_dir)
    t_all, sim_all = frames["t_wall_s"], frames["sim_t_tdb_s"]
    _, after_jump = last_discontinuity(sim_all)
    step = speed_step_index(t_all, sim_all, after_jump or 0)
    cran_wall_s = None if step is None else t_all[step]
    win = analysis.select_window(frames, warmup_s)
    jumps, first = last_discontinuity(win["sim_t_tdb_s"])
    trimmed_s, from_wall = 0.0, None
    if first is not None:
        from_wall = win["t_wall_s"][first]
        trimmed_s = from_wall - win["t_wall_s"][0]
        if len(win["t_wall_s"]) - first < 2:
            raise contracts.ContractViolation("frames.csv: moins de 2 frames après la dernière discontinuité de date")
        win = {k: v[first:] for k, v in win.items()}
    if cran_warmup_s is not None and cran_wall_s is not None and cran_wall_s + cran_warmup_s > win["t_wall_s"][0]:
        from_wall = cran_wall_s + cran_warmup_s
        keep = [i for i, x in enumerate(win["t_wall_s"]) if x >= from_wall]
        if len(keep) < 2:
            raise contracts.ContractViolation("frames.csv: moins de 2 frames après le changement de vitesse et sa chauffe")
        win = {k: [v[i] for i in keep] for k, v in win.items()}
    sim = win["sim_t_tdb_s"]
    return PassResult(label, run, analysis.frame_stats(win), years_per_s(win), frames_over(win),
                      analysis.gpu_by_decade(win), analysis.check_cpu_split(win), sim[0], sim[-1],
                      stale_in_window(Path(out_dir) / "frames.csv", warmup_s, from_wall), jumps, trimmed_s, cran_wall_s)


def cran_active(p: PassResult) -> bool:
    """Le cran 1 an/s a pris effet : un changement de vitesse est vu ET l'horloge de la fenêtre court à plus de CRAN_ACTIVE_MIN_S_PER_S.
    Faux : l'horloge cible reste à 1 s/s, le geste a raté et la passe est INVALIDE pour tout CA qu'elle sert. Un cran actif avec un monde
    en retard (débit sous 1 an/s) est vrai ici : c'est un FAIL réel d'ENF-05, jugé par le contrôle du débit."""
    return p.cran_wall_s is not None and p.years_per_s * JULIAN_YEAR_S > CRAN_ACTIVE_MIN_S_PER_S


INVALIDATES = "invalidates"     # clé de `Check.data` : un FAIL de ce contrôle rend la passe, donc le CA, INVALIDE (`q3.summary`)


def cran_checks(cas: list[str], passes: list[PassResult]) -> list[Check]:
    """Contrôle bloquant de validité, un par CA servi par les passes pilotées : le cran 1 an/s est actif sur CHAQUE passe. Sans lui, la
    physique tourne presque à l'arrêt et tout ce que la passe mesure (fps, CPU actif, mémoire) est sans valeur : le FAIL rend le CA
    INVALIDE (verdict propre, jamais un PASS sur une passe ratée). Distinct d'un monde en retard : cran actif et débit < 1 an/s est un FAIL
    réel d'ENF-05, jugé par le contrôle de débit, pas ici."""
    def one(p: PassResult) -> str:
        rate = p.years_per_s * JULIAN_YEAR_S
        if p.cran_wall_s is None:
            return f"{p.label} : AUCUN changement de vitesse (horloge {rate:.3g} s/s)"
        late = " (monde en retard sur 1 an/s : débit " + f"{p.years_per_s:.3f} an/s)" if p.years_per_s < RATE_MIN_YEARS_PER_S else ""
        return f"{p.label} : cran pris à {p.cran_wall_s:.1f} s, horloge {rate:.3g} s/s{late}" if cran_active(p) else \
            f"{p.label} : changement de vitesse à {p.cran_wall_s:.1f} s mais horloge {rate:.3g} s/s dans la fenêtre"
    ok = bool(passes) and all(cran_active(p) for p in passes)
    detail = ("" if ok else "PASSE INVALIDE : le cran 1 an/s n'est pas actif (geste raté : clic perdu pendant le saut de date ?), la physique tourne à "
              "1 s/s ; tout ce que cette passe mesure est sans valeur. À rejouer après correction du geste (tools/q3/gestures.py).")
    return [Check(ca, "cran 1 an/s actif sur chaque passe (validité de la passe)", verdict(ok),
                  "; ".join(one(p) for p in passes) or "aucune passe", f"horloge > {CRAN_ACTIVE_MIN_S_PER_S:g} s/s après le geste",
                  "validité", detail, {INVALIDATES: True}) for ca in cas]


def _median_of(passes: list[PassResult], key: str) -> float:
    return median([p.stats[key] for p in passes])


def _per_pass(passes: list[PassResult], fmt) -> str:
    return ", ".join(fmt(p) for p in passes)


def stability_checks(ca: str, passes: list[PassResult], expect_profiling: bool, expect_build: str = "release",
                     check_set: bool = True) -> list[Check]:
    """Le build mesuré est celui qu'on croit, sur chaque passe : arbre propre, profilage, release, 1080p, jeu Full.
    `check_set=False` : scène de charge (`--load-scene`), dont les masses-tests sont synthétiques, sans jeu `Full` ni `Sample`."""
    out: list[Check] = []
    for p in passes:
        tag = f"[{p.label}] "
        out += [replace(c, ca=ca, name=tag + c.name) for c in analysis.check_run_clean(p.run, expect_profiling)]
        out.append(Check(ca, tag + "build", verdict(p.run["build"] == expect_build), p.run["build"], expect_build))
        out.append(Check(ca, tag + "résolution", verdict(list(p.run["resolution"]) == EXPECTED_RESOLUTION),
                         "x".join(map(str, p.run["resolution"])), "1920x1080", "ENF-01"))
        if check_set:
            out.append(replace(analysis.check_test_mass_set(p.run, ca, "ENF-01"), name=tag + "jeu de masses-tests"))
    return out


# ENF-26 / CA-83 / CA-158 : scène de charge chargée par le crochet du produit (`pandora --load-scene`, crates/app/src/load_scene.rs)
LOAD_MASSIVE, LOAD_TEST_MASSES = 300, 10_000     # exigences.md ENF-26
LOAD_FPS_TARGET, LOAD_RATE_TARGET = 60.0, 1.0    # objectifs ENF-26 (non bloquants : consignés, écart à présenter à l'owner)
LOAD_SCENE_ARG = "--load-scene"


def load_scene_counts_check(ca: str, passes: list[PassResult]) -> Check:
    """Le produit a CHARGÉ puis PUBLIÉ 300 corps massifs et 10^4 masses-tests (`loadScene` de run.json) : sans cette preuve, un fps
    ou un débit mesuré sur une autre scène ne serait pas celui de la scène de charge. Absent ou différent = FAIL."""
    want = {"massive": LOAD_MASSIVE, "testMasses": LOAD_TEST_MASSES, "publishedMassive": LOAD_MASSIVE, "publishedTestMasses": LOAD_TEST_MASSES}

    def one(p: PassResult) -> tuple[bool, str]:
        got = p.run.get("loadScene")
        if not isinstance(got, dict):
            return False, "loadScene absent de run.json"
        ok = all(got.get(k) == v for k, v in want.items())
        return ok, f"{got.get('massive')} massifs, {got.get('testMasses')} masses-tests (publiés : {got.get('publishedMassive')}, {got.get('publishedTestMasses')})"
    rows = [one(p) for p in passes]
    return Check(ca, "scène de charge chargée (corps massifs, masses-tests : chargés puis publiés)", verdict(bool(rows) and all(ok for ok, _ in rows)),
                 "; ".join(text for _, text in rows) or "aucune passe", f"{LOAD_MASSIVE} massifs, {LOAD_TEST_MASSES} masses-tests", "ENF-26")


def load_scene_checks(ca: str, passes: list[PassResult], min_passes: int = 3, min_window_s: float = MIN_WINDOW_S) -> list[Check]:
    """CA-83 / CA-158 : la scène de charge complète, rendu ET physique mesurés ensemble sur les mêmes images. Les objectifs (fps >= 60,
    débit >= 1 an/s) sont consignés, jamais bloquants : un écart est un ALERT à présenter à l'owner."""
    fps = [p.stats["fpsMedian"] for p in passes]
    rate = [p.years_per_s for p in passes]
    note = "scène de charge complète, un seul processus produit : rendu et physique simultanés"
    out = [load_scene_counts_check(ca, passes)]
    if not passes:
        return out
    # Mêmes contrôles que `ca80_checks` (qui les met en FAIL) : une mesure sur trop peu de passes ou une fenêtre trop courte ne prouve rien.
    out += [
        Check(ca, "nombre de passes, scène de charge", verdict(len(passes) >= min_passes), str(len(passes)), f">= {min_passes}",
              "spec 003 § 8 : 3 passes"),
        Check(ca, "fenêtre mesurée par passe, scène de charge (après chauffe)", verdict(all(p.stats["windowS"] >= min_window_s for p in passes)),
              _per_pass(passes, lambda p: f"{p.stats['windowS']:.1f} s"), f">= {min_window_s:g} s"),
    ]
    out += [
        Check(ca, "fps médian, scène de charge complète (médiane des passes)", INFO if median(fps) >= LOAD_FPS_TARGET else ALERT,
              f"{median(fps):.1f}", f">= {LOAD_FPS_TARGET:g} (objectif ENF-26, non bloquant)", "ENF-26",
              note + " ; " + _per_pass(passes, lambda p: f"{p.stats['fpsMedian']:.1f}")),
        Check(ca, "débit physique, scène de charge complète (médiane des passes)", INFO if median(rate) >= LOAD_RATE_TARGET else ALERT,
              f"{median(rate):.3f} an/s", f">= {LOAD_RATE_TARGET:g} an/s (objectif ENF-26, non bloquant)", "ENF-26",
              note + " ; " + _per_pass(passes, lambda p: f"{p.years_per_s:.3f}") + " ; un clic manqué sur le cran 1 an/s donne ~0 ici"),
        Check(ca, "p99 du temps de frame, scène de charge (consigné)", INFO, f"{median([p.stats['frameMsP99'] for p in passes]):.2f} ms", "consigné"),
        Check(ca, "bornages d'horloge, scène de charge (consigné)", INFO,
              _per_pass(passes, lambda p: f"{p.stats['clampCount']} / {p.stats['frames']} frames"), "consigné",
              detail="un bornage = la physique n'a pas suivi l'horloge demandée : débit réel inférieur au cran"),
    ]
    out += [c for c in [jump_check(ca, passes)] if c is not None]
    out += [c for c in [range_check(ca, passes)] if c is not None]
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
    out += [c for c in [jump_check(ca, passes)] if c is not None]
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


def jump_check(ca: str, passes: list[PassResult]) -> Check | None:
    """Saut ou recul de date dans la fenêtre après chauffe : ALERT, jamais avalé. Le saut de la scène doit tomber pendant la chauffe ;
    s'il tombe dans la fenêtre (chauffe trop courte), la fenêtre est tronquée après lui et la durée perdue est dite ici. None si
    aucune passe n'en a."""
    hit = [p for p in passes if p.jumps > 0]
    if not hit:
        return None
    per = _per_pass(hit, lambda p: f"{p.label} : {p.jumps} discontinuité(s), {p.trimmed_s:.1f} s retirées")
    return Check(ca, "discontinuité de date dans la fenêtre (saut ou recul)", ALERT, per, "0 après la chauffe", "spec 003 CA-80",
                 "la fenêtre du débit et de la plage commence après la dernière discontinuité ; chauffe à allonger pour que le saut "
                 "tombe avant la fenêtre ; la durée de fenêtre restante reste contrôlée (>= seuil)")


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
