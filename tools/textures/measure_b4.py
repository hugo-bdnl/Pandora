#!/usr/bin/env python3
"""Banc B4 de CA-61 (D91) : perte de qualité de chaque KTX2 livrée contre son original.

    python -I tools/textures/measure_b4.py [--keys moon,sun] [--out measurements/ca61-b4/b4.csv] [--channels] [--tile 512]

Depuis la racine du dépôt. Référence = image que reçoit l'encodeur : l'original lu et réduit par `build_textures.load_pixels`
(même filtre LANCZOS, mêmes teintes, même roulement de longitude, même étirement au multiple de 4, même découpe en tuiles) ;
mesuré = niveau 0 du KTX2, décodé par `bc7_mode6.decode` (décodeur du projet, BC7 mode 6). Seuls numpy et Pillow, déjà
prérequis de `build_textures.py`, sont utilisés ; la source est vérifiée (SHA-256) comme à la génération.

Métriques (SSIM de `ssim.py`, Wang et al. 2004) : SSIM sur la luma Rec. 709 des valeurs sRGB, PSNR sur les trois canaux RGB,
pire tuile (SSIM moyen minimal sur des tuiles d'environ 512 x 512 de la carte SSIM), optionnellement SSIM minimal par canal.
Anneaux (alpha utile) : la luma est celle de la couleur prémultipliée sur fond noir ; alpha mesuré à part (SSIM, PSNR, écart max).
Le niveau de base seul est mesuré : les mips sont des moyennes en lumière linéaire, hors périmètre de B4.
"""

import argparse
import csv
import struct
import sys
import time
from pathlib import Path
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

try:
    from . import bc7_mode6, build_textures, ssim
except ImportError:
    import bc7_mode6
    import build_textures
    import ssim

ROOT = build_textures.ROOT
DEFAULT_OUT = ROOT / "measurements" / "ca61-b4" / "b4.csv"
KTX2_ID = b"\xabKTX 20\xbb\r\n\x1a\n"
DECODE_BLOCKS = 200_000  # blocs décodés d'un coup (borne la mémoire du décodeur)

FIELDS = [
    "key", "width", "height", "layers", "ssim_luma", "psnr_rgb", "tile_min_ssim", "tile_worst",
    "ssim_chan_min", "ssim_alpha", "psnr_alpha", "alpha_max_err", "seconds",
]  # fmt: skip


def read_ktx2(path):
    """En-tête minimal (celui que produit `write_ktx2`) : taille, couches, tranche d'octets du niveau 0."""
    data = Path(path).read_bytes()
    if data[:12] != KTX2_ID:
        raise ValueError(f"{path} : pas un KTX2")
    fmt, _ts, w, h, _d, layers, _faces, levels, supercompression = struct.unpack_from("<9I", data, 12)
    if fmt not in (build_textures.VK_FORMAT_BC7_SRGB_BLOCK, build_textures.VK_FORMAT_R8G8B8A8_SRGB) or supercompression != 0:
        raise ValueError(f"{path} : format {fmt} / supercompression {supercompression} non pris en charge")
    off, length, _ulen = struct.unpack_from("<3Q", data, 80)  # niveau 0 = premier de l'index
    layers = max(layers, 1)
    return SimpleNamespace(
        width=w, height=h, layers=layers, levels=levels, data=memoryview(data)[off : off + length], layer_bytes=length // layers,
        lossless=fmt == build_textures.VK_FORMAT_R8G8B8A8_SRGB,
    )  # fmt: skip


def decode_layer(info, layer):
    """Couche `layer` du niveau 0 -> RGBA uint8 (h, w, 4), décodée par blocs de lignes."""
    w, h = info.width, info.height
    if info.lossless:  # RGBA8 non compressé (lunes d'Uranus) : les octets sont les texels
        return np.frombuffer(info.data[layer * info.layer_bytes : (layer + 1) * info.layer_bytes], np.uint8).reshape(h, w, 4)
    bw, bh = (w + 3) // 4, (h + 3) // 4
    raw = info.data[layer * info.layer_bytes : (layer + 1) * info.layer_bytes]
    rows = max(1, DECODE_BLOCKS // bw)
    out = np.empty((bh * 4, bw * 4, 4), np.uint8)
    for r in range(0, bh, rows):
        r2 = min(bh, r + rows)
        out[r * 4 : r2 * 4] = bc7_mode6.decode(bytes(raw[r * bw * 16 : r2 * bw * 16]), bw * 4, (r2 - r) * 4)
    return out[:h, :w]


def tile_edges(n, target):
    """Bornes de tuiles sur `n` éléments : floor(n / target) tuiles (au moins 1), chacune d'au moins `min(n, target)`."""
    count = max(1, n // target)
    return [n * i // count for i in range(count + 1)]


def _luma_view(rgba, premultiplied):
    rgb = rgba[..., :3].astype(np.float64)
    if premultiplied:
        rgb *= rgba[..., 3:4].astype(np.float64) / 255.0
    return ssim.luma709(rgb)


def measure_pair(ref, dec, premultiplied=False, tile=512, channels=False):
    """Compare deux images RGBA uint8 de même forme, par bandes de lignes de tuiles. Retourne un dict de métriques et
    `tiles` : liste (x0, y0, w, h, ssim_moyen) des tuiles de la carte SSIM."""
    if ref.shape != dec.shape or ref.ndim != 3 or ref.shape[2] != 4:
        raise ValueError(f"formes incompatibles : {ref.shape} et {dec.shape}")
    h, w = ref.shape[:2]
    rows, cols = tile_edges(h - ssim.HALF, tile), tile_edges(w - ssim.HALF, tile)
    sums = np.zeros((len(rows) - 1, len(cols) - 1))
    count = np.zeros_like(sums)
    chan_sum = np.zeros(3)
    alpha_sum, sq_rgb, sq_alpha, alpha_max = 0.0, 0.0, 0.0, 0
    has_alpha = bool((ref[..., 3] != 255).any() or (dec[..., 3] != 255).any())
    for ti in range(len(rows) - 1):
        r0, r1 = rows[ti], rows[ti + 1]
        a, b = ref[r0 : r1 + ssim.HALF], dec[r0 : r1 + ssim.HALF]
        smap = ssim.ssim_map(_luma_view(a, premultiplied), _luma_view(b, premultiplied))
        sums[ti] = np.add.reduceat(smap.sum(axis=0), cols[:-1])
        count[ti] = (r1 - r0) * np.diff(cols)
        if channels:
            for c in range(3):
                chan_sum[c] += ssim.ssim_map(a[..., c], b[..., c]).sum()
        if has_alpha:
            alpha_sum += ssim.ssim_map(a[..., 3], b[..., 3]).sum()
        # PSNR et écarts sur les lignes propres de la bande (sans recouvrement) ; la dernière bande va jusqu'en bas.
        e1 = r1 if ti < len(rows) - 2 else h
        d = ref[r0:e1].astype(np.int32) - dec[r0:e1].astype(np.int32)
        sq_rgb += float((d[..., :3].astype(np.float64) ** 2).sum())
        sq_alpha += float((d[..., 3].astype(np.float64) ** 2).sum())
        alpha_max = max(alpha_max, int(np.abs(d[..., 3]).max()))
    total = count.sum()
    means = sums / count
    worst = np.unravel_index(np.argmin(means), means.shape)
    result = {
        "ssim_luma": float(sums.sum() / total),
        "tile_min_ssim": float(means[worst]),
        "tile_worst_xy": f"{cols[worst[1]]},{rows[worst[0]]}",
        "psnr_rgb": ssim.psnr_from_mse(sq_rgb / (h * w * 3)),
        "alpha_max_err": alpha_max,
        "ssim_alpha": float(alpha_sum / total) if has_alpha else "",
        "psnr_alpha": ssim.psnr_from_mse(sq_alpha / (h * w)) if has_alpha else "",
        "ssim_chan_min": float(chan_sum.min() / total) if channels else "",
    }
    tiles = [
        (cols[j], rows[i], cols[j + 1] - cols[j], rows[i + 1] - rows[i], float(means[i, j]))
        for i in range(means.shape[0])
        for j in range(means.shape[1])
    ]
    return {**result, "tiles": tiles}


def reference_tiles(t):
    """Images de référence par tuile (RGBA uint8), comme les reçoit l'encodeur ; `None` si pas d'original. Refuse une
    solution d'attente (mesurer B4 contre autre chose que l'original n'aurait pas de sens)."""
    from PIL import Image

    img, stopgap = build_textures.load_pixels(t)
    if img is None:
        return None
    if stopgap:
        raise RuntimeError(f"{t['key']} : solution d'attente utilisée, pas l'original : non mesurable")
    w, h = img.size
    tiles = t["process"].get("tiles", 1)
    parts = [img] if tiles == 1 else [img.crop((i * w // tiles, 0, (i + 1) * w // tiles, h)) for i in range(tiles)]
    out = []
    for part in parts:
        pw, ph = (part.width + 3) // 4 * 4, (part.height + 3) // 4 * 4
        if (pw, ph) != part.size:
            part = part.resize((pw, ph), Image.LANCZOS)
        out.append(np.asarray(part.convert("RGBA")))
    return out


def measure_texture(t, tile, channels):
    """(ligne CSV, SSIM de toutes les tuiles) ou `None` si KTX2 ou original absent."""
    started = time.time()
    path = build_textures.OUT / f"{t['key']}.ktx2"
    if not path.exists():
        return None
    info = read_ktx2(path)
    refs = reference_tiles(t)
    if refs is None:
        return None
    premult = t["role"] == "rings"
    per_layer = []
    for layer, ref in enumerate(refs):
        if ref.shape[:2] != (info.height, info.width):
            raise ValueError(f"{t['key']} : référence {ref.shape[:2]} différente du KTX2 {(info.height, info.width)}")
        per_layer.append((layer, measure_pair(ref, decode_layer(info, layer), premult, tile, channels)))
    n = len(per_layer)  # couches de même taille : moyennes simples
    mean = lambda k: sum(m[k] for _, m in per_layer) / n  # noqa: E731
    mse = sum(10 ** (-m["psnr_rgb"] / 10) for _, m in per_layer) / n
    worst_layer, worst = min(per_layer, key=lambda p: p[1]["tile_min_ssim"])
    has_alpha = per_layer[0][1]["ssim_alpha"] != ""
    row = {
        "key": t["key"], "width": info.width, "height": info.height, "layers": info.layers,
        "ssim_luma": mean("ssim_luma"),
        "psnr_rgb": ssim.psnr_from_mse(mse * 255.0**2),
        "tile_min_ssim": worst["tile_min_ssim"],
        "tile_worst": f"layer{worst_layer}@{worst['tile_worst_xy']}",
        "ssim_chan_min": min(m["ssim_chan_min"] for _, m in per_layer) if channels else "",
        "ssim_alpha": mean("ssim_alpha") if has_alpha else "",
        "psnr_alpha": mean("psnr_alpha") if has_alpha else "",
        "alpha_max_err": max(m["alpha_max_err"] for _, m in per_layer),
        "seconds": time.time() - started,
    }  # fmt: skip
    return row, sorted(v[4] for _, m in per_layer for v in m["tiles"])


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--keys", help="clés séparées par des virgules (défaut : toutes)")
    p.add_argument("--out", type=Path, default=DEFAULT_OUT, help="CSV de résultats (défaut : measurements/ca61-b4/b4.csv)")
    p.add_argument("--tile", type=int, default=512, help="côté visé des tuiles de la carte SSIM (défaut 512)")
    p.add_argument("--channels", action="store_true", help="SSIM minimal par canal R, G, B (3 fois plus long)")
    args = p.parse_args()
    manifest = build_textures.load_manifest()
    rows = []
    for t in build_textures.select(manifest, args.keys):
        print(f"{t['key']} ...", flush=True)
        got = measure_texture(t, args.tile, args.channels)
        if got is None:
            print("  KTX2 ou original absent : non mesuré")
            continue
        row, tile_values = got
        rows.append(row)
        print(
            f"  {row['width']}x{row['height']}x{row['layers']} SSIM {row['ssim_luma']:.5f} PSNR {row['psnr_rgb']:.2f} dB "
            f"pire tuile {row['tile_min_ssim']:.5f} ({row['tile_worst']}) "
            f"tuiles p1 {tile_values[len(tile_values) // 100]:.5f} {row['seconds']:.0f} s",
            flush=True,
        )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="", encoding="utf-8") as f:
        wr = csv.DictWriter(f, FIELDS)
        wr.writeheader()
        for r in rows:
            wr.writerow({k: (f"{v:.6f}" if isinstance(v, float) else v) for k, v in r.items()})
    print(f"écrit : {args.out}")


if __name__ == "__main__":
    sys.exit(main())
