"""Dérive commune du barycentre simulé (TOL-97 (b)) : mesure contre prédiction par les corps absents du moteur.

    python measurements/e22a-avance/derive_commune.py extraire   # réseau : écrit corps-absents.csv (~10 min)
    python measurements/e22a-avance/derive_commune.py            # tableau, après les relevés (LECTURE.md, « Rejouer »)

DE441 place l'origine au barycentre de tous ses corps, 343 astéroïdes, 30 transneptuniens et un anneau compris (Park et al.
2021, AJ 161:105, § 2.2) : somme(GM r) = 0. Le moteur part des mêmes états sans les corps absents A et conserve la quantité de
mouvement. Écart prédit des barycentres, sans aucun paramètre ajusté, M = GM total des corps comparés :

    D(t) = somme sur A de GM_k [r_k(t) - r_k(0) - v_k(0) t] / M

États et GM de A : SB441-N373 (JPL IOM 392R-21-005), les perturbateurs de DE441. L'anneau (36 masses égales, 44 au) n'a pas
d'états publiés : hors prédiction. Le fichier s'arrête à l'an 9000 : au-delà, orbites de Kepler barycentriques depuis 8976.
"""

import csv
import http.client
import json
import math
import re
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import analyse  # noqa: E402

entree = analyse.entree
HOST, DIR = "ssd.jpl.nasa.gov", "/ftp/eph/small_bodies/asteroids_de441/"
DATA, WORK = HERE / "corps-absents.csv", entree.WORK
STARTS = {"1976": (entree.JD_1976, [100, 600, 1000, 7000]), "2026": (2461041.5, [600, 1000]),
          "an -24": (entree.JD_ANCIENT, [600, 1000, 9000])}
IN_1976 = {2000001, 2000002, 2000004}  # Cérès, Pallas, Vesta : dans la scène du produit, pas dans celle de l'an -24
MEASURED = [("1976", 100), ("1976", 600), ("1976", 1000), ("1976", 7000), ("1976", 8000), ("2026", 600), ("2026", 1000),
            ("an -24", 600), ("an -24", 1000), ("an -24", 9000), ("an -24", 10000)]
RING_GM = 36 * 5.522769971698821e-13 * entree.AU ** 3 / entree.DAY ** 2  # MA8201 à MA8236, en-tête header.441 du JPL
KM_YEAR = entree.YEAR * entree.DAY / 1e3  # m/s -> km/an
add = lambda a, b: [x + y for x, y in zip(a, b)]  # noqa: E731


class Remote:
    """Lecture par plages d'octets d'un fichier du JPL, une connexion, requêtes en série."""

    def __init__(self, name):
        self.path, self.link = DIR + name, http.client.HTTPSConnection(HOST, timeout=120)

    def read(self, first=None, size=0):
        head = {} if first is None else {"Range": f"bytes={first}-{first + size - 1}"}
        for attempt in range(5):
            try:
                self.link.request("GET", self.path, headers=head)
                answer = self.link.getresponse()
                data = answer.read()
                if answer.status == (200 if first is None else 206) and (first is None or len(data) == size):
                    return data
            except (OSError, http.client.HTTPException):
                pass
            self.link.close()
        raise RuntimeError(f"lecture impossible : {self.path} {first}")

    def words(self, first, count):
        return struct.unpack(f"<{count}d", self.read(8 * (first - 1), 8 * count))


def masses():
    """{identifiant SPICE: GM m³/s²}, tableau 1 de l'IOM 392R-21-005 (GM de DE441, au³/j²)."""
    pdf = WORK / "iom.pdf"
    pdf.write_bytes(Remote("SB441_IOM392R-21-005_perturbers.pdf").read())
    text = subprocess.run(["pdftotext", "-layout", str(pdf), "-"], capture_output=True, check=True).stdout.decode("latin-1")
    found = {int(i): float(g) * entree.AU ** 3 / entree.DAY ** 2 for i, g in re.findall(r"\b([23]\d{6})\s+(\d\.\d+e-\d+)", text)}
    assert len(found) == 373, len(found)
    return found


def segments(spk):
    """{cible: [(début, fin, premier mot, dernier mot)]} d'un fichier SPK (type 2, centre Soleil, ICRF)."""
    out, record = {}, struct.unpack("<i", spk.read(0, 1024)[76:80])[0]
    while record:
        block = spk.read(1024 * (record - 1), 1024)
        following, _, count = struct.unpack("<3d", block[:24])
        for k in range(int(count)):
            start, end, target, centre, frame, kind, first, last = struct.unpack("<2d6i", block[24 + 40 * k:64 + 40 * k])
            assert (centre, frame, kind) == (10, 1, 2)
            out.setdefault(target, []).append((start, end, first, last))
        record = int(following)
    return out


def heliocentric(spk, parts, et, seen):
    """État héliocentrique (m, m/s) : polynômes de Tchebychev et leur dérivée."""
    first, last = next((f, l) for s, e, f, l in parts if s <= et <= e)
    if last not in seen:
        seen[last] = spk.words(last - 3, 4)
    init, length, size, _ = seen[last]
    size = int(size)
    record = spk.words(first + int((et - init) // length) * size, size)
    s, n = (et - record[0]) / record[1], (size - 2) // 3
    t, d = [1.0, s], [0.0, 1.0]
    for _ in range(n - 2):
        d.append(2 * t[-1] + 2 * s * d[-1] - d[-2])
        t.append(2 * s * t[-1] - t[-2])
    axes = [record[2 + c * n:2 + (c + 1) * n] for c in range(3)]
    return [1e3 * entree.dot(a, t) for a in axes] + [1e3 * entree.dot(a, d) / record[1] for a in axes]


def extract():
    WORK.mkdir(parents=True, exist_ok=True)
    gm, spk, client, seen = masses(), Remote("sb441-n373.bsp"), entree.client(), {}
    parts, far = segments(spk), set()
    with open(DATA, "w", encoding="utf-8", newline="\n") as f:
        f.write("# États barycentriques (m, m/s, ICRF) des corps de DE441 absents du moteur, écrits par derive_commune.py extraire.\n"
                f"# Source : https://{HOST}{DIR} sb441-n373.bsp (héliocentrique) et IOM 392R-21-005 (GM) ; Soleil : Horizons, DE441.\n"
                "# Astéroïdes : instants de départ seulement.\ndepart;annees;spk;transneptunien;gm_m3_s2;x;y;z;vx;vy;vz\n")
        for start, (jd0, years) in STARTS.items():
            suns = entree.reference(client, "10", jd0, [0, *years])
            for year in [0, *years]:
                et = entree.horizons.jd_to_tdb_s(jd0 + entree.YEAR * year)
                for body, value in gm.items():
                    if year and (start, body) not in far:
                        continue
                    state = add(heliocentric(spk, parts[body], et, seen), suns[year])
                    # Transneptunien : à plus de 25 au du Soleil au départ (la ceinture s'arrête bien avant).
                    if not year and entree.norm(entree.sub(state[:3], suns[0][:3])) > 25 * entree.AU:
                        far.add((start, body))
                    f.write(f"{start};{year};{body};{int((start, body) in far)};{value!r};" + ";".join(f"{x:.12g}" for x in state) + "\n")
                print(start, year, flush=True)
    assert len(far) == 3 * 30, len(far)


def load():
    out = {}
    lines = [line for line in DATA.read_text(encoding="utf-8").splitlines() if not line.startswith("#")]
    for r in csv.DictReader(lines, delimiter=";"):
        state = [float(r[k]) for k in ("x", "y", "z", "vx", "vy", "vz")]
        out.setdefault((r["depart"], int(r["annees"])), {})[int(r["spk"])] = (float(r["gm_m3_s2"]), r["transneptunien"] == "1", state)
    return out


def kepler(state, mu, dt):
    """Mouvement à deux corps elliptique, fonctions f et g."""
    r, v = state[:3], state[3:]
    d = entree.norm(r)
    a = 1 / (2 / d - entree.dot(v, v) / mu)
    n, ec, es = math.sqrt(mu / a ** 3), 1 - d / a, entree.dot(r, v) / math.sqrt(mu * a)
    x = m = math.remainder(n * dt, 2 * math.pi)  # tours entiers retirés, donc aussi de la durée utilisée par g
    for _ in range(60):
        x -= (x - ec * math.sin(x) + es * (1 - math.cos(x)) - m) / (1 - ec * math.cos(x) + es * math.sin(x))
    f, g = 1 - a / d * (1 - math.cos(x)), (m - x + math.sin(x)) / n
    return [f * p + g * q for p, q in zip(r, v)]


def measured():
    """{(départ, années): (états simulés, DE441)}, états DE441 au départ, états simulés au départ ; fichiers d'analyse.py."""
    refs = json.loads((WORK / "refs.json").read_text(encoding="utf-8"))
    fixture, product = analyse.read_states(analyse.FIXTURE), analyse.read_states(HERE / "etats-produit.csv")
    base, old = entree.read_run("base"), entree.read_run("ancien")
    out = {}
    for start, year in MEASURED:
        if start == "2026":
            out[(start, year)] = product[(start, year)], fixture[(start, year)]
        else:
            run, key = (base, "1976") if start == "1976" else (old, "ancien")
            at = {b: refs[key][b].get(str(year)) for b in analyse.BODIES}
            out[(start, year)] = run[year][4], at if at["10"] else fixture[(start, year)]
    client = entree.client()
    zero = {s: {b: entree.reference(client, b, jd, [0])[0] for b in analyse.BODIES} for s, (jd, _) in STARTS.items()}
    return out, zero, {"1976": base[0][4], "an -24": old[0][4]}


def weighted(rows, pick, total):
    return [math.fsum(gm * pick(b, s)[c] for b, (gm, _, s) in rows.items()) / total for c in range(3)]


def text(v):
    return "(" + " ; ".join(f"{x:+.3f}" for x in v) + f") {entree.norm(v):.3f}"


def main():
    data, (runs, zero, first) = load(), measured()
    total = math.fsum(entree.GM[b] for b in analyse.BODIES)
    absent = {s: {b: r for b, r in data[(s, 0)].items() if s == "an -24" or b not in IN_1976} for s in STARTS}

    print("### Au départ, sans simulation : vitesse du barycentre des corps simulés dans DE441, km/an (x ; y ; z) norme\n")
    for s, rows in absent.items():
        bodies = dict(zero[s])
        gms = {b: entree.GM[b] for b in bodies}
        for b in () if s == "an -24" else IN_1976:
            gms[b], _, bodies[b] = data[(s, 0)][b]
        big = math.fsum(gms.values())
        speed = [KM_YEAR * math.fsum(gms[b] * x[c] for b, x in bodies.items()) / big for c in (3, 4, 5)]
        want = [-KM_YEAR * x for x in weighted(rows, lambda b, x: x[3:], big)]
        print(f"{s} : DE441 {text(speed)} | - somme(GM v)/M des absents {text(want)} | reste {text(entree.sub(speed, want))}")
        groups = {"transneptuniens": [b for b in rows if rows[b][1]], "Cérès, Pallas, Vesta": [b for b in rows if b in IN_1976],
                  "autres astéroïdes": [b for b in rows if not rows[b][1] and b not in IN_1976], "Éris seule": [2136199]}
        for name, ids in groups.items():
            part = [-KM_YEAR * x for x in weighted({b: rows[b] for b in ids}, lambda b, x: x[3:], big)]
            print(f"    {name} ({len(ids)}) {text(part)}")
        eris, sun = rows[2136199][2], zero[s]["10"]
        print(f"    Éris : {entree.norm(entree.sub(eris, sun)[:3]) / entree.AU:.1f} au du Soleil, "
              f"{entree.norm(entree.sub(eris, sun)[3:]) / 1e3:.2f} km/s")

    print("\n### Dérive moyenne depuis le départ, km/an (x ; y ; z) norme\n")
    print("| Départ | Durée | Mesurée | Prédite | Reste | Reste / mesurée | Angle | Corps simulés : écart de leur barycentre à la ligne droite, km |")
    print("|---|---|---|---|---|---|---|---|")
    for (s, year), (sim, ref) in runs.items():
        dt = year * entree.YEAR * entree.DAY
        got = [x / 1e3 / year for x in entree.sub(entree.barycentre(sim, analyse.BODIES), entree.barycentre(ref, analyse.BODIES))]
        far = {b: r for b, r in absent[s].items() if r[1]}
        last = year if (s, year) in data else max(STARTS[s][1])
        ends = {b: (kepler(data[(s, last)][b][2], total, (year - last) * entree.YEAR * entree.DAY) if last != year
                    else data[(s, year)][b][2][:3]) for b in far}
        # Astéroïdes : terme de vitesse et position de départ ; position finale non lue (bornée ci-dessous).
        want = [-x / 1e3 / year for x in weighted(absent[s], lambda b, x: [p + v * dt for p, v in zip(x[:3], x[3:])], total)]
        want = add(want, [x / 1e3 / year for x in weighted(far, lambda b, x: ends[b], total)])
        rest = entree.sub(got, want)
        angle = math.degrees(math.acos(entree.dot(got, want) / entree.norm(got) / entree.norm(want)))
        line = "–"  # etats-produit.csv n'a ni état de départ ni astéroïde
        if s in first:
            gone = {b: [q - p - v * dt for q, p, v in zip(sim[b], x, x[3:])] for b, x in first[s].items()}
            line = f"{entree.norm(entree.barycentre(gone, list(gone))) / 1e3:.1g}"
        print(f"| {s} | + {year} | {text(got)} | {text(want)} | {text(rest)} | {entree.norm(rest) / entree.norm(got):.1%} "
              f"| {angle:.1f}° | {line} |")
    rocks = [r for r in absent["1976"].values() if not r[1]]
    print(f"\nPosition finale des {len(rocks)} astéroïdes, non lue : au plus "
          f"{math.fsum(gm for gm, _, _ in rocks) / total * 3.5 * entree.AU / 1e3:.2f} km (tous à 3,5 au, alignés).")
    worst = max(entree.norm(z["10"][3:]) for z in zero.values())
    print(f"Anneau, hors prédiction : {RING_GM / total * worst * KM_YEAR:.3f} km/an au plus s'il suivait le Soleil "
          f"({worst:.1f} m/s), nul s'il est centré sur le barycentre.")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    extract() if sys.argv[1:] == ["extraire"] else main()
