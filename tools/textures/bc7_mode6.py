"""Encodeur BC7 (mode 6 seulement) en numpy, sans binaire externe : code du dépôt, MIT/Apache comme le reste.

Mode 6 : un seul sous-ensemble, extrémités RGBA 7 bits + un bit de parité chacune, indices de 4 bits (16 niveaux).
Les extrémités viennent de l'axe principal du bloc (itération de puissance), affinées par deux moindres carrés ; les
indices sont les niveaux de la rampe les plus proches de la projection de chaque texel. Qualité visée : ~38 à 45 dB de
PSNR sur des images photographiques, inférieure à un encodeur à recherche de modes (texconv, Compressonator) : D34 exige un
seuil perceptuel mesuré au banc B4, non disponible ici ; `selftest` imprime le PSNR réel.

Format du bloc (128 bits, ordre des bits little-endian) : mode (7 bits : six 0 puis un 1), R0 R1 G0 G1 B0 B1 A0 A1
(7 bits chacun), P0, P1, indices (3 bits pour le texel 0, dont le bit de poids fort est omis, puis 4 bits).
Interpolation : c = ((64 - w) * e0 + w * e1 + 32) >> 6 avec w dans {0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55,
60, 64} (Khronos / Microsoft BC7 spec).
"""

import numpy as np

WEIGHTS = np.array([0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64], dtype=np.float32)
_MIDPOINTS = ((WEIGHTS[:-1] + WEIGHTS[1:]) / 2.0 / 64.0).astype(np.float32)
CHUNK_BLOCKS = 131072


def _quantize(e):
    """Extrémités flottantes (N,4) -> (q 7 bits (N,4), pbit (N,), reconstruction 8 bits (N,4))."""
    best = None
    for p in (0, 1):
        q = np.clip(np.rint((e - p) / 2.0), 0, 127)
        rec = q * 2 + p
        err = ((rec - e) ** 2 * np.array([1.0, 1.0, 1.0, 8.0], dtype=np.float32)).sum(1)
        if best is None:
            best = (q, np.full(len(e), p), rec, err)
        else:
            take = err < best[3]
            best = (
                np.where(take[:, None], q, best[0]),
                np.where(take, p, best[1]),
                np.where(take[:, None], rec, best[2]),
                np.minimum(err, best[3]),
            )
    return best[0], best[1], best[2]


def _indices(px, e0, e1):
    """Indice (0..15) du niveau le plus proche pour chaque texel (N,16) ; projection sur le segment e0 -> e1."""
    axis = e1 - e0
    norm2 = (axis * axis).sum(1)
    s = ((px - e0[:, None, :]) * axis[:, None, :]).sum(2) / np.maximum(norm2, 1e-6)[:, None]
    idx = np.searchsorted(_MIDPOINTS, np.clip(s, 0.0, 1.0).ravel()).reshape(s.shape)
    idx[norm2 < 1e-6] = 0
    return idx


def _refine(px, idx, e0, e1):
    """Moindres carrés des deux extrémités pour des indices donnés."""
    a = (WEIGHTS[idx] / 64.0)[:, :, None]
    b = 1.0 - a
    alpha = (b * b).sum((1, 2))
    beta = (a * b).sum((1, 2))
    gamma = (a * a).sum((1, 2))
    r0 = (b * px).sum(1)
    r1 = (a * px).sum(1)
    det = alpha * gamma - beta * beta
    ok = np.abs(det) > 1e-6
    safe = np.where(ok, det, 1.0)[:, None]
    n0 = (gamma[:, None] * r0 - beta[:, None] * r1) / safe
    n1 = (alpha[:, None] * r1 - beta[:, None] * r0) / safe
    return np.where(ok[:, None], np.clip(n0, 0, 255), e0), np.where(ok[:, None], np.clip(n1, 0, 255), e1)


def _encode_chunk(px):
    """px (N,16,4) float32 0..255 -> (N,16) octets."""
    n = len(px)
    mu = px.mean(1)
    d = px - mu[:, None, :]
    cov = np.einsum("npi,npj->nij", d, d)
    v = px.max(1) - px.min(1)
    for _ in range(4):
        v = np.einsum("nij,nj->ni", cov, v)
        norm = np.linalg.norm(v, axis=1, keepdims=True)
        v = np.where(norm > 1e-6, v / np.maximum(norm, 1e-6), 0.0)
    t = np.einsum("npi,ni->np", d, v)
    e0 = np.clip(mu + v * t.min(1)[:, None], 0, 255)
    e1 = np.clip(mu + v * t.max(1)[:, None], 0, 255)
    for _ in range(2):
        idx = _indices(px, e0, e1)
        e0, e1 = _refine(px, idx, e0, e1)
    q0, p0, r0 = _quantize(e0)
    q1, p1, r1 = _quantize(e1)
    idx = _indices(px, r0, r1)
    swap = idx[:, 0] >= 8  # le texel d'ancrage a son bit de poids fort implicite à 0
    q0, q1 = np.where(swap[:, None], q1, q0), np.where(swap[:, None], q0, q1)
    p0, p1 = np.where(swap, p1, p0), np.where(swap, p0, p1)
    idx = np.where(swap[:, None], 15 - idx, idx)
    q0, q1 = q0.astype(np.uint64), q1.astype(np.uint64)
    lo = np.full(n, 1 << 6, dtype=np.uint64)  # mode 6
    shift = 7
    for ch in range(4):
        lo |= q0[:, ch] << np.uint64(shift)
        lo |= q1[:, ch] << np.uint64(shift + 7)
        shift += 14
    lo |= p0.astype(np.uint64) << np.uint64(63)
    hi = p1.astype(np.uint64)
    idx = idx.astype(np.uint64)
    hi |= idx[:, 0] << np.uint64(1)
    for i in range(1, 16):
        hi |= idx[:, i] << np.uint64(4 * i)
    out = np.empty((n, 2), dtype="<u8")
    out[:, 0], out[:, 1] = lo, hi
    return out.view(np.uint8).reshape(n, 16)


def encode(rgba):
    """Image RGBA uint8 (H, W, 4) -> octets BC7 (blocs de 4 x 4, lignes de blocs de haut en bas). Bords répétés."""
    h, w, _ = rgba.shape
    ph, pw = (-h) % 4, (-w) % 4
    if ph or pw:
        rgba = np.pad(rgba, ((0, ph), (0, pw), (0, 0)), mode="edge")
    bh, bw = rgba.shape[0] // 4, rgba.shape[1] // 4
    out = np.empty((bh * bw, 16), dtype=np.uint8)
    rows_per_chunk = max(1, CHUNK_BLOCKS // bw)
    for r in range(0, bh, rows_per_chunk):
        r2 = min(bh, r + rows_per_chunk)
        band = rgba[r * 4 : r2 * 4].astype(np.float32)
        blocks = band.reshape(r2 - r, 4, bw, 4, 4).transpose(0, 2, 1, 3, 4).reshape(-1, 16, 4)
        out[r * bw : r2 * bw] = _encode_chunk(blocks)
    return out.tobytes()


def decode(data, w, h):
    """Décode du BC7 mode 6 (celui de cet encodeur) en RGBA uint8 (h, w, 4) ; sert à `selftest`."""
    bw, bh = (w + 3) // 4, (h + 3) // 4
    raw = np.frombuffer(data, dtype="<u8").reshape(-1, 2)
    lo, hi = raw[:, 0], raw[:, 1]
    assert np.all((lo & np.uint64(0x7F)) == np.uint64(0x40)), "bloc qui n'est pas en mode 6"
    ep = []
    for e in range(2):
        chans = []
        for ch in range(4):
            q = (lo >> np.uint64(7 + 14 * ch + 7 * e)) & np.uint64(0x7F)
            p = (lo >> np.uint64(63)) if e == 0 else (hi & np.uint64(1))
            chans.append(((q << np.uint64(1)) | (p & np.uint64(1))).astype(np.float32))
        ep.append(np.stack(chans, 1))
    idx = np.empty((len(raw), 16), dtype=np.int64)
    idx[:, 0] = ((hi >> np.uint64(1)) & np.uint64(7)).astype(np.int64)
    for i in range(1, 16):
        idx[:, i] = ((hi >> np.uint64(4 * i)) & np.uint64(15)).astype(np.int64)
    wgt = WEIGHTS[idx][:, :, None]
    col = np.floor(((64.0 - wgt) * ep[0][:, None, :] + wgt * ep[1][:, None, :] + 32.0) / 64.0)
    img = col.reshape(bh, bw, 4, 4, 4).transpose(0, 2, 1, 3, 4).reshape(bh * 4, bw * 4, 4)
    return np.clip(img[:h, :w], 0, 255).astype(np.uint8)


def psnr(a, b):
    mse = np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2)
    return 99.0 if mse == 0 else 10.0 * np.log10(255.0**2 / mse)


_SRGB_TO_LINEAR = np.array(
    [(c / 255.0 / 12.92) if c / 255.0 <= 0.04045 else (((c / 255.0) + 0.055) / 1.055) ** 2.4 for c in range(256)],
    dtype=np.float32,
)
_LINEAR_GRID = np.linspace(0.0, 1.0, 4097, dtype=np.float32)
_LINEAR_TO_SRGB = np.rint(
    255.0 * np.where(_LINEAR_GRID <= 0.0031308, _LINEAR_GRID * 12.92, 1.055 * _LINEAR_GRID ** (1 / 2.4) - 0.055)
).astype(np.uint8)


def downsample(rgba, srgb=True, premultiplied=False):
    """Niveau de mip suivant : boîte 2 x 2 (bord répété si impair), couleur moyennée en lumière linéaire, alpha linéaire.

    `premultiplied` (anneaux, bandes à alpha) : la couleur est moyennée PONDÉRÉE par l'alpha puis dé-prémultipliée, sans
    quoi les texels transparents (souvent noirs) assombrissent les mips et font un liseré sombre aux bords. Une cellule
    entièrement transparente garde la moyenne simple de ses couleurs.
    """
    h, w, _ = rgba.shape
    nh, nw = max(h // 2, 1), max(w // 2, 1)
    out = np.empty((nh, nw, 4), dtype=np.uint8)
    step = 512
    for y0 in range(0, nh, step):
        y1 = min(nh, y0 + step)
        ys0 = np.minimum(2 * np.arange(y0, y1), h - 1)
        ys1 = np.minimum(ys0 + 1, h - 1)
        xs0 = np.minimum(2 * np.arange(nw), w - 1)
        xs1 = np.minimum(xs0 + 1, w - 1)
        taps = [rgba[ys][:, xs] for ys in (ys0, ys1) for xs in (xs0, xs1)]
        alpha = sum(t[..., 3].astype(np.float32) for t in taps) / 4.0
        if srgb:
            colours = [_SRGB_TO_LINEAR[t[..., :3]] for t in taps]
        else:
            colours = [t[..., :3].astype(np.float32) / 255.0 for t in taps]
        mean = sum(colours) / 4.0
        if premultiplied:
            weights = [t[..., 3:4].astype(np.float32) / 255.0 for t in taps]
            weighted = sum(c * wt for c, wt in zip(colours, weights)) / 4.0
            coverage = alpha[..., None] / 255.0
            lin = np.where(coverage > 1e-6, weighted / np.maximum(coverage, 1e-6), mean)
            lin = np.clip(lin, 0.0, 1.0)
        else:
            lin = mean
        if srgb:
            out[y0:y1, :, :3] = _LINEAR_TO_SRGB[np.rint(lin * 4096.0).astype(np.int32)]
        else:
            out[y0:y1, :, :3] = np.rint(lin * 255.0).astype(np.uint8)
        out[y0:y1, :, 3] = np.rint(alpha).astype(np.uint8)
    return out


def encode_chain(rgba, premultiplied=False):
    """(largeur, hauteur, [niveaux BC7]) : chaîne de mips complète jusqu'à 1 x 1 (niveau 0 d'abord)."""
    h, w, _ = rgba.shape
    levels = []
    cur = rgba
    while True:
        levels.append(encode(cur))
        if cur.shape[0] == 1 and cur.shape[1] == 1:
            break
        cur = downsample(cur, premultiplied=premultiplied)
    return w, h, levels


def selftest(image_path=None):
    """PSNR de l'encodeur sur un dégradé bruité et, si fourni, sur un recadrage d'une image réelle."""
    rng = np.random.default_rng(1)
    y, x = np.mgrid[0:256, 0:256]
    synth = np.stack([x, y, (x + y) // 2, np.full_like(x, 255)], -1).astype(np.float32)
    synth[..., :3] += rng.normal(0, 4, synth[..., :3].shape)
    synth = np.clip(synth, 0, 255).astype(np.uint8)
    print(f"dégradé bruité : PSNR {psnr(synth, decode(encode(synth), 256, 256)):.1f} dB")
    if image_path:
        from PIL import Image

        Image.MAX_IMAGE_PIXELS = None
        img = np.asarray(Image.open(image_path).convert("RGBA"))
        crop = np.ascontiguousarray(img[2000:2512, 3000:3512])
        print(f"{image_path} (512 x 512) : PSNR {psnr(crop, decode(encode(crop), 512, 512)):.1f} dB")


if __name__ == "__main__":
    import sys

    selftest(sys.argv[1] if len(sys.argv) > 1 else None)
