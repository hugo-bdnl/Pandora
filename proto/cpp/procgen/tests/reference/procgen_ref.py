"""Reference independante du generateur procedural (spec 002, 2.3), en Python pur (flottants IEEE
binary64 de CPython, entiers a precision arbitraire masques modulo 2^64).

Sert a figer les valeurs de reference de `procgen/tests/` (CA-16 / CA-17). N'importe aucun code du depot.
Usage : python -I procgen_ref.py   -> imprime les valeurs (flottants en hexadecimal exact).
"""

import hashlib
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


def u(key, j):
    return (mix((key + (j + 1) * GOLDEN) & M64) >> 11) * 2.0**-53


def object_key(seed, region, index, version):
    return mix(mix(mix(mix(seed) ^ region) ^ index) ^ version)


def region_key(seed, region, version):
    return mix(mix(mix(seed) ^ region) ^ version)


def generate(seed, region, index, version):
    rk = region_key(seed, region, version)
    c = (
        (2.0 * u(rk, 0) - 1.0) * 5e20,
        (2.0 * u(rk, 1) - 1.0) * 5e20,
        (2.0 * u(rk, 2) - 1.0) * 2.5e19,
    )
    k = object_key(seed, region, index, version)
    cell, off = [], []
    for a in range(3):
        x = c[a] + (2.0 * u(k, a) - 1.0) * 1e18
        cl = int(x // CELL)  # floor ; x / 2^40 est exact (puissance de deux)
        cell.append(cl)
        off.append(x - float(cl) * CELL)
    return cell, off, u(k, 3), u(k, 4)


def pack(obj):
    cell, off, lum, col = obj
    return struct.pack("<3q5d", *cell, *off, lum, col)


def params_hash(seed, regions, per_region, version):
    h = hashlib.sha256()
    for r in range(regions):
        for i in range(per_region):
            h.update(pack(generate(seed, r, i, version)))
    return h.hexdigest()


def fh(x):
    return float(x).hex()


if __name__ == "__main__":
    print("mix(0x9E3779B97F4A7C15) =", hex(mix(GOLDEN)))
    print("mix(0) =", hex(mix(0)))
    print("mix(1) =", hex(mix(1)))
    for args in [
        (0, 0, 0, 0),
        (42, 3, 17, 1),
        (0xDEADBEEFCAFEF00D, 9, 999, 7),
        (M64, M64, M64, 0xFFFFFFFF),
    ]:
        cell, off, lum, col = generate(*args)
        print(args, "key=", hex(object_key(*args)))
        print("  cell", cell)
        print("  offset", [fh(v) for v in off])
        print("  lum", fh(lum), "color", fh(col))
    print("hash(42, 2x3, v1) =", params_hash(42, 2, 3, 1))
    print("hash(0, 1x1, v0) =", params_hash(0, 1, 1, 0))
    print("hash(42, 10x1000, v1) =", params_hash(42, 10, 1000, 1))
    print("hash(42, 10x1000, v2) =", params_hash(42, 10, 1000, 2))
    print("hash(123456789, 10x1000, v1) =", params_hash(123456789, 10, 1000, 1))
    print("hash(empty) =", hashlib.sha256(b"").hexdigest())
