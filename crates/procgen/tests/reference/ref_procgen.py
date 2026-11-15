"""Implémentation de référence indépendante du générateur de la spec 002 § 2.3 (Python, stdlib seule).

Sert uniquement à calculer les valeurs de référence figées dans `tests/reference_values.rs`.
Aucun code Rust n'est partagé. Usage : python ref_procgen.py
"""

import hashlib
import math
import struct

M64 = (1 << 64) - 1
GOLDEN = 0x9E3779B97F4A7C15
CELL = 2.0**40


def mix(z):
    z &= M64
    z ^= z >> 30
    z = (z * 0xBF58476D1CE4E5B9) & M64
    z ^= z >> 27
    z = (z * 0x94D049BB133111EB) & M64
    z ^= z >> 31
    return z


def uniform(key, j):
    return (mix((key + (j + 1) * GOLDEN) & M64) >> 11) * 2.0**-53


def generate(seed, region, index, version):
    ck = mix(mix(mix(seed) ^ region) ^ version)
    cu = [uniform(ck, j) for j in range(3)]
    centre = [
        (2.0 * cu[0] - 1.0) * 5e20,
        (2.0 * cu[1] - 1.0) * 5e20,
        (2.0 * cu[2] - 1.0) * 2.5e19,
    ]
    k = mix(mix(mix(mix(seed) ^ region) ^ index) ^ version)
    u = [uniform(k, j) for j in range(5)]
    cell, off = [], []
    for a in range(3):
        x = centre[a] + (2.0 * u[a] - 1.0) * 1e18
        c = math.floor(x / CELL)
        cell.append(c)
        off.append(x - c * CELL)
    return cell, off, u[3], u[4]


def params_hash(objects):
    h = hashlib.sha256()
    for cell, off, lum, col in objects:
        h.update(struct.pack("<3q5d", *cell, *off, lum, col))
    return h.hexdigest()


def table(seed, regions, per_region, version):
    return [
        generate(seed, r, i, version)
        for r in range(regions)
        for i in range(per_region)
    ]


def shuffle_perm(n, seed):
    state = seed
    perm = list(range(n))
    for i in range(n - 1, 0, -1):
        state = (state + GOLDEN) & M64
        j = mix(state) % (i + 1)
        perm[i], perm[j] = perm[j], perm[i]
    return perm


def bits(x):
    return "0x%016x" % struct.unpack("<Q", struct.pack("<d", x))[0]


if __name__ == "__main__":
    print("mix(0) = 0x%016x" % mix(0))
    print("mix(GOLDEN) = 0x%016x  (1re sortie SplitMix64 graine 0 : 0xe220a8397b1dcdaf)" % mix(GOLDEN))
    for seed in (0, 42, M64):
        print("mix(seed=%d) = 0x%016x" % (seed, mix(seed)))
    for seed, region, index, version in ((0, 0, 0, 0), (42, 3, 7, 0), (42, 3, 7, 1), (M64, 999, 999, 4000000000)):
        cell, off, lum, col = generate(seed, region, index, version)
        print("generate", (seed, region, index, version))
        print("  cell", cell)
        print("  offset", [repr(o) for o in off], [bits(o) for o in off])
        print("  lum", repr(lum), bits(lum), "col", repr(col), bits(col))
    for cfg in ((42, 3, 4, 0), (42, 3, 4, 1), (7, 1, 1, 0), (42, 10, 1000, 0), (42, 10, 1000, 1)):
        print("hash", cfg, params_hash(table(*cfg)))
    print("perm(10, seed 42) =", shuffle_perm(10, 42))
    print("perm(10, seed 0) =", shuffle_perm(10, 0))
