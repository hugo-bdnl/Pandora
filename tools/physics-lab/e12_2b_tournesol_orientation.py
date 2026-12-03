"""Lot 2b E1.2: error of the 48-ray sunflower for a sharp opaque straight edge crossing the solar disc, versus edge orientation
(bias check of a base tied to the ring plane). Exact reference: quadratic limb darkening (ombres-eclipses.md 1.2), chord integral."""
import math
A0, A1, A2 = 0.29462, 0.98032, -0.27494
N, GOLD = 48, 2.399963229728653
def I(r): m = math.sqrt(max(0.0, 1 - r * r)); return A0 + A1 * m + A2 * m * m
pts = [(math.sqrt((i + 0.5) / N), i * GOLD) for i in range(N)]
w = [I(r) for r, _ in pts]; W = sum(w); w = [x / W for x in w]
# exact fraction of flux with y > p (straight edge), via 1D quadrature of chord integrals
M = 4000
ys = [-1 + 2 * (k + 0.5) / M for k in range(M)]
def chord(y):
    h = math.sqrt(max(0.0, 1 - y * y)); n = 200
    return sum(I(math.hypot(-h + 2 * h * (j + 0.5) / n, y)) for j in range(n)) * 2 * h / n
cw = [chord(y) for y in ys]; ct = sum(cw)
cum = [0.0]
for c in reversed(cw): cum.append(cum[-1] + c / ct)
def exact(p):  # fraction with y > p
    k = int((1 - p) / 2 * M); return cum[max(0, min(M, k))]
res = []
for deg in range(0, 180, 5):
    psi = math.radians(deg); worst = 0.0
    proj = [r * math.sin(t - psi) for r, t in pts]
    for k in range(1, 2000):
        p = -1 + 2 * k / 2000
        f48 = sum(wi for wi, y in zip(w, proj) if y > p)
        worst = max(worst, abs(f48 - exact(p)))
    res.append((deg, worst))
for d, e in res: print(f"edge at {d:3d} deg from e1: max |dF| = {e:.4f}")
print("max weight", max(w), " min/max over orientations", min(e for _, e in res), max(e for _, e in res))
