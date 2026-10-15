"""Oracle du générateur procédural (spec § 2.3), écrit d'après la spec seule, indépendant des variantes."""
from __future__ import annotations

import hashlib
import math
import struct

M64 = (1 << 64) - 1
GOLDEN = 0x9E3779B97F4A7C15
CELL = float(1 << 40)
TWO_M53 = 2.0 ** -53


def mix(z: int) -> int:
    z &= M64
    z ^= z >> 30
    z = (z * 0xBF58476D1CE4E5B9) & M64
    z ^= z >> 27
    z = (z * 0x94D049BB133111EB) & M64
    z ^= z >> 31
    return z


def uniform(key: int, j: int) -> float:
    return (mix((key + (j + 1) * GOLDEN) & M64) >> 11) * TWO_M53


def region_key(seed: int, region: int, version: int) -> int:
    return mix(mix(mix(seed) ^ region) ^ version)


def object_key(seed: int, region: int, index: int, version: int) -> int:
    return mix(mix(mix(mix(seed) ^ region) ^ index) ^ version)


def generate(seed: int, region: int, index: int, version: int):
    """Renvoie (cell[3], offset_m[3], luminosity_rel, color_u). Offset dans [0 ; 2^40) (formule littérale de § 2.3)."""
    rk = region_key(seed, region, version)
    u = [uniform(rk, j) for j in range(3)]
    c = ((2 * u[0] - 1) * 5e20, (2 * u[1] - 1) * 5e20, (2 * u[2] - 1) * 2.5e19)
    k = object_key(seed, region, index, version)
    v = [uniform(k, j) for j in range(5)]
    pos = [c[a] + (2 * v[a] - 1) * 1e18 for a in range(3)]
    cells = [math.floor(x / CELL) for x in pos]
    offs = [x - cl * CELL for x, cl in zip(pos, cells)]
    return tuple(cells), tuple(offs), v[3], v[4]


def params_sha256(seed: int, regions: int, per_region: int, version: int) -> str:
    """Hachage en ordre canonique (région croissante, puis index croissant), indépendant de l'ordre de visite."""
    h = hashlib.sha256()
    for r in range(regions):
        for i in range(per_region):
            cell, off, lum, col = generate(seed, r, i, version)
            h.update(struct.pack("<3q5d", *cell, *off, lum, col))
    return h.hexdigest()
