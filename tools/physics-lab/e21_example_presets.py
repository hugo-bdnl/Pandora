"""Prereglages des formulaires de creation (docs/physics/exemples-astres.md, E2.1 lot 3b).

Calcule, avec les lois de creation-astres.md, les valeurs du document, balaie les classes de phrases (aucun trou, un seul
texte par valeur) et compte les mots des phrases du document. Bibliotheque standard ; rien n'est lu dans le code produit.
Usage : python tools/physics-lab/e21_example_presets.py
"""
import contextlib
import io
import math
import re
from pathlib import Path

with contextlib.redirect_stdout(io.StringIO()):
    from e21_radius_law import R as planet_radius_earths

G = 6.67430e-11
M_EARTH, R_EARTH = 5.9722e24, 6.371e6
T_SUN = 5772.0
DOC = Path(__file__).resolve().parents[2] / "docs" / "physics" / "exemples-astres.md"
MAX_WORDS = 25


def star(m):
    """Rayon, temperature, luminosite (unites solaires, K) : etoiles.md, valeurs brutes."""
    x = math.log10(m)
    pieces = [(0.45, 2.028, -0.976), (0.72, 4.572, -0.102), (1.05, 5.743, -0.007), (2.40, 4.329, 0.010),
              (7.0, 3.967, 0.093), (math.inf, 2.865, 1.105)]
    slope, zero = next((a, b) for top, a, b in pieces if m <= top)
    lum = 10 ** (slope * x + zero)
    if m <= 1.5:
        r = 0.438 * m * m + 0.479 * m + 0.075
        return r, T_SUN * lum ** 0.25 / math.sqrt(r), lum
    t = 10 ** (-0.170 * x * x + 0.888 * x + 3.671)
    return math.sqrt(lum) * (T_SUN / t) ** 2, t, lum


def star_class(m, t):
    if m < 0.075:
        return "E-1"
    if m > 31:
        return "E-2"
    for top, name in [(3890, "E-M"), (5325, "E-K"), (5960, "E-G"), (7310, "E-F"), (10050, "E-A"), (31650, "E-B")]:
        if t < top:
            return name
    return "E-O"


def planet_in_domain(m, ice, gas):
    if gas <= 0:
        return 0.01 <= m <= 100
    if m < 20:
        return m >= 1 and 1e-4 <= gas <= 0.20
    return m <= 3594 and (1 - gas) * m <= 100


def planet_class(m, ice, gas):
    if not planet_in_domain(m, ice, gas):
        return "P-1"
    if gas >= 0.5:
        return "P-GG"
    if gas >= 0.01:
        return "P-GL" if m >= 10 and ice >= 0.5 * (1 - gas) else "P-EG"
    if ice >= 0.5:
        return "P-I"
    if ice >= 0.05:
        return "P-RI"
    return "P-T" if m < 2 else ("P-ST" if m <= 10 else "P-RM")


def small_class(d, rho):
    rock, metal = 1000 <= rho <= 4000, 7000 <= rho <= 8500
    if d > 1.0e6 or not (rock or metal):
        return "I-1"
    if metal and d < 140:
        return "I-M" if d >= 30 else "I-1"
    for top, name in [(1, "I-a"), (10, "I-b"), (25, "I-c"), (140, "I-d"), (1000, "I-e"), (10000, "I-f")]:
        if d < top:
            return name
    return "I-g"


def pct(a, b):
    return f"{100 * (a / b - 1):+.1f} %"


def sweep():
    edges, previous = [], None
    for i in range(200001):
        m = 0.05 * (40 / 0.05) ** (i / 200000)
        r, t, _ = star(m)
        name = star_class(m, t)
        if name != previous:
            edges.append(f"{name} des {m:.3f}")
        previous = name
    print("Classes d'etoile verrouillee selon la masse (M_sun) :", " ; ".join(edges))
    seen = {}
    for i in range(121):
        for ice in [k / 20 for k in range(21)]:
            for gas in [0, 5e-5, 1e-4, 0.005, 0.01] + [k / 20 for k in range(1, 21)]:
                if ice + gas <= 1 + 1e-12:
                    name = planet_class(0.001 * 1e7 ** (i / 120), ice, gas)
                    seen[name] = seen.get(name, 0) + 1
    print("Classes de planete rencontrees :", seen)


def phrases():
    text = DOC.read_text(encoding="utf-8")
    bad = count = 0
    for line in text.splitlines():
        cells = [c.strip() for c in line.split("|")]
        if len(cells) < 5 or not re.fullmatch(r"\*\*[EPI]-\w+\*\*", cells[1]):
            continue
        for sentence in cells[3:5]:
            filled = re.sub(r"\{\s*\w+\s*\}", "9", sentence)
            words = [w for w in filled.split() if re.search(r"\w", w)]
            count += 1
            if len(words) > MAX_WORDS:
                bad += 1
                print("TROP LONG", cells[1], len(words), sentence)
    print(f"Phrases controlees : {count}, trop longues : {bad}")


def main():
    print("ETOILES  M ; R, T, L de la loi ; reel ; ecarts ; classe")
    for name, m, r0, t0, l0 in [("Lalande 21185", 0.390, 0.392, 3464, None), ("Epsilon Eridani", 0.82, 0.74, 5039, None),
                                ("Soleil", 1.0, 1.0, 5772, 1.0), ("Sirius A", 2.063, 1.7144, 9845, 24.74),
                                ("Algol A", 3.39, 2.87, 12550, None), ("10 Lacertae", 21.6, 7.4, 34550, 10 ** 4.84),
                                ("Proxima", 0.1221, None, None, None)]:
        r, t, lum = star(m)
        l_real = l0 or (r0 * r0 * (t0 / T_SUN) ** 4 if r0 else None)
        gaps = f"{pct(r, r0)} {pct(t, t0)} L={l_real:.4g} {pct(lum, l_real)}" if r0 else ""
        print(f"{name:16} {m:7} R={r:.4f} T={t:.0f} ({t - 273.15:.0f} C) L={lum:.4g} | {gaps} | {star_class(m, t)}")
    print("PLANETES  m ; r, g de la loi ; reel ; classe")
    for name, m, ice, gas, r_km, m_kg in [("Mars", 0.10745, 0, 0, 3389.5, 6.416909e23), ("Terre", 1, 0, 0, 6371.0084, 5.972168e24),
                                          ("Kepler-10 b", 3.33, 0, 0, 1.47 * 6371, 3.33 * M_EARTH),
                                          ("Neptune", 17.15, 0.65, 0.10, 24622, 6.835099968e15 / G),
                                          ("Saturne", 95.16, 0.13, 0.737, 58232, 3.793120623e16 / G),
                                          ("Jupiter", 317.8, 0.04, 0.92, 69911, 1.266865319e17 / G)]:
        r = planet_radius_earths(m, ice, gas)
        real = r_km * 1e3 / R_EARTH
        g, g0 = m / r**2, m_kg / M_EARTH / real**2
        print(f"{name:12} m={m} (reel {m_kg / M_EARTH:.5g}) r={r:.4f} reel {real:.4f} {pct(r, real)} ; g={g:.3f} reel {g0:.3f} {pct(g, g0)} | {planet_class(m, ice, gas)}")
    print("13 M_J =", 13 * 1.266865319e17 / G / M_EARTH, "M_terre")
    print("PETITS CORPS  D ; masse ; rho ; TNT a 20 km/s ; classe")
    for name, r, m in [("Bennu", 242.22, 7.327e10), ("Eros", 8420, 6.687e15), ("Chicxulub", 8500, 2630 * math.pi / 6 * 17000**3),
                       ("Vesta", 261385, 2.5903e20), ("Ceres", 469700, 9.3836e20), ("2008 TC3", 2.05, 8.3e4),
                       ("Tcheliabinsk", 9.5, 1.2e7), ("Toungouska", 32.5, 1.2e7 / 9.5**3 * 32.5**3),
                       ("Canyon Diablo", 25, 7850 * math.pi / 6 * 50**3)]:
        rho = m / (4 / 3 * math.pi * r**3)
        print(f"{name:14} D={2 * r:g} m M={m:.4g} rho={rho:.0f} E={0.5 * m * 4e8 / 4.184e9:.3g} t TNT | {small_class(2 * r, rho)}")
    print("GM -> masse : Bennu", 4.8904 / G, "Eros", 4.463e5 / G, "; fer : 46 m", 4e8 / (math.pi / 6 * 46**3), "66 m", 1.2e9 / (math.pi / 6 * 66**3))
    print("Tcheliabinsk 19 km/s :", 0.5 * 1.2e7 * 19e3**2 / 4.184e12, "kt ; Toungouska 10-20 Mt -> v =",
          [round(math.sqrt(2 * e * 4.184e15 / 4.8e8)) for e in (10, 20)])
    ladder = [12, 105, 330, 8848.86, 183e3, 3474.8e3]
    print("Changement de repere a D =", [f"{math.sqrt(a * b):.4g}" for a, b in zip(ladder, ladder[1:])])
    sweep()
    if DOC.exists():
        phrases()


if __name__ == "__main__":
    main()
