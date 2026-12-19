"""Contrôles du lot 4c (purs, testés) : chaque fonction rend des `Check` PASS / FAIL / ALERT / INFO.

Règles du harnais Q3 conservées : une mesure non prouvée (ligne absente, sortie illisible) n'est jamais un PASS. Les cinq points
d'instrumentation du produit (I-1 à I-5, PROTOCOLE.md § 7) sont livrés (9711115, c782801) : une ligne de banc absente est donc un FAIL
(la mesure devait exister) ; une preuve de contenu absente d'un `run.json` ou d'un `scene.json` (binaire antérieur au lot 4c) reste un ALERT.
"""
from __future__ import annotations

import json
import math
from pathlib import Path

from harness.results import ALERT, FAIL, INFO, PASS, Check, verdict

from . import parsers

SHADOW_SUB_BUDGET_MS = 2.6      # D117 (2026-11-24), `SUB_BUDGET_MS` de crates/render/tests/shadows_cost.rs : CA-127
PUBLISH_MAX_MS = 0.45           # ADR-0028, ADR-0029 § 7 : CA-96
LATENCY_MAX_S = 0.5             # CA-45, repris par CA-159
LATENCY_TRIALS = 20             # « médiane de 20 »
TM_COST_MAX_RATIO = 1.2         # D111 : CA-156
EXPECTED_MOONS, EXPECTED_BODIES = 12, 26      # EF-04 : 14 corps d'E1.1 + 12 lunes
ALTITUDE_MAX_M = 1.0e10         # un « plein écran » sur une planète géante est à moins de ~10^9 m ; au-delà la recherche n'a pas cadré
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
        ratio = e12 / e11
        out.append(Check(ca, tag + "coût des masses-tests E1.2 / E1.1 (médiane)", verdict(ratio <= TM_COST_MAX_RATIO), f"x{ratio:.3f}",
                         f"<= x{TM_COST_MAX_RATIO}", "D111", f"E1.1 {e11:.4f} s/an, E1.2 {e12:.4f} s/an"))
        out.append(Check(ca, tag + "J2 terrestre actif sur les masses-tests (D113)", verdict(r.get("j2_earth") == "true"),
                         r.get("j2_earth", "absent"), "true", "D113"))
        out.append(Check(ca, tag + "jeu de 10^4 masses-tests", verdict(_num(r, "test_masses") == 10_000), r.get("test_masses", "absent"), "10000"))
    got = {r.get("threads") for r in rows}
    out.append(Check(ca, "fils mesurés", verdict({"1", "6"} <= got), ", ".join(sorted(map(str, got))), "1 et 6", "B0-5"))
    return out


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
        out.append(Check(ca, f"[{r.get('threads', '?')} fil(s)] monde avec les 12 lunes", verdict(r.get("moons") == str(EXPECTED_MOONS)),
                         r.get("moons", "absent"), str(EXPECTED_MOONS)))
        out.append(Check(ca, f"[{r.get('threads', '?')} fil(s)] jeu de 10^4 masses-tests", verdict(_num(r, "test_masses") == 10_000),
                         r.get("test_masses", "absent"), "10000"))
    return out


# ---------------------------------------------------------------------------------------------------------------------
# CA-159 : latence d'un événement immédiat
# ---------------------------------------------------------------------------------------------------------------------
def latency_checks(by_class: dict[str, list[float]], threshold_s: float = LATENCY_MAX_S, trials: int = LATENCY_TRIALS) -> list[Check]:
    ca = "CA-159"
    if not by_class:
        return [Check(ca, "latence d'un événement immédiat", FAIL, "ca45-latency.csv vide ou absent", f"<= {threshold_s} s", detail="non prouvé")]
    out = []
    for cls in sorted(by_class):
        v = by_class[cls]
        med = parsers.median_inf(v)
        n_inf = sum(1 for x in v if math.isinf(x))
        out.append(Check(ca, f"[{cls}] nombre d'essais", verdict(len(v) >= trials), str(len(v)), f">= {trials}", "CA-45"))
        out.append(Check(ca, f"[{cls}] latence (image exacte), médiane", verdict(med <= threshold_s),
                         "infinie" if math.isinf(med) else f"{med:.3f} s", f"<= {threshold_s} s", "CA-45",
                         f"min {min(v):.3f} s, max {max(v):.3f} s, {n_inf} essai(s) sans image" if v else ""))
    if "Lune" not in by_class:
        out.append(Check(ca, "événement sur une lune (coupe du sous-système)", FAIL, "classe `Lune` absente de la mesure", "présente",
                         "CA-159", "non prouvé : le banc p6f_ca45_latency joue le monde du produit (26 corps, 12 lunes) et 20 essais `Lune` "
                         "(`modify-body` du GM d'Io, point I-4) ; ca45-latency.csv n'en porte aucun"))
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


def shadows_active_check(run: dict | None, label: str) -> Check:
    """Preuve que les ombres étaient actives pendant la passe : `run.json` doit porter `shadows.enabled` (écrit par `crates/app/src/shell.rs`
    et par le lab depuis 9711115, point I-1). Absent : ALERT (binaire antérieur au lot 4c), jamais un PASS par défaut."""
    sh = (run or {}).get("shadows")
    if isinstance(sh, dict) and sh.get("enabled") is True:
        return Check("CA-150", f"[{label}] ombres actives (run.json)", PASS, "shadows.enabled = true", "true", "CA-150")
    if isinstance(sh, dict):
        return Check("CA-150", f"[{label}] ombres actives (run.json)", FAIL, f"shadows = {sh}", "shadows.enabled = true", "CA-150")
    return Check("CA-150", f"[{label}] ombres actives (run.json)", ALERT, "champ `shadows` absent de run.json", "shadows.enabled = true",
                 "CA-150", "preuve absente : `run.json` d'un binaire antérieur à 9711115 (point I-1 livré, PROTOCOLE.md § 7) ; le réglage par "
                 "défaut du produit est « ombres actives » (PostSettings), à confirmer par les captures")


LAB_E12_BODIES, LAB_E12_MOONS = 26, 12     # `lab path --scene e12` (crates/lab/src/bodies.rs, `Scene::e12`)


def read_scene_json(pass_dir: Path) -> dict | None:
    """`scene.json` écrit par `lab path` dans le dossier de la passe (corps, lunes, corps aplatis réellement rendus) ; `None` si absent."""
    try:
        data = json.loads((pass_dir / "scene.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) else None


def lab_scene_check(scene: dict | None, run: dict | None, label: str) -> Check:
    """`lab path --scene e12` porte le contenu d'E1.2 (26 corps, 12 lunes, aplatissement) avec les ombres actives (`run.json`). Preuve
    absente (`scene.json` d'un lab ancien) : ALERT, jamais un PASS par défaut ; contenu différent ou ombres coupées : FAIL."""
    name = f"[{label}] `path` avec le contenu E1.2 (26 corps, 12 lunes, aplatissement, ombres)"
    expected = f"{LAB_E12_BODIES} corps dont {LAB_E12_MOONS} lunes, corps aplatis > 0, shadows.enabled = true"
    if not isinstance(scene, dict):
        return Check("CA-152", name, ALERT, "scene.json absent", expected, "CA-152", "preuve absente : `scene.json` non écrit (lab antérieur à 9711115, point I-5 livré) ou passe sans scène")
    bodies, moons, flat = scene.get("bodies"), scene.get("moons"), scene.get("flattened")
    sh = (run or {}).get("shadows")
    shadows_on = isinstance(sh, dict) and sh.get("enabled") is True
    ok = bodies == LAB_E12_BODIES and moons == LAB_E12_MOONS and isinstance(flat, int) and flat > 0 and shadows_on
    measured = f"{bodies} corps dont {moons} lunes, {flat} aplatis, ombres {'actives' if shadows_on else 'ABSENTES ou coupées'}"
    return Check("CA-152", name, verdict(ok), measured, expected, "CA-152")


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
        Check(ca, f"[{planet}] la caméra est près de la planète (recherche réussie)", verdict(stats["altitudeMaxM"] < ALTITUDE_MAX_M),
              f"altitude {stats['altitudeMinM']:.3g} à {stats['altitudeMaxM']:.3g} m", f"< {ALTITUDE_MAX_M:.0e} m",
              detail="altitude de la fenêtre mesurée ; sinon la recherche n'a pas cadré la planète : relire la capture"),
        shadows_active_check(run, planet),
    ]
    return out
