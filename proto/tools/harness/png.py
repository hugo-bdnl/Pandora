"""Lecteur PNG minimal (8 bits, gris / RVB / RVBA, sans entrelacement) pour les statistiques de captures. Bibliothèque standard + numpy."""
from __future__ import annotations

import struct
import zlib
from pathlib import Path

import numpy as np

from .errors import ContractViolation

SIG = b"\x89PNG\r\n\x1a\n"
CHANNELS = {0: 1, 2: 3, 4: 2, 6: 4}


def read(path: str | Path) -> np.ndarray:
    """Renvoie un tableau (h, w, canaux) uint8."""
    try:
        data = Path(path).read_bytes()
    except OSError as exc:
        raise ContractViolation(f"PNG illisible: {path} ({exc})") from exc
    if not data.startswith(SIG):
        raise ContractViolation(f"{path}: signature PNG absente")
    pos, ihdr, idat = 8, None, []
    while pos + 8 <= len(data):
        n, typ = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + n]
        if typ == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", body)
        elif typ == b"IDAT":
            idat.append(body)
        elif typ == b"IEND":
            break
        pos += 12 + n
    if ihdr is None or not idat:
        raise ContractViolation(f"{path}: PNG incomplet")
    w, h, depth, ctype, _, _, interlace = ihdr
    if depth != 8 or ctype not in CHANNELS or interlace != 0:
        raise ContractViolation(f"{path}: PNG non géré (profondeur {depth}, type {ctype}, entrelacement {interlace})")
    ch = CHANNELS[ctype]
    stride = w * ch
    try:
        raw = zlib.decompress(b"".join(idat))
    except zlib.error as exc:
        raise ContractViolation(f"{path}: flux zlib invalide ({exc})") from exc
    if len(raw) != h * (stride + 1):
        raise ContractViolation(f"{path}: taille de données inattendue")
    img = np.zeros((h, stride), dtype=np.uint8)
    prev = np.zeros(stride, dtype=np.int32)
    for y in range(h):
        off = y * (stride + 1)
        ft = raw[off]
        line = np.frombuffer(raw, dtype=np.uint8, count=stride, offset=off + 1).astype(np.int32)
        if ft == 0:
            cur = line
        elif ft == 2:
            cur = (line + prev) & 255
        elif ft in (1, 3, 4):
            cur = line.copy()
            for i in range(stride):
                a = cur[i - ch] if i >= ch else 0
                b = prev[i]
                c = prev[i - ch] if i >= ch else 0
                if ft == 1:
                    p = a
                elif ft == 3:
                    p = (a + b) >> 1
                else:
                    pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                    p = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                cur[i] = (cur[i] + p) & 255
        else:
            raise ContractViolation(f"{path}: filtre PNG {ft} invalide")
        img[y] = cur
        prev = cur
    return img.reshape(h, w, ch)


def stats(path: str | Path) -> dict:
    img = read(path)
    h, w, ch = img.shape
    rgb = img[..., :3] if ch >= 3 else img[..., :1]
    return {"width": w, "height": h, "mean": float(rgb.mean()), "stddev": float(rgb.std())}


def write_rgb(path: str | Path, img: np.ndarray) -> None:
    """Écrit un PNG RVB 8 bits (filtre 0) : sert aux sorties factices des tests."""
    h, w, ch = img.shape
    ctype = {1: 0, 3: 2, 4: 6}[ch]
    raw = b"".join(b"\x00" + img[y].tobytes() for y in range(h))

    def chunk(t: bytes, b: bytes) -> bytes:
        return struct.pack(">I", len(b)) + t + b + struct.pack(">I", zlib.crc32(t + b) & 0xFFFFFFFF)

    Path(path).write_bytes(SIG + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, ctype, 0, 0, 0))
                           + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
