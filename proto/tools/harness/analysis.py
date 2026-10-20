"""Analyse de frames.csv, centroid.csv, zfight.csv, stars.csv et des captures (statistiques calculées par le harnais seul).

Formats non fixés par la spec (retenus ici, voir retour Q1) :
  centroid.csv : frame,cx_px,cy_px           (centroïde du masque du cube ; cellules vides = masque vide -> FAIL)
  zfight.csv   : frame,phase,blue_px         (phase = origin | far ; blue_px = pixels bleus dans l'empreinte rouge, bord 2 px exclu)
  stars.csv    : star_id,x_px,y_px[,aim_x,aim_y,aim_z]   (une ligne par étoile visée, position projetée mesurée)
"""
from __future__ import annotations

import math
from pathlib import Path

from . import contracts
from .contracts import num, read_csv
from .errors import ContractViolation
from .results import ALERT, FAIL, INFO, PASS, Check, verdict
from .stats import median, percentile_nearest_rank

PC_M = 648000.0 / math.pi * 149597870700.0  # parsec IAU 2015 B2, en m
FPS_MIN, P99_MAX_MS = 60.0, 25.0
GPU_TARGET_MS, GPU_ALERT_MS = 6.0, 9.0
JITTER_MAX_PX = 0.5
ZFIGHT_COVER_MIN = 0.99
STARS_MAX_PX = 1.0
FOV_DEG = 60.0


def select_window(frames: dict[str, list[float]], duration_s: float, warmup_s: float,
                  warmup_in_file: bool | None = True) -> tuple[dict[str, list[float]], bool]:
    """Retire `warmupS` du début (§ 4.4: frames.csv contient les frames de chauffe, t_wall_s relatif à la première).

    warmup_in_file=None active la détection (durée couverte > duration + warmup/2) pour d'anciens fichiers.
    """
    t = frames["t_wall_s"]
    span = t[-1] - t[0]
    if warmup_in_file is None:
        warmup_in_file = span > duration_s + warmup_s / 2.0
    if not warmup_in_file:
        return frames, False
    t_cut = t[0] + warmup_s
    idx = [i for i, x in enumerate(t) if x >= t_cut]
    if len(idx) < 2:
        raise ContractViolation("frames.csv: moins de 2 frames après la chauffe")
    return {k: [v[i] for i in idx] for k, v in frames.items()}, True


def frame_stats(frames: dict[str, list[float]]) -> dict:
    """fps médian et p99 du temps de frame (intervalle t_wall_s), temps GPU/CPU médians, bornages."""
    t = frames["t_wall_s"]
    dt_ms = [(b - a) * 1000.0 for a, b in zip(t, t[1:])]
    gpu_cols = sorted(c for c in frames if c.startswith("gpu_") and c.endswith("_ms"))
    return {
        "frames": len(t),
        "windowS": t[-1] - t[0],
        "fpsMedian": 1000.0 / median(dt_ms),
        "frameMsP99": percentile_nearest_rank(dt_ms, 0.99),
        "frameMsMax": max(dt_ms),
        "cpuFrameMsMedian": median(frames["cpu_frame_ms"]),
        "cpuSubmitMsMedian": median(frames["cpu_submit_ms"]),
        "gpuTotalMsMedian": median(frames["gpu_total_ms"]),
        "gpuPassMsMedian": {c[4:-3]: median(frames[c]) for c in gpu_cols if c != "gpu_total_ms"},
        "clampCount": int(sum(frames["sim_clamped"])),
        "altitudeMinM": min(frames["cam_altitude_m"]),
        "altitudeMaxM": max(frames["cam_altitude_m"]),
    }


def gpu_by_decade(frames: dict[str, list[float]]) -> dict[int, dict]:
    """Médianes GPU (par passe) par décade d'altitude de la caméra : décade d = [10^d ; 10^(d+1)[ m, d = floor(log10 h)."""
    groups: dict[int, list[int]] = {}
    for i, h in enumerate(frames["cam_altitude_m"]):
        if h > 0 and math.isfinite(h):
            groups.setdefault(math.floor(math.log10(h)), []).append(i)
    cols = sorted(c for c in frames if c.startswith("gpu_") and c.endswith("_ms"))
    return {d: {"frames": len(ix), **{c[4:-3]: median([frames[c][i] for i in ix]) for c in cols}} for d, ix in sorted(groups.items())}


def check_path_run(stats: dict, label: str = "") -> list[Check]:
    """CA-20 pour un passage `path` ; CA-21 (temps GPU médian, consigné, alerte > 9 ms)."""
    tag = f" [{label}]" if label else ""
    out = [
        Check("CA-20", "fps médian" + tag, verdict(stats["fpsMedian"] >= FPS_MIN), f"{stats['fpsMedian']:.1f}", f">= {FPS_MIN:g}"),
        Check("CA-20", "p99 du temps de frame" + tag, verdict(stats["frameMsP99"] <= P99_MAX_MS),
              f"{stats['frameMsP99']:.2f} ms", f"<= {P99_MAX_MS:g} ms"),
        Check("CA-20", "bornages d'horloge sur la fenêtre" + tag, verdict(stats["clampCount"] == 0),
              str(stats["clampCount"]), "0"),
    ]
    g = stats["gpuTotalMsMedian"]
    out.append(Check("CA-21", "temps GPU médian" + tag, ALERT if g > GPU_ALERT_MS else INFO, f"{g:.2f} ms",
                     f"<= {GPU_TARGET_MS:g} ms (alerte > {GPU_ALERT_MS:g})",
                     detail="" if g <= GPU_TARGET_MS else "au-dessus de la cible consignée"))
    return out


def check_path_altitude(stats: dict) -> Check:
    """Cohérence du scénario path: altitude de 2 m à 1e26 m (profil h(t) = 2 m x (5e25)^u)."""
    lo, hi = stats["altitudeMinM"], stats["altitudeMaxM"]
    ok = lo <= 10.0 and 0.9e26 <= hi <= 1.1e26
    return Check("CA-20", "profil d'altitude du scénario path", verdict(ok), f"min {lo:.3g} m, max {hi:.3g} m",
                 "min <= 10 m, max ~ 1e26 m", detail="" if ok else "le scénario ne parcourt pas 2 m -> 1e26 m")


def check_drawcalls(stats: dict) -> Check:
    return Check("CA-28", "temps CPU de soumission médian (drawcalls)", INFO, f"{stats['cpuSubmitMsMedian']:.3f} ms", "consigné")


def check_jitter(path: str | Path) -> Check:
    header, rows = read_csv(path)
    for c in ("frame", "cx_px", "cy_px"):
        if c not in header:
            return Check("CA-23", "tremblement", FAIL, "", "", detail=f"centroid.csv: colonne {c} manquante")
    xs, ys, masks = [], [], []
    for i, r in enumerate(rows):
        if "mask_px" in header:
            masks.append(num(r, "mask_px", f"centroid.csv ligne {i + 2}"))
        x, y = num(r, "cx_px", f"centroid.csv ligne {i + 2}"), num(r, "cy_px", f"centroid.csv ligne {i + 2}")
        if not (math.isfinite(x) and math.isfinite(y)):
            return Check("CA-23", "tremblement", FAIL, "", f"<= {JITTER_MAX_PX} px",
                         detail=f"masque vide ou centroïde non fini à la ligne {i + 2}")
        xs.append(x)
        ys.append(y)
    if len(xs) < 2:
        return Check("CA-23", "tremblement", FAIL, "", "", detail="moins de 2 frames")
    if "mask_px" not in header or min(masks) <= 0:  # § 4.5 : masque vide = FAIL ; sans mask_px le centroïde ne prouve rien
        return Check("CA-23", "masque du cube non vide", FAIL, f"min {min(masks):g} px" if masks else "colonne mask_px absente",
                     "mask_px > 0 à chaque frame (§ 4.5)", "ENF-21")
    mx, my = sum(xs) / len(xs), sum(ys) / len(ys)
    dev = max(math.hypot(x - mx, y - my) for x, y in zip(xs, ys))
    return Check("CA-23", "écart max du centroïde à sa moyenne", verdict(dev <= JITTER_MAX_PX), f"{dev:.4f} px",
                 f"<= {JITTER_MAX_PX} px", "ENF-21", f"{len(xs)} frames, masque {min(masks):g} à {max(masks):g} px, moyenne ({mx:.3f}, {my:.3f})")


def check_zfight(path: str | Path) -> list[Check]:
    header, rows = read_csv(path)
    for c in ("frame", "phase", "blue_px"):
        if c not in header:
            return [Check("CA-24", "z-fighting", FAIL, "", "", detail=f"zfight.csv: colonne {c} manquante")]
    per: dict[str, list[float]] = {}
    cover: list[float] = []
    has_cov = "red_px" in header and "footprint_px" in header
    for i, r in enumerate(rows):
        if has_cov:
            fp = num(r, "footprint_px", f"zfight.csv ligne {i + 2}")
            cover.append(num(r, "red_px", f"zfight.csv ligne {i + 2}") / fp if fp > 0 else 0.0)
        ph = r["phase"].strip()
        if ph not in ("origin", "far"):
            return [Check("CA-24", "z-fighting", FAIL, "", "", detail=f"ligne {i + 2}: phase {ph!r} (origin|far attendu)")]
        per.setdefault(ph, []).append(num(r, "blue_px", f"zfight.csv ligne {i + 2}"))
    out = []
    for ph in ("origin", "far"):
        v = per.get(ph, [])
        if not v:
            out.append(Check("CA-24", f"pixels bleus, phase {ph}", FAIL, "aucune frame", "0 sur toutes les frames", "ENF-21"))
            continue
        out.append(Check("CA-24", f"pixels bleus, phase {ph}", verdict(max(v) == 0 and min(v) >= 0),
                         f"max {max(v):g} sur {len(v)} frames", "0 sur toutes les frames", "ENF-21"))
    # § 4.5 : sans couverture rouge >= 0,99, « 0 pixel bleu » peut être vide de sens
    out.append(Check("CA-24", "couverture rouge de l'empreinte (red_px / footprint_px)", verdict(has_cov and min(cover) >= ZFIGHT_COVER_MIN),
                     f"min {min(cover):.4f}" if has_cov else "colonnes red_px / footprint_px absentes", f">= {ZFIGHT_COVER_MIN} (§ 4.5)", "ENF-21"))
    return out


def brightest_stars(catalog_csv: str | Path, n: int = 20) -> list[dict]:
    """Les n étoiles les plus brillantes (mag croissante), hors Soleil (id 0 ou mag < -20)."""
    _, rows = read_csv(catalog_csv)
    cand = [r for r in rows if r["id"].strip() != "0" and float(r["mag"]) > -20.0]
    cand.sort(key=lambda r: (float(r["mag"]), int(r["id"])))
    return [{"id": r["id"].strip(), "pc": [float(r["x_pc"]), float(r["y_pc"]), float(r["z_pc"])], "mag": float(r["mag"])}
            for r in cand[:n]]


def star_direction(pc: list[float], observer_m: list[float] | None = None) -> list[float]:
    v = [p * PC_M - (observer_m[i] if observer_m else 0.0) for i, p in enumerate(pc)]
    n = math.sqrt(sum(x * x for x in v))
    return [x / n for x in v]


def px_angle_rad(height_px: int, fov_deg: float = FOV_DEG) -> float:
    """Angle au centre d'un pixel (champ vertical fov_deg, projection sténopé)."""
    f = (height_px / 2.0) / math.tan(math.radians(fov_deg) / 2.0)
    return math.atan(1.0 / f)


def check_stars(path: str | Path, catalog_csv: str | Path, *, width: int = 1920, height: int = 1080,
                observer_m: list[float] | None = None) -> list[Check]:
    """CA-27 (informatif): la visée successive des 20 plus brillantes met chaque étoile au centre, à 1 px près."""
    header, rows = read_csv(path)
    for c in ("star_id", "x_px", "y_px"):
        if c not in header:
            return [Check("CA-27", "direction des étoiles", FAIL, "", "", detail=f"stars.csv: colonne {c} manquante")]
    want = brightest_stars(catalog_csv)
    got = [r["star_id"].strip() for r in rows]
    out = [Check("CA-27", "20 étoiles les plus brillantes visées (ids et ordre)", verdict(got == [w["id"] for w in want]),
                 f"{len(got)} lignes", "20 ids de mag croissante, Soleil exclu", detail="" if got == [w["id"] for w in want]
                 else f"attendu {[w['id'] for w in want][:5]}…, reçu {got[:5]}…")]
    worst, worst_aim = 0.0, 0.0
    ang = px_angle_rad(height)
    for r, w in zip(rows, want):
        x, y = num(r, "x_px", "stars.csv"), num(r, "y_px", "stars.csv")
        d = min(math.hypot(x - cx, y - cy) for cx, cy in ((width / 2, height / 2), ((width - 1) / 2, (height - 1) / 2)))
        worst = max(worst, d)
        if all(k in r for k in ("aim_x", "aim_y", "aim_z")):
            a = [num(r, k, "stars.csv") for k in ("aim_x", "aim_y", "aim_z")]
            na = math.sqrt(sum(v * v for v in a))
            cosang = sum(u * v for u, v in zip([v / na for v in a], star_direction(w["pc"], observer_m)))
            worst_aim = max(worst_aim, math.acos(max(-1.0, min(1.0, cosang))) / ang)
    ok = worst <= STARS_MAX_PX and worst_aim <= STARS_MAX_PX
    out.append(Check("CA-27", "écart position projetée / direction catalogue", INFO if ok else ALERT,
                     f"{worst:.3f} px (visée: {worst_aim:.3f} px équivalents)", f"<= {STARS_MAX_PX} px"))
    return out


OFFAXIS_MIN_DEG = 5.0  # en deçà, la visée ne sort pas du centre : le fichier n'exerce pas la projection hors centre


def _project(d: list[float], aim: list[float], width: int, height: int) -> tuple[float, float] | None:
    """Projection sténopé indépendante de l'application : haut de caméra au plus près de +Z ICRF (convention de la variante cpp)."""
    f = [v / math.sqrt(sum(x * x for x in aim)) for v in aim]
    r = [f[1], -f[0], 0.0]  # f x (0,0,1)
    nr = math.sqrt(sum(x * x for x in r))
    if nr < 1e-9:
        return None
    r = [x / nr for x in r]
    u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]]  # r x f
    df = sum(a * b for a, b in zip(d, f))
    if df <= 0:
        return None
    focal = 1.0 / math.tan(math.radians(FOV_DEG) / 2.0)
    nx = focal / (width / height) * sum(a * b for a, b in zip(d, r)) / df
    ny = -focal * sum(a * b for a, b in zip(d, u)) / df
    return (nx + 1.0) * 0.5 * width, (ny + 1.0) * 0.5 * height


def check_stars_offaxis(path: str | Path, catalog_csv: str | Path, *, width: int = 1920, height: int = 1080) -> list[Check]:
    """Optionnel (variante cpp) : stars-offaxis.csv, visée décalée de 6 à 24 degrés ; position attendue recalculée ici
    depuis le catalogue et la visée enregistrée (pas depuis expected_x_px, qui vient de l'application)."""
    header, rows = read_csv(path)
    miss = [c for c in ("star_id", "x_px", "y_px", "aim_x", "aim_y", "aim_z") if c not in header]
    if miss:
        return [Check("CA-27", "projection hors centre", FAIL, "", "", detail=f"stars-offaxis.csv: colonnes manquantes {miss}")]
    want = brightest_stars(catalog_csv)
    got = [r["star_id"].strip() for r in rows]
    ids_ok = got == [w["id"] for w in want]
    out = [Check("CA-27", "hors centre : 20 étoiles les plus brillantes (ids et ordre)", verdict(ids_ok), f"{len(got)} lignes",
                 "20 ids de mag croissante, Soleil exclu")]
    if not ids_ok:
        return out
    worst, off_min, off_max, bad = 0.0, 1e9, 0.0, []
    for r, w in zip(rows, want):
        x, y = num(r, "x_px", "stars-offaxis.csv"), num(r, "y_px", "stars-offaxis.csv")
        aim = [num(r, k, "stars-offaxis.csv") for k in ("aim_x", "aim_y", "aim_z")]
        d = star_direction(w["pc"])
        na = math.sqrt(sum(v * v for v in aim))
        off = math.degrees(math.acos(max(-1.0, min(1.0, sum(a / na * b for a, b in zip(aim, d))))))
        off_min, off_max = min(off_min, off), max(off_max, off)
        exp = _project(d, aim, width, height)
        if exp is None or not (math.isfinite(x) and math.isfinite(y)):
            bad.append(w["id"])
            continue
        worst = max(worst, math.hypot(x - exp[0], y - exp[1]))
    ok = not bad and worst <= STARS_MAX_PX
    out.append(Check("CA-27", "hors centre : écart position projetée / projection recalculée", INFO if ok else ALERT,
                     f"{worst:.3f} px" + (f", étoiles non mesurées/hors champ {bad}" if bad else ""), f"<= {STARS_MAX_PX} px"))
    out.append(Check("CA-27", "hors centre : décalage de visée", verdict(off_min >= OFFAXIS_MIN_DEG),
                     f"{off_min:.1f} à {off_max:.1f} deg", f">= {OFFAXIS_MIN_DEG:g} deg (sinon la projection hors centre n'est pas exercée)"))
    return out


def check_shots(out_dir: str | Path, width: int = 1920, height: int = 1080) -> list[Check]:
    """Contrôle automatique des 6 captures (présence, taille, non uniformité). Le jugement CA-26 reste à l'owner (D)."""
    from . import png
    found: dict[int, Path] = {}
    for p in sorted(Path(out_dir).glob("*.png")):
        m = contracts.SHOT_RE.match(p.name)
        if m:
            found.setdefault(int(m.group(1)), p)
    out = []
    for i in range(1, 7):
        if i not in found:
            out.append(Check("CA-26", f"capture {i}", FAIL, "absente", "shot-<n>*.png"))
            continue
        try:
            info = png.stats(found[i])
        except ContractViolation as exc:
            out.append(Check("CA-26", f"capture {i}", FAIL, "", "PNG valide", detail=str(exc)))
            continue
        ok = (info["width"], info["height"]) == (width, height) and info["stddev"] > 0.0
        out.append(Check("CA-26", f"capture {i} (contrôle automatique)", verdict(ok),
                         f"{info['width']}x{info['height']}, moyenne {info['mean']:.1f}, écart-type {info['stddev']:.1f}",
                         f"{width}x{height}, image non uniforme", detail="revue visuelle owner requise (D)"))
    return out
