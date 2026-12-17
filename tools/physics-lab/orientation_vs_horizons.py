"""D136 (lot 3g d'E1.2) : modèle d'orientation IAU (pck00011.tpc) contre JPL Horizons, et taille des termes périodiques.

Le modèle est celui de docs/physics/orientation-corps.md. Référence : table OBSERVER d'Horizons (quantité 14, point sous
l'observateur : subsolaire si l'observateur est le centre du Soleil ; quantité 32, pôle ICRF, qui contient l'angle du pôle de
la quantité 17) ; la direction corps -> observateur vient des VECTEURS d'Horizons (temps de lumière seul), donc seul le modèle
d'orientation est testé. ATTENTION : hors Terre, Lune, Cérès et Vesta, Horizons utilise les mêmes éléments IAU : il contrôle le
calcul (convention, époque, unités), pas la vérité des éléments.
Usage : python -I tools/physics-lab/orientation_vs_horizons.py [selftest|horizons|sanity|earth|terms|cases ...] (défaut : tout)
Bibliothèque standard seulement ; réponses gardées dans <temp>/pandora-orientation.
"""
import hashlib
import math
import os
import re
import sys
import tempfile
import urllib.parse
import urllib.request

PCK_URL = "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc"
API = "https://ssd.jpl.nasa.gov/api/horizons.api"
CACHE = os.path.join(tempfile.gettempdir(), "pandora-orientation")
DAY_S, CY_D, J2000 = 86400.0, 36525.0, 2451545.0
D2R = math.pi / 180.0

BODIES = {
    "sun": 10, "mercury": 199, "venus": 299, "earth": 399, "mars": 499, "jupiter": 599, "saturn": 699, "uranus": 799,
    "neptune": 899, "pluto": 999, "moon": 301, "io": 501, "europa": 502, "ganymede": 503, "callisto": 504, "titan": 606,
    "triton": 801, "charon": 901, "miranda": 705, "ariel": 701, "umbriel": 702, "titania": 703, "oberon": 704,
    "ceres": 2000001, "pallas": 2000002, "vesta": 2000004,
}
PRIMARY = {301: 399, 501: 599, 502: 599, 503: 599, 504: 599, 606: 699, 801: 899, 901: 999, 701: 799, 702: 799, 703: 799,
           704: 799, 705: 799}


def fetch(url):
    os.makedirs(CACHE, exist_ok=True)
    path = os.path.join(CACHE, hashlib.sha256(url.encode()).hexdigest()[:24])
    if not os.path.exists(path):
        with urllib.request.urlopen(url, timeout=120) as r:
            data = r.read()
        with open(path, "wb") as f:
            f.write(data)
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read()


def load_pck():
    """Mots-clés numériques des blocs de données ; le texte libre (anciennes valeurs) est ignoré."""
    text = "\n".join(re.findall(r"\\begindata(.*?)(?:\\begintext|\Z)", fetch(PCK_URL), re.S))
    out = {}
    for key, value in re.findall(r"(BODY\w+)\s*=\s*(\([^)]*\)|\S+)", text):
        try:
            out[key] = [float(x.replace("D", "e")) for x in value.strip("()").replace(",", " ").split()]
        except ValueError:
            continue
    return out


def elements(pck, naif):
    """(alpha, delta, W, angles [(phase, taux/siècle, acc.)], termes RA, DEC, PM) du corps."""
    system = str(naif)[0] if naif < 1000 and naif != 10 else "none"
    raw = pck.get(f"BODY{system}_NUT_PREC_ANGLES", [])
    step = 3 if system == "4" else 2  # BODY4_MAX_PHASE_DEGREE = 2
    angles = [(raw[i:i + step] + [0.0])[:3] for i in range(0, len(raw), step)]
    poly = [pck[f"BODY{naif}_{k}"] for k in ("POLE_RA", "POLE_DEC", "PM")]
    terms = [[(i, a) for i, a in enumerate(pck.get(f"BODY{naif}_NUT_PREC_{k}", [])) if a] for k in ("RA", "DEC", "PM")]
    return (*poly, angles, *terms)


def angles_deg(el, jd_tdb, periodic=True, secular=True):
    """(alpha0, delta0, W) en degrés à `jd_tdb`."""
    ra, dec, pm, ang, t_ra, t_dec, t_pm = el
    d = jd_tdb - J2000
    t = d / CY_D
    poly = lambda c, x: c[0] + c[1] * x + c[2] * x * x
    a, b = (poly(ra, t), poly(dec, t)) if secular else (ra[0], dec[0])
    w = poly(pm, d)
    if periodic:
        th = [poly(c, t) * D2R for c in ang]
        a += sum(k * math.sin(th[i]) for i, k in t_ra)
        b += sum(k * math.cos(th[i]) for i, k in t_dec)
        w += sum(k * math.sin(th[i]) for i, k in t_pm)
    return a, b, w


def rot(axis, deg):
    c, s = math.cos(deg * D2R), math.sin(deg * D2R)
    return [[1, 0, 0], [0, c, -s], [0, s, c]] if axis == "x" else [[c, -s, 0], [s, c, 0], [0, 0, 1]]


def mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def body_to_icrf(abw):
    """Colonnes : x (équateur, longitude 0), y (longitude 90 E), z (pôle nord) dans l'ICRF."""
    a, d, w = abw
    return mul(mul(rot("z", a + 90.0), rot("x", 90.0 - d)), rot("z", w % 360.0))


def lonlat(m, v):
    """Longitude est et latitude planétocentrique (degrés) de la direction ICRF `v`."""
    b = [sum(m[k][i] * v[k] for k in range(3)) for i in range(3)]
    return math.atan2(b[1], b[0]) / D2R % 360.0, math.atan2(b[2], math.hypot(b[0], b[1])) / D2R


def wrap(x):
    return (x + 180.0) % 360.0 - 180.0


def sep_deg(u, v):
    c = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    return math.atan2(math.sqrt(sum(x * x for x in c)), sum(x * y for x, y in zip(u, v))) / D2R


def pole(a, d):
    return [math.cos(d * D2R) * math.cos(a * D2R), math.cos(d * D2R) * math.sin(a * D2R), math.sin(d * D2R)]


def query(**kw):
    q = dict(format="text", OBJ_DATA="NO", CSV_FORMAT="YES", **{k: f"'{v}'" for k, v in kw.items()})
    text = fetch(API + "?" + urllib.parse.urlencode(q))
    if "$$SOE" not in text:
        raise SystemExit(f"Horizons : {kw}\n{text[:800]}")
    return text, [[c.strip() for c in line.split(",")] for line in text.split("$$SOE")[1].split("$$EOE")[0].strip().splitlines()]


def command(naif):
    return str(naif) if naif < 1000 else f"{naif - 2000000};"


def horizons_case(naif, center, jd):
    """Un cas : référence Horizons (est positif, latitude planétocentrique) et direction corps -> observateur."""
    common = dict(COMMAND=command(naif), CENTER=f"500@{center}", TLIST=f"{jd!r}")
    text, rows = query(EPHEM_TYPE="OBSERVER", TIME_TYPE="TT", QUANTITIES="14,32", ANG_FORMAT="DEG",
                       EXTRA_PREC="YES", **common)
    r = rows[0]
    head = re.search(r"Target pole/equ\s*:\s*(.*?)\s*\{(\w+)-longitude positive", text)
    if not head or "n.a." in r[3:7]:
        return None
    sign = 1.0 if head[2] == "East" else -1.0
    radii = [float(x) for x in re.findall(r"[\d.]+", re.search(r"Target radii\s*:\s*([^{]*)km", text)[1])]
    f2 = (radii[2] / radii[0]) ** 2 if len(radii) == 3 else 1.0
    centric = lambda lat: math.atan(f2 * math.tan(lat * D2R)) / D2R
    _, vec = query(EPHEM_TYPE="VECTORS", TIME_TYPE="TDB", REF_PLANE="FRAME", REF_SYSTEM="ICRF", VEC_TABLE="2",
                   VEC_CORR="LT", OUT_UNITS="KM-S", **common)
    v = [-float(x) for x in vec[0][2:5]]
    tau_s = math.sqrt(sum(x * x for x in v)) / 299792.458
    return dict(model=head[1], jd_body=jd - tau_s / DAY_S, dir=v, lon=sign * float(r[3]) % 360.0,
                lat=centric(float(r[4])), pole=(float(r[5]), float(r[6])))


def compare(pck, names, jds):
    print("| corps | centre | JD (TT) | modèle Horizons | écart pôle (deg) | écart longitude (deg) | écart latitude (deg) |")
    print("|---|---|---|---|---|---|---|")
    for name in names:
        naif = BODIES[name]
        for jd in jds:
            center = PRIMARY.get(naif, 10 if naif != 10 else 399)
            c = horizons_case(naif, center, jd)
            if c is None:
                print(f"| {name} | {center} | {jd} | aucun modèle d'orientation | | | |")
                continue
            m = angles_deg(elements(pck, naif), c["jd_body"])
            lon, lat = lonlat(body_to_icrf(m), c["dir"])
            print(f"| {name} | {center} | {jd} | {c['model']} | {sep_deg(pole(m[0], m[1]), pole(*c['pole'])):.5f} | "
                  f"{wrap(lon - c['lon']):+.5f} | {lat - c['lat']:+.5f} |")


def rotation_angle(m, n):
    """Angle (degrés) de la rotation qui sépare deux orientations."""
    tr = sum(m[i][j] * n[i][j] for i in range(3) for j in range(3))
    return math.acos(max(-1.0, min(1.0, (tr - 1.0) / 2.0))) / D2R


def terms(pck):
    """Écarts maximaux sur 1976-2076 si l'on coupe les termes périodiques, ou aussi les termes séculaires du pôle."""
    print("| corps | pôle sans périodiques | orientation sans périodiques | pôle constant J2000 | orientation, constantes seules |")
    print("|---|---|---|---|---|")
    n = 2003  # ~18 j, sans rapport simple avec les périodes des termes (27 j pour la Lune)
    for name, naif in BODIES.items():
        el = elements(pck, naif)
        worst = [0.0] * 4
        for k in range(n + 1):
            jd = 2442778.5 + CY_D * k / n  # 1976-01-01
            full, cut, const = angles_deg(el, jd), angles_deg(el, jd, False), angles_deg(el, jd, False, False)
            mats = [body_to_icrf(x) for x in (full, cut, const)]
            p = [[m[i][2] for i in range(3)] for m in mats]
            for i, v in enumerate((sep_deg(p[0], p[1]), rotation_angle(mats[0], mats[1]), sep_deg(p[0], p[2]),
                                   rotation_angle(mats[0], mats[2]))):
                worst[i] = max(worst[i], v)
        print(f"| {name} | " + " | ".join(f"{v:.4f}" for v in worst) + " |")


def sanity(pck):
    """Obliquité (pôle contre normale de l'orbite du barycentre) et longitude sous la planète des lunes synchrones."""
    jd = 2461223.0
    print("| planète | obliquité au 2026-07-01 (deg) |\n|---|---|")
    for name, bary in (("mercury", 1), ("venus", 2), ("earth", 3), ("mars", 4), ("jupiter", 5), ("saturn", 6),
                       ("uranus", 7), ("neptune", 8), ("pluto", 9)):
        _, rows = query(COMMAND=str(bary), CENTER="500@10", TLIST=f"{jd!r}", EPHEM_TYPE="VECTORS", TIME_TYPE="TDB",
                        REF_PLANE="FRAME", REF_SYSTEM="ICRF", VEC_TABLE="2", OUT_UNITS="KM-S")
        x = [float(v) for v in rows[0][2:8]]
        h = [x[1] * x[5] - x[2] * x[4], x[2] * x[3] - x[0] * x[5], x[0] * x[4] - x[1] * x[3]]
        m = angles_deg(elements(pck, BODIES[name]), jd)
        print(f"| {name} | {sep_deg(pole(m[0], m[1]), h):.2f} |")
    print("| lune | point sous la planète, modèle, 4 dates : lon E / lat (deg) |\n|---|---|")
    for name, naif in BODIES.items():
        if naif in PRIMARY:
            out = []
            for date in EPOCHS:
                c = horizons_case(naif, PRIMARY[naif], date)
                lon, lat = lonlat(body_to_icrf(angles_deg(elements(pck, naif), c["jd_body"])), c["dir"])
                out.append(f"{wrap(lon):+.2f} / {lat:+.2f}")
            print(f"| {name} | " + " ; ".join(out) + " |")


def earth_options(pck):
    """Terre : W de pck00011 contre W = ERA(UTC) - 90 - alpha0 (IERS 2010 éq. 5.14, UT1 ~ UTC), contre ITRF93."""
    dat = {2442961.0: 15, 2451545.0: 32, 2461223.0: 37}  # TAI - UTC (naif0012.tls) ; inconnu en 2076
    print("| JD (TT) | écart longitude, pck00011 (deg) | écart longitude, ERA(UTC) (deg) |\n|---|---|---|")
    for jd, leap in dat.items():
        c = horizons_case(399, 10, jd)
        a, d, w = angles_deg(elements(pck, 399), c["jd_body"])
        tu = c["jd_body"] - J2000 - (leap + 32.184) / DAY_S
        era = 360.0 * ((0.7790572732640 + 0.00273781191135448 * tu + tu % 1.0) % 1.0)
        errs = [wrap(lonlat(body_to_icrf((a, d, x)), c["dir"])[0] - c["lon"]) for x in (w, era - 90.0 - a)]
        print(f"| {jd} | {errs[0]:+.4f} | {errs[1]:+.4f} |")


def selftest(pck):
    """Contrôles sans réseau autre que le noyau : convention, valeurs lues, sens de rotation."""
    earth = elements(pck, 399)
    assert earth[2] == [190.147, 360.9856235, 0.0]
    assert elements(pck, 2000002)[0][0] == 33.0  # Pallas est bien dans pck00011
    m = body_to_icrf((0.0, 90.0, 0.0))  # nœud à alpha + 90 : le méridien 0 regarde +Y ICRF
    assert abs(m[1][0] - 1.0) < 1e-15 and abs(m[2][2] - 1.0) < 1e-15
    m = body_to_icrf(angles_deg(elements(pck, 699), J2000))
    assert sep_deg([m[i][2] for i in range(3)], pole(40.589, 83.537)) < 1e-12
    print("selftest OK")


def cases(pck):
    """Cas de TOL-80 : entrée (instant au corps, direction ICRF), référence Horizons, valeur du modèle."""
    print("| cas | t au corps (s TDB) | direction ICRF unitaire | Horizons lon E, lat centrique | pôle Horizons | modèle lon E, lat | pôle modèle |")
    print("|---|---|---|---|---|---|---|")
    for name, center, jd in CASES:
        naif = BODIES[name]
        c = horizons_case(naif, center, jd)
        m = angles_deg(elements(pck, naif), c["jd_body"])
        lon, lat = lonlat(body_to_icrf(m), c["dir"])
        r = math.sqrt(sum(x * x for x in c["dir"]))
        print(f"| {name} vu de {center}, JD {jd} | {(c['jd_body'] - J2000) * DAY_S:.3f} | "
              + ", ".join(f"{x / r:+.9f}" for x in c["dir"]) + f" | {c['lon']:.5f}, {c['lat']:+.5f} | "
              f"{c['pole'][0]:.5f}, {c['pole'][1]:+.5f} | {lon:.5f}, {lat:+.5f} | {m[0] % 360:.5f}, {m[1]:+.5f} |")


CASES = [("earth", 10, 2461223.0), ("earth", 10, 2442961.0), ("moon", 399, 2461223.0), ("mars", 10, 2479486.0),
         ("jupiter", 10, 2461223.0), ("saturn", 10, 2461223.0), ("uranus", 10, 2461223.0), ("io", 599, 2461223.0),
         ("titan", 699, 2461223.0), ("miranda", 799, 2479486.0), ("triton", 899, 2442961.0), ("neptune", 10, 2479486.0)]
EPOCHS = (2442961.0, 2451545.0, 2461223.0, 2479486.0)  # 1976-07-01, J2000, 2026-07-01, 2076-07-01 (12 h TT)

if __name__ == "__main__":
    args = sys.argv[1:] or ["selftest", "horizons", "sanity", "earth", "terms", "cases"]
    kernel = load_pck()
    if "selftest" in args:
        selftest(kernel)
    if "horizons" in args:
        compare(kernel, BODIES, EPOCHS)
    if "sanity" in args:
        sanity(kernel)
    if "earth" in args:
        earth_options(kernel)
    if "terms" in args:
        terms(kernel)
    if "cases" in args:
        cases(kernel)
