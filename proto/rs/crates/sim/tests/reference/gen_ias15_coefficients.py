"""Génère `src/coefficients.rs` : constantes du schéma IAS15 dérivées des nœuds de Gauss-Radau.

Source des nœuds : docs/physics/modele-dynamique.md (racines de P7 + P8 sur [-1, 1] ramenées à [0, 1], 30 chiffres,
mpmath 40 chiffres, 2026-10-11). Tous les autres coefficients sont dérivés ici en arithmétique entière exacte à
60 chiffres décimaux (algèbre de Rein & Spiegel 2015 section 2, Everhart 1985), puis convertis au double le plus
proche : un seul arrondi par coefficient. Aucun coefficient n'est recopié d'un code tiers.

Usage : python -I gen_ias15_coefficients.py <fichier de sortie .rs>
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
    """Division entière tronquée vers zéro (comme BigInt)."""
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b >= 0) else -q


def from_decimal(s):
    int_part, _, frac = s.partition(".")
    frac = (frac + "0" * DIGITS)[:DIGITS]
    return int(int_part) * SCALE + int(frac)


def mul(a, b):
    return tdiv(a * b, SCALE)


def to_double(x):
    neg = x < 0
    ab = -x if neg else x
    value = float(f"{ab // SCALE}.{str(ab % SCALE).rjust(DIGITS, '0')}")
    return -value if neg else value


def build():
    nodes = [from_decimal(s) for s in NODE_DECIMALS]
    n = {}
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


def fmt_array(name, doc, values):
    lines = [f"/// {doc}", f"pub const {name}: [f64; {len(values)}] = ["]
    for v in values:
        lines.append(f"    {v!r},")
    lines.append("];")
    return "\n".join(lines)


def main(out):
    h, g_to_b, b_to_g, h_inv, r_inv = build()
    parts = [
        "//! Coefficients du schéma IAS15 (GÉNÉRÉ par `tests/reference/gen_ias15_coefficients.py`, ne pas éditer).",
        "//!",
        "//! Nœuds de Gauss-Radau : docs/physics/modele-dynamique.md. Autres coefficients : algèbre de Rein & Spiegel 2015",
        "//! section 2 / Everhart 1985, arithmétique entière à 60 chiffres, un seul arrondi au double. Mise en page :",
        "//! `H[n]` n = 0..7 ; `G_TO_B[j*7 + k-1]` coefficient de g_k dans b_j ; `B_TO_G[(k-1)*7 + j]` coefficient de b_j",
        "//! dans g_k ; `H_INV[k]` = 1/h_k ; `R_INV[8*k + m]` = 1/(h_k - h_m), 0 < m < k <= 7.",
        "",
        fmt_array("H", "Nœuds h_0..h_7 dans [0, 1).", h),
        "",
        fmt_array("G_TO_B", "b_j = somme_k G_TO_B[j*7 + k-1] g_k (nul sous la diagonale).", g_to_b),
        "",
        fmt_array("B_TO_G", "g_k = somme_j B_TO_G[(k-1)*7 + j] b_j.", b_to_g),
        "",
        fmt_array("H_INV", "1 / h_k (k = 1..7 ; indice 0 inutilisé).", h_inv),
        "",
        fmt_array("R_INV", "1 / (h_k - h_m) à l'indice 8*k + m.", r_inv),
        "",
        "/// Ordre du polynôme du pas (nombre de jeux de coefficients b).",
        "pub const B_COUNT: usize = 7;",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    use super::*;",
        "",
        "    #[test]",
        "    fn b_to_g_inverts_g_to_b() {",
        "        for r in 0..7 {",
        "            for c in 0..7 {",
        "                let mut s = 0.0;",
        "                for t in 0..7 {",
        "                    s += G_TO_B[r * 7 + t] * B_TO_G[t * 7 + c];",
        "                }",
        "                let expected = if r == c { 1.0 } else { 0.0 };",
        "                assert!((s - expected).abs() < 1e-12, \"({r},{c}) = {s}\");",
        "            }",
        "        }",
        "    }",
        "",
        "    #[test]",
        "    fn nodes_are_increasing_and_inverse_tables_are_consistent() {",
        "        for k in 1..8 {",
        "            assert!(H[k] > H[k - 1]);",
        "            assert!((H_INV[k] * H[k] - 1.0).abs() < 1e-15);",
        "            for m in 1..k {",
        "                assert!((R_INV[8 * k + m] * (H[k] - H[m]) - 1.0).abs() < 1e-14);",
        "            }",
        "        }",
        "        // Diagonale unité de G_TO_B (c_66 = 1) : b_6 = g_7.",
        "        assert_eq!(G_TO_B[6 * 7 + 6], 1.0);",
        "    }",
        "}",
        "",
    ]
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(parts))


if __name__ == "__main__":
    main(sys.argv[1])
