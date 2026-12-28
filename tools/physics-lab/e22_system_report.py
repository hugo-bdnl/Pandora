"""Cas chiffrés du rapport de système (docs/physics/evenements-astres.md § 4) et températures d'équilibre
(docs/physics/creation-astres.md § 3.1). Calcul à part du moteur : bibliothèque standard, decimal à 40 chiffres.

Usage : python tools/physics-lab/e22_system_report.py
"""
from decimal import Decimal as D, getcontext
from itertools import combinations, permutations

getcontext().prec = 40
AU = D(149597870700)
GMS = D("1.3271244e20")          # GM solaire nominal, UAI 2015 B3 (constantes.md)
LSUN = D("3.828e26")
SIGMA = D("5.670374419e-8")
PI = D("3.141592653589793238462643383279502884197")


def sub(a, b): return [x - y for x, y in zip(a, b)]
def dot(a, b): return sum((x * y for x, y in zip(a, b)), D(0))
def norm(a): return dot(a, a).sqrt()


def bary(g):
    m = sum(s[0] for s in g)
    return (m, [sum(s[0] * s[1][k] for s in g) / m for k in range(3)],
            [sum(s[0] * s[2][k] for s in g) / m for k in range(3)])


def two_body(a, b):
    """(energie relative, demi-grand axe) entre barycentres de groupes."""
    ma, ra, va = bary(a)
    mb, rb, vb = bary(b)
    v = sub(va, vb)
    e = dot(v, v) / 2 - (ma + mb) / norm(sub(ra, rb))
    return e, (-(ma + mb) / (2 * e) if e < 0 else None)


def eps(body, g):
    """epsilon_i(G) du § 4."""
    m, _, vg = bary(g)
    v = sub(body[2], vg)
    return dot(v, v) / 2 - (1 + body[0] / m) * sum(s[0] / norm(sub(body[1], s[1])) for s in g)


def tree(stars):
    """Groupes de la regle d : chaque etoile, puis chaque reunion."""
    key = lambda s: (-s[0], s[1], s[2])
    active = [[s] for s in stars]
    kept = list(active)
    while True:
        best = None
        for a, b in combinations(active, 2):
            e, sma = two_body(a, b)
            if e < 0:
                k = (sma, sorted(map(key, a + b)))
                if best is None or k < best[0]:
                    best = (k, a, b)
        if best is None:
            return kept
        _, a, b = best
        new = sorted(a + b, key=key)
        active = [g for g in active if g is not a and g is not b] + [new]
        kept.append(new)


def elements(body, g):
    m, rg, vg = bary(g)
    mu = m + body[0]
    r, v = sub(body[1], rg), sub(body[2], vg)
    e = dot(v, v) / 2 - mu / norm(r)
    a = -mu / (2 * e)
    h = [r[1] * v[2] - r[2] * v[1], r[2] * v[0] - r[0] * v[2], r[0] * v[1] - r[1] * v[0]]
    return norm(r), a, max(D(0), 1 - dot(h, h) / (mu * a)).sqrt()


def f(x, n=12): return f"{x:.{n}E}"


def case_d():
    print("== cas d : triple 1 + 1 M a 0,1 au, 2 M a 20 au, planete a 200 au")
    vin = (2 * GMS / (AU / 10)).sqrt() / 2
    vout = (4 * GMS / (20 * AU)).sqrt() / 2
    z = D(0)
    a1 = (GMS, [-10 * AU + AU / 20, z, z], [z, -vout + vin, z], "A1")
    a2 = (GMS, [-10 * AU - AU / 20, z, z], [z, -vout - vin, z], "A2")
    c = (2 * GMS, [10 * AU, z, z], [z, vout, z], "C")
    p = (D("3.986004e14"), [z, 200 * AU, z], [D(-4000), z, z], "P")
    for s in (a1, a2, c, p):
        print(s[3], [f"{x:.9E}" for x in s[1]], [f"{x:.12E}" for x in s[2]])
    for x, y in combinations((a1, a2, c), 2):
        e, a = two_body([x], [y])
        print("  paire", x[3], y[3], "eps", f(e), "a/au", a and f(a / AU, 9))
    ref = None
    for o in permutations((a1, a2, c)):
        names = sorted("".join(sorted(s[3] for s in g)) for g in tree(list(o)))
        ref = ref or names
        assert names == ref
    print("  groupes", ref)
    for g in tree([a1, a2, c]):
        print("  eps_P", [s[3] for s in g], f(eps(p, g)))
    r, a, e = elements(p, [a1, a2, c])
    print("  autour des trois : r, a (m), e", f(r), f(a), f(e, 6))
    for s in (a1, a2, c):
        others = [o for o in (a1, a2, c) if o is not s]
        print("  etoile", s[3], [([o[3] for o in g], f(eps(s, g), 9)) for g in tree(others)])


def case_g():
    print("== cas g : A 20 M -> 1,4 M, B 10 M, 1 au, circulaire, sans impulsion")
    z = D(0)
    v = (30 * GMS / AU).sqrt()
    a = (D("1.4") * GMS, [-AU / 3, z, z], [z, -v / 3, z], "A")
    b = (10 * GMS, [2 * AU / 3, z, z], [z, 2 * v / 3, z], "B")
    for s in (a, b):
        print(s[3], "GM", f(s[0]), [f"{x:.12E}" for x in s[1]], [f"{x:.12E}" for x in s[2]])
    ea, eb = eps(a, [b]), eps(b, [a])
    print("  eps_A(B)", f(ea), "eps_B(A)", f(eb), "v_inf", f((2 * ea).sqrt()), f((2 * eb).sqrt()))


def case_f():
    v = (GMS / AU).sqrt()
    print("== cas f : planete sans masse a 1 au d'une etoile de 1 M disparue : vitesse", f(v))


def temperatures():
    print("== temperatures d'equilibre")
    # demi-grands axes en au : fiches NSSDC, lues le 2026-12-28
    rows = [("Venus", "0.72333199", "0.76"), ("Terre", "1.00000011", "0.294"), ("Jupiter", "5.20336301", "0.503"),
            ("Mercure", "0.38709893", "0.088"), ("Mars", "1.52366231", "0.241"), ("Saturne", "9.53707032", "0.41"),
            ("Uranus", "19.19126393", "0.349"), ("Neptune", "30.06896348", "0.290"),
            ("Pluton", "39.48168677", "0.41"), ("Pluton", "39.48168677", "0.54"), ("Pluton", "39.48168677", "0.72")]
    for n, d, al in rows:
        flux = LSUN / (4 * PI * (D(d) * AU) ** 2)
        t = ((1 - D(al)) * flux / (4 * SIGMA)).sqrt().sqrt()
        print(f"  {n:12s} d={d} A={al} flux={flux:.4f} T={t:.6f}")


if __name__ == "__main__":
    case_d()
    case_g()
    case_f()
    temperatures()
