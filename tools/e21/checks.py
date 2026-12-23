"""Contrôles de CA-169 (purs, testés). Seuils : spec 005 § 5 (D151, ENF-27), jugés À CHAQUE PASSE, sur les mêmes images d'un même
processus : médiane >= 60 i/s et p99 <= 25 ms (les deux scènes) ; débit >= 1 an/s (référence), >= 0,1 an/s (serrée).

Une passe au cran 1 an/s non actif (`q3.product.cran_checks`) ou sans le trajet de caméra du protocole (`trajectory_check`) est
INVALIDE, jamais PASS. Un monde en retard avec le cran actif est un
FAIL. Scène non prouvée dans `run.json` (`e21Scene`) ou modifiée pendant la passe : FAIL. La fluidité de la date affichée (`fluidity_checks`) est un critère à part, sans seuil D151 : ALERT, jamais FAIL. Coût d'un pas :
consigné, sans seuil.
"""
from __future__ import annotations

import re
from dataclasses import dataclass, replace

from harness import analysis, contracts
from harness.results import ALERT, FAIL, INFO, PASS, Check, verdict

from q3 import product
from q4c import checks as q4checks


@dataclass(frozen=True)
class Scene:
    name: str               # valeur de `--e21-scene` et de `run.json` e21Scene.scene
    label: str
    image_ca: str
    rate_ca: str
    massive: int            # 26 du produit + les astres du § 5
    created: int
    min_rate_years_per_s: float

    @property
    def cas(self) -> tuple[str, str]:
        return (self.image_ca, self.rate_ca)


REFERENCE = Scene("reference", "référence", "169-REF-IMG", "169-REF-DEBIT", 36, 10, product.RATE_MIN_YEARS_PER_S)   # 1 an/s, marge d'arrondi de CA-80
TIGHT = Scene("tight", "variante serrée", "169-SER-IMG", "169-SER-DEBIT", 37, 11, 0.1)
SCENES = (REFERENCE, TIGHT)
TEST_MASSES = 10_000
COST_CA = "169-COUT"
FLUIDITY_CA = "169-FLUIDITE"
STALE_NOTABLE_SHARE = 0.01     # convention du harnais (aucun seuil dans la spec) : au-delà de 1 % d'images périmées, ALERT
# Trajet de caméra du protocole (gestes de la scène de référence, `q3.gestures.reference_scene_script`) : +10 crans (400 km), -100 crans
# (10^5 au), +100 crans (400 km), deux rotations, recherche « Saturne » puis vol (au plus 6 s, `navigation::fly_to::FLIGHT_MAX_S`).
NEAR_MAX_M = 5.0e5             # « 400 km » : 4,0e5 m atteints sur toutes les passes relevées
FAR_MIN_M = 1.0e16             # « 10^5 au » : 1,13e16 (répétition) à 1,49e16 m (campagne 4c n° 3)
ARRIVAL_MIN_M = 1.0e8          # arrivée sur Saturne : 2,48e8 m relevés (campagne 4c n° 3) ; au-dessous, la caméra n'a pas quitté 400 km
ARRIVAL_MAX_M = q4checks.ALTITUDE_MAX_RADII * q4checks.PLANET_RADIUS_M["Saturne"]     # au plus 10 rayons : au-delà, vol pas fini
ARRIVAL_HOLD_S = 1.0           # l'altitude reste dans la bande sur la dernière seconde
FPS_MIN, P99_MAX_MS = analysis.FPS_MIN, analysis.P99_MAX_MS     # 60 i/s et 25 ms (D151, mêmes valeurs qu'ENF-01)


def scene_counts_check(ca: str, scene: Scene, p: product.PassResult) -> Check:
    """Corps massifs et masses-tests chargés PUIS publiés, astres posés : écart ou preuve absente = FAIL."""
    want = {"scene": scene.name, "massive": scene.massive, "testMasses": TEST_MASSES, "publishedMassive": scene.massive,
            "publishedTestMasses": TEST_MASSES, "created": scene.created}
    got = p.run.get("e21Scene")
    name = f"[{p.label}] scène chargée puis publiée ({scene.massive} massifs, {TEST_MASSES} masses-tests)"
    expected = ", ".join(f"{k}={v}" for k, v in want.items())
    if not isinstance(got, dict):
        return Check(ca, name, FAIL, "e21Scene absent de run.json", expected, "§ 5", "binaire sans le banc, ou option non passée")
    ok = all(got.get(k) == v for k, v in want.items())
    return Check(ca, name, verdict(ok), ", ".join(f"{k}={got.get(k)}" for k in want), expected, "§ 5")


def parasite_check(ca: str, scene: Scene, p: product.PassResult) -> Check:
    """Le journal du monde à la fin de la passe ne porte que les poses : une collision ou une dissolution de sous-système y ajoute un
    événement de simulation, et la scène mesurée n'est plus celle du § 5."""
    got = (p.run.get("e21Scene") or {}).get("journalEvents")
    return Check(ca, f"[{p.label}] aucun événement parasite pendant la passe", verdict(got == scene.created),
                 f"{got} événements au journal", f"{scene.created} (les poses)", "§ 5")


@dataclass(frozen=True)
class Trace:
    """Toutes les images d'une passe : ce que `PassResult` ne garde pas (trajet de caméra, date affichée image par image)."""

    t_wall_s: list[float]
    sim_tdb_s: list[float]
    altitude_m: list[float]
    stale: list[bool]


def load_trace(pass_dir) -> Trace:
    """`frames.csv` entier. Colonne `sim_stale` absente : ContractViolation (la fluidité ne serait pas prouvée)."""
    path = pass_dir / "frames.csv"
    frames = contracts.load_frames(path)
    header, rows = contracts.read_csv(path)
    if "sim_stale" not in header:
        raise contracts.ContractViolation("frames.csv: colonne sim_stale absente")
    return Trace(frames["t_wall_s"], frames["sim_t_tdb_s"], frames["cam_altitude_m"],
                 [(r.get("sim_stale") or "").strip().lower() in ("1", "true") for r in rows])


def trajectory_check(ca: str, label: str, trace: Trace | None) -> Check:
    """Le trajet du protocole a eu lieu, dans l'ordre : loin (10^5 au), près (400 km), puis arrivée sur Saturne. Sinon le geste a raté
    et la passe est INVALIDE : une caméra immobile rend des images faciles. La première approche (+10 crans) n'est pas exigée : aux
    crans rapides de la répétition, la caméra repart avant d'atteindre 400 km."""
    name = f"[{label}] trajet de caméra du protocole (validité de la passe)"
    expected = (f">= {FAR_MIN_M:.0e} m, puis <= {NEAR_MAX_M:.0e} m, puis fin entre {ARRIVAL_MIN_M:.1e} et "
                f"{ARRIVAL_MAX_M:.2e} m (Saturne)")
    invalid = {product.INVALIDATES: True}
    if trace is None or not trace.altitude_m:
        return Check(ca, name, FAIL, "trace illisible", expected, "validité", "non prouvé", invalid)
    alt, t = trace.altitude_m, trace.t_wall_s
    reached, i = [], 0
    for step, ok in (("loin", lambda a: a >= FAR_MIN_M), ("400 km", lambda a: a <= NEAR_MAX_M)):
        i = next((k for k in range(i, len(alt)) if ok(alt[k])), None)
        if i is None:
            break
        reached.append(step)
    tail = [a for x, a in zip(t, alt) if x >= t[-1] - ARRIVAL_HOLD_S]
    arrived = len(reached) == 2 and all(ARRIVAL_MIN_M <= a <= ARRIVAL_MAX_M for a in tail)
    measured = f"min {min(alt):.3g} m, max {max(alt):.3g} m, fin {alt[-1]:.3g} m ; étapes : {', '.join(reached) or 'aucune'}"
    return Check(ca, name, verdict(arrived), measured, expected, "validité",
                 "" if arrived else "PASSE INVALIDE : geste raté ou vol vers Saturne non terminé", invalid)


@dataclass(frozen=True)
class Fluidity:
    changes_per_s: float
    longest_stop_s: float
    backward_steps: int
    largest_backward_days: float
    stale_share: float


def fluidity_of(trace: Trace, window_s: float) -> Fluidity:
    """Date affichée dans la fenêtre mesurée (les `window_s` dernières secondes, comme les statistiques d'images) : changements par
    seconde, plus longue durée sans changement, reculs, part d'images `sim_stale`."""
    start = trace.t_wall_s[-1] - window_s - 1e-6
    rows = [(t, s, st) for t, s, st in zip(trace.t_wall_s, trace.sim_tdb_s, trace.stale) if t >= start]
    changes, backwards, longest, since = 0, [], 0.0, rows[0][0]
    for (_, before, _), (t, now, _) in zip(rows, rows[1:]):
        if now != before:
            changes += 1
            longest, since = max(longest, t - since), t
            if now < before:
                backwards.append((before - now) / 86_400.0)
    longest = max(longest, rows[-1][0] - since)
    span = rows[-1][0] - rows[0][0]
    return Fluidity(changes / span if span > 0 else 0.0, longest, len(backwards), max(backwards, default=0.0),
                    sum(st for _, _, st in rows) / len(rows))


def fluidity_checks(scene: Scene, passes: list[product.PassResult], traces: dict[str, Trace], min_passes: int) -> list[Check]:
    """Mouvement vu à l'écran, hors D151 : ALERT (« À TRANCHER ») au moindre recul ou au-delà de 1 % d'images périmées."""
    measured = [p for p in passes if p.label in traces]
    out = [Check(FLUIDITY_CA, f"[{scene.name}] nombre de passes relevées", verdict(len(measured) >= min_passes), str(len(measured)),
                 f">= {min_passes}", "CA-169")]
    for p in measured:
        f = fluidity_of(traces[p.label], p.stats["windowS"])
        smooth = f.backward_steps == 0 and f.stale_share <= STALE_NOTABLE_SHARE
        out.append(Check(FLUIDITY_CA, f"[{scene.name}, {p.label}] fluidité de la date affichée", PASS if smooth else ALERT,
                         f"{f.changes_per_s:.1f} changements/s, arrêt le plus long {f.longest_stop_s:.2f} s, {f.backward_steps} recul(s) "
                         f"(le plus grand {f.largest_backward_days:.2f} j), sim_stale {100 * f.stale_share:.1f} %",
                         f"0 recul et sim_stale <= {100 * STALE_NOTABLE_SHARE:g} % (convention du harnais, pas D151)", "hors D151",
                         data={"scene": scene.name, "passe": p.label, "changesPerS": f.changes_per_s, "longestStopS": f.longest_stop_s,
                               "backwardSteps": f.backward_steps, "largestBackwardDays": f.largest_backward_days,
                               "staleShare": f.stale_share}))
    return out


def threshold_checks(scene: Scene, p: product.PassResult) -> list[Check]:
    fps, p99, rate = p.stats["fpsMedian"], p.stats["frameMsP99"], p.years_per_s
    tag = f"[{p.label}] "
    return [
        Check(scene.image_ca, tag + "images par seconde, médiane", verdict(fps >= FPS_MIN), f"{fps:.1f}", f">= {FPS_MIN:g}", "D151"),
        Check(scene.image_ca, tag + "temps d'image, 99e centile", verdict(p99 <= P99_MAX_MS), f"{p99:.2f} ms", f"<= {P99_MAX_MS:g} ms", "D151"),
        Check(scene.rate_ca, tag + "débit, sur les mêmes images", verdict(rate >= scene.min_rate_years_per_s), f"{rate:.3f} an/s",
              f">= {scene.min_rate_years_per_s:g} an/s", "D151", "pente du temps simulé affiché contre le temps mural"),
    ]


def recorded_checks(scene: Scene, passes: list[product.PassResult]) -> list[Check]:
    """Valeurs consignées qui expliquent un débit : bornages d'horloge, images périmées, images longues, GPU, CPU actif."""
    def per(fmt) -> str:
        return ", ".join(fmt(p) for p in passes)
    return [
        Check(scene.rate_ca, "bornages d'horloge (consigné)", INFO, per(lambda p: f"{p.stats['clampCount']} / {p.stats['frames']}"), "consigné",
              detail="un bornage : instant voulu hors de la plage des éphémérides ; ce n'est PAS l'indicateur d'un monde en retard "
                     "(voir images sim_stale)"),
        replace(product.stale_frames_check(scene.rate_ca, passes), name="images sim_stale (consigné)"),
        Check(scene.image_ca, "images de plus de 25 ms (consigné)", INFO, per(lambda p: str(p.long_frames)), "consigné"),
        Check(scene.image_ca, "temps GPU médian (consigné)", INFO, per(lambda p: f"{p.stats['gpuTotalMsMedian']:.3f} ms"), "consigné"),
        Check(scene.image_ca, "CPU actif du fil de rendu, médiane (consigné)", INFO, per(lambda p: f"{p.stats['cpuActiveMsMedian']:.3f} ms"),
              "consigné"),
    ]


def scene_checks(scene: Scene, passes: list[product.PassResult], min_passes: int, min_window_s: float,
                 traces: dict[str, Trace]) -> list[Check]:
    """Tous les contrôles d'une scène. Ceux qui valident les passes (nombre, fenêtre, cran, scène, build) portent sur les DEUX CA de la
    scène (images et débit) ; les seuils, chacun sur le sien, à chaque passe."""
    out: list[Check] = fluidity_checks(scene, passes, traces, min_passes)
    for ca in scene.cas:
        out += [trajectory_check(ca, p.label, traces.get(p.label)) for p in passes]
        out += [
            Check(ca, "nombre de passes analysées", verdict(len(passes) >= min_passes), str(len(passes)), f">= {min_passes}", "CA-169"),
            Check(ca, "fenêtre mesurée par passe (après chauffe)", verdict(bool(passes) and all(p.stats["windowS"] >= min_window_s for p in passes)),
                  ", ".join(f"{p.stats['windowS']:.1f} s" for p in passes) or "aucune", f">= {min_window_s:g} s"),
        ]
        if passes:
            out += [scene_counts_check(ca, scene, p) for p in passes]
            out += [parasite_check(ca, scene, p) for p in passes]
            out += product.stability_checks(ca, passes, expect_profiling=False)
            out += [Check(ca, "mode de présentation (défaut du produit)",
                          verdict(all(p.run["presentModeRequested"] == product.DEFAULT_PRESENT_MODE for p in passes)),
                          ", ".join(sorted({p.run["presentModeRequested"] for p in passes})), product.DEFAULT_PRESENT_MODE)]
            out += [c for c in (product.jump_check(ca, passes), product.range_check(ca, passes)) if c is not None]
    if not passes:
        return out
    out += product.cran_checks(list(scene.cas), passes)
    for p in passes:
        out += threshold_checks(scene, p)
    return out + recorded_checks(scene, passes)


BLOCK_TAG, WORLD_TAG = "E21COST-BLOCK", "E21COST-WORLD"
BENCH_SCENES = (("e12", 26, 14), ("reference", 36, 24), ("tight", 37, 25))   # (scène, massifs du monde, corps du bloc global)


def parse_lines(text: str, tag: str) -> list[dict[str, str]]:
    """Lignes `<tag> clé=valeur ...` de la sortie du banc."""
    return [dict(kv.split("=", 1) for kv in line.split()[1:]) for line in text.splitlines()
            if re.fullmatch(re.escape(tag) + r"(?: [a-z0-9_]+=\S+)+\s*", line)]


def cost_checks(block: list[dict[str, str]], world: list[dict[str, str]]) -> list[Check]:
    """Coût d'un pas : une ligne de bloc par configuration, une ligne de monde par configuration avec et sans masses-tests. Consigné ;
    une ligne absente, en double ou avec un autre nombre de corps est un FAIL (la mesure demandée n'a pas été faite). `us_per_step` est le
    coût du NOYAU massif seul : il ne calibre pas le débit estimé, d'où le coût marginal mesuré dans le monde (`marginal_cost_checks`)."""
    out: list[Check] = []
    for scene, massive, bodies in BENCH_SCENES:
        rows = [r for r in block if r.get("scene") == scene]
        name = f"[{scene}] noyau massif seul (bloc global isolé) : pas par an simulé et coût d'un pas"
        if len(rows) != 1 or rows[0].get("bodies") != str(bodies):
            out.append(Check(COST_CA, name, FAIL, f"{len(rows)} ligne(s), corps {[r.get('bodies') for r in rows]}", f"1 ligne de {bodies} corps"))
        else:
            r = rows[0]
            out.append(Check(COST_CA, name, INFO, f"{r['steps_per_year']} pas/an, {r['us_per_step']} us/pas (noyau seul)", "consigné", "CA-169",
                             f"{r['bodies']} corps, IAS15, 1PN solaire, sans aplatissement ; NOYAU SEUL, pas le coût d'un pas dans le monde"))
        for tm in (TEST_MASSES, 0):
            rows = [r for r in world if r.get("scene") == scene and r.get("test_masses") == str(tm)]
            name = f"[{scene}] monde sans rendu, {tm} masses-tests : calcul par an simulé"
            if len(rows) != 1 or rows[0].get("massive") != str(massive):
                out.append(Check(COST_CA, name, FAIL, f"{len(rows)} ligne(s), massifs {[r.get('massive') for r in rows]}",
                                 f"1 ligne de {massive} massifs"))
                continue
            r = rows[0]
            out.append(Check(COST_CA, name, INFO, f"{r['s_per_year']} s/an ({r['years_per_s']} an/s)", "consigné", "CA-169",
                             f"{r['threads']} fils, {r['rounds']} tours, de {r['min_s_per_year']} à {r['max_s_per_year']} s/an"))
    return out + marginal_cost_checks(block, world)


def marginal_cost_checks(block: list[dict[str, str]], world: list[dict[str, str]]) -> list[Check]:
    """Coût marginal d'un pas supplémentaire dans le monde : (serrée - référence) en s/an, divisé par l'écart de pas/an du bloc isolé,
    avec et sans masses-tests. Suppose le même nombre de pas dans le monde que dans le bloc ; la serrée a aussi un corps de plus."""
    out: list[Check] = []
    steps = {r.get("scene"): r for r in block}
    for tm in (TEST_MASSES, 0):
        name = f"coût marginal par pas supplémentaire dans le monde (serrée moins référence), {tm} masses-tests"
        rows = {r.get("scene"): r for r in world if r.get("test_masses") == str(tm)}
        try:
            extra_steps = float(steps["tight"]["steps_per_year"]) - float(steps["reference"]["steps_per_year"])
            extra_s = float(rows["tight"]["s_per_year"]) - float(rows["reference"]["s_per_year"])
        except (KeyError, ValueError):
            out.append(Check(COST_CA, name, FAIL, "lignes du banc absentes", "référence et serrée, bloc et monde"))
            continue
        if extra_steps <= 0:
            out.append(Check(COST_CA, name, FAIL, f"écart de {extra_steps:g} pas/an", "> 0"))
            continue
        out.append(Check(COST_CA, name, INFO, f"{1e6 * extra_s / extra_steps:.0f} us/pas ({extra_s:+.4f} s/an pour {extra_steps:+.1f} pas/an)",
                         "consigné", "CA-169",
                         "suppose le même nombre de pas dans le monde que dans le bloc isolé ; comprend aussi le 37e corps"))
    return out
