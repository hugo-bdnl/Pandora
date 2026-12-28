"""Autour de quoi tourne un corps (docs/physics/creation-astres.md § 6) : règle d'avant (2026-12-23) et règle corrigée
(2026-12-28), sur les états du 2026-01-01 00:00 TDB
(2025-12-31 23:58:51 UTC, départ d'une partie) plus une étoile créée, et sur des cas fabriqués.
Calcul à part du moteur, bibliothèque standard. Aucun centre déclaré : c'est le cas du rapport de système.

Usage : python tools/physics-lab/e22_hosts.py
"""
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AU = 149597870700.0
T0_TDB_S = 820497600.0
GMS = 1.3271244e20          # GM solaire nominal, UAI 2015 B3 (constantes.md)
INF = math.inf
F = 0.1                     # fraction de masse d'un compagnon


def sub(a, b): return [x - y for x, y in zip(a, b)]
def norm(a): return math.sqrt(sum(x * x for x in a))
def cross(a, b): return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]


def bary(*bodies):
    m = sum(b[0] for b in bodies)
    return (m, *([sum(b[0] * b[q][k] for b in bodies) / m for k in range(3)] for q in (1, 2)))


def energy(b, c):
    return 0.5 * norm(sub(b[2], c[2])) ** 2 - (b[0] + c[0]) / norm(sub(b[1], c[1]))


def dist(b, c): return norm(sub(b[1], c[1]))


def elements(b, c):
    mu, r, v = b[0] + c[0], sub(b[1], c[1]), sub(b[2], c[2])
    a = -mu / (2 * energy(b, c))
    h = norm(cross(r, v))
    return a, math.sqrt(max(0.0, 1 - h * h / (mu * a)))


def hill(c, centre): return dist(c, centre) * (c[0] / (3 * centre[0])) ** (1 / 3)


def is_pair_around(s, b, h, c):
    """Conditions communes : compagnon, corps léger, paire liée, corps plus loin de chacun que leur écart, corps lié."""
    H, C, sep = s[h], s[c], dist(s[h], s[c])
    tot = H[0] + C[0]
    return (C[0] / tot >= F and b[0] / (tot + b[0]) < F and energy(C, H) < 0
            and dist(b, H) > sep and dist(b, C) > sep and energy(b, bary(H, C)) < 0)


def solve(s, rule):
    order = sorted(s, key=lambda n: -s[n][0])
    hosts = {}
    for k, n in enumerate(order):
        hosts[n] = rule(s, hosts, order[:k], n)
    return hosts


def centre(s, host): return bary(*(s[x] for x in host))


def old(s, hosts, placed, n):
    b, widest, best = s[n], None, None
    for c in placed:
        if hosts[c] and len(hosts[c]) == 1 and is_pair_around(s, b, hosts[c][0], c):
            sep = dist(s[c], s[hosts[c][0]])
            if widest is None or sep > widest[0]:
                widest = (sep, (hosts[c][0], c))
    if widest:
        return widest[1]
    for c in placed:
        r = hill(s[c], centre(s, hosts[c])) if hosts[c] else INF
        if energy(b, s[c]) < 0 and dist(b, s[c]) < r:
            key = (r, -s[c][0] / dist(b, s[c]) ** 2)
            if best is None or key < best[0]:
                best = (key, (c,))
    return best and best[1]


def radius(s, hosts, placed, head, cand, d):
    """R(C) de la règle 2 ; `head` : le corps, ou le plus lourd de la paire. None : corps hors de la sphère."""
    if hosts[head]:
        r = hill(cand, centre(s, hosts[head]))
        return r if d < r else None
    heavier = placed[:placed.index(head)]
    if not heavier:
        return INF
    x = max(heavier, key=lambda y: s[y][0] / dist(cand, s[y]) ** 2)
    r = hill(cand, s[x])
    return r if d < r else INF


def new(s, hosts, placed, n):
    b, cands, inside = s[n], [], set()
    by_head = {}
    for c in placed:
        if hosts[c] and len(hosts[c]) == 1 and is_pair_around(s, b, hosts[c][0], c):
            h = hosts[c][0]
            p = bary(s[h], s[c])
            r = radius(s, hosts, placed, h, p, dist(b, p))
            if r is None:
                continue
            inside |= {h, c}
            sep = dist(s[h], s[c])
            if h not in by_head or sep > by_head[h][0]:
                by_head[h] = (sep, r, p, (h, c))
    for _, r, p, name in by_head.values():
        cands.append(((r, -p[0] / dist(b, p) ** 2), name))
    for c in placed:
        if c not in inside and energy(b, s[c]) < 0:
            r = radius(s, hosts, placed, c, s[c], dist(b, s[c]))
            if r is not None:
                cands.append(((r, -s[c][0] / dist(b, s[c]) ** 2), (c,)))
    return min(cands)[1] if cands else None


def show(title, s, only=None):
    print(f"\n## {title}")
    o, w = solve(s, old), solve(s, new)
    for n in s:
        if only and n not in only:
            continue
        txt = []
        for h in (o[n], w[n]):
            if h:
                a, e = elements(s[n], centre(s, h))
                txt.append(f"{'+'.join(h):18s} a={a:.9e} m ({a/AU:.5f} au) e={e:.6f}")
            else:
                txt.append("rien")
        print(f"{n:10s} avant {txt[0]:62s} apres {txt[1]} {'' if o[n] == w[n] else '<<<'}")
    return w


def real():
    eph = json.loads((ROOT / "data/ephemeris/2026.json").read_text("utf8"))
    subs = json.loads((ROOT / "data/ephemeris-subsystems/2026.json").read_text("utf8"))
    gm = {}
    for b in json.loads((ROOT / "data/bodies/bodies.json").read_text("utf8"))["bodies"]:
        gm[b["horizons_id"]] = b["gm_m3_per_s2"]["value"]
    base = {b["horizons_id"]: b for b in eph["bodies"]}
    s = {}
    skip = {x["barycentre_horizons_id"] for x in subs["systems"]}
    raw = json.loads((ROOT / "data/bodies/subsystems.json").read_text("utf8"))

    def find(o):
        if isinstance(o, dict):
            if "horizons_id" in o and "gm_m3_per_s2" in o:
                gm.setdefault(o["horizons_id"], o["gm_m3_per_s2"]["value"])
            for v in o.values():
                find(v)
        elif isinstance(o, list):
            for v in o:
                find(v)
    find(raw)
    for x in subs["systems"]:
        gm[x["planet_horizons_id"]] = x["planet_effective_gm_m3_per_s2"]
    for i, b in base.items():
        if i not in skip:
            q = b["states"][0]
            s[b["name"]] = (gm[i], q[:3], q[3:])
    for b in subs["bodies"]:
        q, c = b["states"][0], base[b["system"]]["states"][0]
        w = [x + y for x, y in zip(q, c)]
        s[b["target"].split(" (")[0]] = (gm[b["horizons_id"]], w[:3], w[3:])
    assert eph["first_epoch_tdb_s"] == subs["first_epoch_tdb_s"] == T0_TDB_S
    return s


def with_star(s, a_au, gm=GMS, name="Etoile"):
    """Étoile circulaire, écliptique J2000 (84 381,448"), angles à 0."""
    e = math.radians(84381.448 / 3600)
    _, r, v = s["Sun"]
    w = math.sqrt((s["Sun"][0] + gm) / (a_au * AU))
    return {**s, name: (gm, [r[0] + a_au * AU, r[1], r[2]], [v[0], v[1] + w * math.cos(e), v[2] + w * math.sin(e)])}


def circ(c, gm, d, angle=0.0, v=None):
    v = math.sqrt((c[0] + gm) / d) if v is None else v
    ca, sa = math.cos(angle), math.sin(angle)
    return (gm, [c[1][0] + d * ca, c[1][1] + d * sa, 0.0], [c[2][0] - v * sa, c[2][1] + v * ca, 0.0])


if __name__ == "__main__":
    s = real()
    show("Système livré, sans étoile", s)
    t = with_star(s, 5.0)
    show("Étoile de 1 Msol à 5 au", t)
    for n in ("Ceres", "Saturn", "Jupiter"):
        if n in t:
            b = t[n]
            print(n, "Soleil", dist(b, t["Sun"]) / AU, energy(b, t["Sun"]), "Etoile", dist(b, t["Etoile"]) / AU,
                  energy(b, t["Etoile"]), "Hill etoile", hill(t["Etoile"], t["Sun"]) / AU)
    p = bary(t["Sun"], t["Etoile"])
    print("Saturne autour de la paire", [x for x in elements(t["Saturn"], p)][0] / AU, elements(t["Saturn"], p)[1])
    print("Io : E paire", energy(t["Io"], p), "E Jupiter", energy(t["Io"], t["Jupiter"]), "d", dist(t["Io"], t["Jupiter"]),
          "Hill Jupiter", hill(t["Jupiter"], centre(t, solve(t, new)["Jupiter"])))
    for a in (0.3, 1, 3, 5, 8, 15, 20, 40, 60, 100):
        for k in (0.2, 1, 5):
            u = with_star(s, a, k * GMS)
            o, w = solve(u, old), solve(u, new)
            ref = solve(s, new)
            moons = [n for n in s if ref[n] and ref[n] != ("Sun",)]
            bad = lambda h: sorted(n for n in moons if h[n] != ref[n])
            print(f"a={a} au, {k} Msol : lunes mal placees avant {len(bad(o))}, apres {bad(w)}")

    # Cas fabriqués : paire 1 + 1 Msol à 5 au, planète de 1,2668653e17 circulaire à 15 au du barycentre.
    v = math.sqrt(2 * GMS / (5 * AU)) / 2
    A, B = (GMS, [-2.5 * AU, 0, 0], [0, -v, 0]), (GMS, [2.5 * AU, 0, 0], [0, v, 0])
    P = circ(bary(A, B), 1.2668653e17, 15 * AU)
    R = hill(P, bary(A, B))
    print("\nR_Hill planete", R, "etats", P, "v etoiles", v)
    base = {"A": A, "B": B, "P": P}
    for f in (0.02, 0.5, 0.99, 1.01, 1.5):
        M = circ(P, 5.96e12, f * R, math.pi)
        show(f"lune à {f} R_H, côté paire", {**base, "M": M}, ("M",))
        print("  E planete", energy(M, P), "E paire", energy(M, bary(A, B)), M)
    # Étoile C lourde, paire serrée A-B autour d'elle, planète de C.
    C = (4 * GMS, [0.0] * 3, [0.0] * 3)
    q = circ(C, 2 * GMS, 50 * AU)
    w = math.sqrt(2 * GMS / (0.2 * AU)) / 2
    tr = {"C": C, "A": (GMS, [q[1][0] - .1 * AU, 0, 0], [0, q[2][1] - w, 0]),
          "B": (GMS, [q[1][0] + .1 * AU, 0, 0], [0, q[2][1] + w, 0]), "P": circ(C, 3.986e14, 10 * AU),
          "Q": circ(q, 3.986e14, 3 * AU, 1.0)}
    show("triple : P autour de C, Q autour de A+B", tr)
    # Planète déliée par la perte de masse de son étoile.
    d = dict(s)
    for k in (0.5, 0.49, 0.48, 0.47):
        d["Sun"] = (k * s["Sun"][0], *s["Sun"][1:])
        show(f"Soleil réduit à {k}", d, ("Earth", "Moon"))
    S = (0.48 * GMS, [0.0] * 3, [0.0] * 3)
    E = circ(S, 3.986e14, AU, 0, math.sqrt(GMS / AU))
    show("propre : étoile 0,48, planète déliée, lune", {"S": S, "E": E, "L": circ(E, 4.9e12, 3.844e8, math.pi)})
    print(E, circ(E, 4.9e12, 3.844e8, math.pi))
    # Petite lune de Pluton-Charon, avec l'étoile.
    pc = bary(t["Pluto"], t["Charon"])
    show("Petite lune à 48 694 km de Pluton-Charon", {**t, "N": tuple([1.0] + [
        [x + y for x, y in zip(pc[k + 1], z)] for k, z in enumerate(
            ([4.8694e7, 0, 0], [0, math.sqrt(pc[0] / 4.8694e7), 0]))])}, ("N",))
    # Supernova de la compagne : reste de 1,4 Msol, vitesses inchangées (sans impulsion).
    ref = solve(s, new)
    moons = [n for n in s if ref[n] and ref[n] != ("Sun",)]
    for a, m in ((5, 2), (5, 10), (10, 20), (30, 20)):
        u = with_star(s, a, m * GMS)
        u["Etoile"] = (1.4 * GMS, *u["Etoile"][1:])
        o, w = solve(u, old), solve(u, new)
        print(f"supernova {m} -> 1,4 Msol a {a} au : lunes mal placees avant",
              [n for n in moons if o[n] != ref[n]], "apres", [n for n in moons if w[n] != ref[n]],
              "| hote de la Terre", w["Earth"], "etoile", w["Etoile"])
    # Limite connue de la sphère de Hill d'un compagnon.
    A0 = (GMS, [0.0] * 3, [0.0] * 3)
    B0 = circ(A0, GMS, 5 * AU)
    for x in (1.0, 1.4, 1.6, 2.0, 2.4):
        show(f"planète à {x} au de A, entre A et B (5 au)", {"A": A0, "B": B0, "P": circ(A0, 3.986e14, x * AU)}, ("P",))
