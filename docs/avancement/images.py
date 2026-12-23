"""Calcule les images de la carte d'avancement (numpy et Pillow). Usage : python docs/avancement/images.py

Astres : textures de assets/textures éclairées par une source unique. Trou noir : rayons lumineux intégrés dans la métrique
de Schwarzschild. Galaxie, disque et vaisseau : procéduraux. Crédits et licences : assets/LICENSES.md.
"""
from pathlib import Path

import numpy as np
from PIL import Image

RACINE = Path(__file__).resolve().parents[2]
TEX = RACINE / "assets" / "textures"
SORTIE = Path(__file__).resolve().parent / "img"
N = 480  # taille finale, le calcul se fait au double
RNG = np.random.default_rng(7)
GRILLE = RNG.random((64, 64, 64)).astype(np.float32)


def unit(v):
    v = np.asarray(v, float)
    return v / np.linalg.norm(v)


JOUR, NUIT = unit([-0.66, 0.42, 0.62]), unit([-0.74, 0.5, -0.42])


def lin(c):
    return np.asarray(c, np.float32) ** 2.2


def bruit(p):
    """Bruit de valeur 3D, périodique sur 64."""
    i = np.floor(p).astype(int)
    f = p - i
    f = f * f * (3 - 2 * f)
    r = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (f[..., 0] if dx else 1 - f[..., 0]) * (f[..., 1] if dy else 1 - f[..., 1]) * (f[..., 2] if dz else 1 - f[..., 2])
                r = r + w * GRILLE[(i[..., 0] + dx) % 64, (i[..., 1] + dy) % 64, (i[..., 2] + dz) % 64]
    return r


def fbm(p, n=6):
    return sum(bruit(p * 2**k + 11.3 * k) / 2 ** (k + 1) for k in range(n))


def lisse(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def ecrire(nom, rgb, alpha=None, n=N, q=86):
    """rgb linéaire. Sans alpha, l'image est traitée comme de la lumière ajoutée au noir."""
    c = np.clip(rgb, 0, 1) ** (1 / 2.2)
    m = c.max(-1)
    a = m if alpha is None else np.maximum(np.clip(alpha, 0, 1), m)
    c = c / np.maximum(a, 1e-4)[..., None]
    im = Image.fromarray((np.dstack([np.clip(c, 0, 1), a]) * 255 + 0.5).astype(np.uint8), "RGBA")
    im.resize((n, round(n * im.height / im.width)), Image.LANCZOS).save(SORTIE / f"{nom}.webp", quality=q, method=6)


def plan(n, demi):
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    return (x + 0.5 - n / 2) / (n / 2) * demi, -(y + 0.5 - n / 2) / (n / 2) * demi


def texture(nom):
    return lin(np.asarray(Image.open(TEX / f"{nom}.webp").convert("RGB"), np.float32) / 255)


def lire(t, p, lon0):
    h, w = t.shape[:2]
    u = (np.arctan2(p[..., 0], p[..., 2]) / (2 * np.pi) + 0.5 + lon0 / 360) % 1 * w - 0.5
    v = np.clip((0.5 - np.arcsin(np.clip(p[..., 1], -1, 1)) / np.pi) * h - 0.5, 0, h - 1.001)
    i, j = np.floor(u).astype(int), np.floor(v).astype(int)
    f, g = (u - i)[..., None], (v - j)[..., None]
    a = t[j, i % w] * (1 - f) + t[j, (i + 1) % w] * f
    b = t[j + 1, i % w] * (1 - f) + t[j + 1, (i + 1) % w] * f
    return a * (1 - g) + b * g


def incliner(p, deg):
    c, s = np.cos(np.radians(deg)), np.sin(np.radians(deg))
    x, y, z = p[..., 0], p[..., 1], p[..., 2]
    y, z = y * c + z * s, -y * s + z * c
    return np.stack([x, y, z], -1)


def globe(nom, tex, lon=0, tilt=12, sat=0.8, gain=1.7, relief=0.0, air=None, nuages=0.0, villes=0.0, teinte=None, lum=None, anneaux=False):
    demi = 2.5 if anneaux else 1.25
    x, y = plan(2 * N, demi)
    r2 = x * x + y * y
    z = np.sqrt(np.clip(1 - r2, 0, None))
    n = np.stack([x, y, z], -1)
    p = incliner(n, tilt)
    t = texture(tex)
    c = lire(t, p, lon)
    gris = c.mean(-1, keepdims=True)
    c = gris + (c - gris) * sat
    if teinte is not None:
        c = teinte(c)
    L = JOUR if lum is None else lum
    nl = n @ L
    if relief:
        g = lire(t, p, lon).mean(-1) ** 0.5
        gy, gx = np.gradient(g)
        nl = nl + relief * N / 100 * (-gx * L[0] + gy * L[1]) * lisse(0, 0.25, z)
    jour = np.clip(nl, 0, None) ** 0.9
    voile = 0
    if nuages:
        q = p * 2.1 + 5
        w = np.stack([fbm(q + 3, 4), fbm(q + 17, 4), fbm(q + 29, 4)], -1)
        voile = lisse(0.5, 0.72, fbm(p * [2.2, 4.2, 2.2] + w * 2.6, 7)) * nuages
        c = c * (1 - voile[..., None]) + 0.62 * voile[..., None]
    rgb = c * (jour * gain)[..., None]
    if villes:
        feu = np.clip(lire(texture("earth_night_4k"), p, lon) - 0.012, 0, None) * np.array([1.25, 0.95, 0.6])
        rgb = rgb + feu * villes * (lisse(0.08, -0.12, nl) * (1 - 0.8 * voile))[..., None]
    bord = np.sqrt(r2)
    couv = np.clip((1 - bord) / (demi / N) + 0.5, 0, 1)
    alpha = couv
    if air is not None:
        k = (1 - z) ** 3.2 * couv * lisse(-0.05, 0.5, n @ L)
        rgb = rgb * (1 - 0.35 * k[..., None]) + np.array(air) * (k * 0.9)[..., None]
    rgb = rgb * couv[..., None]
    if air is not None:
        e = np.stack([x, y, 0 * x], -1) / np.maximum(bord, 1e-3)[..., None]
        h = np.exp(-(bord - 1) / 0.022) * (1 - couv) * lisse(0.0, 0.6, e @ L + 0.2 * L[2])
        rgb = rgb + np.array(air) * h[..., None] * 0.55
    if anneaux:
        rgb, alpha = poser_anneaux(rgb, alpha, x, y, z, couv, L, tilt)
    ecrire(nom, rgb, alpha)


def poser_anneaux(rgb, alpha, x, y, z, couv, L, tilt):
    bande = np.asarray(Image.open(TEX / "saturn_ring_alpha_4k.webp").convert("RGBA"), np.float32)[125] / 255
    c, s = np.cos(np.radians(tilt)), np.sin(np.radians(tilt))
    nrm = np.array([0, c, s])
    zr = -y * c / s  # plan de l'anneau vu en projection parallèle
    P = np.stack([x, y, zr], -1)
    d = np.linalg.norm(P, axis=-1)

    def ech(d):
        k = np.clip((d - 1.24) / (2.27 - 1.24), 0, 1) * (len(bande) - 1)
        e = bande[k.astype(int)]
        return lin(e[..., :3]), e[..., 3] * ((d > 1.24) & (d < 2.27))

    col, a = ech(d)
    b = P @ L
    ombre = 1 - 0.97 * ((b < 0) & (np.sum(P * P, -1) - b * b < 1))
    # ombre des anneaux sur le globe
    n = np.stack([x, y, z], -1)
    t = -(n @ nrm) / (L @ nrm)
    _, ao = ech(np.linalg.norm(n + t[..., None] * L, axis=-1))
    rgb = rgb * (1 - 0.85 * ao * (t > 0) * couv)[..., None]
    a = a * np.where((zr < z) & (couv > 0.5), 0, 1)
    return rgb * (1 - a[..., None]) + col * (a * ombre * 1.15)[..., None], np.maximum(alpha, a)


def soleil():
    x, y = plan(2 * N, 2.0)
    r = np.sqrt(x * x + y * y)
    z = np.sqrt(np.clip(1 - r * r, 0, None))
    c = lire(texture("sun_2k"), incliner(np.stack([x, y, z], -1), 8), 60).mean(-1)
    surf = (0.62 + 0.75 * c) * (0.35 + 0.65 * z**0.6)
    couv = np.clip((1 - r) / (2.0 / N) + 0.5, 0, 1)
    rgb = surf[..., None] * np.array([1.35, 0.86, 0.42]) * couv[..., None]
    th = np.arctan2(y, x)
    jet = fbm(np.stack([np.cos(th) * 3 + 9, np.sin(th) * 3 + 9, r * 0.5], -1), 5)
    cour = np.exp(-(r - 1) / 0.16) * (0.35 + 1.3 * jet) * (1 - couv) * lisse(2, 1.3, r)
    ecrire("e1", rgb + cour[..., None] * np.array([0.75, 0.33, 0.10]) * 0.75, couv)


def disque():
    """Disque protoplanétaire : poussière, sillons creusés par des planètes, étoile jeune."""
    x, y = plan(2 * N, 1.0)
    a = np.radians(-18)
    u, v = x * np.cos(a) + y * np.sin(a), (-x * np.sin(a) + y * np.cos(a)) / 0.42
    r, th = np.hypot(u, v), np.arctan2(v, u)
    ec = th + 2.2 * np.log(r + 0.03)
    grain = fbm(np.stack([np.cos(ec) * r * 14 + 20, np.sin(ec) * r * 14 + 20, 0 * r + 3], -1), 6)
    dens = np.exp(-r / 0.34) * lisse(0.95, 0.6, r) * lisse(0.03, 0.09, r)
    for r0, w, k in ((0.24, 0.016, 0.8), (0.40, 0.024, 0.88), (0.60, 0.022, 0.7)):
        dens = dens * (1 - k * np.exp(-(((r - r0) / w) ** 2)))
    i = dens * (0.35 + 1.5 * grain) * (1 + 0.35 * np.sign(-v) * lisse(0, 0.3, abs(v)))
    chaud = np.exp(-r / 0.16)[..., None]
    rgb = i[..., None] * (np.array([1.0, 0.44, 0.17]) * (1 - chaud) + np.array([1.5, 1.0, 0.62]) * chaud) * 1.25
    d = np.hypot(x, y)
    rgb = rgb + (np.exp(-((d / 0.022) ** 2)) * 3 + np.exp(-d / 0.045) * 0.7)[..., None] * np.array([1, 0.87, 0.7])
    ecrire("e2", rgb)


def galaxie():
    x, y = plan(2 * N, 1.0)
    a = np.radians(24)
    u, v = x * np.cos(a) + y * np.sin(a), (-x * np.sin(a) + y * np.cos(a)) / 0.55
    r, th = np.hypot(u, v) + 1e-4, np.arctan2(v, u)
    p = np.stack([u * 9 + 20, v * 9 + 20, 0 * u + 7], -1)
    n1, n2 = fbm(p, 7), fbm(p * 2.3 + 31, 6)
    ph = 2 * (th - 3.1 * np.log(r)) + (n1 - 0.5) * 3
    bras = (0.5 + 0.5 * np.cos(ph)) ** 2.2
    pous = (0.5 + 0.5 * np.cos(ph + 0.95)) ** 6 * lisse(0.45, 0.6, n2)
    disc = np.exp(-r / 0.27) * lisse(1, 0.65, r)
    etoiles = RNG.random(x.shape) ** 60 * 9
    lum = disc * (0.10 + 0.95 * bras * (0.3 + 1.5 * n1)) * (1 + etoiles * bras * 0.35)
    coul = np.array([0.55, 0.72, 1.05]) * (1 - np.exp(-r / 0.2))[..., None] + np.array([1.1, 0.84, 0.56]) * np.exp(-r / 0.2)[..., None]
    rgb = lum[..., None] * coul * 1.6
    rgb = rgb + (disc * bras * lisse(0.66, 0.78, n2))[..., None] * np.array([0.9, 0.22, 0.32]) * 0.6
    rgb = rgb * (1 - 0.8 * pous * lisse(0.05, 0.16, r))[..., None]
    d = np.hypot(u, v * 0.7)
    rgb = rgb + (np.exp(-d / 0.05) * 1.1 + np.exp(-d / 0.13) * 0.22)[..., None] * np.array([1, 0.83, 0.58])
    ecrire("e3", rgb)


def trou_noir():
    """Photons remontés depuis l'observateur : x'' = -3/2 h² x / r⁵, rayon de Schwarzschild = 1."""
    x, y = plan(2 * N, 9.5)
    inc = np.radians(8)
    cam, av = np.array([0, np.sin(inc), np.cos(inc)]) * 30, -np.array([0, np.sin(inc), np.cos(inc)])
    ht = np.array([0, np.cos(inc), -np.sin(inc)])
    pos = (cam + x[..., None] * np.array([1, 0, 0]) + y[..., None] * ht).reshape(-1, 3)
    vit = np.broadcast_to(av, pos.shape).copy()
    h2 = np.sum(np.cross(pos, vit) ** 2, -1)
    rgb, trans, vif = np.zeros_like(pos), np.ones(len(pos)), np.ones(len(pos), bool)
    for _ in range(900):
        k = np.where(vif)[0]
        if not len(k):
            break
        q, w = pos[k], vit[k]
        r = np.linalg.norm(q, axis=-1)
        dt = np.clip(0.06 * r, 0.02, 0.9)[:, None]
        acc = lambda q: -1.5 * h2[k, None] * q / np.linalg.norm(q, axis=-1)[:, None] ** 5
        w2 = w + acc(q) * dt / 2
        q2 = q + w2 * dt
        w2 = w2 + acc(q2) * dt / 2
        f = q[:, 1] / (q[:, 1] - q2[:, 1] + 1e-12)
        m = q + (q2 - q) * f[:, None]
        rd = np.hypot(m[:, 0], m[:, 2])
        hit = (q[:, 1] * q2[:, 1] < 0) & (rd > 2.6) & (rd < 8.6)
        if hit.any():
            j, mh, rh = k[hit], m[hit], rd[hit]
            th = np.arctan2(mh[:, 2], mh[:, 0]) + 5 * rh**-0.5
            g = fbm(np.stack([rh * 5, np.cos(th) * 1.6 + 9, np.sin(th) * 1.6 + 9], -1), 5)
            beta = np.sqrt(0.5 / rh)
            tg = np.stack([mh[:, 2], 0 * rh, -mh[:, 0]], -1) / rh[:, None]
            dop = (np.sqrt(1 - beta**2) / (1 + beta * np.sum(tg * w2[hit], -1) / np.linalg.norm(w2[hit], axis=-1))) ** 2.2
            i = (3.0 / rh) ** 2.1 * (0.2 + 1.7 * g) * lisse(8.6, 5, rh) * lisse(2.6, 3.1, rh) * dop
            t = np.clip(i, 0, 1.4)[:, None]
            op = np.clip(0.35 + g, 0, 0.92) * lisse(8.6, 5.5, rh)
            rgb[j] += trans[j, None] * i[:, None] * (np.array([1.0, 0.40, 0.13]) * (1 - t / 1.4) + np.array([1.2, 0.95, 0.72]) * t / 1.4)
            trans[j] *= 1 - op
        pos[k], vit[k] = q2, w2
        r2 = np.linalg.norm(q2, axis=-1)
        vif[k[(r2 < 1.01) | ((r2 > 32) & (np.sum(q2 * w2, -1) > 0))]] = False
    rgb = rgb.reshape(2 * N, 2 * N, 3) * 1.15
    fond = np.linalg.norm(pos, axis=-1).reshape(2 * N, 2 * N) < 1.6
    flou = np.asarray(Image.fromarray((np.clip(rgb, 0, 1) * 255).astype(np.uint8)).resize((60, 60), Image.BOX).resize((2 * N, 2 * N), Image.BICUBIC), float) / 255
    ecrire("e10", rgb + flou * 0.12, fond.astype(float))


def vaisseau():
    """Vaisseau à anneau d'habitation, rendu par lancer de rayons sur champs de distance. Avant vers +x."""
    n = 2 * 360
    x, y = plan(n, 1.18)
    e = np.radians(52)
    vue = np.array([-0.42, np.sin(e), np.cos(e)])
    vue = unit(vue)
    dr = unit(np.cross([0, 1, 0], vue))
    ht = np.cross(vue, dr)
    pos = (vue * 3 + x[..., None] * dr + y[..., None] * ht).reshape(-1, 3)

    def cyl(p, a, b, r):
        return np.maximum(np.hypot(p[:, 1], p[:, 2]) - r, np.maximum(a - p[:, 0], p[:, 0] - b))

    def boite(p, c, d):
        q = np.abs(p - c) - d
        return np.linalg.norm(np.maximum(q, 0), axis=-1) + np.minimum(q.max(-1), 0)

    def sdf(p):
        rho = np.hypot(p[:, 1], p[:, 2])
        th = np.arctan2(p[:, 2], p[:, 1])
        pas = 2 * np.pi / 12
        t = (th + pas / 2) % pas - pas / 2
        q = np.stack([p[:, 0] - 0.2, rho * np.cos(t) - 0.5, rho * np.sin(t)], -1)
        mod = boite(q, np.zeros(3), np.array([0.085, 0.052, 0.095])) - 0.012
        ann = np.hypot(np.hypot(p[:, 0] - 0.2, 0), rho - 0.5) - 0.036
        t4 = (th + np.pi / 4) % (np.pi / 2) - np.pi / 4
        ray = boite(np.stack([p[:, 0] - 0.2, rho * np.cos(t4), rho * np.sin(t4)], -1), np.array([0, 0.25, 0]), np.array([0.016, 0.25, 0.016]))
        res = np.linalg.norm(np.stack([np.maximum(np.abs(p[:, 0] + 0.36) - 0.13, 0), rho * np.cos(t4 ) - 0.135, rho * np.sin(t4)], -1), axis=-1) - 0.085
        rad = np.minimum(boite(p, np.array([-0.36, 0, 0.42]), np.array([0.15, 0.007, 0.2])), boite(p, np.array([-0.36, 0, -0.42]), np.array([0.15, 0.007, 0.2])))
        tuy = np.maximum(np.abs(rho - (0.055 + 0.24 * np.clip(-0.78 - p[:, 0], 0, 1))) - 0.012, np.maximum(-1.02 - p[:, 0], p[:, 0] + 0.78))
        nez = np.maximum(rho - 0.085 * np.sqrt(np.clip(1 - ((p[:, 0] - 0.62) / 0.33) ** 2, 0, 1)), np.abs(p[:, 0] - 0.62) - 0.33) * 0.7
        parts = [mod, ann, ray, res, rad, tuy, nez, cyl(p, -0.8, 0.6, 0.042), cyl(p, -0.8, -0.6, 0.1), cyl(p, 0.1, 0.3, 0.095)]
        a = np.stack(parts)
        return a.min(0), a.argmin(0)

    t = np.zeros(len(pos))
    for _ in range(160):
        t = t + np.where(t < 6, sdf(pos - vue * t[:, None])[0] * 0.8, 0)
    p = pos - vue * t[:, None]
    d, quoi = sdf(p)
    ok = (t < 5) & (d < 0.01)
    h = 0.0015
    nrm = np.stack([sdf(p + h * np.eye(3)[i])[0] - sdf(p - h * np.eye(3)[i])[0] for i in range(3)], -1)
    nrm = nrm / np.maximum(np.linalg.norm(nrm, axis=-1, keepdims=True), 1e-9)
    L = unit([0.25, 0.85, -0.45])
    s = np.full(len(p), 0.02)
    omb = np.ones(len(p))
    for _ in range(60):
        dd = sdf(p + nrm * 0.006 + L * s[:, None])[0]
        omb = np.minimum(omb, np.clip(dd * 40, 0, 1))
        s = s + np.clip(dd, 0.008, 0.2)
    alb = np.array([0.62, 0.55, 0.45, 0.34, 0.10, 0.12, 0.66, 0.3, 0.26, 0.4])[quoi]
    plaq = 0.72 + 0.5 * bruit(np.floor(p * [26, 18, 18]) * 1.7 + 0.5)
    dif = np.clip(nrm @ L, 0, 1) * omb
    spec = np.clip(nrm @ unit(L + vue), 0, 1) ** 40 * omb
    c = (alb * plaq * (dif * 1.25 + 0.05 + 0.05 * np.clip(-nrm[:, 1], 0, 1)) + spec * 0.35)[:, None] * np.array([1, 0.985, 0.95])
    ecrire("vaisseau", (c * ok[:, None]).reshape(n, n, 3), ok.reshape(n, n).astype(float), n=360)


def ciel():
    """Fond : étoiles à luminosité en loi de puissance et couleurs de corps noir, plus denses le long d'une bande."""
    n = 1400
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) / n
    d = (x - 0.5) * 0.55 + (y - 0.5) * 0.83
    band = np.exp(-((d / 0.17) ** 2))
    rgb = np.zeros((n, n, 3))
    m = 9000
    px, py = RNG.random(m) * (n - 5) + 2, RNG.random(m) * (n - 5) + 2
    garde = RNG.random(m) < 0.3 + 0.7 * band[py.astype(int), px.astype(int)]
    flux = 0.012 * (1 - RNG.random(m)) ** (-1 / 1.35)
    pal = np.array([[0.65, 0.78, 1.0], [0.9, 0.95, 1.0], [1.0, 0.95, 0.86], [1.0, 0.78, 0.55]])[RNG.integers(0, 4, m)]
    for i in np.where(garde)[0]:
        fl = min(flux[i], 1.6)
        cx, cy = int(px[i]), int(py[i])
        s = 0.55 + 0.25 * min(fl, 1)
        yy, xx = np.mgrid[cy - 2 : cy + 3, cx - 2 : cx + 3]
        k = np.exp(-((xx + 0.5 - px[i]) ** 2 + (yy + 0.5 - py[i]) ** 2) / (2 * s * s))
        rgb[cy - 2 : cy + 3, cx - 2 : cx + 3] += (k * fl)[..., None] * pal[i]
    c = np.clip(rgb, 0, 1) ** (1 / 2.2)
    Image.fromarray((np.clip(c, 0, 1) * 255 + 0.5).astype(np.uint8)).save(SORTIE / "ciel.webp", quality=80, method=6)


def archeen(c):
    """Terre primitive : océan verdi par le fer dissous, continents nus."""
    mer = np.clip((c[..., 2] - c[..., 0]) * 9, 0, 1)[..., None]
    terre = c.mean(-1, keepdims=True) * np.array([1.15, 0.72, 0.46])
    return terre * (1 - mer) + np.array([0.020, 0.105, 0.070]) * mer


BLEU = (0.30, 0.55, 1.0)

if __name__ == "__main__":
    SORTIE.mkdir(exist_ok=True)
    soleil(); disque(); galaxie(); trou_noir(); vaisseau(); ciel()
    globe("e4", "mars_4k", 150, sat=0.62, relief=0.5, air=(0.5, 0.3, 0.2))
    globe("e5", "earth_day_4k", 20, sat=0.8, air=BLEU, nuages=0.95, gain=2.1)
    globe("e6", "earth_day_4k", 285, tilt=5, sat=1, air=(0.85, 0.52, 0.25), nuages=0.7, teinte=archeen, gain=2.2)
    globe("e7", "earth_day_4k", 262, tilt=30, air=BLEU, nuages=0.5, villes=11, lum=unit([-0.62, 0.55, -0.62]), gain=2.1)
    globe("e8", "earth_day_4k", 85, tilt=28, air=BLEU, nuages=0.8, villes=9, lum=unit([-0.93, 0.25, 0.05]), gain=2.3)
    globe("e9", "saturn_4k", 0, tilt=22, sat=0.75, gain=1.35, anneaux=True)
    corps = {
        "terre": dict(tex="earth_day_4k", lon=300, sat=0.8, air=BLEU, nuages=0.9, gain=2.1),
        "lune": dict(tex="moon_4k", lon=0, sat=0.7, relief=0.5, gain=1.25),
        "venus": dict(tex="venus_surface_2k", lon=40, sat=0.6, relief=0.4, air=(0.8, 0.5, 0.25), gain=1.7),
        "jupiter": dict(tex="jupiter_4k", lon=110, sat=0.85, gain=1.35),
        "mercure": dict(tex="mercury_2k", lon=90, sat=0.8, relief=0.6, gain=1.5),
        "neptune": dict(tex="neptune_2k", lon=30, sat=0.6, air=(0.3, 0.5, 1.0), gain=2.0),
        "uranus": dict(tex="uranus_2k", lon=0, sat=0.75, air=(0.5, 0.8, 0.9), gain=1.1),
    }
    for nom, o in corps.items():
        globe(nom, **o)
        globe(f"{nom}-nuit", lum=NUIT, **{**o, "gain": o["gain"] * 1.5})
    print(sum(f.stat().st_size for f in SORTIE.iterdir()) // 1024, "Ko")
