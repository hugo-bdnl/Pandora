"""Lot 2b E1.2 review: Saturn sub-solar latitude on 2026-07-01 (Horizons, planetodetic -> planetocentric) and
latitudes of the ring-shadow edges on the globe at the sub-solar meridian. Inputs: Horizons API 2026-12-03,
target 699 (sat441l), centre 500@399, quantities 14,15, 2026-07-01 00:00 TT; pck00011 radii; NSSDC ring edges."""
import math
A, C = 60268.0, 54364.0
k = (C / A) ** 2
def centric(detic_deg):
    return math.degrees(math.atan(k * math.tan(math.radians(detic_deg))))
sun_d, obs_d = -7.706824, -11.025201
B = centric(sun_d)
print(f"Sun sub-lat detic {sun_d} -> centric {B:.3f} deg ; observer {obs_d} -> {centric(obs_d):.3f} deg")
Bs = abs(math.radians(B))
def r_hit(beta):  # beta = reduced latitude, point in NORTHERN hemisphere, Sun south of the plane
    rho, z = A * math.cos(beta), C * math.sin(beta)
    return rho + z / math.tan(Bs)
def lat_for(r):
    lo, hi = 0.0, math.pi / 2
    for _ in range(80):
        m = (lo + hi) / 2
        lo, hi = (m, hi) if r_hit(m) < r else (lo, m)
    beta = lo
    phic = math.degrees(math.atan(C / A * math.tan(beta)))
    phig = math.degrees(math.atan(A / C * math.tan(beta)))
    return phic, phig
for name, r in [("B inner 91975", 91975), ("B outer 117507", 117507), ("A inner 122340", 122340), ("A outer 136780", 136780)]:
    c, g = lat_for(r)
    print(f"{name:16s} -> shadow at +{c:.2f} deg centric (+{g:.2f} graphic), north")
# max difference reduced vs centric / graphic
best = max((abs(math.degrees(math.atan(A / C * math.tan(math.radians(b)))) - b), b) for b in [x / 100 for x in range(1, 9000)])
print(f"max |graphic - reduced| = {best[0]:.2f} deg at beta {best[1]:.1f}")
best = max((abs(math.degrees(math.atan(A / C * math.tan(math.radians(b))) - math.atan(C / A * math.tan(math.radians(b))))), b) for b in [x / 100 for x in range(1, 9000)])
print(f"max |graphic - centric| = {best[0]:.2f} deg at beta {best[1]:.1f}")
# visible effect of dF = 1.25e-4 in 8-bit sRGB after Reinhard (slope <= 1)
dF = 1.25e-4
print(f"8-bit worst (linear sRGB segment, slope 12.92, full-light ring at display 1.0): {255*12.92*dF:.2f} level")
for L in (0.05, 0.2, 0.5):
    slope = 1.055 / 2.4 * L ** (1 / 2.4 - 1)
    print(f"  display {L}: {255*slope*dF:.3f} level")
# ring shadow band: ray weight with limb darkening
a0, a1, a2 = 0.29462, 0.98032, -0.27494
mean = 2 * (a0 / 2 + a1 / 3 + a2 / 4)
print(f"max weight of 1 of 48 rays (centre, I=1): {1/(48*mean):.4f}")
# theta_sun at Saturn, f32 sun-difference
au = 1.495978707e11
d = 9.4628 * au
th = math.asin(695700e3 / d)
print(f"theta_sun = {th:.3e} rad ; ulp f32 at {d:.2e} m = {2.0**(math.floor(math.log2(d))-23):.3e} m")
