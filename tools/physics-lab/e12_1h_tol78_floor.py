"""Lot 1h d'E1.2 : plancher de mesure de TOL-78 (a) sur la Terre, Mars, Mercure (et les géantes pour comparaison).

Protocole du test (e12_1h_planets_ellipsoid.rs) : la recherche de l'instant rend t_rel (relatif à l'origine de grille), côté
« dedans », profondeur <= max(eps (R + R_p), v * 1e-8 s) ; l'époque de l'événement est t_c = fl(origine + t_rel) (erreur
<= ulp(t_c)/2) ; le test mesure l'état à t_c.next_down() (un ulp de plus vers l'extérieur). D'où, en incidence normale :
gap ∈ [0.5 v ulp - depth_max, 1.5 v ulp]. Rayons : constantes.md (pck00011 a/c, [PHYS] R moyen).
"""
import math

EPS = 4.0e-10            # CrossingTolerance::SURFACE.relative_distance
WIDTH_S = 1.0e-8         # CrossingTolerance::SURFACE.time_s
R_P = 1.0e-3             # rayon du météore, m
BODIES = {  # nom : (R moyen, a, c) en m
    "Terre": (6371.0084e3, 6378.1366e3, 6356.7519e3),
    "Mars": (3389.50e3, 3396.19e3, 3376.20e3),
    "Mercure": (2439.4e3, 2440.53e3, 2438.26e3),
    "Jupiter": (69911e3, 71492e3, 66854e3),
    "Saturne": (58232e3, 60268e3, 54364e3),
}
V_ESC = {"Terre": 11.19e3, "Mars": 5.027e3, "Mercure": 4.25e3}

def ulp(t):
    return math.ulp(t)

def floor(name, v, t_c):
    r, a, c = BODIES[name]
    depth = max(EPS * (r + R_P), v * WIDTH_S)
    u = v * ulp(t_c)
    lo, hi = 0.5 * u - depth, 1.5 * u
    gap_max = max(abs(lo), hi)
    return depth, u, gap_max, 2 * gap_max / c, 2 * depth / c, 1e-9 * c / 2, 1e-9 * c / (2 * (r + R_P))

T0 = 820_497_600.0 + 8 * 86400.0
print(f"ulp(t_c={T0:.0f}) = {ulp(T0):.4e} s ; ulp(2^30) = {ulp(2.0**30):.4e} ; ulp(2^31) = {ulp(2.0**31):.4e}")
for v in (60e3,):
    for t in (T0, 2.0**30 + 1, 2.0**31 + 1):
        print(f"\nv = {v/1e3:.0f} km/s, t_c = {t:.4e} s")
        for n in BODIES:
            d, u, g, fg, fd, lim, epsmax = floor(n, v, t)
            print(f"  {n:8s} depth_search<= {d*1e3:6.3f} mm (|F-1| {fd:.2e}) ; v ulp {u*1e3:6.3f} mm ;"
                  f" |gap| mesuré <= {g*1e3:6.2f} mm (|F-1| {fg:.2e}) ; 1e-9 c/2 = {lim*1e3:6.2f} mm ; eps_max {epsmax:.3e}")
print("\nv = v_esc (vitesse d'impact minimale), t_c = T0")
for n, v in V_ESC.items():
    d, u, g, fg, fd, lim, _ = floor(n, v, T0)
    print(f"  {n:8s} v {v/1e3:.2f} km/s : |gap| <= {g*1e3:.2f} mm (|F-1| {fg:.2e}) ; 1e-9 c/2 = {lim*1e3:.2f} mm")
print("\nÉcart sphère (R moyen) - ellipsoïde : pôle R - c, équateur a - R")
for n in ("Terre", "Mars", "Mercure"):
    r, a, c = BODIES[n]
    print(f"  {n:8s} pôle {(r-c)/1e3:.2f} km, équateur {(a-r)/1e3:.2f} km")
