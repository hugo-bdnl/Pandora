"""Calage de T_aer (Lune cuivree, ombres-eclipses.md § 3) : replique du profil de crates/render/src/shadows/umbra.rs, puis
magnitude integree de la Lune a mi-totalite comparee aux mesures photometriques publiees.

Usage : python e12_4d_t_aer_calibration.py
Entrees : constantes de `atmosphere::EARTH` et `SUN_LIMB_DARKENING` (recopiees du code), gamma d'Espenak (NASA GSFC).
"""
import numpy as np

R_GROUND, R_TOP, H_R, H_M = 6371.0, 6471.0, 8.0, 1.2
RAYLEIGH = np.array([0.005802, 0.013558, 0.033100])
MIE_EXT = 0.004440
OZONE, OZ_C, OZ_W = np.array([0.000650, 0.001881, 0.000085]), 25.0, 15.0
LIMB = (0.29462, 0.98032, -0.27494)
AU, R_SUN, D_MOON, R_MOON = 149_597_870.7, 695_700.0, 384_400.0, 1737.4
R_EQ = 6378.137
LUMA = np.array([0.2126, 0.7152, 0.0722])  # Rec. 709, luminance du rendu


def edlen(um):
    s2 = 1 / um**2
    return (8342.13 + 2_406_030 / (130 - s2) + 15_997 / (38.9 - s2)) * 1e-8


def optical_depth(h):
    r_t = R_GROUND + h
    u, w = np.polynomial.legendre.leggauss(200)
    u, w = (u + 1) / 2, w / 2
    s_max = np.sqrt(R_TOP**2 - r_t**2)
    s, ds = s_max * u**2, 2 * s_max * u * w
    z = np.sqrt(r_t**2 + s**2) - R_GROUND
    ext = (RAYLEIGH * np.exp(-z / H_R)[:, None] + (MIE_EXT * np.exp(-z / H_M))[:, None]
           + OZONE * np.clip(1 - abs(z - OZ_C) / OZ_W, 0, None)[:, None])
    return 2 * (ds[:, None] * ext).sum(0)


class Profile:
    """e(rho) RVB, fraction de l'eclairement solaire non occulte (umbra.rs, irradiance_fraction)."""

    def __init__(self, cloud_top_km=0.0, n=3000, d_moon=D_MOON, d_sun=AU):
        h_max = R_GROUND / 85
        dh = h_max / n
        h = (np.arange(n) + 0.5) * dh
        delta = edlen(0.55) * np.exp(-h / H_R) * np.sqrt(2 * np.pi * (R_GROUND + h) / H_R)
        self.land = abs(R_GROUND + h - d_moon * delta)
        tau = np.array([optical_depth(x) for x in h])
        self.weight = ((R_GROUND + h) * dh * (h >= cloud_top_km))[:, None] * np.exp(-tau)
        self.width = d_moon * np.arcsin(R_SUN / d_sun)
        r_o = R_GROUND * (1 + 1 / 85)
        self.umbra = r_o - d_moon * (R_SUN - r_o) / d_sun

    def at(self, rho):
        a0, a1, a2 = LIMB
        phi = (np.arange(256) + 0.5) / 256 * np.pi
        d2 = self.land[:, None] ** 2 + rho**2 - 2 * self.land[:, None] * rho * np.cos(phi)
        mu2 = 1 - d2 / self.width**2
        mu = np.sqrt(np.clip(mu2, 0, None))
        ring = np.where(mu2 > 0, a0 + a1 * mu + a2 * mu * mu, 0).mean(1) * 2 * np.pi
        return (self.weight * ring[:, None]).sum(0) / (np.pi * self.width**2 * (a0 + 2 * a1 / 3 + a2 / 2))

    def moon_mean(self, gamma, n=24):
        """Moyenne RVB de e sur le disque lunaire (albedo uniforme), centre a gamma R_eq de l'axe."""
        rho_c = abs(gamma) * R_EQ
        grid = np.linspace(0, rho_c + R_MOON, 60)
        table = np.log(np.array([self.at(r) for r in grid]))
        x = (np.arange(n) + 0.5) / n * 2 - 1
        gx, gy = np.meshgrid(x, x)
        ok = gx**2 + gy**2 < 1
        rho = np.hypot(rho_c + R_MOON * gx[ok], R_MOON * gy[ok])
        return np.array([np.exp(np.interp(rho, grid, table[:, c])).mean() for c in range(3)])


# Eclipse : gamma (Espenak), chute de magnitude mesuree (pleine Lune -> mi-totalite), incertitude, source
MEASURED = [
    ("2007-03-03", 0.3175, 11.15, 0.35, "Hernitschek+ 2008, Table 2 (mvis)"),
    ("1990-02-09", -0.4148, 9.6, 0.1, "Hernitschek+ 2008, Table 2 (mvis)"),
    ("2003-05-16", 0.4123, 10.73, 0.07, "Schmude 2004 (V)"),
    ("2004-10-28", 0.2846, 10.61, 0.15, "Schmude 2004 (V)"),
]
# Danjon -> profondeur optique stratospherique (Stothers 2004, d'apres Keen 1983) ; pente en mag par unite de profondeur
# optique et fond 1996-2018 : Keen 2019 (« half a magnitude fainter [...] AOD of about 0.01 » ; moyenne 0,002).
DANJON_AOD = {4: 0.0, 3: 0.01, 2.5: 0.015, 2: 0.02}
MAG_PER_AOD, AOD_BACKGROUND = 50.0, 0.002
MALLAMA_2026 = 12.7 - 2.0  # chute en atmosphere claire : pleine Lune -12,7 (§ 5), 2026-03-03 a -2 (appendice C)
T_AER = 0.12


def mag(x):
    return -2.5 * np.log10(x)


def main():
    p = Profile()
    print(f"rayon de l'ombre {p.umbra:.0f} km, demi-largeur du Soleil {p.width:.0f} km")
    print("q     e_R        e_V        e_B        luminance  (T_aer = 1)")
    for q in (0, 0.143, 0.25, 0.5, 0.75, 0.888, 0.95):
        e = p.at(q * p.umbra)
        print(f"{q:5.3f} " + " ".join(f"{v:.3e}" for v in (*e, e @ LUMA)))
    print("\nchute de magnitude a mi-totalite : modele (T_aer = 1) contre mesure")
    logs = []
    for name, gamma, drop, sig, src in MEASURED:
        dy = mag(p.moon_mean(gamma) @ LUMA)
        logs.append(np.log(10 ** (-0.4 * (drop - dy))))
        print(f"{name} modele {dy:5.2f} mesure {drop:5.2f}+-{sig:.2f}  T_aer = {np.exp(logs[-1]):.3f}  "
              f"[T_aer = {T_AER} : chute {dy - 2.5 * np.log10(T_AER):.2f}]  {src}")
    t_phot, scatter = np.exp(np.mean(logs)), np.exp(np.std(logs, ddof=1))
    print(f"moyenne geometrique {t_phot:.3f}, dispersion x/ {scatter:.2f}, sur la moyenne x/ {scatter ** 0.5:.2f}")
    e = p.moon_mean(-0.3765)
    d26 = mag(e @ LUMA)
    t_clear = 10 ** (-0.4 * (MALLAMA_2026 - d26))
    print(f"\n2026-03-03 : e RVB moyen {e}, chute {d26:.2f} (T_aer = 1), {d26 - 2.5 * np.log10(T_AER):.2f} (T_aer = {T_AER})")
    print("T_aer par degre de Danjon : ancre photometrique (fond 0,002) / ancre Mallama 2021 (atmosphere claire)")
    for degree, aod in DANJON_AOD.items():
        a = t_phot * 10 ** (-0.4 * MAG_PER_AOD * max(aod - AOD_BACKGROUND, 0))
        print(f"  L = {degree} : {a:.3f} / {t_clear * 10 ** (-0.4 * MAG_PER_AOD * aod):.3f}")


if __name__ == "__main__":
    main()
