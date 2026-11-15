"""R2 : anneaux de Saturne, I/F rendu AVEC la bande de texture réelle, moyenné sur les régions de Salo & French 2010.

Revue astrophysicist du 2026-11-04 (seconde passe). Le test `r2_rings.rs` utilise une bande uniforme : il ne voit ni la
normalisation de la luminance de texture, ni l'effet de Jensen (I/F non linéaire en τ, τ(r) variable dans une zone).
Ce script :
  1. évalue l'I/F de face éclairée (μ = μ0 = sin B_eff, ϖP à α = 6°) que produit le shader avec les constantes de
     `rings/mod.rs` (SATURN_RINGS) et la bande `assets/textures/saturn_ring_alpha_4k.webp`, moyenné par aire (moyenne
     simple en u) sur les régions de [salo-french-2010] Table 5, et le compare à la Table 5 (F555W, α = 6°) ;
  2. réajuste, par région, ϖP et τ moyens (moyennes NON pondérées de la bande) pour que la moyenne rendue suive la Table 5.

Hors dépôt : numpy, Pillow. Usage : python -I tools/physics-lab/r2_rings_texture_fit.py [chemin de la bande]
"""
import math
import sys

import numpy as np
from PIL import Image

STRIP = sys.argv[1] if len(sys.argv) > 1 else r"assets/textures/saturn_ring_alpha_4k.webp"
INNER_KM, OUTER_KM = 72_633.0, 140_886.0  # rings/mod.rs, SATURN_RINGS.inner_m / outer_m
# rings/mod.rs : (u_max, ϖP, τ, mean_alpha, mean_luma) par zone C, B, Cassini, A.
LAYERS = [(0.2830, 0.96, 0.090, 0.2707, 0.0329), (0.6708, 2.93, 2.0, 0.8709, 0.1619),
          (0.7136, 0.96, 0.090, 0.3553, 0.0399), (1.0, 2.71, 0.5, 0.7174, 0.0930)]
B_EFF = [26.1, 23.6, 20.1, 15.4, 10.2, 4.5]
# [salo-french-2010] Table 5, colonne F555W, I/F(6°) ; régions de la table (km).
TABLE5 = {"C": ((78_000, 83_000), [0.0412, 0.0437, 0.0480, 0.0580, 0.0765, 0.1088]),
          "B": ((100_000, 107_000), [0.4696, 0.4650, 0.4580, 0.4477, 0.4294, 0.3665]),
          "A": ((127_000, 129_000), [0.2924, 0.2970, 0.3072, 0.3182, 0.3342, 0.3387])}


def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def lit_iof(varpi, tau, mu):
    """[cuzzi-filacchione-marouf-2018] éq. 3.5, μ = μ0."""
    return varpi / 8.0 * (1.0 - np.exp(-2.0 * tau / mu))


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    img = np.asarray(Image.open(STRIP).convert("RGBA")).astype(float) / 255.0
    row = img.mean(axis=0)
    lum = (0.2126 * srgb_to_linear(row[:, 0]) + 0.7152 * srgb_to_linear(row[:, 1])
           + 0.0722 * srgb_to_linear(row[:, 2]))
    alpha = row[:, 3]
    n = len(alpha)
    u = (np.arange(n) + 0.5) / n
    r_km = INNER_KM + u * (OUTER_KM - INNER_KM)
    varpi = np.zeros(n)
    tau = np.zeros(n)
    for i in range(n):
        u_max, w, t, ma, ml = next(layer for layer in LAYERS if u[i] < layer[0] or layer is LAYERS[-1])
        varpi[i] = w * lum[i] / ml
        tau[i] = t * alpha[i] / ma

    print("1. Constantes actuelles, bande réelle, moyenne par aire sur la région de la Table 5 :")
    for name, ((lo, hi), meas) in TABLE5.items():
        m = (r_km >= lo) & (r_km < hi)
        res = [np.mean(lit_iof(varpi[m], tau[m], math.sin(math.radians(b)))) / x - 1 for b, x in zip(B_EFF, meas)]
        print(f"   {name} : " + " ".join(f"{b}° {100 * e:+.1f} %" for b, e in zip(B_EFF, res)))

    print("2. Réajustement par région (ϖP et τ moyens, moyennes simples de la bande) :")
    for name, ((lo, hi), meas) in TABLE5.items():
        m = (r_km >= lo) & (r_km < hi)
        meas = np.array(meas)
        best = None
        for k_tau in np.arange(0.002, 8.0, 0.002):
            base = np.array([np.mean(lit_iof(lum[m], k_tau * alpha[m], math.sin(math.radians(b)))) for b in B_EFF])
            if name == "B":
                scale = meas[-1] / base[-1]  # ancré à 4,5° (effet d'inclinaison non classique au-delà)
            else:
                ratio = meas / base
                scale = math.sqrt(ratio.max() * ratio.min())
            res = scale * base / meas - 1
            if best is None or np.max(np.abs(res)) < best[0]:
                best = (np.max(np.abs(res)), k_tau, scale, res)
        err, k_tau, scale, res = best
        y_mean, a_mean = lum[m].mean(), alpha[m].mean()
        print(f"   {name} : ϖP {scale * y_mean:.3f}, τ {k_tau * a_mean:.3f} (<Y> {y_mean:.4f}, <alpha> {a_mean:.4f}) ; "
              f"résidus " + " ".join(f"{100 * e:+.1f}" for e in res) + f" % ; max {100 * err:.1f} %")


if __name__ == "__main__":
    main()
