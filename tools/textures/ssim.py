"""SSIM (Wang et al. 2004) et PSNR pour le banc B4 de CA-61 (D91) : code du dépôt, numpy seulement.

Fenêtre gaussienne 11 x 11, sigma = 1,5, mode « valide » (pas de bord), K1 = 0,01, K2 = 0,03, L = 255. Calcul en float64.
"""

import numpy as np

K1, K2, L = 0.01, 0.03, 255.0
C1, C2 = (K1 * L) ** 2, (K2 * L) ** 2
WIN, SIGMA = 11, 1.5
HALF = WIN - 1  # marge perdue (en lignes et en colonnes) par le mode « valide »


def gaussian_window():
    """Noyau 1D normalisé (somme 1) de 11 taps, sigma 1,5."""
    x = np.arange(WIN, dtype=np.float64) - (WIN - 1) / 2.0
    g = np.exp(-(x**2) / (2.0 * SIGMA**2))
    return g / g.sum()


def _filter(a, g):
    """Filtre gaussien séparable en mode valide : (h, w) -> (h - 10, w - 10)."""
    h, w = a.shape
    horiz = sum(g[k] * a[:, k : k + w - HALF] for k in range(WIN))
    return sum(g[k] * horiz[k : k + h - HALF] for k in range(WIN))


def luma709(rgb):
    """Luma Rec. 709 calculée sur les valeurs sRGB codées (0..255), float64. `rgb` : (..., 3) uint8 ou flottant."""
    c = np.asarray(rgb, dtype=np.float64)
    return 0.2126 * c[..., 0] + 0.7152 * c[..., 1] + 0.0722 * c[..., 2]


def ssim_map(x, y):
    """Carte SSIM (h - 10, w - 10) de deux images 2D (valeurs 0..255). Lève ValueError si formes différentes ou < 11 px."""
    x = np.asarray(x, dtype=np.float64)
    y = np.asarray(y, dtype=np.float64)
    if x.shape != y.shape or x.ndim != 2:
        raise ValueError(f"formes incompatibles ou non 2D : {x.shape} et {y.shape}")
    if min(x.shape) < WIN:
        raise ValueError(f"image trop petite pour une fenêtre {WIN} x {WIN} : {x.shape}")
    g = gaussian_window()
    mx, my = _filter(x, g), _filter(y, g)
    vx = _filter(x * x, g) - mx * mx
    vy = _filter(y * y, g) - my * my
    cxy = _filter(x * y, g) - mx * my
    return ((2.0 * mx * my + C1) * (2.0 * cxy + C2)) / ((mx * mx + my * my + C1) * (vx + vy + C2))


def ssim(x, y):
    """SSIM moyen (MSSIM) de deux images 2D."""
    return float(ssim_map(x, y).mean())


def psnr_from_mse(mse):
    """PSNR en dB pour L = 255 ; 99 dB si l'erreur est nulle (convention de `bc7_mode6.psnr`)."""
    return 99.0 if mse <= 0.0 else float(10.0 * np.log10(L * L / mse))


def psnr(x, y):
    d = np.asarray(x, dtype=np.float64) - np.asarray(y, dtype=np.float64)
    return psnr_from_mse(float(np.mean(d * d)))
