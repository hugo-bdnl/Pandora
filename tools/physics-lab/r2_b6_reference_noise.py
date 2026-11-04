"""R2 / B6 : bruit statistique et biais de quadrature de la référence Monte-Carlo de l'atmosphère.

Portage Python ligne à ligne de `crates/render/src/atmosphere/reference.rs` (état du 2026-11-04), pour mesurer :
  1. l'erreur-type relative de l'estimateur à 60 000 chemins (écart-type par chemin / moyenne / sqrt(N)) ;
  2. le biais de la transmittance solaire intégrée par 48 points milieu (contre 20 000 points).
Usage : python -I tools/physics-lab/r2_b6_reference_noise.py [chemins_par_cas]
Aucune dépendance hors numpy. Ne valide pas le rendu : seulement la référence.
"""
import math
import random
import sys

import numpy as np

# Constantes recopiées de `atmosphere::EARTH` (Hillaire 2020, SkyAtmosphereCommon.cpp ; albédo du sol 0,294).
RG, RT = 6371.0, 6471.0
HR, HM = 8.0, 1.2
BR = [0.005802, 0.013558, 0.033100]
BM_S, BM_E, G = 0.003996, 0.004440, 0.8
BO = [0.000650, 0.001881, 0.000085]
OZ_C, OZ_W = 25.0, 15.0
ALB = 0.294


def coeffs(c, h):
    r = BR[c] * math.exp(-h / HR)
    md = math.exp(-h / HM)
    o = BO[c] * max(0.0, 1.0 - abs(h - OZ_C) / OZ_W)
    return r, BM_S * md, r + BM_E * md + o


def ext_vec(c, h):
    o = BO[c] * np.maximum(0.0, 1.0 - np.abs(h - OZ_C) / OZ_W)
    return BR[c] * np.exp(-h / HR) + BM_E * np.exp(-h / HM) + o


def entry(o, d, rad):
    b = o @ d
    p = o - d * b
    h2 = rad * rad - p @ p
    if h2 < 0:
        return None
    t = -b - math.sqrt(h2)
    return t if t >= 0 else None


def exit_(o, d, rad):
    b = o @ d
    p = o - d * b
    return max(0.0, -b + math.sqrt(max(0.0, rad * rad - p @ p)))


def sun_t(c, pos, sun, steps=48):
    if entry(pos, sun, RG) is not None:
        return 0.0
    length = exit_(pos, sun, RT)
    dt = length / steps
    s = (np.arange(steps) + 0.5) * dt
    pts = pos[None, :] + s[:, None] * sun[None, :]
    h = np.linalg.norm(pts, axis=1) - RG
    return math.exp(-ext_vec(c, h).sum() * dt)


def p_ray(x):
    return 3 / (16 * math.pi) * (1 + x * x)


def p_mie(x):
    return 3 / (8 * math.pi) * (1 - G * G) / (2 + G * G) * (1 + x * x) / (1 + G * G - 2 * G * x) ** 1.5


def rot(d, ct, rng):
    st = math.sqrt(max(0.0, 1 - ct * ct))
    ph = 2 * math.pi * rng.random()
    helper = np.array([1.0, 0, 0]) if abs(d[0]) < 0.9 else np.array([0, 1.0, 0])
    u = np.cross(d, helper)
    u /= np.linalg.norm(u)
    v = np.cross(d, u)
    return d * ct + u * st * math.cos(ph) + v * st * math.sin(ph)


def s_ray(rng):
    while True:
        x = 2 * rng.random() - 1
        if 2 * rng.random() < 1 + x * x:
            return x


def s_mie(rng):
    while True:
        u = rng.random()
        x = (1 + G * G - ((1 - G * G) / (1 - G + 2 * G * u)) ** 2) / (2 * G)
        if rng.random() < 0.5 * (1 + x * x):
            return x


def one_path(c, origin, d, sun, maj, rng):
    pos = origin.copy()
    if np.linalg.norm(pos) > RT:
        t = entry(pos, d, RT)
        if t is None:
            return 0.0
        pos = pos + d * t
    acc = 0.0
    while True:
        t = -math.log(1 - rng.random()) / maj
        to_top = exit_(pos, d, RT)
        tg = entry(pos, d, RG)
        if tg is not None and t >= tg:
            if tg >= to_top:
                return acc
            n = pos + d * tg
            n /= np.linalg.norm(n)
            surf = n * (RG + 1e-6)
            cs = n @ sun
            if cs > 0:
                acc += ALB * cs / math.pi * sun_t(c, surf, sun)
            if rng.random() >= ALB:
                return acc
            u = rng.random()
            ph = 2 * math.pi * rng.random()
            st, ct = math.sqrt(u), math.sqrt(1 - u)
            helper = np.array([1.0, 0, 0]) if abs(n[0]) < 0.9 else np.array([0, 1.0, 0])
            a = np.cross(n, helper)
            a /= np.linalg.norm(a)
            b = np.cross(n, a)
            d = n * ct + a * st * math.cos(ph) + b * st * math.sin(ph)
            pos = surf
            continue
        if t >= to_top:
            return acc
        pos = pos + d * t
        rs, ms, ext = coeffs(c, np.linalg.norm(pos) - RG)
        if rng.random() * maj >= ext:
            continue
        cv = d @ sun
        acc += (rs * p_ray(cv) + ms * p_mie(cv)) / ext * sun_t(c, pos, sun)
        if rng.random() * ext >= rs + ms:
            return acc
        ct = s_ray(rng) if rng.random() * (rs + ms) < rs else s_mie(rng)
        d = rot(d, ct, rng)


N_PX = 256


def row_dir(elev_deg):
    """Direction réellement évaluée par B6 : ligne arrondie (`row_for_elevation_deg`), conversion `as u32` saturante
    (une ligne négative devient 0, donc un site > 45° est ramené à ~44,9° avec le champ de 90°)."""
    row = max(0, round((1 - math.tan(math.radians(elev_deg))) / 2 * N_PX - 0.5))
    ndc = 1 - 2 * (row + 0.5) / N_PX
    v = np.array([1.0, ndc, 0.0])
    return v / np.linalg.norm(v)


def cases():
    g = np.array([0.0, RG + 0.5, 0.0])
    out = []
    for z in (30.0, 75.0, 88.0):
        zr = math.radians(z)
        sun = np.array([math.sin(zr), math.cos(zr), 0.0])
        for e in (5.0, 30.0, 60.0):
            d = row_dir(e)
            out.append((f"sol z={z:.0f} site {e:.0f} (réel {math.degrees(math.asin(d[1])):.1f})", g, d, sun))
    orb = np.array([0.0, RG + 400.0, 0.0])
    zr = math.radians(60.0)
    sun = np.array([math.sin(zr), math.cos(zr), 0.0])
    for h in (10.0, 30.0, 60.0):
        d = row_dir(-math.degrees(math.acos((RG + h) / (RG + 400.0))))
        ht = (RG + 400.0) * math.cos(math.asin(d[1])) - RG
        out.append((f"limbe h={h:.0f} (réel {ht:.1f} km)", orb, d, sun))
    return out


def noise(n_paths):
    print(f"Erreur-type relative extrapolée à 60 000 chemins (estimée sur {n_paths} chemins/canal)")
    lum = (0.2126, 0.7152, 0.0722)
    for label, o, d, sun in cases():
        means, rel = [], []
        for c in range(3):
            maj = max(coeffs(c, float(h))[2] for h in range(101)) * 1.05
            rng = random.Random(1000 + c)
            x = np.array([one_path(c, o, d, sun, maj, rng) for _ in range(n_paths)])
            means.append(x.mean())
            rel.append(x.std(ddof=1) / x.mean() / math.sqrt(60000))
        # Canaux indépendants : variance de Y = somme des variances pondérées.
        y = sum(w * m for w, m in zip(lum, means))
        sy = math.sqrt(sum((w * m * r) ** 2 for w, m, r in zip(lum, means, rel))) / y
        print(f"  {label:<34} RVB {rel[0]*100:5.2f} {rel[1]*100:5.2f} {rel[2]*100:5.2f} %   Y {sy*100:5.2f} %")


def quadrature_bias():
    print("Biais de la transmittance solaire à 48 points (relatif, contre 20 000 points)")
    for z in (75.0, 88.0, 90.0, 92.0):
        zr = math.radians(z)
        sun = np.array([math.sin(zr), math.cos(zr), 0.0])
        for h in (0.5, 2.0, 10.0):
            p = np.array([0.0, RG + h, 0.0])
            row = []
            for c in range(3):
                a, b = sun_t(c, p, sun, 48), sun_t(c, p, sun, 20000)
                row.append(a / b - 1 if b > 0 else float("nan"))
            print(f"  z={z:5.1f}° h={h:4.1f} km  RVB " + " ".join(f"{v*100:+7.3f}" for v in row) + " %")


if __name__ == "__main__":
    quadrature_bias()
    noise(int(sys.argv[1]) if len(sys.argv) > 1 else 2000)
