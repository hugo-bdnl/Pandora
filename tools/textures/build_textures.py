#!/usr/bin/env python3
"""Textures des corps (D48, D49) : téléchargement poli des originaux, conversion en KTX2 BC7 avec mips.

    python -I tools/textures/build_textures.py status
    python -I tools/textures/build_textures.py download [--keys earth,moon] [--record]
    python -I tools/textures/build_textures.py build    [--keys earth,moon]
    python -I tools/textures/build_textures.py all

Depuis la racine du dépôt. Prérequis (gratuits) : Python 3.12, `python -m pip install pillow numpy` (lecture et réduction
des images ; calcul). L'encodeur BC7 est `bc7_mode6.py` (code du dépôt, sans binaire externe). Aucune dépendance n'entre
dans le produit : les KTX2 sont des données.

Sorties (ignorées par git, D49) : originaux dans `.cache/textures/orig/`, intermédiaires dans `.cache/textures/work/`,
KTX2 dans `assets/textures/<clé>.ktx2`. Le manifeste `tools/textures/manifest.json` (versionné) porte les URL, empreintes,
licences, crédits et paramètres. Une source marquée `manual` n'est pas téléchargée par ce script (le site refuse les
téléchargements automatiques ou l'URL directe est introuvable) : déposer le fichier dans `.cache/textures/orig/`.

Format KTX2 produit : BC7 sRGB, mips complets par tuile, tableau de `tiles` couches (longitude : couche 0 = u de 0 à
1/tiles), descripteur de format DFD de BC7. Sans supercompression (le décodeur zstd n'est pas choisi).
"""

import argparse
import hashlib
import json
import os
import platform
import re
import struct
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "tools" / "textures" / "manifest.json"
CACHE = ROOT / ".cache" / "textures"
ORIG = CACHE / "orig"
OUT = ROOT / "assets" / "textures"
BUILD_INFO = CACHE / "BUILD.json"
RINGS_SOURCE = ROOT / "crates" / "render" / "src" / "rings" / "mod.rs"


def user_agent():
    """Client identifié sans donnée personnelle ; contact facultatif par la variable PANDORA_BUILD_CONTACT."""
    contact = os.environ.get("PANDORA_BUILD_CONTACT", "").strip()
    return f"PandoraTextureBuild/1.0 ({contact})" if contact else "PandoraTextureBuild/1.0"



POLITE_DELAY_S = 5.0
VK_FORMAT_BC7_SRGB_BLOCK = 146
VK_FORMAT_R8G8B8A8_SRGB = 43


def load_manifest():
    return json.loads(MANIFEST.read_text(encoding="utf-8"))


def save_manifest(manifest):
    MANIFEST.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


class IntegrityError(RuntimeError):
    """Fichier source absent du manifeste ou d'empreinte différente : la génération est refusée."""


def verify_sha256(path, expected, what):
    """Refuse (IntegrityError) si l'empreinte du fichier diffère de celle du manifeste ou si elle n'y est pas consignée."""
    if not expected:
        raise IntegrityError(
            f"{what} {path.name} : empreinte SHA-256 absente du manifeste. Vérifier la provenance du fichier puis "
            f"lancer `download --record` pour la consigner."
        )
    digest = sha256_of(path)
    if digest != expected:
        raise IntegrityError(f"{what} {path.name} : empreinte {digest} différente du manifeste ({expected})")
    return digest


def source_file(t):
    """(chemin, empreinte attendue, nature) de la source RÉELLEMENT utilisée : original, sinon solution d'attente ;
    `None` si aucune n'existe."""
    src = t["source"]
    original = ORIG / src["file"]
    if original.exists():
        return original, src.get("sha256"), "original"
    stop = t.get("stopgap")
    if stop and (OUT / stop["file"]).exists():
        return OUT / stop["file"], stop.get("sha256"), "solution d'attente"
    return None


def rust_ring_extent_m():
    """(inner_m, outer_m) de `SATURN_RINGS` dans le code du rendu."""
    text = RINGS_SOURCE.read_text(encoding="utf-8")
    found = re.search(r"SATURN_RINGS[^{]*\{\s*inner_m:\s*([0-9_.e+]+),\s*outer_m:\s*([0-9_.e+]+)", text)
    if not found:
        raise IntegrityError(f"{RINGS_SOURCE} : SATURN_RINGS introuvable")
    return tuple(float(g.replace("_", "")) for g in found.groups())


def check_ring_extent(t, kind):
    """Les anneaux sont dessinés avec l'étendue de `SATURN_RINGS` : le manifeste doit consigner la MÊME étendue pour la
    bande utilisée (ajustée sur ses bords, voir `ring_extent_m`), sinon refus."""
    extent = (t.get("ring_extent_m") or {}).get("original" if kind == "original" else "stopgap")
    if not extent:
        raise IntegrityError(
            f"{t['key']} : étendue radiale de la bande ({kind}) non consignée dans le manifeste. L'ajuster sur les bords "
            f"de la bande (NSSDC) avant de générer."
        )
    expected = rust_ring_extent_m()
    got = (extent["inner_m"], extent["outer_m"])
    if any(abs(a - b) > 1.0 for a, b in zip(got, expected)):
        raise IntegrityError(f"{t['key']} : étendue {got} du manifeste différente de SATURN_RINGS {expected}")


def download(url, dest, expected_bytes=None):
    """Téléchargement séquentiel vers `dest` (fichier .part puis renommage). Identifie le client, pas de contournement."""
    dest.parent.mkdir(parents=True, exist_ok=True)
    part = dest.with_suffix(dest.suffix + ".part")
    request = urllib.request.Request(url, headers={"User-Agent": user_agent()})
    started = time.time()
    with urllib.request.urlopen(request, timeout=60) as response, open(part, "wb") as out:
        total = int(response.headers.get("Content-Length") or 0)
        done = 0
        while True:
            chunk = response.read(1 << 20)
            if not chunk:
                break
            out.write(chunk)
            done += len(chunk)
    if total and done != total:
        raise RuntimeError(f"{url} : {done} octets reçus sur {total}")
    if expected_bytes and abs(done - expected_bytes) > max(1024, expected_bytes // 100):
        print(f"  avertissement : {done} octets, {expected_bytes} annoncés par le manifeste")
    part.replace(dest)
    print(f"  {dest.name} : {done / 1e6:.1f} Mo en {time.time() - started:.0f} s")


def select(manifest, keys):
    wanted = set(keys.split(",")) if keys else None
    return [t for t in manifest["textures"] if wanted is None or t["key"] in wanted]


def cmd_status(manifest, args):
    for t in select(manifest, args.keys):
        src = t["source"]
        orig = ORIG / src["file"]
        ktx2 = OUT / f"{t['key']}.ktx2"
        state = "original présent" if orig.exists() else ("MANUEL" if src.get("manual") else "à télécharger")
        stop = f", attente : {t['stopgap']['file']}" if t.get("stopgap") else ""
        print(f"{t['key']:14s} {state:18s} ktx2 : {'oui' if ktx2.exists() else 'non'}{stop}")


def cmd_download(manifest, args):
    first = True
    for t in select(manifest, args.keys):
        src = t["source"]
        dest = ORIG / src["file"]
        stop = t.get("stopgap")
        if args.record and stop and (OUT / stop["file"]).exists() and not stop.get("sha256"):
            stop["sha256"] = sha256_of(OUT / stop["file"])
        if dest.exists():
            digest = sha256_of(dest)
            if src.get("sha256") and src["sha256"] != digest:
                raise IntegrityError(f"{dest} : empreinte {digest} différente du manifeste")
            if args.record and not src.get("sha256"):
                src["sha256"] = digest
            print(f"{t['key']} : déjà présent")
            continue
        if src.get("manual") or not src.get("url"):
            print(f"{t['key']} : téléchargement manuel requis. {src.get('manual', '')}\n  page : {src['page']}")
            continue
        if not first:
            time.sleep(POLITE_DELAY_S)
        first = False
        print(f"{t['key']} : {src['url']}")
        download(src["url"], dest, src.get("bytes"))
        if args.record and not src.get("sha256"):
            src["sha256"] = sha256_of(dest)
        # Vérification juste après téléchargement (le fichier corrompu ou modifié est refusé et retiré).
        try:
            verify_sha256(dest, src.get("sha256"), "original téléchargé")
        except IntegrityError:
            if src.get("sha256"):
                dest.unlink(missing_ok=True)
            raise
    if args.record:
        save_manifest(manifest)


def roll_pixels(width, offset_deg):
    """Décalage en colonnes (vers la gauche) d'un roulement de `offset_deg` degrés de longitude sur `width` colonnes ;
    refuse un décalage qui ne tombe pas sur un nombre entier de colonnes (pas de rééchantillonnage)."""
    exact = width * (offset_deg % 360.0) / 360.0
    shift = round(exact)
    if abs(exact - shift) > 1e-6:
        raise IntegrityError(f"décalage de longitude {offset_deg} deg : {exact} colonnes sur {width}, non entier")
    return shift % width


def apply_longitude_offset(img, offset_deg):
    """Roulement horizontal : la colonne qui portait la longitude `-180 + offset_deg` (est positif) passe au bord gauche,
    ce qui est la convention du rendu (u = 0 à la longitude -180, méridien 0 au centre, est vers la droite)."""
    from PIL import ImageChops

    shift = roll_pixels(img.width, offset_deg)
    return img if shift == 0 else ImageChops.offset(img, -shift, 0)


def load_pixels(t):
    """Image traitée (Pillow) ; `(None, False)` si ni original ni solution d'attente. L'empreinte de la source utilisée
    est vérifiée ICI aussi (refus si différente ou non consignée)."""
    from PIL import Image

    Image.MAX_IMAGE_PIXELS = None
    proc = t["process"]
    chosen = source_file(t)
    if chosen is None:
        return None, False
    src, expected, kind = chosen
    stopgap = kind != "original"
    verify_sha256(src, expected, kind)
    img = Image.open(src)
    img.load()
    if proc.get("coverage"):
        return load_covered(t, img), stopgap
    if t["role"] == "rings":
        return img.convert("RGBA"), stopgap
    tint = proc.get("grayscale_tint")
    if tint:
        grey = img.convert("L")
        if proc.get("fill_zero_with_mean"):
            hist = grey.histogram()
            mean = round(sum(i * h for i, h in enumerate(hist)) / max(1, sum(hist[1:])))
            grey = grey.point(lambda v, m=mean: v if v > 0 else m)
        size = proc.get("size")
        if size and list(grey.size) != size:
            grey = grey.resize(tuple(size), Image.LANCZOS)
        bands = [grey.point(lambda v, f=f: min(255, round(v * f))) for f in tint]
        return apply_longitude_offset(Image.merge("RGB", bands), proc.get("longitude_offset_deg", 0.0)), stopgap
    rgb = img.convert("RGB")
    size = proc.get("size")
    # Une solution d'attente n'est jamais agrandie : elle garde sa résolution réelle (visible dans le résumé).
    if size and not stopgap and list(rgb.size) != size:
        rgb = rgb.resize(tuple(size), Image.LANCZOS)
    return apply_longitude_offset(rgb, proc.get("longitude_offset_deg", 0.0)), stopgap


COVERAGE_REPORTS = {}  # clé -> rapport de la dernière chaîne de couverture (affichage et BUILD.json)


def load_covered(t, img):
    """Carte partielle (D105, CA-136) : RGBA avec masque de couverture en alpha, teinte neutre hors masque, roulement de
    longitude. Voir `coverage.py` pour la chaîne ; le rapport (niveau neutre, part non cartographiée) est affiché."""
    import numpy as np
    from PIL import Image

    try:
        from . import coverage
    except ImportError:
        import coverage

    proc = t["process"]
    if img.mode not in ("L", "RGB"):
        raise IntegrityError(f"{t['key']} : mode {img.mode} non pris en charge par la chaîne de couverture (L ou RGB)")
    left_edge = (t.get("longitude") or {}).get("left_edge_deg_east")
    rgba, report = coverage.build_rgba(
        np.asarray(img), proc.get("size"), proc["coverage"], proc.get("grayscale_tint"), left_edge
    )
    COVERAGE_REPORTS[t["key"]] = report
    print(
        f"  couverture : {report['unmapped_texels']} texels non cartographiés "
        f"({100 * report['unmapped_area_fraction']:.2f} % de la surface), niveau neutre {report['level']} (lumière linéaire)"
    )
    coverage.verify_neutral(rgba)  # CA-136 sur la texture finale avant encodage : refus de générer sinon
    return apply_longitude_offset(Image.fromarray(rgba, "RGBA"), proc.get("longitude_offset_deg", 0.0))


def bc7_dfd():
    sample = struct.pack("<IIII", 127 << 16, 0, 0, 0xFFFFFFFF)
    block = struct.pack("<IIIIII", 0, 2 | (40 << 16), 134 | (1 << 8) | (2 << 16), 3 | (3 << 8), 16, 0)
    return struct.pack("<I", 44) + block + sample


def rgba8_dfd():
    """Descripteur de format DFD de R8G8B8A8 sRGB (4 échantillons de 8 bits ; alpha linéaire, non prémultiplié)."""
    block = struct.pack("<IIIIII", 0, 2 | (88 << 16), 1 | (1 << 8) | (2 << 16), 0, 4, 0)
    samples = b""
    for channel, offset in ((0, 0), (1, 8), (2, 16), (15, 24)):
        qualifiers = 0x10 if channel == 15 else 0  # alpha : transfert linéaire
        samples += struct.pack("<IIII", offset | (7 << 16) | (channel << 24) | (qualifiers << 24), 0, 0, 255)
    return struct.pack("<I", 92) + block + samples


def write_ktx2(path, width, height, tile_levels, rgba8=False):
    """KTX2 BC7 sRGB (ou R8G8B8A8 sRGB non compressé si `rgba8`) : `tile_levels[tuile][niveau]` ; couches contiguës dans chaque niveau, niveaux du plus petit au plus
    grand dans le fichier (ordre recommandé), alignés sur 16 octets."""
    layers = len(tile_levels)
    count = len(tile_levels[0])
    datas = [b"".join(tile[level] for tile in tile_levels) for level in range(count)]
    dfd = rgba8_dfd() if rgba8 else bc7_dfd()
    header_end = 80 + 24 * count
    dfd_offset = header_end
    cursor = dfd_offset + len(dfd)
    offsets = [0] * count
    for level in reversed(range(count)):  # le plus petit d'abord
        cursor = (cursor + 15) // 16 * 16
        offsets[level] = cursor
        cursor += len(datas[level])
    out = bytearray(b"\xabKTX 20\xbb\r\n\x1a\n")
    out += struct.pack(
        "<9I",
        VK_FORMAT_R8G8B8A8_SRGB if rgba8 else VK_FORMAT_BC7_SRGB_BLOCK,
        1,
        width,
        height,
        0,
        layers if layers > 1 else 0,
        1,
        count,
        0,
    )
    out += struct.pack("<4I2Q", dfd_offset, len(dfd), 0, 0, 0, 0)
    for level in range(count):
        out += struct.pack("<3Q", offsets[level], len(datas[level]), len(datas[level]))
    out += dfd
    for level in reversed(range(count)):
        out += b"\0" * (offsets[level] - len(out))
        out += datas[level]
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".ktx2.part")
    tmp.write_bytes(bytes(out))
    tmp.replace(path)
    return len(out)


def rgba8_chain(rgba, bc7_mode6):
    """(largeur, hauteur, [niveaux RGBA8 bruts]) : chaîne de mips complète, boîte 2 x 2 en lumière linéaire (même réduction que
    BC7), pour les cartes livrées non compressées (lunes d'Uranus : leur frange BC7 se verrait de près)."""
    h, w, _ = rgba.shape
    levels, cur = [], rgba
    while True:
        levels.append(np_bytes(cur))
        if cur.shape[0] == 1 and cur.shape[1] == 1:
            break
        cur = bc7_mode6.downsample(cur)
    return w, h, levels


def np_bytes(arr):
    return arr.tobytes()


def decoded_level_zero_stats(level0, width, height, lossless, bc7_mode6):
    """Écart du niveau 0 ÉCRIT au neutre (`coverage.decoded_stats`) : relit les octets que le moteur va charger."""
    import numpy as np

    try:
        from . import coverage
    except ImportError:
        import coverage

    if lossless:
        dec = np.frombuffer(level0, np.uint8).reshape(height, width, 4)
    else:
        bw, bh = width // 4, height // 4
        rows = max(1, 200_000 // bw)  # blocs décodés d'un coup (borne la mémoire du décodeur)
        dec = np.empty((height, width, 4), np.uint8)
        for r in range(0, bh, rows):
            r2 = min(bh, r + rows)
            dec[r * 4 : r2 * 4] = bc7_mode6.decode(bytes(level0[r * bw * 16 : r2 * bw * 16]), width, (r2 - r) * 4)
    return coverage.decoded_stats(dec)


def cmd_build(manifest, args):
    import numpy as np
    from PIL import Image

    try:
        from . import bc7_mode6
    except ImportError:
        import bc7_mode6

    selected = select(manifest, args.keys)
    # Refus AVANT tout encodage long : empreintes de toutes les sources utilisées, étendue des anneaux.
    for t in selected:
        chosen = source_file(t)
        if chosen is None:
            continue
        path, expected, kind = chosen
        verify_sha256(path, expected, kind)
        if t["role"] == "rings":
            check_ring_extent(t, "original" if kind == "original" else "stopgap")
    info = json.loads(BUILD_INFO.read_text(encoding="utf-8")) if BUILD_INFO.exists() else {"textures": {}}
    info["tools"] = {
        "python": platform.python_version(),
        "pillow": __import__("PIL").__version__,
        "numpy": np.__version__,
        "encoder_sha256": sha256_of(Path(bc7_mode6.__file__)),
        "manifest_sha256": sha256_of(MANIFEST),
    }
    for t in selected:
        key = t["key"]
        print(f"{key} :")
        img, stopgap = load_pixels(t)
        if img is None:
            print("  ni original ni solution d'attente : ignoré (corps non texturé)")
            continue
        w, h = img.size
        tiles = t["process"].get("tiles", 1)
        parts = [img] if tiles == 1 else [img.crop((i * w // tiles, 0, (i + 1) * w // tiles, h)) for i in range(tiles)]
        tile_levels = []
        lossless = t["process"].get("encoding", "bc7") == "rgba8"
        for i, part in enumerate(parts):
            started = time.time()
            # BC7 : le niveau de base doit être un multiple de 4 px (wgpu le refuse sinon) ; étirement de <= 3 px.
            pw, ph = (part.width + 3) // 4 * 4, (part.height + 3) // 4 * 4
            if (pw, ph) != part.size:
                print(f"  {part.width} x {part.height} -> {pw} x {ph} (multiple de 4)")
                part = part.resize((pw, ph), Image.LANCZOS)
            if lossless:
                tw, th, levels = rgba8_chain(np.asarray(part.convert("RGBA")), bc7_mode6)
            else:
                tw, th, levels = bc7_mode6.encode_chain(
                    np.asarray(part.convert("RGBA")), premultiplied=t["role"] == "rings"
                )
            tile_levels.append(levels)
            print(f"  tuile {i} : {tw} x {th}, {len(levels)} niveaux, {time.time() - started:.0f} s")
        size = write_ktx2(OUT / f"{key}.ktx2", tw, th, tile_levels, rgba8=lossless)
        if key in COVERAGE_REPORTS:
            COVERAGE_REPORTS[key]["decoded"] = decoded_level_zero_stats(tile_levels[0][0], tw, th, lossless, bc7_mode6)
            print(f"  niveau 0 décodé : {COVERAGE_REPORTS[key]['decoded']}")
        path, _, kind = source_file(t)
        info["textures"][key] = {
            "ktx2_sha256": sha256_of(OUT / f"{key}.ktx2"),
            "bytes": size,
            "size_px": [tw, th],
            "tiles": tiles,
            "source": kind,
            "source_file": path.name,
            "source_sha256": sha256_of(path),
            "longitude_offset_deg": t["process"].get("longitude_offset_deg", 0.0),
        }
        if key in COVERAGE_REPORTS:
            info["textures"][key]["coverage"] = COVERAGE_REPORTS[key]
        if t["role"] == "rings":
            info["textures"][key]["ring_extent_m"] = (t.get("ring_extent_m") or {}).get(
                "original" if kind == "original" else "stopgap"
            )
        origin = "SOLUTION D'ATTENTE (original absent)" if stopgap else "original"
        print(f"  -> assets/textures/{key}.ktx2 : {size / 1e6:.1f} Mo, {tw} x {th} x {tiles} tuile(s), {origin}")
    BUILD_INFO.parent.mkdir(parents=True, exist_ok=True)
    BUILD_INFO.write_text(json.dumps(info, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"versions et empreintes : {BUILD_INFO.relative_to(ROOT)}")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["status", "download", "build", "all"])
    parser.add_argument("--keys", help="clés séparées par des virgules (défaut : toutes)")
    parser.add_argument("--record", action="store_true", help="consigne les empreintes SHA-256 dans le manifeste")
    args = parser.parse_args()
    manifest = load_manifest()
    if args.command == "status":
        cmd_status(manifest, args)
    if args.command in ("download", "all"):
        cmd_download(manifest, args)
        if args.record:
            save_manifest(manifest)
    if args.command in ("build", "all"):
        cmd_build(manifest, args)


if __name__ == "__main__":
    sys.exit(main())
