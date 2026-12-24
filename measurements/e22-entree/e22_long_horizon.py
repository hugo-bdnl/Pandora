"""Étude d'entrée d'E2.2 : le noyau actuel contre JPL DE441 au-delà de 100 ans (voir LECTURE.md).

    python measurements/e22-entree/e22_long_horizon.py prepare   # scènes et références Horizons (cache .cache/horizons)
    python measurements/e22-entree/e22_long_horizon.py analyse   # tableaux, et ecarts.csv

Entre les deux : le test `e22_run_scene` de `crates/sim/tests/e22_long_horizon.rs`, une fois par scène. Bibliothèque standard.
"""

import json
import math
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
from data import horizons  # noqa: E402

HERE = Path(__file__).resolve().parent
WORK = ROOT / ".cache" / "e22"
DAY = 86400.0
YEAR = 365.25
AU = 149597870700.0
JD_1976 = 2442778.5
# Dernière date servie par Horizons pour les planètes : 9999-12-30 ; petits corps : 2500-12-31 (réponses du 2026-12-24).
YEARS_1976 = list(range(2, 11, 2)) + list(range(20, 1001, 20)) + list(range(1100, 8001, 100))
YEARS_ANCIENT = [2, 10, 100, 300, 600] + list(range(1000, 10001, 200))
# Départ ancien : T0 + 10 000 ans tombe en 9976. Horizons n'a ni Cérès, ni Pallas, ni Vesta à cette date.
JD_ANCIENT = JD_1976 + (8000 - 10000) * YEAR
SMALL = {"1;", "2;", "4;"}
SMALL_LAST_YEARS = 520  # 1976 + 520 = 2496
NAMES = {"10": "Soleil", "199": "Mercure", "299": "Vénus", "399": "Terre", "301": "Lune", "4": "Mars", "5": "Jupiter",
         "6": "Saturne", "7": "Uranus", "8": "Neptune", "9": "Pluton", "1;": "Cérès", "2;": "Pallas", "4;": "Vesta"}


def bodies():
    return json.loads((ROOT / "data/bodies/bodies.json").read_text(encoding="utf-8"))["bodies"]


def client():
    return horizons.Client(cache_dir=ROOT / ".cache" / "horizons")


def reference(cl, command, jd0, years):
    """{année: état SI} aux époques jd0 + 365,25 j x année, une requête TLIST par paquet de 80."""
    out = {}
    for k in range(0, len(years), horizons.TLIST_MAX):
        chunk = years[k:k + horizons.TLIST_MAX]
        jds = [jd0 + YEAR * y for y in chunk]
        table = cl.table(horizons.url_for_list(command, jds))
        assert "DE441" in table.source or command in SMALL, table.source
        assert [r.jd_tdb for r in table.rows] == jds, "époques reçues"
        out.update({y: r.state_si for y, r in zip(chunk, table.rows)})
    return out


def zonal_line():
    sub = json.loads((ROOT / "data/bodies/subsystems.json").read_text(encoding="utf-8"))
    e, gm = sub["earth"], next(b for b in bodies() if b["horizons_id"] == "399")["gm_m3_per_s2"]["value"]
    p = e["pole"]
    v = [gm, e["r_ref_m"]["value"], e["j2"]["value"], *p["alpha0_deg_poly"][:2], *p["delta0_deg_poly"][:2]]
    return "zonal 3 " + " ".join(repr(float(x)) for x in v)


def scene_text(jd0, rows, years):
    lines = [f"t0 {horizons.jd_to_tdb_s(jd0)!r}"]
    for ident, gm, radius, state in rows:
        lines.append(f"body {ident} {gm!r} {radius!r} " + " ".join(repr(x) for x in state))
    return "\n".join([*lines, zonal_line(), "days " + " ".join(repr(YEAR * y) for y in years)]) + "\n"


def spk_heliocentric(target, et):
    """État héliocentrique (m, m/s) lu dans sb441-n16.bsp (SPK type 2, centre 10), Tchebychev."""
    with open(ROOT / ".cache/sb441-n16.bsp", "rb") as f:
        def words(first, count):
            f.seek(8 * (first - 1))
            return struct.unpack(f"<{count}d", f.read(8 * count))
        f.seek(0)
        head = f.read(1024)
        record = struct.unpack("<i", head[76:80])[0]
        while record:
            base = 128 * (record - 1)
            nxt, _, count = words(base + 1, 3)
            for k in range(int(count)):
                f.seek(8 * (base + 3 + 5 * k))
                start, end, tgt, centre, _frame, kind, first, last = struct.unpack("<2d6i", f.read(40))
                if tgt == target and start <= et <= end:
                    assert (centre, kind) == (10, 2)
                    init, length, size, n = words(last - 3, 4)
                    i = min(int((et - init) // length), int(n) - 1)
                    rec = words(first + i * int(size), int(size))
                    s, deg, state = (et - rec[0]) / rec[1], (int(size) - 2) // 3, []
                    derivs = []
                    for c in range(3):
                        co = rec[2 + c * deg:2 + (c + 1) * deg]
                        t, d = [1.0, s], [0.0, 1.0]
                        for _ in range(deg - 2):
                            t.append(2 * s * t[-1] - t[-2])
                            d.append(2 * t[-2] + 2 * s * d[-1] - d[-2])
                        state.append(1e3 * math.fsum(a * b for a, b in zip(co, t)))
                        derivs.append(1e3 * math.fsum(a * b for a, b in zip(co, d)) / rec[1])
                    return state + derivs
            record = int(nxt)
    raise ValueError(target)


def perturbers():
    """13 perturbateurs de SB441-N16 absents du produit : (numéro, GM au³/j²), lus dans le test de référence du dépôt."""
    text = (ROOT / "crates/world/tests/reference27/mod.rs").read_text(encoding="utf-8")
    found = re.findall(r'perturber!\((\d+), "\w+", ([\d.e-]+),', text)
    assert len(found) == 13
    return [(int(n), float(gm)) for n, gm in found]


def prepare():
    WORK.mkdir(parents=True, exist_ok=True)
    cl = client()
    first = json.loads((ROOT / "data/ephemeris/1976.json").read_text(encoding="utf-8"))
    t0 = horizons.jd_to_tdb_s(JD_1976)
    assert first["first_epoch_tdb_s"] == t0
    rows = []
    for b, e in zip(bodies(), first["bodies"], strict=True):
        assert b["horizons_id"] == e["horizons_id"]
        rows.append((b["horizons_id"], b["gm_m3_per_s2"]["value"], b["radius_m"]["value"], e["states"][0]))
    years = [*YEARS_1976, 9000, 10000]
    (WORK / "base.txt").write_text(scene_text(JD_1976, rows, years), encoding="utf-8")
    sun = rows[0][3]
    extra = [(f"n{n}", gm * AU ** 3 / DAY ** 2, 1.0,
              [a + b for a, b in zip(spk_heliocentric(2000000 + n, t0), sun)]) for n, gm in perturbers()]
    short = [y for y in years if y <= 1000]
    (WORK / "ast16.txt").write_text(scene_text(JD_1976, rows + extra, short), encoding="utf-8")
    planets = [r for r in rows if r[0] not in SMALL]
    (WORK / "sans-asteroides.txt").write_text(scene_text(JD_1976, planets, short), encoding="utf-8")
    refs = {"1976": {}, "ancien": {}}
    for r in rows:
        ys = [y for y in YEARS_1976 if r[0] not in SMALL or y <= SMALL_LAST_YEARS]
        refs["1976"][r[0]] = reference(cl, r[0], JD_1976, ys)
    old = []
    for r in planets:
        got = reference(cl, r[0], JD_ANCIENT, [0, *YEARS_ANCIENT])
        old.append((r[0], r[1], r[2], got.pop(0)))
        refs["ancien"][r[0]] = got
    (WORK / "ancien.txt").write_text(scene_text(JD_ANCIENT, old, YEARS_ANCIENT), encoding="utf-8")
    (WORK / "refs.json").write_text(json.dumps(refs), encoding="utf-8")
    print("scènes et références écrites dans", WORK)


def sub(a, b):
    return [x - y for x, y in zip(a, b)]


def dot(a, b):
    return math.fsum(x * y for x, y in zip(a, b))


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def norm(a):
    return math.sqrt(dot(a, a))


def orbit(state, mu):
    """Demi-grand axe (m), vecteur excentricité, normale unitaire de l'orbite osculatrice."""
    r, v = state[:3], state[3:]
    d, h = norm(r), cross(r, v)
    ecc = [x / mu - y / d for x, y in zip(cross(v, h), r)]
    return 1.0 / (2.0 / d - dot(v, v) / mu), ecc, [x / norm(h) for x in h]


def compare(sim, ref, mu):
    """Écarts d'un état relatif (autour du Soleil, ou de la Terre pour la Lune) à sa référence, km, secondes d'arc."""
    a, e, n = orbit(sim, mu)
    ar, er, nr = orbit(ref, mu)
    r, rr = sim[:3], ref[:3]
    phase = math.atan2(dot(nr, cross(rr, r)), dot(rr, r))
    return {"total_km": norm(sub(r, rr)) / 1e3, "phase_arcsec": math.degrees(phase) * 3600,
            "longueur_km": phase * norm(rr) / 1e3, "radial_km": (norm(r) - norm(rr)) / 1e3, "hors_plan_km": dot(r, nr) / 1e3,
            "da_km": (a - ar) / 1e3, "de": norm(e) - norm(er), "dvec_e": norm(sub(e, er)),
            "plan_arcsec": math.degrees(math.asin(min(1.0, norm(cross(n, nr))))) * 3600}


def read_run(name):
    """{année: (durée s, pas, E Newton, E modèle, {corps: état})}."""
    scene = {"base": "base", "eps": "base", "ast16": "ast16", "sans-ast": "sans-asteroides", "ancien": "ancien"}[name]
    ids = [line.split()[1] for line in (WORK / f"{scene}.txt").read_text(encoding="utf-8").splitlines()
           if line.startswith("body")]
    out = {}
    for line in (WORK / f"out-{name}.csv").read_text(encoding="utf-8").splitlines()[1:]:
        day, wall, steps, newton, model, states = line.split(";")
        v = [float(x) for x in states.split()]
        out[round(float(day) / YEAR)] = (float(wall), int(steps), float(newton), float(model),
                                         {b: v[6 * k:6 * k + 6] for k, b in enumerate(ids)})
    return out


GM = {b["horizons_id"]: b["gm_m3_per_s2"]["value"] for b in bodies()}


def relative(states, ident):
    centre = "399" if ident == "301" else "10"
    return sub(states[ident], states[centre])


def earth_moon_barycentre(states):
    m = GM["399"] + GM["301"]
    return [(GM["399"] * a + GM["301"] * b) / m for a, b in zip(states["399"], states["301"])]


def moon_mean_longitude(state):
    """Longitude moyenne osculatrice de la Lune, radians, écliptique J2000 (obliquité 84381,448")."""
    eps, mu = math.radians(84381.448 / 3600), GM["399"] + GM["301"]
    r, v = ([x[0], math.cos(eps) * x[1] + math.sin(eps) * x[2], math.cos(eps) * x[2] - math.sin(eps) * x[1]]
            for x in (state[:3], state[3:]))
    _, ecc, n = orbit(r + v, mu)
    node = math.atan2(n[0], -n[1])
    axis = [math.cos(node), math.sin(node), 0.0]
    other, e = cross(n, axis), norm(ecc)
    peri = math.atan2(dot(ecc, other), dot(ecc, axis))
    f = math.atan2(dot(r, other), dot(r, axis)) - peri
    anomaly = 2 * math.atan2(math.sqrt(1 - e) * math.sin(f / 2), math.sqrt(1 + e) * math.cos(f / 2))
    return node + peri + anomaly - e * math.sin(anomaly)


def errors(run, refs, ident):
    """[(année, écart barycentrique km, écart relatif détaillé)] ; Soleil : pas d'écart relatif."""
    rows = []
    for y, (_, _, _, _, states) in run.items():
        ref = {b: r.get(str(y)) for b, r in refs.items()}
        if y == 0 or ref.get(ident) is None:
            continue
        bary = norm(sub(states[ident][:3], ref[ident][:3])) / 1e3
        mu = GM["399"] + GM["301"] if ident == "301" else GM["10"] + GM[ident]
        rel = None if ident == "10" else compare(relative(states, ident), relative(ref, ident), mu)
        if ident == "399":  # forme de l'orbite : barycentre Terre-Lune, sinon le reflet de la Lune domine a, e et i
            sun, sun_ref = states["10"], ref["10"]
            shape = compare(sub(earth_moon_barycentre(states), sun), sub(earth_moon_barycentre(ref), sun_ref), mu + GM["301"])
            rel = {k: (shape if k in ("da_km", "de", "dvec_e", "plan_arcsec") else rel)[k] for k in rel}
        rows.append((y, bary, rel))
    return rows


def envelope(rows, year, key):
    """Plus grand écart relevé jusqu'à `year` : lisse la phase de l'orbite."""
    return max(key(r) for r in rows if r[0] <= year)


def fmt(x):
    return f"{x:,.0f}".replace(",", " ") if abs(x) >= 100 else f"{x:.3g}"


def table_errors(title, run, refs, years, idents):
    print(f"\n### {title}\n")
    print("| Corps | " + " | ".join(f"+ {y}" for y in years) + " |\n|" + "---|" * (len(years) + 1))
    for ident in idents:
        rows = errors(run, refs, ident)
        cells = []
        for y in years:
            at = [r for r in rows if r[0] == y]
            if not at:
                cells.append("—")
                continue
            key = (lambda r: r[2]["total_km"]) if ident == "301" else (lambda r: r[1])
            cells.append(f"{fmt(key(at[0]))} ({fmt(envelope(rows, y, key))})")
        print(f"| {NAMES[ident]} | " + " | ".join(cells) + " |")


def analyse():
    refs = json.loads((WORK / "refs.json").read_text(encoding="utf-8"))
    base = read_run("base")
    years = [100, 300, 500, 520, 600, 1000, 3000, 8000]
    table_errors("Départ 1976, écart au jour dit (pire relevé jusque-là), km", base, refs["1976"], years, NAMES)
    print("\n### Détail relatif (héliocentrique ; Lune : géocentrique)\n")
    print("| Corps | an | total km | phase \" | long km | radial km | hors plan km | da km | de | dvec e | plan \" |")
    with open(HERE / "ecarts.csv", "w", encoding="utf-8", newline="\n") as f:
        f.write("depart;corps;annees;ecart_barycentrique_km;ecart_relatif_km;phase_arcsec;da_km;de;dvec_e;plan_arcsec\n")
        for start, run in (("1976", base), ("ancien", read_run("ancien"))):
            for ident in NAMES:
                if ident not in refs[start]:
                    continue
                for y, bary, r in errors(run, refs[start], ident):
                    tail = ";;;;;" if r is None else (f"{r['total_km']:.6g};{r['phase_arcsec']:.6g};{r['da_km']:.4g};{r['de']:.4g};"
                                                      f"{r['dvec_e']:.4g};{r['plan_arcsec']:.4g}")
                    f.write(f"{start};{NAMES[ident]};{y};{bary:.6g};{tail}\n")
                    if start == "1976" and r and y in (100, 520, 1000, 3000, 8000):
                        print(f"| {NAMES[ident]} | {y} | " + " | ".join(f"{v:.4g}" for v in r.values()) + " |")
    table_errors("Départ de l'an -24, sans astéroïdes, km", read_run("ancien"), refs["ancien"],
                 [100, 300, 600, 1000, 3000, 8000, 10000], refs["ancien"])
    print("\n### Énergie et coût\n")
    for name in ("base", "eps", "ancien"):
        run = read_run(name)
        zero = run[0]
        for y in (100, 1000, 3000, 8000, 10000):
            sel = [r for k, r in run.items() if 0 < k <= y]
            drift = [max(abs(r[c] / zero[c] - 1) for r in sel) for c in (2, 3)]
            print(f"{name} + {y} : |dE/E| Newton {drift[0]:.2e}, modèle {drift[1]:.2e} ; {run[y][0]:.1f} s, {run[y][1]} pas")
    eps = read_run("eps")
    print("\n### Bruit d'intégration : eps 1e-9 contre 1e-10 (km ; Lune géocentrique)\n")
    for ident in NAMES:
        print(NAMES[ident], *(f"+{y}: " + fmt(norm(sub(*((relative(r[y][4], ident) if ident == "301" else r[y][4][ident])[:3]
              for r in (base, eps)))) / 1e3) for y in (100, 1000, 3000, 8000, 10000)))
    print("\n### Ablations, écart à DE441, pire relevé jusque-là, km\n")
    for ident in NAMES:
        cells = []
        for name in ("sans-ast", "base", "ast16"):
            run = read_run(name)
            if ident not in run[0][4]:
                continue
            rows = errors(run, refs["1976"], ident)
            key = (lambda r: r[2]["total_km"]) if ident == "301" else (lambda r: r[1])
            cells.append(name + " " + " / ".join(fmt(envelope(rows, y, key)) for y in (100, 500, 1000)
                                                 if any(r[0] == y for r in rows)))
        print(NAMES[ident], "|", " | ".join(cells))
    print("\n### Barycentre des 11 corps (Soleil, planètes, Lune) : déplacement depuis T0 et écart à DE441, km\n")
    ids = [i for i in NAMES if i not in SMALL]
    for y in (100, 520, 1000, 3000, 8000):
        got = barycentre(base[y][4], ids)
        want = barycentre({i: refs["1976"][i][str(y)] for i in ids}, ids)
        zero = barycentre(base[0][4], ids)
        sun = sub(base[y][4]["10"][:3], refs["1976"]["10"][str(y)][:3])
        print(f"+ {y} : Pandora {norm(sub(got, zero)) / 1e3:.0f}, DE441 {norm(sub(want, zero)) / 1e3:.0f}, écart "
              f"{norm(sub(got, want)) / 1e3:.0f} ; écart du Soleil {norm(sun) / 1e3:.0f}")
    print("\n### Lune, longitude moyenne (Pandora - DE441), ajustement c0 + c1 T + c2 T² (T en siècles)\n")
    for start, run in (("1976", base), ("ancien", read_run("ancien"))):
        pts = []
        for y in [y for y in run if str(y) in refs[start]["301"]]:
            ref = {b: refs[start][b][str(y)] for b in ("399", "301")}
            d = moon_mean_longitude(relative(run[y][4], "301")) - moon_mean_longitude(relative(ref, "301"))
            pts.append((y / 100, math.degrees((d + math.pi) % (2 * math.pi) - math.pi) * 3600))
        for last in (600, 1000, 3000, 8000):
            sel = [p for p in pts if p[0] <= last / 100]
            c = quadratic(sel)
            rms = math.sqrt(sum((p - c[0] - c[1] * t - c[2] * t * t) ** 2 for t, p in sel) / len(sel))
            print(f"{start}, 0 à {last} ans ({len(sel)} points) : c1 {c[1]:.1f} \"/siècle, c2 {c[2]:.2f} \"/siècle², reste {rms:.0f}\"")


def barycentre(states, ids):
    total = math.fsum(GM[i] for i in ids)
    return [math.fsum(GM[i] * states[i][c] for i in ids) / total for c in range(3)]


def quadratic(points):
    """Moindres carrés, polynôme de degré 2 (équations normales, pivot de Gauss)."""
    m = [[math.fsum(t ** (i + j) for t, _ in points) for j in range(3)] + [math.fsum(p * t ** i for t, p in points)]
         for i in range(3)]
    for i in range(3):
        m[i] = [x / m[i][i] for x in m[i]]
        for k in range(3):
            if k != i:
                m[k] = [x - m[k][i] * y for x, y in zip(m[k], m[i])]
    return [row[3] for row in m]


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    {"prepare": prepare, "analyse": analyse}[sys.argv[1]]()
