"""Lot 2b E1.2 review: error of the osculating-circle approximation of an elliptic silhouette
partially covering the limb-darkened solar disc (centre of the silhouette outside the disc).

Flux masked computed by angular trapezoid around the solar centre, exact radial integral
(quadratic limb darkening, Pierce & Slaughter 1977 line 5522 A, ombres-eclipses.md 1.2).
Usage: python e12_2b_osculating_domain.py
"""
import math

A0, A1, A2 = 0.29462, 0.98032, -0.27494
TOTAL = 2 * math.pi * (A0 / 2 + A1 / 3 + A2 / 4)


def g(rho):
    mu2 = max(0.0, 1.0 - rho * rho)
    mu = math.sqrt(mu2)
    return -(A0 * mu2 / 2 + A1 * mu2 * mu / 3 + A2 * mu2 * mu2 / 4)


def masked_flux(chord, n_theta=20000):
    """chord(ux, uy) -> (t1, t2) interval of the ray t*u inside the occulter, or None."""
    s = 0.0
    h = 2 * math.pi / n_theta
    for k in range(n_theta):
        th = (k + 0.5) * h
        iv = chord(math.cos(th), math.sin(th))
        if iv is None:
            continue
        t1, t2 = max(0.0, iv[0]), min(1.0, iv[1])
        if t2 > t1:
            s += g(t2) - g(t1)
    return s * h / TOTAL


def ellipse_chord(cx, cy, A, B, phi):
    e1 = (math.cos(phi), math.sin(phi))
    e2 = (-math.sin(phi), math.cos(phi))
    def f(ux, uy):
        # ((t u - C).e1)^2/A^2 + ((t u - C).e2)^2/B^2 <= 1
        u1, u2 = ux * e1[0] + uy * e1[1], ux * e2[0] + uy * e2[1]
        c1, c2 = cx * e1[0] + cy * e1[1], cx * e2[0] + cy * e2[1]
        a = u1 * u1 / A**2 + u2 * u2 / B**2
        b = -2 * (u1 * c1 / A**2 + u2 * c2 / B**2)
        c = c1 * c1 / A**2 + c2 * c2 / B**2 - 1
        d = b * b - 4 * a * c
        if d <= 0:
            return None
        r = math.sqrt(d)
        return ((-b - r) / (2 * a), (-b + r) / (2 * a))
    return f


def circle_chord(cx, cy, R):
    def f(ux, uy):
        b = -2 * (ux * cx + uy * cy)
        c = cx * cx + cy * cy - R * R
        d = b * b - 4 * c
        if d <= 0:
            return None
        r = math.sqrt(d)
        return ((-b - r) / 2, (-b + r) / 2)
    return f


def osculating(cx, cy, A, B, phi, n=200000):
    """Closest point of the ellipse boundary to the origin, its curvature radius and circle centre."""
    best = None
    for k in range(n):
        t = 2 * math.pi * k / n
        x, y = A * math.cos(t), B * math.sin(t)
        X = cx + x * math.cos(phi) - y * math.sin(phi)
        Y = cy + x * math.sin(phi) + y * math.cos(phi)
        d = X * X + Y * Y
        if best is None or d < best[0]:
            best = (d, t, X, Y)
    _, t, X, Y = best
    # curvature radius of the ellipse at parameter t
    rc = (A * A * math.sin(t) ** 2 + B * B * math.cos(t) ** 2) ** 1.5 / (A * B)
    # inward normal (towards ellipse centre side)
    nx, ny = B * math.cos(t), A * math.sin(t)
    nl = math.hypot(nx, ny)
    nx, ny = nx / nl, ny / nl
    gx = nx * math.cos(phi) - ny * math.sin(phi)
    gy = nx * math.sin(phi) + ny * math.cos(phi)
    return X - rc * gx, Y - rc * gy, rc


def worst(Ro, ratio, label, offsets=None, phis=(0.0, math.pi / 4, math.pi / 2)):
    A, B = Ro, Ro * ratio
    out = 0.0
    arg = None
    if offsets is None:
        # sweep the partial-overlap range: boundary crossing the disc, centre outside the disc
        offsets = [max(1.0001, Ro - 1 + 0.05 + i * (2.0 - 0.1) / 10) for i in range(11)]
    for D in offsets:
        if D <= 1.0:
            continue
        for phi in phis:
            fe = masked_flux(ellipse_chord(D, 0.0, A, B, phi), 6000)
            if fe <= 0.0 or fe >= 1.0:
                continue
            ox, oy, rc = osculating(D, 0.0, A, B, phi, 20000)
            fc = masked_flux(circle_chord(ox, oy, rc), 6000)
            if abs(fe - fc) > out:
                out, arg = abs(fe - fc), (D, round(phi, 3), round(fe, 4))
    print(f"{label:38s} R_o={Ro:6.2f} c/a={ratio:.5f}  worst |dF| = {out:.2e}  at (D, phi, F) = {arg}")
    return out


if __name__ == "__main__":
    sat = 54364.0 / 60268.0
    print("-- reproduction of render-dev's Saturn rows --")
    for Ro in (0.5, 1.0, 1.5, 2.0, 2.5):
        worst(Ro, sat, "Saturn, centre 1.5 R_sun off", offsets=[1.5])
    for Ro in (4.1, 6.1, 8.2, 12.3):
        worst(Ro, sat, "Saturn, edge sweep")
    print("-- other ellipsoidal occulters (lot 2c) --")
    earth = 6356.7519 / 6378.1366
    for Ro in (3.4, 3.6, 3.8):
        worst(Ro, earth, "Earth (pck00011, x(1+1/85)) seen from Moon")
    jup = 66854.0 / 71492.0
    for Ro in (3.5, 7.0):
        worst(Ro, jup, "Jupiter seen from irregular moons")
    nep = 24341.0 / 24764.0
    worst(16.0, nep, "Neptune seen from Nereid apocentre")
    for Ro in (7.0, 8.0, 9.0):
        worst(Ro, sat, "Saturn seen from Phoebe")
