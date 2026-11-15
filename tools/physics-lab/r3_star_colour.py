"""A-2 : couleur d'affichage des étoiles. Contrôle de Kang et al. 2002 contre le lieu de Planck exact (CIE 1931 2°),
passage en sRGB linéaire normalisé à Y = 1, et comparaison Ballesteros 2012 / table de Pecaut & Mamajek.

Usage : python tools/physics-lab/r3_star_colour.py <CIE_xyz_1931_2deg.csv>
Le fichier CIE (doi:10.25039/CIE.DS.xvudnb9b, CC BY-SA 4.0) n'est pas versionné : le télécharger depuis
https://files.cie.co.at/Publications-datasets/CIE_xyz_1931_2deg.csv
"""

from __future__ import annotations

import sys

import numpy as np

C2_M_K = 1.438776877e-2  # hc/k (CODATA 2018, exacte depuis le SI 2019)
# XYZ -> sRGB linéaire, IEC 61966-2-1 amendement 2003 (7 décimales).
M_SRGB = np.array([[3.2406255, -1.5372080, -0.4986286],
                   [-0.9689307, 1.8757561, 0.0415175],
                   [0.0557101, -0.2040211, 1.0569959]])

# Pecaut & Mamajek 2013, table en ligne version 2022.04.16 (SpT, Teff, B-V, BP-RP ; None = absent).
PM = [("O3V", 44900, -0.330, None), ("O5V", 41400, -0.323, None), ("O7V", 37100, -0.318, None),
      ("O9V", 33300, -0.312, None), ("B0V", 31400, -0.301, None), ("B1V", 26000, -0.278, None),
      ("B2V", 20600, -0.215, None), ("B3V", 17000, -0.178, None), ("B5V", 15700, -0.156, None),
      ("B7V", 14000, -0.128, None), ("B8V", 12300, -0.109, None), ("B9V", 10700, -0.070, -0.120),
      ("A0V", 9700, 0.000, -0.037), ("A2V", 8800, 0.070, 0.068), ("A5V", 8100, 0.160, 0.194),
      ("F0V", 7220, 0.295, 0.377), ("F5V", 6550, 0.440, 0.587), ("G0V", 5930, 0.595, 0.784),
      ("G2V", 5770, 0.650, 0.823), ("G5V", 5660, 0.680, 0.850), ("K0V", 5270, 0.816, 0.983),
      ("K3V", 4830, 0.990, 1.21), ("K5V", 4440, 1.150, 1.43), ("K7V", 4100, 1.340, 1.70),
      ("M0V", 3850, 1.420, 1.84), ("M2V", 3560, 1.505, 2.23), ("M3V", 3430, 1.53, 2.50),
      ("M4V", 3210, 1.65, 2.94), ("M5V", 3060, 1.83, 3.35), ("M6V", 2810, 2.01, 4.16),
      ("M7V", 2680, 2.12, 4.65), ("M8V", 2570, 2.15, 4.86), ("M8.5V", 2420, 2.16, 5.10)]


def planck_xy(cmf: np.ndarray, t_k: float) -> tuple[float, float]:
    lam_m = cmf[:, 0] * 1e-9
    b = 1.0 / (lam_m**5 * np.expm1(C2_M_K / (lam_m * t_k)))
    x, y, z = (b[:, None] * cmf[:, 1:]).sum(0)
    return x / (x + y + z), y / (x + y + z)


def kang_xy(t: float) -> tuple[float, float]:
    tc = min(max(t, 1667.0), 25000.0)
    if tc <= 4000.0:
        x = -0.2661239e9 / tc**3 - 0.2343580e6 / tc**2 + 0.8776956e3 / tc + 0.179910
    else:
        x = -3.0258469e9 / tc**3 + 2.1070379e6 / tc**2 + 0.2226347e3 / tc + 0.240390
    if tc <= 2222.0:
        y = -1.1063814 * x**3 - 1.34811020 * x**2 + 2.18555832 * x - 0.20219683
    elif tc <= 4000.0:
        y = -0.9549476 * x**3 - 1.37418593 * x**2 + 2.09137015 * x - 0.16748867
    else:
        y = 3.0817580 * x**3 - 5.87338670 * x**2 + 3.75112997 * x - 0.37001483
    return x, y


def srgb_y1(x: float, y: float) -> np.ndarray:
    return M_SRGB @ np.array([x / y, 1.0, (1.0 - x - y) / y])


def uv1960(x: float, y: float) -> tuple[float, float]:
    d = -2 * x + 12 * y + 3
    return 4 * x / d, 6 * y / d


def ballesteros(bv: float) -> float:
    return 4600.0 * (1.0 / (0.92 * bv + 1.7) + 1.0 / (0.92 * bv + 0.62))


def main() -> None:
    cmf = np.loadtxt(sys.argv[1], delimiter=",")
    print("T(K)   x_exact  y_exact  dx_kang   dy_kang   duv_kang   sRGB lin. (Y=1)        max")
    worst = 0.0
    for t in (1667, 2000, 2222, 2420, 2600, 3000, 3500, 4000, 4500, 5000, 5772, 6500, 8000, 10000, 15000, 20000, 25000):
        xe, ye = planck_xy(cmf, t)
        xk, yk = kang_xy(t)
        ue, ve = uv1960(xe, ye)
        uk, vk = uv1960(xk, yk)
        duv = float(np.hypot(ue - uk, ve - vk))
        worst = max(worst, duv)
        rgb = srgb_y1(xe, ye)
        print(f"{t:6d} {xe:.5f} {ye:.5f} {xk - xe:+.2e} {yk - ye:+.2e} {duv:.2e}  "
              f"[{rgb[0]:.3f} {rgb[1]:.3f} {rgb[2]:+.3f}] {rgb.max():.3f}")
    fine = [float(np.hypot(*np.subtract(uv1960(*planck_xy(cmf, t)), uv1960(*kang_xy(t)))))
            for t in np.geomspace(1667, 25000, 400)]
    print(f"max Delta(u,v) Kang - exact, 1667-25000 K (400 points) : {max(fine):.2e}")
    print("\nBallesteros (B-V) contre Pecaut & Mamajek (Teff)")
    for spt, teff, bv, _ in PM:
        tb = ballesteros(bv)
        print(f"  {spt:6s} B-V {bv:+.3f} Teff {teff:6d}  Ballesteros {tb:8.0f}  écart {100 * (tb - teff) / teff:+6.1f} %")


if __name__ == "__main__":
    main()
