"""Contrôles du lot 4c (purs, testés) : chaque fonction rend des `Check` PASS / FAIL / ALERT / INFO.

Règles du harnais Q3 conservées : une mesure non prouvée (ligne absente, sortie illisible) n'est jamais un PASS. Les cinq points
d'instrumentation du produit (I-1 à I-5, PROTOCOLE.md § 7) sont livrés (9711115, c782801) : une ligne de banc absente est donc un FAIL
(la mesure devait exister) ; une preuve de contenu absente d'un `run.json` ou d'un `scene.json` (binaire antérieur au lot 4c) reste un ALERT.
"""
from __future__ import annotations

import json
import math
import re
from pathlib import Path

from harness.results import ALERT, FAIL, INFO, PASS, Check, verdict

from . import parsers

SHADOW_SUB_BUDGET_MS = 2.6      # D117 (2026-11-24), `SUB_BUDGET_MS` de crates/render/tests/shadows_cost.rs : CA-127
PUBLISH_MAX_MS = 0.45           # ADR-0028, ADR-0029 § 7 : CA-96
LATENCY_MAX_S = 0.5             # CA-45, repris par CA-159
LATENCY_TRIALS = 20             # « médiane de 20 »
TM_COST_MAX_RATIO = 1.2         # D111 : CA-156
EXPECTED_MOONS, EXPECTED_BODIES = 12, 26      # EF-04 : 14 corps d'E1.1 + 12 lunes
WARP_YEARS_PER_S = 5.0          # m5 : débit demandé de CA-157
# « Plein écran » : altitude de la caméra <= 10 rayons équatoriaux de la planète visée (altitude = distance à la surface, `cam_altitude_m`).
# Un seuil en rayons suit la planète (Jupiter 71 492 km, Saturne 60 268 km : l'ancien 10^10 m valait 140 à 166 rayons, un disque de
# 0,4 degré, donc n'importe quel cadrage raté passait) ; un diamètre apparent minimal exigerait le champ de vision, absent de `run.json`.
# 10 rayons : disque d'environ 11 degrés de diamètre apparent, large marge sur un cadrage « planète entière » du produit, et exclut toute
# recherche qui n'a pas quitté la vue du système. Rayons équatoriaux nominaux : IAU 2015, résolution B3 (NASA Planetary Fact Sheet).
ALTITUDE_MAX_RADII = 10.0
PLANET_RADIUS_M = {"Jupiter": 71_492_000.0, "Saturne": 60_268_000.0}
KNOWN_CLASSES = ("MasseTest", "Massif", "Lune")


# ---------------------------------------------------------------------------------------------------------------------
# CA-127 / CA-155 : sous-budget GPU « ombres »
# ---------------------------------------------------------------------------------------------------------------------
def shadow_checks(costs: list[parsers.ShadowCost], budget_ms: float = SHADOW_SUB_BUDGET_MS) -> list[Check]:
    if not costs:
        return [Check(ca, "surcoût GPU des ombres : lignes de mesure", FAIL, "aucune ligne `surcoût médian`", f"<= {budget_ms:g} ms",
                      detail="sortie des bancs shadows_pass_cost / e12_2b_cost / e12_2c_cost illisible ou absente : non prouvé")
                for ca in ("CA-127", "CA-155")]
    worst = max(costs, key=lambda c: c.median_ms)
    rows = "; ".join(f"{c.scene} {c.median_ms:+.3f} ({c.min_ms:+.3f} ; {c.max_ms:+.3f})" for c in costs)
    short = [c.scene for c in costs if c.passes < 3]
    out = [
        Check("CA-127", "sous-budget GPU « ombres » : pire scène, médiane des passes", verdict(worst.median_ms <= budget_ms),
              f"{worst.median_ms:+.3f} ms ({worst.scene})", f"<= {budget_ms:g} ms", "D117, R31",
              "surcoût médian de (planets + atmosphere) ombres actives moins coupées, 1080p, GPU saturé ; dans le produit seul ENF-01 "
              "s'applique (CA-150)"),
        Check("CA-127", "passes de mesure par scène", verdict(not short), f"{len(costs)} scènes", "3 passes chacune",
              detail="scènes avec moins de 3 passes : " + ", ".join(short) if short else ""),
        Check("CA-155", "sous-budget GPU « ombres » remesuré à la clôture (consigné)", INFO, f"{worst.median_ms:+.3f} ms au pire",
              "consigné", "D117", rows),
    ]
    return out


# ---------------------------------------------------------------------------------------------------------------------
# suivis de SUIVIS.md renvoyés à 4c
# ---------------------------------------------------------------------------------------------------------------------
def atmosphere_checks(rows: list[tuple[str, float, int]]) -> list[Check]:
    ca = "SUIVI-20"
    if not rows:
        return [Check(ca, "passe `atmosphere`, coût GPU", FAIL, "aucune ligne `atmosphère GPU`", "consigné", detail="non prouvé")]
    limb = [r for r in rows if "limbe" in r[0]]
    out = [Check(ca, f"passe `atmosphere`, {name} (médiane)", INFO, f"{med:.3f} ms ({n} images)", "consigné",
                 detail="valeur de référence du suivi : limbe à 400 km 2,42 -> 2,63 ms (3 passes, RX 6700)") for name, med, n in rows]
    if not limb:
        out.append(Check(ca, "scène du limbe à 400 km présente", FAIL, "absente", "présente"))
    else:
        out.append(Check(ca, "sous-budget à inscrire (budget-performance.md § 2.5)", INFO, f"{max(r[1] for r in limb):.3f} ms au limbe",
                         "décision de l'orchestrateur", detail="le § 2.5 natif ne fixe rien : une valeur mesurée au repos y est à inscrire"))
    return out


def label_checks(found: tuple[int, int, float, float] | None) -> list[Check]:
    ca = "SUIVI-10"
    if found is None:
        return [Check(ca, "coût CPU des libellés", FAIL, "ligne `coût des libellés` absente", "consigné", detail="non prouvé")]
    anchors, shown, med, p99 = found
    return [Check(ca, "coût CPU des libellés par image (médiane, consigné)", INFO, f"{med:.1f} us (p99 {p99:.1f} us)", "consigné",
                  detail=f"{anchors} marqueurs, {shown} libellés ; test e12_3c_labels (release) ; le coût DANS le produit est dans "
                         "CA-151 (cpu_active_ms) ; le « corps plein écran » du suivi (0,09 ms, build de test) n'a pas de banc nommé")]


# ---------------------------------------------------------------------------------------------------------------------
# CA-96
# ---------------------------------------------------------------------------------------------------------------------
def publish_checks(found: dict | None) -> list[Check]:
    ca = "CA-96"
    if found is None:
        return [Check(ca, "publication de la vue : médiane", FAIL, "ligne `CA96 ... publish médiane` absente", f"<= {PUBLISH_MAX_MS} ms",
                      detail="non prouvé")]
    return [
        Check(ca, "publication de la vue, 26 corps lus (médiane)", verdict(found["medianMs"] <= PUBLISH_MAX_MS), f"{found['medianMs']:.3f} ms",
              f"<= {PUBLISH_MAX_MS} ms", "ADR-0028", f"p99 {found['p99Ms']:.3f} ms, min {found['minMs']:.3f} ms"),
        Check(ca, "contenu de la vue publiée", verdict(found["objects"] >= EXPECTED_BODIES and found["testMasses"] == 10_000),
              f"{found['objects']} objets, {found['testMasses']} masses-tests", f">= {EXPECTED_BODIES} objets, 10000 masses-tests"),
    ]


# ---------------------------------------------------------------------------------------------------------------------
# CA-156 (D111) et CA-157 (m5) : contrat d'instrumentation
# ---------------------------------------------------------------------------------------------------------------------
def _num(row: dict[str, str], key: str) -> float | None:
    try:
        v = float(row[key])
    except (KeyError, ValueError):
        return None
    return v if math.isfinite(v) else None


def testmass_cost_checks(rows: list[dict[str, str]], no_test_hint: str = "") -> list[Check]:
    ca = "CA-156"
    if not rows:
        return [Check(ca, "coût des masses-tests dans le produit, rapport à E1.1", FAIL, "aucune ligne `CA156`", f"<= {TM_COST_MAX_RATIO}",
                      "D111, D113", "non prouvé : le banc ca156_test_mass_cost_e11_against_product (crates/world/tests/e12_4c_bench.rs, point I-2) "
                      "n'a imprimé aucune ligne `CA156` lisible. " + no_test_hint)]
    out = []
    for r in rows:
        threads = r.get("threads", "?")
        e11, e12 = _num(r, "e11_s_per_year"), _num(r, "e12_s_per_year")
        tag = f"[{threads} fil(s)] "
        if e11 is None or e12 is None or e11 <= 0 or e12 <= 0:
            # le coût est une différence de médianes (avec - sans masses-tests) : négatif ou nul = mesure noyée dans le bruit, jamais un PASS
            out.append(Check(ca, tag + "rapport des coûts illisible ou non positif", FAIL, str(r), "e11_s_per_year et e12_s_per_year > 0",
                             detail="coût = t(avec) - t(sans) masses-tests ; une différence <= 0 est du bruit (machine non au repos ?)"))
            continue
        out.append(ratio_interval_check(tag, e12 / e11, _num(r, "ratio_min"), _num(r, "ratio_max"), r.get("rounds", "?"), e11, e12))
        out.append(invalid_rounds_check(tag, _num(r, "rounds"), _num(r, "invalid_rounds")))
        out.append(Check(ca, tag + "J2 terrestre actif sur les masses-tests (D113)", verdict(r.get("j2_earth") == "true"),
                         r.get("j2_earth", "absent"), "true", "D113"))
        out.append(Check(ca, tag + "jeu de 10^4 masses-tests", verdict(_num(r, "test_masses") == 10_000), r.get("test_masses", "absent"), "10000"))
    got = {r.get("threads") for r in rows}
    out.append(Check(ca, "fils mesurés", verdict({"1", "6"} <= got), ", ".join(sorted(map(str, got))), "1 et 6", "B0-5"))
    return out


def invalid_rounds_check(tag: str, rounds: float | None, invalid: float | None) -> Check:
    """Rondes au coût <= 0 (exclues des rapports) : aucune = PASS ; au plus un tiers des rondes = ALERT ; au-delà = FAIL ; champ absent = FAIL."""
    name, thr = tag + "rondes exclues (coût <= 0)", "0 (ALERT jusqu'à rounds/3, FAIL au-delà)"
    if invalid is None or invalid < 0 or invalid != int(invalid) or rounds is None or rounds <= 0:
        return Check("CA-156", name, FAIL, f"invalid_rounds={invalid}, rounds={rounds}", thr, "D111", "champ `invalid_rounds` absent ou illisible : non prouvé")
    k, n = int(invalid), int(rounds)
    if k == 0:
        return Check("CA-156", name, PASS, "0", thr, "D111")
    status = ALERT if k <= n / 3 else FAIL
    return Check("CA-156", name, status, f"{k} ronde(s) exclue(s) sur {n}", thr, "D111", f"{k} ronde(s) sur {n} au coût <= 0 exclue(s) des rapports (bruit)")


def ratio_interval_check(tag: str, median: float, rmin: float | None, rmax: float | None, rounds: str, e11: float, e12: float) -> Check:
    """Rapport E1.2 / E1.1 jugé sur l'intervalle des rapports appariés ronde par ronde, pas sur la seule médiane (D111, seuil inclusif) :
    PASS si `ratio_max <= 1,2` (toutes les rondes sous le seuil) ; FAIL si `ratio_min > 1,2` (toutes au-dessus) ; ALERT si l'intervalle
    chevauche 1,2 (mesure trop dispersée pour trancher : à présenter). Bornes absentes ou incohérentes : FAIL (non prouvé)."""
    ca, name, thr = "CA-156", tag + "coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde)", f"ratio_max <= x{TM_COST_MAX_RATIO}"
    if rmin is None or rmax is None or rmin <= 0 or rmin > rmax:
        return Check(ca, name, FAIL, f"ratio_min={rmin}, ratio_max={rmax}", thr, "D111",
                     "bornes `ratio_min` / `ratio_max` absentes, non positives ou incohérentes dans la ligne `CA156` : non prouvé")
    status = PASS if rmax <= TM_COST_MAX_RATIO else FAIL if rmin > TM_COST_MAX_RATIO else ALERT
    detail = f"{rounds} rondes ; coût des médianes E1.1 {e11:.4f} s/an, E1.2 {e12:.4f} s/an"
    if status == ALERT:
        detail += f" ; l'intervalle [x{rmin:.3f} ; x{rmax:.3f}] chevauche x{TM_COST_MAX_RATIO} : écart non tranché, à présenter à l'owner"
    return Check(ca, name, status, f"min x{rmin:.3f}, médiane x{median:.3f}, max x{rmax:.3f}", thr, "D111", detail)


def rate_checks(rows: list[dict[str, str]], proxy: dict[int, tuple[float, float]]) -> list[Check]:
    """CA-157 : débit à 5 ans/s avec lunes, consigné. `proxy` : débits maximaux du banc `e12_1d_throughput` (mesure d'attente, pas la
    mesure demandée)."""
    ca = "CA-157"
    out = []
    for threads, (block, subs) in sorted(proxy.items()):
        out.append(Check(ca, f"[banc e12_1d, {threads} fil(s)] débit maximal du monde du produit avec lunes et 10^4 masses-tests", INFO,
                         f"{subs:.3f} an/s (bloc unique : {block:.3f})", "consigné", "m5",
                         "borne complémentaire du débit tenable (monde seul, sans rendu) ; la mesure demandée est la ligne `CA157` du banc "
                         "ca157_rate_at_5_years_per_s_*"))
    if not proxy:
        out.append(Check(ca, "banc e12_1d_throughput", FAIL, "aucune ligne `THROUGHPUT`", "consigné", detail="non prouvé"))
    if not rows:
        out.append(Check(ca, "débit à 5 ans/s demandés, par l'hôte, avec lunes", FAIL, "aucune ligne `CA157`", "consigné (m5)", "m5",
                         "non prouvé : les bancs ca157_rate_at_5_years_per_s_one_thread / _six_threads (crates/world/tests/e12_4c_bench.rs, point "
                         "I-3) n'ont imprimé aucune ligne `CA157` lisible"))
    for r in rows:
        got, want = _num(r, "achieved_years_per_s"), _num(r, "warp_years_per_s")
        if got is None or want is None:
            out.append(Check(ca, "ligne CA157 illisible", FAIL, str(r), "achieved_years_per_s et warp_years_per_s"))
            continue
        out.append(Check(ca, f"[{r.get('threads', '?')} fil(s)] débit atteint à {want:g} ans/s demandés (consigné)", INFO, f"{got:.3f} an/s",
                         "consigné", "m5", f"{r.get('moons', '?')} lunes, {r.get('test_masses', '?')} masses-tests"))
        out.append(Check(ca, f"[{r.get('threads', '?')} fil(s)] débit demandé = {WARP_YEARS_PER_S:g} ans/s", verdict(want == WARP_YEARS_PER_S),
                         f"{want:g} ans/s", f"{WARP_YEARS_PER_S:g} ans/s", "m5", "le débit atteint ne vaut que pour le débit demandé par le banc"))
        out.append(Check(ca, f"[{r.get('threads', '?')} fil(s)] monde avec les 12 lunes", verdict(r.get("moons") == str(EXPECTED_MOONS)),
                         r.get("moons", "absent"), str(EXPECTED_MOONS)))
        out.append(Check(ca, f"[{r.get('threads', '?')} fil(s)] jeu de 10^4 masses-tests", verdict(_num(r, "test_masses") == 10_000),
                         r.get("test_masses", "absent"), "10000"))
    return out


# ---------------------------------------------------------------------------------------------------------------------
# CA-159 : latence d'un événement immédiat
# ---------------------------------------------------------------------------------------------------------------------
def latency_checks(by_class: dict[str, list[float]], threshold_s: float = LATENCY_MAX_S, trials: int = LATENCY_TRIALS,
                   operations: dict[str, list[str]] | None = None) -> list[Check]:
    """`operations` : opération de chaque essai (même ordre que `by_class`). Les essais non joués ou invalides ne comptent ni dans le nombre
    d'essais ni dans la médiane, et leur présence est un FAIL (jamais un PASS sur les seuls essais joués)."""
    ca = "CA-159"
    if not by_class:
        return [Check(ca, "latence d'un événement immédiat", FAIL, "ca45-latency.csv vide ou absent", f"<= {threshold_s} s", detail="non prouvé")]
    out = []
    for cls in sorted(by_class):
        v = by_class[cls]
        ops = (operations or {}).get(cls)
        if ops is not None and len(ops) == len(v):
            bad = [o for o in ops if o in parsers.UNPLAYED_OPERATIONS]
            v = [x for x, o in zip(v, ops) if o not in parsers.UNPLAYED_OPERATIONS]
            for op in sorted(set(bad)):
                out.append(Check(ca, f"[{cls}] essais non joués ou invalides (`{op}`)", FAIL, f"{bad.count(op)} essai(s)", "0", "CA-45",
                                 f"{bad.count(op)} essai(s) sur {len(ops)} : {parsers.UNPLAYED_OPERATIONS[op]} ; mesure incomplète"))
        if not v:
            out.append(Check(ca, f"[{cls}] nombre d'essais", FAIL, "0 joué", f">= {trials}", "CA-45"))
            continue
        med = parsers.median_inf(v)
        n_inf = sum(1 for x in v if math.isinf(x))
        out.append(Check(ca, f"[{cls}] nombre d'essais", verdict(len(v) >= trials), str(len(v)), f">= {trials}", "CA-45"))
        out.append(Check(ca, f"[{cls}] latence (image exacte), médiane", verdict(med <= threshold_s),
                         "infinie" if math.isinf(med) else f"{med:.3f} s", f"<= {threshold_s} s", "CA-45",
                         f"min {min(v):.3f} s, max {max(v):.3f} s, {n_inf} essai(s) sans image" if v else ""))
    for cls in KNOWN_CLASSES:
        if cls in by_class:
            continue
        if cls == "Lune":
            out.append(Check(ca, "événement sur une lune (coupe du sous-système)", FAIL, "classe `Lune` absente de la mesure", "présente",
                             "CA-159", "non prouvé : le banc p6f_ca45_latency joue le monde du produit (26 corps, 12 lunes) et 20 essais `Lune` "
                             "(`modify-body` du GM d'Io, point I-4) ; ca45-latency.csv n'en porte aucun"))
        else:
            out.append(Check(ca, f"classe d'événements `{cls}` mesurée", FAIL, f"classe `{cls}` absente de la mesure", "présente", "CA-159",
                             f"non prouvé : ca45-latency.csv ne porte aucun essai `{cls}` (les trois classes sont exigées)"))
    unknown = sorted(set(by_class) - set(KNOWN_CLASSES))
    if unknown:
        out.append(Check(ca, "classes d'événements inconnues du harnais", ALERT, ", ".join(unknown), ", ".join(KNOWN_CLASSES)))
    return out


# ---------------------------------------------------------------------------------------------------------------------
# scène de référence E1.2 et ombres actives (CA-150), captures (CA-152)
# ---------------------------------------------------------------------------------------------------------------------
def e12_content_check(data_dir: Path) -> Check:
    """Le dossier de données du portable porte la scène d'E1.2 : 14 corps du jeu + 12 lunes membres de sous-systèmes = 26 corps."""
    ca = "CA-150"
    try:
        bodies = json.loads((data_dir / "bodies" / "bodies.json").read_text(encoding="utf-8"))["bodies"]
        systems = json.loads((data_dir / "bodies" / "subsystems.json").read_text(encoding="utf-8"))["systems"]
    except (OSError, ValueError, KeyError) as exc:
        return Check(ca, "scène de référence E1.2 (26 corps, 12 lunes)", FAIL, "données illisibles", "26 corps, 12 lunes", detail=str(exc)[:200])
    moons = sum(len(s.get("member_horizons_ids", [])) for s in systems)
    total = len(bodies) + moons
    ok = total == EXPECTED_BODIES and moons == EXPECTED_MOONS
    has_grid = (data_dir / "ephemeris-subsystems").is_dir()
    return Check(ca, "scène de référence E1.2 (26 corps, 12 lunes) dans les données du portable", verdict(ok and has_grid),
                 f"{total} corps dont {moons} lunes ; grille des sous-systèmes {'présente' if has_grid else 'ABSENTE'}",
                 f"{EXPECTED_BODIES} corps dont {EXPECTED_MOONS} lunes", "EF-04")


def shadow_proof(run: dict | None) -> tuple[str, str]:
    """(état, texte) des ombres d'un `run.json` : `ok` (actives, plan d'ombres avec participants > 0), `off` (coupées, ou plan sans aucun
    participant : les ombres ne projettent rien), `unproven` (champ absent : binaire antérieur au lot 4c)."""
    sh = (run or {}).get("shadows")
    if not isinstance(sh, dict):
        return "unproven", "champ `shadows` absent de run.json"
    if sh.get("enabled") is not True:
        return "off", f"shadows = {sh}"
    n = sh.get("participants")
    if isinstance(n, bool) or not isinstance(n, int):
        return "unproven", f"shadows = {sh} : champ `participants` absent"
    if n <= 0:
        return "off", f"shadows.enabled = true mais participants = {n} : plan d'ombres sans participant"
    return "ok", f"shadows.enabled = true, participants = {n}"


def shadows_active_check(run: dict | None, label: str) -> Check:
    """Preuve que les ombres étaient actives pendant la passe : `run.json` doit porter `shadows.enabled` ET `shadows.participants > 0`
    (maximum sur la fenêtre du nombre de participants au plan d'ombres construit ; 0 si le plan est inactif). Coupées ou 0 participant :
    FAIL. Champ absent : ALERT (binaire antérieur au lot 4c), jamais un PASS par défaut."""
    name, thr = f"[{label}] ombres actives (run.json)", "shadows.enabled = true et participants > 0"
    state, text = shadow_proof(run)
    if state == "ok":
        return Check("CA-150", name, PASS, text, thr, "CA-150")
    if state == "off":
        return Check("CA-150", name, FAIL, text, thr, "CA-150")
    return Check("CA-150", name, ALERT, text, thr, "CA-150", "preuve absente : `run.json` d'un binaire antérieur au lot 4c (PROTOCOLE.md § 7) ; "
                 "le réglage par défaut du produit est « ombres actives » (PostSettings), à confirmer par les captures")


def read_run_json(pass_dir: Path) -> dict | None:
    try:
        data = json.loads((pass_dir / "run.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) else None


def pass_shadow_checks(step_dir: Path, prefix: str = "") -> list[Check]:
    """Une preuve des ombres par passe (`pass-*` de `step_dir`) : les trois passes de `ca150-scene`, la passe Tracy, pas seulement la sonde.
    Aucun dossier de passe : aucun contrôle (l'étape a déjà échoué ailleurs)."""
    return [shadows_active_check(read_run_json(d), f"{prefix}{d.name}") for d in sorted(step_dir.glob("pass-*")) if d.is_dir()]


LAB_E12_BODIES, LAB_E12_MOONS = 26, 12     # `lab path --scene e12` (crates/lab/src/bodies.rs, `Scene::e12`)


def read_scene_json(pass_dir: Path) -> dict | None:
    """`scene.json` écrit par `lab path` dans le dossier de la passe (corps, lunes, corps aplatis réellement rendus) ; `None` si absent."""
    try:
        data = json.loads((pass_dir / "scene.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) else None


def lab_scene_check(scene: dict | None, run: dict | None, label: str) -> Check:
    """`lab path --scene e12` porte le contenu d'E1.2 (26 corps, 12 lunes, aplatissement) avec les ombres actives et au moins un participant
    (`run.json` : `shadows.enabled`, `shadows.participants` ; `scene.json` : `shadowParticipants`). Contenu différent, ombres coupées ou
    zéro participant : FAIL. Preuve absente (`scene.json` ou champ d'un lab ancien) : ALERT, jamais un PASS par défaut."""
    name = f"[{label}] `path` avec le contenu E1.2 (26 corps, 12 lunes, aplatissement, ombres)"
    expected = f"{LAB_E12_BODIES} corps dont {LAB_E12_MOONS} lunes, corps aplatis > 0, shadows.enabled = true, participants > 0"
    if not isinstance(scene, dict):
        return Check("CA-152", name, ALERT, "scene.json absent", expected, "CA-152", "preuve absente : `scene.json` non écrit (lab antérieur au lot 4c) ou passe sans scène")
    bodies, moons, flat = scene.get("bodies"), scene.get("moons"), scene.get("flattened")
    sp = scene.get("shadowParticipants")
    sp_known = isinstance(sp, int) and not isinstance(sp, bool)
    state, text = shadow_proof(run)
    content_ok = bodies == LAB_E12_BODIES and moons == LAB_E12_MOONS and isinstance(flat, int) and flat > 0
    scene_shadows = "absent" if not sp_known else str(sp)
    measured = (f"{bodies} corps dont {moons} lunes, {flat} aplatis, scene.shadowParticipants {scene_shadows} ; run.json : "
                + ("ombres actives" if state == "ok" else text if state == "unproven" else "ombres ABSENTES ou coupées (" + text + ")"))
    if not content_ok or state == "off" or (sp_known and sp <= 0):
        return Check("CA-152", name, FAIL, measured, expected, "CA-152")
    if state == "unproven" or not sp_known:
        return Check("CA-152", name, ALERT, measured, expected, "CA-152", "preuve des ombres absente : binaire du lab antérieur au lot 4c")
    return Check("CA-152", name, PASS, measured, expected, "CA-152")


MOON_TEXTURES_SOURCE = Path("crates") / "render" / "src" / "planet" / "body_textures.rs"
_MOON_TABLE = re.compile(r"pub const MOON_TEXTURES: \[BodyTexture; (?P<n>\d+)\] = \[(?P<body>.*?)\n\];", re.DOTALL)
_MOON_KEY = re.compile(r'(?:standard|exception)\("(?P<key>[a-z0-9_]+)"')


def moon_texture_keys(root: Path) -> list[str] | None:
    """Clés de `MOON_TEXTURES` (crates/render/src/planet/body_textures.rs) : la liste que le produit attend (`<clé>.ktx2`). `None` si la
    table est illisible ou si le nombre de clés ne répond pas à la taille déclarée du tableau."""
    try:
        m = _MOON_TABLE.search((root / MOON_TEXTURES_SOURCE).read_text(encoding="utf-8"))
    except OSError:
        return None
    keys = _MOON_KEY.findall(m["body"]) if m else []
    return keys if m and keys and len(keys) == int(m["n"]) else None


def moon_texture_checks(root: Path, textures_dir: Path, sha256) -> list[Check]:
    """CA-150, CA-152 : les textures de lunes que le produit attend sont dans `<portable>/assets/textures` (KTX2 hors git, D49 : un clone ou
    un dossier portable construit sans elles rend les lunes en gris uni, sans autre signal que le journal). Manquante : FAIL ; SHA-256
    consignés. `sha256` : fonction fichier -> hexadécimal (injectée)."""
    ca, name = "CA-152", "textures des lunes dans le dossier portable"
    keys = moon_texture_keys(root)
    if keys is None:
        return [Check(ca, name, FAIL, f"table MOON_TEXTURES illisible dans {MOON_TEXTURES_SOURCE.as_posix()}", "table lue", "CA-137",
                      "non prouvé : la liste attendue vient du source du rendu")]
    absent = [k for k in keys if not (textures_dir / f"{k}.ktx2").is_file()]
    out = [Check(ca, name, verdict(not absent), f"{len(keys) - len(absent)}/{len(keys)} présentes" + (f", absentes : {', '.join(absent)}" if absent else ""),
                 f"{len(keys)}/{len(keys)} (`<clé>.ktx2`)", "CA-137", str(textures_dir))]
    sums = "; ".join(f"{k} {sha256(textures_dir / f'{k}.ktx2')[:16]}" for k in keys if k not in absent)
    out.append(Check(ca, "textures des lunes (SHA-256, 16 premiers caractères)", INFO, f"{len(keys) - len(absent)} fichiers", "consigné", detail=sums))
    return out


def altitude_check(planet: str, stats: dict) -> Check:
    """Caméra à moins de `ALTITUDE_MAX_RADII` rayons de la planète sur toute la fenêtre mesurée ; planète sans rayon connu : FAIL."""
    name = f"[{planet}] la caméra est près de la planète (recherche réussie)"
    radius = PLANET_RADIUS_M.get(planet)
    if radius is None:
        return Check("CA-152", name, FAIL, f"rayon de {planet} inconnu du harnais", f"<= {ALTITUDE_MAX_RADII:g} rayons")
    limit = ALTITUDE_MAX_RADII * radius
    alt_min, alt_max = stats["altitudeMinM"], stats["altitudeMaxM"]
    return Check("CA-152", name, verdict(alt_max <= limit), f"altitude {alt_min:.3g} à {alt_max:.3g} m ({alt_min / radius:.1f} à {alt_max / radius:.1f} rayons)",
                 f"<= {limit:.3g} m ({ALTITUDE_MAX_RADII:g} rayons)", "IAU 2015 B3",
                 "altitude de la fenêtre mesurée ; sinon la recherche n'a pas cadré la planète : relire la capture")


def shot_checks(planet: str, stats: dict | None, capture: Path, run: dict | None) -> list[Check]:
    ca = "CA-152"
    out = []
    size = capture.stat().st_size if capture.is_file() else 0
    out.append(Check(ca, f"[{planet}] capture plein écran conservée", verdict(size > 0), f"{size / 1e3:.0f} ko", "> 0",
                     detail=str(capture) if size else "drive.ps1 n'a pas écrit la capture"))
    if stats is None:
        out.append(Check(ca, f"[{planet}] mesure plein écran", FAIL, "frames.csv inexploitable", "fenêtre >= 2 frames"))
        return out
    planets = stats["gpuPassMsMedian"].get("planets")
    out += [
        Check(ca, f"[{planet}] passe planètes, médiane GPU, plein écran avec ombres (consigné)", INFO,
              "absente" if planets is None else f"{planets:.4f} ms", "consigné", "défaut de la validation 003 § 7",
              "mesure « produit » à présenter à l'owner (la spec ne fixe pas de seuil au produit)"),
        Check(ca, f"[{planet}] temps GPU total, médiane (consigné)", INFO, f"{stats['gpuTotalMsMedian']:.3f} ms", "consigné"),
        Check(ca, f"[{planet}] fps médian et p99 (consigné)", INFO, f"{stats['fpsMedian']:.1f} i/s ; p99 {stats['frameMsP99']:.2f} ms", "consigné"),
        Check(ca, f"[{planet}] fenêtre mesurée", verdict(stats["windowS"] >= 8.0), f"{stats['windowS']:.1f} s", ">= 8 s"),
        altitude_check(planet, stats),
        shadows_active_check(run, planet),
    ]
    return out
