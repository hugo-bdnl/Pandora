"""Genere sim/src/ias15_coefficients.hpp : constantes du schema IAS15 derivees des noeuds de Gauss-Radau.

Meme algorithme que le TS de reference (`ias15-coefficients.ts`, branche feat/perf-prototype) : arithmetique
entiere en virgule fixe a 60 chiffres decimaux (la division entiere tronque vers zero, comme BigInt), puis
conversion au double le plus proche ; aucun coefficient ne porte plus d'un arrondi. Les noeuds sont ceux de
docs/physics/modele-dynamique.md (racines de P7 + P8 sur [-1, 1] ramenees a [0, 1], 30 chiffres).

Usage : python -I gen_ias15_coefficients.py <fichier de sortie>
"""

import sys

NODE_DECIMALS = [
    "0",
    "0.056262560536922146465652191032",
    "0.180240691736892364987579942809",
    "0.352624717113169637373907770171",
    "0.547153626330555383001448557652",
    "0.734210177215410531523210608307",
    "0.885320946839095768090359762932",
    "0.977520613561287501891174500429",
]
DIGITS = 60
SCALE = 10**DIGITS


def tdiv(a, b):
    """Division entiere tronquee vers zero (semantique de BigInt)."""
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b >= 0) else -q


def from_decimal(s):
    ip, _, fp = s.partition(".")
    fp = (fp + "0" * DIGITS)[:DIGITS]
    return int(ip or "0") * SCALE + int(fp)


def mul(a, b):
    return tdiv(a * b, SCALE)


def to_double(x):
    neg = x < 0
    a = -x if neg else x
    text = f"{a // SCALE}.{str(a % SCALE).rjust(DIGITS, '0')}"
    v = float(text)
    return -v if neg else v


def build():
    nodes = [from_decimal(s) for s in NODE_DECIMALS]
    n = [None] * 8
    poly = [SCALE]
    for k in range(1, 8):
        hm = nodes[k - 1]
        nxt = [0] * (len(poly) + 1)
        for j in range(len(poly)):
            nxt[j + 1] += poly[j]
            nxt[j] -= mul(poly[j], hm)
        poly = nxt
        n[k] = poly[:]
    m = [[0] * 7 for _ in range(7)]
    for k in range(1, 8):
        for j in range(1, k + 1):
            m[j - 1][k - 1] = n[k][j]
    inv = [[0] * 7 for _ in range(7)]
    for col in range(7):
        for row in range(col, -1, -1):
            s = SCALE if row == col else 0
            for t in range(row + 1, col + 1):
                s -= mul(m[row][t], inv[t][col])
            inv[row][col] = s
    g_to_b = [to_double(m[r][c]) for r in range(7) for c in range(7)]
    b_to_g = [to_double(inv[r][c]) for r in range(7) for c in range(7)]
    h_inv = [0.0] * 8
    r_inv = [0.0] * 64
    for k in range(1, 8):
        h_inv[k] = to_double(tdiv(SCALE * SCALE, nodes[k]))
        for q in range(1, k):
            r_inv[8 * k + q] = to_double(tdiv(SCALE * SCALE, nodes[k] - nodes[q]))
    h = [float(s) for s in NODE_DECIMALS]
    return h, g_to_b, b_to_g, h_inv, r_inv


def emit(name, comment, values):
    lines = [f"// {comment}", f"inline constexpr std::array<double, {len(values)}> {name} = {{"]
    for v in values:
        lines.append(f"    {v.hex()},")
    lines.append("};")
    return "\n".join(lines)


if __name__ == "__main__":
    h, g_to_b, b_to_g, h_inv, r_inv = build()
    out = [
        "// GENERE par sim/tests/reference/gen_ias15_coefficients.py : ne pas editer a la main.",
        "// Constantes du schema IAS15 (Rein & Spiegel 2015, sec. 2 ; Everhart 1985), derivees des noeuds de",
        "// Gauss-Radau de docs/physics/modele-dynamique.md en virgule fixe a 60 chiffres puis arrondies au double",
        "// le plus proche (flottants hexadecimaux exacts).",
        "#pragma once",
        "",
        "#include <array>",
        "",
        "namespace pandora::sim::ias15 {",
        "",
        emit("kH", "noeuds h_0..h_7 dans [0, 1)", h),
        emit("kGToB", "b_j = somme_k kGToB[j*7 + k-1] g_k (zero sous la diagonale)", g_to_b),
        emit("kBToG", "g_k = somme_j kBToG[(k-1)*7 + j] b_j", b_to_g),
        emit("kHInv", "1 / h_k", h_inv),
        emit("kRInv", "1 / (h_k - h_m) a l'indice 8*k + m (0 < m < k <= 7)", r_inv),
        "",
        "}  // namespace pandora::sim::ias15",
        "",
    ]
    with open(sys.argv[1], "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(out))
