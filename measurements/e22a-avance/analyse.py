"""CA-225 : tableaux contre TOL-97 (docs/physics/tolerances.md), sortie versionnée dans tableaux.txt et ecarts.csv.

    python measurements/e22a-avance/analyse.py banc-prepare   # scènes du banc d'E2.2 et références, dans .cache/e22a
    python measurements/e22a-avance/analyse.py                # après les relevés (voir LECTURE.md, « Rejouer »)

Entrées : etats-produit.csv (écrit par le test ca225, avance du produit), .cache/e22a/out-{base,ancien}.csv (banc
`e22_run_scene` de pandora-sim, moteur actuel), fixtures/e22a/de441_advance.csv et .cache/e22a/refs.json (DE441).
"""

import json
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "measurements" / "e22-entree"))
import e22_long_horizon as entree  # noqa: E402

entree.WORK = ROOT / ".cache" / "e22a"  # ne pas écraser les données de l'étude d'entrée

FIXTURE = ROOT / "crates/world/tests/fixtures/e22a/de441_advance.csv"
BODIES = ["10", "199", "299", "399", "301", "4", "5", "6", "7", "8", "9"]
# TOL-97 (a), km : + 600, + 1 000, + 10 000 ans. Lune à + 10 000 : information.
TOL_A = {b: (1000, 1500, 40000) for b in ("199", "299", "399", "4")}
TOL_A |= {b: (2500, 3500, 25000) for b in ("5", "6", "7")}
TOL_A |= {"8": (15000, 25000, 50000), "9": (25000, 35000, 1300000), "301": (5000, 10000, None)}
HORIZONS = (600, 1000, 10000)
TOL_B_RATE, TOL_B_SUN = {"1976": 0.8, "2026": 0.8, "an -24": 1.4}, 5.0  # km/an selon le départ, km


def read_states(path):
    """{(départ, années): {corps: état}}"""
    out = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("#") or line.startswith("depart"):
            continue
        f = line.split(";")
        out.setdefault((f[0], int(f[2])), {})[f[1]] = [float(x) for x in f[-6:]]
    return out


def norm_km(a):
    return math.sqrt(math.fsum(x * x for x in a)) / 1e3


def relative_km(sim, ref, body):
    centre = "399" if body == "301" else "10"
    return norm_km(entree.sub(entree.sub(sim[body], sim[centre])[:3], entree.sub(ref[body], ref[centre])[:3]))


def common(sim, ref, years):
    """(dérive du barycentre en km/an, |erreur du Soleil - erreur du barycentre| en km, erreur du Soleil en km)."""
    bary = entree.sub(entree.barycentre(sim, BODIES), entree.barycentre(ref, BODIES))
    sun = entree.sub(sim["10"][:3], ref["10"][:3])
    return norm_km(bary) / years, norm_km(entree.sub(sun, bary)), norm_km(sun)


def verdict(value, limit):
    return "information" if limit is None else ("PASS" if value <= limit else "FAIL")


def table(title, pairs, columns, csv, source):
    """pairs : {(départ, années): (état simulé, référence)} ; columns : liste de (départ, années)."""
    print(f"\n### {title}\n")
    print("| Corps | " + " | ".join(f"{s} + {y}" for s, y in columns) + " |")
    print("|---|" + "---|" * len(columns))
    for body in BODIES[1:]:
        cells = []
        for start, years in columns:
            error = relative_km(*pairs[(start, years)], body)
            limit = TOL_A[body][HORIZONS.index(years)] if years in HORIZONS else None
            mark = verdict(error, limit)
            cells.append(f"{error:,.1f} / {limit:,} {mark}" if limit else f"{error:,.1f} (information)")
            csv.append(f"{source};{start};{years};{body};{error:.3f};{limit or ''};{mark}")
        print(f"| {entree.NAMES[body]} | " + " | ".join(c.replace(",", " ") for c in cells) + " |")
    for label, pick, limit in (("barycentre, km/an (≤ 0,8 ; départ an -24 ≤ 1,4)", 0, TOL_B_RATE),
                               ("Soleil moins barycentre, km (≤ 5)", 1, TOL_B_SUN)):
        cells = []
        for start, years in columns:
            bound = limit[start] if isinstance(limit, dict) else limit
            value = common(*pairs[(start, years)], years)[pick]
            mark = verdict(value, bound if years in HORIZONS else None)
            cells.append(f"{value:.3f} {mark}")
            csv.append(f"{source};{start};{years};{label};{value:.4f};{bound};{mark}")
        print(f"| {label} | " + " | ".join(cells) + " |")


def main():
    refs = read_states(FIXTURE)
    csv = ["source;depart;annees;grandeur;mesure;seuil;verdict"]
    product = read_states(HERE / "etats-produit.csv")
    pairs = {key: (states, refs[key]) for key, states in product.items()}
    columns = [("1976", 600), ("2026", 600), ("1976", 1000), ("2026", 1000), ("1976", 8000)]
    table("Avance du produit (AdvanceTo, lunes gardées), position relative au Soleil (Lune : à la Terre), "
          "km mesurés / seuil TOL-97", pairs, [c for c in columns if c in pairs], csv, "produit")

    banc_refs = json.loads((entree.WORK / "refs.json").read_text(encoding="utf-8"))
    ancient_refs = banc_refs["ancien"]
    run = entree.read_run("ancien")
    old = {("an -24", y): (run[y][4], {b: ancient_refs[b][str(y)] for b in BODIES}) for y in run if y}
    table("Banc, départ en l'an -24 (sans astéroïdes), mêmes grandeurs", old,
          [("an -24", y) for y in (600, 1000, 10000)], csv, "banc")
    print("\nPire relevé du banc an -24 sur tous les instants jusqu'à 10 000 ans, km :")
    for body in BODIES[1:]:
        worst = max((relative_km(*pair, body), key[1]) for key, pair in old.items())
        print(f"  {entree.NAMES[body]} : {worst[0]:,.0f} (à + {worst[1]})".replace(",", " "))

    base = entree.read_run("base")
    print("\n### Contrôle : avance du produit contre banc du noyau, départ 1976, écart des positions barycentriques, km\n")
    print("| Corps | + 600 | + 1000 | + 8000 |\n|---|---|---|---|")
    for body in BODIES:
        cells = [f"{norm_km(entree.sub(product[('1976', y)][body][:3], base[y][4][body][:3])):.3g}"
                 for y in (600, 1000, 8000) if ("1976", y) in product]
        print(f"| {entree.NAMES[body]} | " + " | ".join(cells) + " |")
    print("\n### Contrôle de (b) : départ 1976 avec et sans Cérès, Pallas, Vesta (banc), km/an\n")
    without = entree.read_run("sans-ast")
    for y in (100, 600, 1000):
        rates = [common(run[y][4], refs[("1976", y)] if ("1976", y) in refs else
                        {b: banc_refs["1976"][b][str(y)] for b in BODIES}, y)[0] for run in (base, without)]
        print(f"+ {y} : avec {rates[0]:.3f}, sans {rates[1]:.3f}")
    (HERE / "ecarts.csv").write_text("\n".join(csv) + "\n", encoding="utf-8", newline="\n")
    failed = [line for line in csv if line.endswith("FAIL")]
    print(f"\n{len(failed)} dépassement(s)" + "".join(f"\n  {line}" for line in failed))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    entree.prepare() if sys.argv[1:] == ["banc-prepare"] else main()
