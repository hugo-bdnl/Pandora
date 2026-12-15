"""Cartes partielles : masque de couverture, réduction pondérée, teinte neutre des zones non cartographiées (D105, CA-136).

Chaîne (D135, lot 2d), appliquée à l'original AVANT toute autre transformation :

1. Masque à la résolution NATIVE : un pixel est « cartographié » si au moins une bande est différente de la valeur nodata
   (0 pour les GeoTIFF USGS : tag GDAL_NODATA = 0 ; par convention pour les PNG et les TIFF sans tag), et s'il n'est pas dans
   un des `extra_mask` du manifeste (bornes en longitude et latitude, ou critère sur les pixels).
2. Réduction à la taille livrée par moyenne de boîte PONDÉRÉE PAR LE MASQUE : valeur = somme(v * m) / somme(m),
   couverture = somme(m) / n. Aucun liséré sombre au bord des zones vides.
3. Un texel est cartographié si sa couverture est >= `min_coverage` (0,5 par défaut).
4. La teinte provisoire (cartes monochromes) ne s'applique qu'aux texels cartographiés.
5. Les texels non cartographiés valent R = G = B = N, avec N = moyenne de la zone cartographiée de la texture FINALE
   (teinte comprise), pondérée par la surface (cos de la latitude de la rangée), EN LUMIÈRE LINÉAIRE : valeurs sRGB décodées,
   luminance linéaire Rec. 709, moyenne, réencodée en sRGB, arrondie. Elle conserve le flux moyen de la carte, c'est l'intention
   de D105 (ne pas fausser la luminosité de la lune). Décision de l'owner (lot 2d, après D135) ; voir `neutral_level`.
6. Le masque de couverture est le canal alpha : 255 cartographié, 0 non cartographié. L'alpha est INFORMATIF : le shader ne lit
   que le RVB. Il survit à BC7 mode 6 avec des erreurs dans les blocs 4 x 4 de bord (une paire d'extrémités par bloc), ce qui est
   accepté ; le seuil « alpha <= 16/255 » de D92 vise les anneaux, pas ce masque binaire. Un lot futur qui lirait le masque au
   texel doit prendre le masque AVANT encodage (`build_rgba`), pas l'alpha décodé.

Rien n'est comblé : aucun texel non cartographié ne reçoit d'information qui ne vienne de l'original.
"""

import math

import numpy as np

LUMA_709 = (0.2126, 0.7152, 0.0722)
DEFAULT_MIN_COVERAGE = 0.5
BAND_ROWS = 64  # rangées cibles traitées d'un coup (borne la mémoire des flottants intermédiaires)


class CoverageError(ValueError):
    """Paramètre de couverture invalide ou résultat sans zone cartographiée."""


def native_mask(arr, nodata=0):
    """Masque booléen (h, w) : `True` si au moins une bande diffère de `nodata`. `arr` : (h, w) ou (h, w, c) uint8."""
    if arr.ndim == 2:
        return arr != nodata
    return (arr != nodata).any(axis=2)


def _runs(row):
    """Segments [a, b) des True d'une rangée booléenne."""
    padded = np.concatenate(([False], row, [False])).astype(np.int8)
    edges = np.flatnonzero(np.diff(padded))
    return list(zip(edges[0::2].tolist(), edges[1::2].tolist()))


def gap_components(empty):
    """Composantes connexes (connexité 8, bords gauche et droit raccordés : la carte est cylindrique) des pixels `empty`
    (bool (h, w)). Retourne (labels int32 (h, w), 0 = hors composante ; tailles par étiquette, index 0 inutilisé).
    Par segments de rangée et union-find : sans scipy, la mémoire reste celle du masque."""
    h, w = empty.shape
    labels = np.zeros((h, w), np.int32)
    parent = [0]

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    def union(i, j):
        a, b = find(i), find(j)
        if a != b:
            parent[max(a, b)] = min(a, b)

    rows = []
    for y in range(h):
        runs = _runs(empty[y])
        ids = []
        for a, b in runs:
            parent.append(len(parent))
            ids.append(len(parent) - 1)
            labels[y, a:b] = ids[-1]
        if len(runs) > 1 and runs[0][0] == 0 and runs[-1][1] == w:
            union(ids[0], ids[-1])  # raccord gauche-droite sur la même rangée
        if rows:
            prev_runs, prev_ids = rows[-1]
            j = 0
            for (a, b), i in zip(runs, ids):  # recouvrement 8-connexe : [a-1, b+1) rencontre [c, d)
                while j < len(prev_runs) and prev_runs[j][1] < a:
                    j += 1
                k = j
                while k < len(prev_runs) and prev_runs[k][0] <= b:
                    union(i, prev_ids[k])
                    k += 1
            if runs and prev_runs:  # diagonales à travers le bord de la carte
                if runs[0][0] == 0 and prev_runs[-1][1] == w:
                    union(ids[0], prev_ids[-1])
                if runs[-1][1] == w and prev_runs[0][0] == 0:
                    union(ids[-1], prev_ids[0])
        rows.append((runs, ids))
    roots = np.array([find(i) for i in range(len(parent))], np.int32)
    merged = roots[labels]
    merged[labels == 0] = 0
    sizes = np.bincount(merged.ravel(), minlength=len(parent))
    sizes[0] = 0
    return merged, sizes


def largest_gap_only(empty):
    """Ne garde dans `empty` que la plus grande composante (la lacune d'imagerie) ; retourne (nouveau masque `empty`, nombre de
    pixels reclassés en donnée). Les autres zéros sont de la donnée sombre écrêtée à 0 (D135, revue m1) : ni neutre ni interpolation."""
    if not empty.any():
        return empty, 0
    labels, sizes = gap_components(empty)
    keep = labels == int(np.argmax(sizes))
    return keep, int(empty.sum() - keep.sum())


def _lon_span_columns(width, left_edge_deg_east, lon_from, lon_to):
    """Colonnes [a, b) couvrant la longitude est de `lon_from` à `lon_to` (sens est, passage par 360 permis) ; liste de
    segments (a, b) car l'intervalle peut franchir le bord de l'image."""
    def col(lon):
        return ((lon - left_edge_deg_east) % 360.0) / 360.0 * width

    span = (lon_to - lon_from) % 360.0
    if span == 0.0 and lon_to != lon_from:
        span = 360.0
    a = col(lon_from)
    b = a + span / 360.0 * width
    a_i, b_i = int(math.floor(a)), int(math.ceil(b))
    if b_i <= width:
        return [(a_i, b_i)]
    return [(a_i, width), (0, b_i - width)]


def extra_mask_pixels(arr, left_edge_deg_east, boxes):
    """Pixels EXCLUS (`True`) par les `boxes` du manifeste, dans le repère de l'original.

    Chaque boîte : `{"lat": [min, max], "lon_east": [de, a], "max_level": n}`. `lat` en degrés (planétocentrique, pôle nord en
    haut), `lon_east` en degrés est (de -> a, sens est ; omis : toutes les longitudes), `max_level` optionnel : dans la
    boîte, seuls les pixels dont TOUTES les bandes sont <= n sont exclus (critère sur les pixels ; omis : toute la boîte).
    """
    h, w = arr.shape[:2]
    out = np.zeros((h, w), bool)
    for box in boxes:
        lat_min, lat_max = box["lat"]
        r0 = max(0, int(math.floor((90.0 - lat_max) / 180.0 * h)))
        r1 = min(h, int(math.ceil((90.0 - lat_min) / 180.0 * h)))
        lon = box.get("lon_east")
        segments = [(0, w)] if lon is None else _lon_span_columns(w, left_edge_deg_east, lon[0], lon[1])
        for c0, c1 in segments:
            region = out[r0:r1, c0:c1]
            level = box.get("max_level")
            if level is None:
                region[:] = True
            else:
                sub = arr[r0:r1, c0:c1]
                dark = (sub <= level) if sub.ndim == 2 else (sub <= level).all(axis=2)
                region |= dark
    return out


def reduce_masked(arr, valid, size):
    """Réduction pondérée par le masque : retourne (valeurs float32 (th, tw, c) NON multipliées par la couverture,
    couverture float32 (th, tw)). `arr` : (h, w, c) uint8 ; `valid` : (h, w) bool ; `size` : (tw, th)."""
    h, w = valid.shape
    tw, th = size
    c = arr.shape[2]
    if (w, h) == (tw, th):
        return arr.astype(np.float32), valid.astype(np.float32)
    if tw > w or th > h:
        raise CoverageError(f"agrandissement refusé : {w} x {h} -> {tw} x {th}")
    values = np.empty((th, tw, c), np.float32)
    cover = np.empty((th, tw), np.float32)
    for t0 in range(0, th, BAND_ROWS):
        t1 = min(th, t0 + BAND_ROWS)
        # Boîte source EXACTE de la bande, en rangées fractionnaires (t0 * h / th .. t1 * h / th) : la rangée cible k couvre les
        # rangées sources [k * h / th, (k + 1) * h / th), sans décalage ni discontinuité aux jonctions de bandes. On découpe les
        # rangées entières qui la contiennent et on passe la boîte, relative à la découpe, à `Image.resize`.
        y0, y1 = t0 * h / th, t1 * h / th
        s0, s1 = int(math.floor(y0)), min(h, int(math.ceil(y1)))
        box = (0.0, y0 - s0, float(w), y1 - s0)
        m = valid[s0:s1].astype(np.float32)
        cover[t0:t1] = _reduce_float_rows(m, (tw, t1 - t0), box)
        for k in range(c):
            band = arr[s0:s1, :, k].astype(np.float32) * m
            values[t0:t1, :, k] = _reduce_float_rows(band, (tw, t1 - t0), box)
    safe = np.where(cover > 0, cover, 1.0)[..., None]
    return np.where(cover[..., None] > 0, values / safe, 0.0).astype(np.float32), cover


def _reduce_float_rows(plane, size, box):
    from PIL import Image

    img = Image.fromarray(np.ascontiguousarray(plane), "F")
    return np.asarray(img.resize(size, Image.BOX, box=box), dtype=np.float32)


def area_weights(height):
    """Poids de surface par rangée d'une carte équirectangulaire : cos(latitude du centre de la rangée)."""
    lat = np.radians(90.0 - (np.arange(height) + 0.5) * 180.0 / height)
    return np.cos(lat)


_SRGB_DECODE = np.array(
    [(c / 255.0 / 12.92) if c / 255.0 <= 0.04045 else (((c / 255.0) + 0.055) / 1.055) ** 2.4 for c in range(256)],
    dtype=np.float32,
)


def srgb_encode(linear):
    """Valeur linéaire (0..1) -> niveau sRGB (flottant 0..255)."""
    linear = min(max(linear, 0.0), 1.0)
    enc = linear * 12.92 if linear <= 0.0031308 else 1.055 * linear ** (1 / 2.4) - 0.055
    return 255.0 * enc


def neutral_level(rgb, mapped):
    """Niveau N (0..255, entier) des texels non cartographiés (D105).

    `rgb` : (h, w, 3) uint8 de la texture finale (teinte comprise) ; `mapped` : (h, w) bool. Moyenne, pondérée par la surface
    (cos de la latitude), de la luminance LINÉAIRE Rec. 709 des texels cartographiés (valeurs sRGB décodées), réencodée en sRGB
    et arrondie : un gris N a la même luminance que la moyenne de la carte, donc le flux moyen de la lune est conservé.
    """
    if not mapped.any():
        raise CoverageError("aucun texel cartographié : moyenne indéfinie")
    w = area_weights(mapped.shape[0])[:, None] * mapped
    total = 0.0
    for r0 in range(0, rgb.shape[0], 256):  # par bandes : pas de tableau flottant de la taille de la texture
        band = rgb[r0 : r0 + 256]
        y = sum(_SRGB_DECODE[band[..., k]] * LUMA_709[k] for k in range(3))
        total += float((y * w[r0 : r0 + 256]).sum())
    return int(round(srgb_encode(total / float(w.sum()))))


def apply_tint(values, tint):
    """Teinte provisoire d'une carte monochrome : (th, tw, 1) float -> (th, tw, 3) uint8."""
    grey = values[..., 0:1]
    return np.clip(np.rint(grey * np.array(tint, np.float32)), 0, 255).astype(np.uint8)


def build_rgba(arr, size, coverage, tint=None, left_edge_deg_east=None):
    """Chaîne complète : original (h, w) ou (h, w, c) uint8 -> (RGBA uint8 (th, tw, 4), rapport dict).

    `coverage` : bloc `process.coverage` du manifeste (`nodata`, `min_coverage`, `extra_mask`). Le roulement de longitude
    n'est PAS fait ici (il ne change ni la moyenne pondérée ni le masque) ; l'appelant le fait sur le RGBA.
    """
    if arr.ndim == 2:
        arr = arr[..., None]
    valid = native_mask(arr, coverage.get("nodata", 0))
    reclassified = 0
    if coverage.get("zero_rule") == "largest_gap":
        gap, reclassified = largest_gap_only(~valid)
        valid = ~gap  # les zéros hors de la grande lacune redeviennent de la donnée (valeur 0)
    elif coverage.get("zero_rule") is not None:
        raise CoverageError(f"zero_rule inconnue : {coverage['zero_rule']}")
    extra = coverage.get("extra_mask")
    if extra:
        if left_edge_deg_east is None:
            raise CoverageError("extra_mask : bord gauche en longitude inconnu")
        valid &= ~extra_mask_pixels(arr, left_edge_deg_east, extra["boxes"])
    native_valid_fraction = float(valid.mean())
    size = tuple(size) if size else (arr.shape[1], arr.shape[0])
    values, cover = reduce_masked(arr, valid, size)
    mapped = cover >= coverage.get("min_coverage", DEFAULT_MIN_COVERAGE)
    if values.shape[2] == 1:
        if not tint:
            tint = (1.0, 1.0, 1.0)
        rgb = apply_tint(values, tint)
    else:
        rgb = np.clip(np.rint(values), 0, 255).astype(np.uint8)
    report = {"native_valid_fraction": native_valid_fraction, "zero_pixels_reclassified_as_data": reclassified}
    if mapped.all():
        report.update(level=None, unmapped_texels=0, unmapped_area_fraction=0.0)
    else:
        level = neutral_level(rgb, mapped)
        rgb = rgb.copy()
        rgb[~mapped] = level
        weights = area_weights(mapped.shape[0])[:, None] * np.ones(mapped.shape[1])
        report.update(
            level=level,
            unmapped_texels=int((~mapped).sum()),
            unmapped_area_fraction=float((weights * ~mapped).sum() / weights.sum()),
        )
    alpha = np.where(mapped, 255, 0).astype(np.uint8)[..., None]
    return np.concatenate([rgb, alpha], axis=2), report


def verify_neutral(rgba, tolerance=1):
    """Contrôle de CA-136 sur la texture finale RGBA8 AVANT encodage (exact, `tolerance` = 1 niveau) : alpha binaire ; chaque
    texel non cartographié (alpha 0) a R = G = B ; cette valeur est à `tolerance` près la moyenne de la zone cartographiée
    (pondérée par la surface, luma Rec. 709). Retourne (texels non cartographiés, niveau recalculé) ; lève CoverageError."""
    alpha = rgba[..., 3]
    if not np.isin(alpha, (0, 255)).all():
        raise CoverageError("alpha non binaire : le masque de couverture est 0 ou 255")
    mapped = alpha == 255
    outside = rgba[~mapped][:, :3]
    if outside.size == 0:
        return 0, None
    if not (outside[:, 0:1] == outside).all():
        raise CoverageError("texels non cartographiés : R, G et B ne sont pas égaux")
    expected = neutral_level(rgba[..., :3], mapped)
    worst = int(np.abs(outside[:, 0].astype(int) - expected).max())
    if worst > tolerance:
        raise CoverageError(f"teinte neutre {int(outside[0, 0])} à {worst} niveaux de la moyenne {expected} (tolérance {tolerance})")
    return int(outside.shape[0]), expected


def decoded_stats(dec):
    """Mesure sur un niveau 0 décodé (RGBA uint8). Blocs 4 x 4 entièrement hors masque (alpha < 128 partout) : écart maximal à N,
    N étant recalculé sur la zone cartographiée décodée. Texels hors masque à plus de 1 niveau de N : leur nombre, l'écart
    maximal, et `outside_fringe_ok` : tous sont dans un bloc 4 x 4 qui touche le masque (frange d'au plus un bloc). Retourne un dict
    (`level` est None sans texel hors masque)."""
    h, w = dec.shape[:2]
    h4, w4 = h // 4 * 4, w // 4 * 4
    alpha = dec[:h4, :w4, 3] >= 128
    out = ~alpha
    stats = {"level": None, "outside_max_dev": 0, "fringe_texels": 0, "fringe_max_dev": 0, "outside_fringe_ok": True}
    if not out.any():
        return stats
    level = neutral_level(dec[:h4, :w4, :3], alpha)
    stats["level"] = level
    dev = np.abs(dec[:h4, :w4, :3].astype(np.int32) - level).max(axis=2)
    block_touches_mask = alpha.reshape(h4 // 4, 4, w4 // 4, 4).any(axis=(1, 3))
    touches = np.repeat(np.repeat(block_touches_mask, 4, axis=0), 4, axis=1)
    bad = out & (dev > 1)
    stats["outside_max_dev"] = int(dev[out & ~touches].max()) if (out & ~touches).any() else 0
    stats["fringe_texels"] = int(bad.sum())
    stats["fringe_max_dev"] = int(dev[bad].max()) if bad.any() else 0
    stats["outside_fringe_ok"] = bool(not (bad & ~touches).any())
    return stats
