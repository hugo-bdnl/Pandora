"""Lot 1f E1.2, TOL-78 (b): reference independante de la distance point-ellipse par minimisation directe
sur l'angle parametrique (flottants double, section doree sur l'angle ; erreur ~1e-8 m), sans equation de Lagrange ni d'Eberly.
Rejoue les 40 points du test crates/sim/tests/e12_1f_ellipsoid.rs (meme generateur) et compare.
Usage : python -I tools/physics-lab/e12_1f_ellipsoid_bruteforce.py (depuis la racine du depot).
La fonction brute(a, c, rho, z) sert aussi a l'oracle CA-113 (e12_1f_ca113_oracle.py).
"""
import math, re, sys
from math import cos, sin, sqrt, pi
mpf = float

def brute(a, c, rho, z):
    a, c, y0, y1 = mpf(a), mpf(c), abs(mpf(rho)), abs(mpf(z))
    def d2(th):
        return (a*cos(th)-y0)**2 + (c*sin(th)-y1)**2
    n = 4000
    best = min(range(n+1), key=lambda k: d2(pi/2*k/n))
    lo, hi = pi/2*max(best-1, 0)/n, pi/2*min(best+1, n)/n
    gr = (sqrt(5)-1)/2
    for _ in range(300):
        m1, m2 = hi-gr*(hi-lo), lo+gr*(hi-lo)
        if d2(m1) < d2(m2): hi = m2
        else: lo = m1
    d = sqrt(d2((lo+hi)/2))
    g = (y0/a)**2 + (y1/c)**2 - 1
    return d if g > 0 else -d


def main():
    s = 0x5EED_F0F1
    def nxt():
        nonlocal s
        s = (s*6364136223846793005 + 1442695040888963407) % (1 << 64)
        return (s >> 11) / float(1 << 53)

    worst = 0
    pts = []
    for name, a, c in [("Saturne", 60268000.0, 54364000.0), ("Jupiter", 71492000.0, 66854000.0)]:
        for k in range(20):
            rho = nxt()*1.6*a; z = (nxt()*2-1)*1.6*c
            if k % 5 == 0: rho = 0.0
            if k % 7 == 3: z = 0.0
            d = brute(a, c, rho, z)
            inside_evolute = z == 0.0 and a*rho < a*a - c*c
            pts.append((a, c, rho, z, d, inside_evolute))

    src = open('crates/sim/tests/e12_1f_ellipsoid.rs', encoding='utf-8').read()
    body = src.split('const REFERENCE')[1].split('];')[0]
    nums = [float(x) for x in re.findall(r'-?\d+\.\d*(?:e-?\d+)?', body)]
    ref = [nums[i:i+5] for i in range(0, len(nums), 5)]
    assert len(ref) == 40, len(ref)
    for (a, c, rho, z, d, ev), r in zip(pts, ref):
        assert (a, c, rho, z) == tuple(r[:4]), (a, c, rho, z, r)
        worst = max(worst, abs(d - r[4]))
        print(f"rho={rho:.4e} z={z:.4e} brute={d:.6f} ref={r[4]:.6f} diff={d-r[4]:.2e} evolute={ev}")
    print('worst |brute - REFERENCE| =', worst, 'm')


if __name__ == '__main__':
    main()
