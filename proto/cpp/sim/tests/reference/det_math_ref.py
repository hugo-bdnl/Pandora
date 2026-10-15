"""Constantes et valeurs de reference de sim/det_math (spec 002, D3), calculees en arithmetique decimale
a 60 chiffres (module `decimal`, bibliotheque standard) : independantes de la libm de la machine et du code C++.

Usage : python -I det_math_ref.py   -> imprime les constantes C++ (hexadecimal exact) et les cas de test.
Les valeurs imprimees sont les arrondis corrects (au plus proche) des valeurs mathematiques.
"""

import math
from decimal import Decimal, getcontext

getcontext().prec = 70
D = Decimal


def pi_dec():
    # Machin : pi = 16 atan(1/5) - 4 atan(1/239)
    def atan_inv(n):
        n = D(n)
        x = 1 / n
        term, s, k = x, x, 1
        n2 = n * n
        while abs(term) > D(10) ** -68:
            term = -term / n2
            k += 2
            s += term / k
        return s

    return 16 * atan_inv(5) - 4 * atan_inv(239)


PI = pi_dec()
LN2 = D(2).ln()


def fx(x):
    return float(x).hex()


def split_bits(value, bits):
    """Arrondit `value` (Decimal) a `bits` bits de mantisse ; renvoie (float, reste Decimal)."""
    f = float(value)
    m, e = math.frexp(f)
    hi = math.ldexp(round(m * 2**bits) / 2**bits, e)
    return hi, value - D(hi)


def sin_dec(x):
    x = D(x)
    n = (x / (PI / 2)).to_integral_value()
    r = x - n * PI / 2
    k = int(n) % 4

    def sin_t(r):
        term, s, i = r, r, 1
        while abs(term) > D(10) ** -68:
            term = -term * r * r / ((i + 1) * (i + 2))
            i += 2
            s += term
        return s

    def cos_t(r):
        term, s, i = D(1), D(1), 0
        while abs(term) > D(10) ** -68:
            term = -term * r * r / ((i + 1) * (i + 2))
            i += 2
            s += term
        return s

    return [sin_t(r), cos_t(r), -sin_t(r), -cos_t(r)][k], [cos_t(r), -sin_t(r), -cos_t(r), sin_t(r)][k]


def atan_dec(x):
    x = D(x)
    if x < 0:
        return -atan_dec(-x)
    if x > 1:
        return PI / 2 - atan_dec(1 / x)
    for _ in range(4):  # reduction : atan x = 2 atan(x / (1 + sqrt(1 + x^2)))
        x = x / (1 + (1 + x * x).sqrt())
    term, s, i = x, x, 1
    while abs(term) > D(10) ** -68:
        term = -term * x * x
        i += 2
        s += term / i
    return s * 16


def atan2_dec(y, x):
    y, x = D(y), D(x)
    if x == 0 and y == 0:
        return D(0)
    if x == 0:
        return PI / 2 if y > 0 else -PI / 2
    a = atan_dec(y / x)
    if x > 0:
        return a
    return a + PI if y >= 0 else a - PI


if __name__ == "__main__":
    ln2_hi, rest = split_bits(LN2, 32)
    ln2_lo = float(rest)
    print("// constantes (ecrites par det_math_ref.py)")
    print("kLn2Hi =", fx(ln2_hi), "(32 bits)")
    print("kLn2Lo =", fx(ln2_lo))
    p1, r1 = split_bits(PI / 2, 33)
    p2, r2 = split_bits(r1, 33)
    print("kPio2_1 =", fx(p1))
    print("kPio2_2 =", fx(p2))
    print("kPio2_3 =", fx(float(r2)))
    print("kTwoOverPi =", fx(2 / PI))
    ph = float(PI / 2)
    print("kPio2Hi =", fx(ph), " kPio2Lo =", fx(PI / 2 - D(ph)))
    pih = float(PI)
    print("kPiHi =", fx(pih), " kPiLo =", fx(PI - D(pih)))

    print("\n// sin / cos : {x, sin, cos}")
    for x in [0.1, 0.5, 1.0, 2.0, 3.0, 3.14159, 10.0, 100.0, 1000.0, 6283.185307179586, 12345.678,
              100000.0, -2.5, 1.5707963267948966, 700000.0, 1e-5, 0.7853981633974483]:
        s, c = sin_dec(x)
        print(f"    {{{fx(x)}, {fx(s)}, {fx(c)}}},  // x = {x!r}")

    print("\n// atan2 : {y, x, atan2}")
    for y, x in [(1.0, 1.0), (1.0, 2.0), (-3.0, 0.5), (2.0, -2.0), (-1.0, -1.0), (0.001, 1000.0), (1e-5, -3.0),
                 (0.0, -1.0), (0.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (5.0, 1e-3), (-7.0, 1e5)]:
        print(f"    {{{fx(y)}, {fx(x)}, {fx(atan2_dec(y, x))}}},  // y = {y!r}, x = {x!r}")

    print("\n// exp : {x, exp}")
    for x in [0.0, 1.0, -1.0, 0.5, 10.0, -10.0, 100.0, -100.0, 700.0, 1e-10, 3.3]:
        print(f"    {{{fx(x)}, {fx(D(x).exp())}}},  // x = {x!r}")

    print("\n// log : {x, log}")
    for x in [1.0, 2.0, 0.5, 10.0, 1e-9, 5.04e-6, 123456.789, 1e300, 1e-300, 1.4142135623730951]:
        print(f"    {{{fx(x)}, {fx(D(x).ln())}}},  // x = {x!r}")

    print("\n// pow : {x, y, pow}")
    for x, y in [(5.04e-6, 1 / 7), (2.0, 0.5), (10.0, 3.0), (1.5, -2.5), (7.0, 1 / 3), (0.3, 20.0), (1e-9 * 5040, 1 / 7),
                 (2.0, 1000.0), (123456.789, 0.25)]:
        print(f"    {{{fx(x)}, {fx(y)}, {fx(D(x) ** D(y))}}},  // x = {x!r}, y = {y!r}")
