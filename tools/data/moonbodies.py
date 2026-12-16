"""`data/bodies/subsystems.json` : les 18 corps ajoutés par E1.2 (Mars 499, 5 planètes au corps, 12 lunes), lot 0c.

Fichier frère de `data/bodies/bodies.json` (E1.1, inchangé) : le passage à 26 corps chargés est le lot 1a. Chaque grandeur
est `{ value, source, origin }` (`source` = `id` de `data/sources.json`, `origin` = d'où vient la valeur) ; GM, rayons,
zonaux, figure : `moonspec.py` (copie de constantes.md) ; GM de Mars et zonaux de la Terre : `header.440` ; pôles :
`pck00011.tpc` (`pck.py`). Aucune valeur de mémoire.
"""

from __future__ import annotations

import json
from decimal import Decimal
from pathlib import Path

from . import bodies as bodies_mod
from . import moonfold, moons, pck
from .moonspec import (
    EARTH_SHAPE_KM, EXTRAS, GALILEAN_FIGURE, MARS_GM_DISPLAY_KM3, PLUTO_J2, SHAPES_KM, SYSTEMS, ZONALS,
    Extra, Member, System, gm_si,
)

FORMAT = "pandora-bodies-subsystems"
VERSION = 1
BODIES_PATH = Path("data") / "bodies" / "subsystems.json"
CONST = "docs/physics/constantes.md § Corps d'E1.2"
SYSTEM_BARYCENTRE_IDS = {s.barycentre: s for s in SYSTEMS}
# Corps dont le fichier ne porte que le pôle et W (lot 3g, orientation-corps.md § 3) : id Horizons, nom, numéro NAIF.
ORIENTATION_ONLY = (("10", "Sun", 10), ("1;", "Ceres", 2000001), ("2;", "Pallas", 2000002), ("4;", "Vesta", 2000004))
MARS_INCLUDED_MOONS = ("401", "402")
E11_BY_HORIZONS = {b.horizons_id: b for b in bodies_mod.BODIES}

SOURCE_KEYS = (
    "jpl-horizons", "jpl-planetary-phys-par", "jpl-satellite-phys-par", "de440-header", "naif-pck00011",
    "naif-jup365", "naif-sat441", "naif-ura182", "naif-nep098", "naif-plu060", "naif-mar099",
    "hgm008", "mgnp180u",
)


def _km_to_m(km: str) -> float:
    return float(Decimal(km) * Decimal(1000))


def _value(value: float, source: int, origin: str) -> dict:
    return {"value": value, "source": source, "origin": origin}


def _pure(text: str) -> float:
    return float(Decimal(text))


def _system_of(member: Member) -> System:
    for system in SYSTEMS:
        if system.planet is member or member in system.members:
            return system
    raise KeyError(member.horizons_id)


def _gm_entry(member: Member, system: System, constants: dict, src: dict) -> dict:
    if member is system.planet and system.barycentre_state:  # Mars : GM dynamique GM4 de DE440 (constantes.md, m1)
        origin = (f"header.440 GM4 (au^3/j^2) converti en SI ; {CONST} (Mars dynamique : Phobos et Deimos replies, "
                  f"etat initial = etat DE441 du barycentre 4, w_P' = 0, lunes-et-aplatissement.md 4.1)")
        return _value(bodies_mod.to_si(constants["GM4"]), src["de440-header"], origin)
    ephemeris = system.gm_key.removeprefix("naif-").upper()
    origin = f"{CONST}, GM de {ephemeris} (km^3/s^2 x 1e9, une conversion decimale exacte) : {member.gm_km3}"
    return _value(gm_si(member.gm_km3), src[system.gm_key], origin)


def _radius_entry(member: Member, src: dict) -> dict:
    if member.radius_km is not None:
        origin = (f"{CONST} § Formes et rayons ; JPL SSD Planetary Satellite Physical Parameters "
                  f"(https://ssd.jpl.nasa.gov/sats/phys_par/), rayon moyen {member.radius_km} km")
        return _value(_km_to_m(member.radius_km), src[member.radius_key], origin)
    e11 = next(b for b in bodies_mod.BODIES if b.name == member.name)  # même rayon que le corps d'E1.1
    return _value(e11.radius_km * 1000.0, src[e11.radius_key], "rayon d'E1.1 repris : " + e11.radius_origin)


def _zonal(hid: str, src: dict) -> dict | None:
    if hid == "999":
        return {"r_ref_m": None, "j2": _value(_pure(PLUTO_J2), src["naif-plu060"], f"{CONST} (J902 = 0, PLU060)"),
                "j4": None}
    if hid not in ZONALS:
        return None
    r_ref, j2, j4, key = ZONALS[hid]
    where = f"{CONST} § Zonaux et rayons de reference ({key.removeprefix('naif-').upper()} : RADIUS, J2, J4)"
    return {
        "r_ref_m": _value(_km_to_m(r_ref), src[key], where + f" : R_ref = {r_ref} km"),
        "j2": _value(_pure(j2), src[key], where + f" : J2 = {j2}"),
        "j4": None if j4 is None else _value(_pure(j4), src[key], where + f" : J4 = {j4}"),
    }


def _shape(hid: str, src: dict) -> dict | None:
    if hid not in SHAPES_KM:
        return None
    eq, po = SHAPES_KM[hid]
    origin = f"{CONST} § Formes et rayons ; pck00011.tpc BODY{hid}_RADII (niveau 1 bar pour les geantes) : {eq} / {po} km"
    return {"equatorial_m": _value(_km_to_m(eq), src["naif-pck00011"], origin),
            "polar_m": _value(_km_to_m(po), src["naif-pck00011"], origin)}


def _figure(hid: str, src: dict) -> dict | None:
    if hid not in GALILEAN_FIGURE:
        return None
    r_s, j2_s, c22_s = GALILEAN_FIGURE[hid]
    where = f"{CONST} § Figure des Galileennes (JUP365 S#RADEQ, J2_s, C22_s)"
    return {"r_s_m": _value(_km_to_m(r_s), src["naif-jup365"], where),
            "j2_s": _value(_pure(j2_s), src["naif-jup365"], where),
            "c22_s": _value(_pure(c22_s), src["naif-jup365"], where)}


def _pole(variables: dict, naif_id: int, barycentre: int | None, src: dict) -> dict:
    entry = pck.pole(variables, naif_id, barycentre)
    entry["source"] = src["naif-pck00011"]
    entry["origin"] = ("pck00011.tpc (Archinal et al. 2018, IAU 2015) BODY%d_POLE_RA/DEC et BODY%d_NUT_PREC_ANGLES ; "
                       "T en siecles juliens TDB depuis J2000, angles en degres" % (naif_id, barycentre or 0))
    return entry


def _orientation_only(horizons_id: str, name: str, naif_id: int, variables: dict, src: dict) -> dict:
    entry = pck.pole(variables, naif_id, None)
    entry["source"] = src["naif-pck00011"]
    entry["origin"] = (f"pck00011.tpc (Archinal et al. 2018, IAU 2015) BODY{naif_id}_POLE_RA/DEC et BODY{naif_id}_PM, sans terme de "
                       "nutation ; T en siecles juliens TDB depuis J2000, W en degres et jours TDB ; "
                       "docs/physics/orientation-corps.md § 3")
    return {"horizons_id": horizons_id, "name": name, "pole": entry}


def _body(member: Member, system: System, constants: dict, variables: dict, src: dict) -> dict:
    hid = member.horizons_id
    entry = {
        "id": member.object_id, "name": member.name, "category": member.category, "horizons_id": hid,
        "system_barycentre_horizons_id": system.barycentre, "centre": system.centre,
        "gm_m3_per_s2": _gm_entry(member, system, constants, src), "radius_m": _radius_entry(member, src),
        "zonal": _zonal(hid, src), "shape": _shape(hid, src), "figure": _figure(hid, src),
        "pole": _pole(variables, int(hid), int(system.barycentre), src),
    }
    if system.barycentre_state:
        entry["gm_display_m3_per_s2"] = _value(
            gm_si(MARS_GM_DISPLAY_KM3), src["naif-mar099"], f"{CONST} (Mars affichage, MAR099) : {MARS_GM_DISPLAY_KM3}")
    return entry


def _system_entry(system: System, src: dict, mars_gm: float, epoch_states: dict | None) -> dict:
    gms = moons.system_gms(system, mars_gm)
    mu_eff = gms[system.planet.horizons_id]
    for f in system.folded:
        mu_eff += gms[f.horizons_id]
    mu_system = mu_eff
    for m in system.members:
        mu_system += gms[m.horizons_id]
    key = src[system.gm_key]
    name = system.gm_key.removeprefix("naif-").upper()
    derived_key = src["de440-header"] if system.barycentre_state else key  # Mars : GM4 de DE440 (m1)

    def lunes(items) -> list:
        return [{"horizons_id": f.horizons_id, "gm_m3_per_s2": _value(gm_si(f.gm_km3), key, f"{CONST}, {name} : {f.gm_km3}")}
                for f in items]

    doc = {
        "barycentre_horizons_id": system.barycentre, "name": system.name, "centre": system.centre,
        "planet_horizons_id": system.planet.horizons_id, "member_horizons_ids": [m.horizons_id for m in system.members],
        "folded": lunes(system.folded), "omitted": lunes(system.omitted),
        "planet_effective_gm_m3_per_s2": _value(mu_eff, derived_key, "Derived : mu_P + somme des repliees (ordre NAIF croissant)"),
        "system_gm_m3_per_s2": _value(mu_system, derived_key, "Derived : mu_P' + somme des membres (ordre NAIF croissant)"),
    }
    if system.mu_system_km3 is not None:
        doc["system_gm_reference_m3_per_s2"] = _value(
            gm_si(system.mu_system_km3), key, f"{CONST} : systeme simule {system.mu_system_km3} km^3/s^2 (controle)")
    if system.barycentre_state:
        doc["gm_included_moons"] = {
            "horizons_ids": list(MARS_INCLUDED_MOONS), "source": derived_key,
            "origin": ("header.440 GM4 est le GM du systeme de Mars : Phobos et Deimos y sont compris et ne sont pas simules a part ; "
                       f"{CONST} (Mars dynamique : Phobos et Deimos replies)")}
    if system.folded:
        _add_fold(doc, system, epoch_states, key)
    return doc


def _add_fold(doc: dict, system: System, epoch_states: dict | None, key: int) -> None:
    """`a_f`, condition, `ΔJ_n` figés au 2026-01-01 (constantes.md § Lunes repliées) ; états `w` de `500@b` à cette date."""
    if epoch_states is None:
        raise ValueError(f"états du JD {moonfold.EPOCH_JD_TDB} requis pour le système {system.name}")
    result = moonfold.fold_constants(system, epoch_states)
    where = (f"calcul de moonfold.py sur les etats Horizons 500@{system.barycentre} du 2026-01-01 00:00 TDB (JD 2461041,5) ; "
             f"{CONST} § Lunes repliees : a_f et dJ_n figes")
    doc["folded_epoch_jd_tdb"] = moonfold.EPOCH_JD_TDB
    doc["r_min_m"] = _value(result["r_min_m"], key, where + " ; r_min = distance du membre le plus proche")
    for entry, computed in zip(doc["folded"], result["folded"]):
        entry["w_minus_planet_m_and_m_per_s"] = computed["w_minus_planet"]
        entry["a_f_m"] = _value(computed["a_f_m"], key, where + " ; 1/a = 2/r - v^2/(mu_P + mu_f)")
        entry["a_over_r_min"] = computed["a_over_r_min"]
        entry["in_delta_j"] = computed["in_delta_j"]
        for field in ("delta_j2", "delta_j4"):
            entry[field] = None if computed[field] is None else _value(computed[field], key, where + f" ; {field}, R_ref = {ZONALS[system.planet.horizons_id][0]} km")
    doc["delta_j2"] = _value(result["delta_j2"], key, where + " ; somme des lunes retenues (a_f <= 0,5 r_min)")
    doc["delta_j4"] = _value(result["delta_j4"], key, where + " ; somme des lunes retenues (a_f <= 0,5 r_min)")


def _shape_pair(equatorial_km: str, polar_km: str, naif_id: str, src: dict) -> dict:
    origin = f"{CONST} § Formes et rayons ; pck00011.tpc BODY{naif_id}_RADII : {equatorial_km} / {polar_km} km"
    return {"equatorial_m": _value(_km_to_m(equatorial_km), src["naif-pck00011"], origin),
            "polar_m": _value(_km_to_m(polar_km), src["naif-pck00011"], origin)}


def _earth(constants: dict, variables: dict, src: dict) -> dict:
    where = "header.440 (RE, J2E, J4E), constantes.md § Zonaux et rayons de reference"
    return {
        "horizons_id": "399", "name": "Earth",
        "r_ref_m": _value(constants["RE"] * 1000.0, src["de440-header"], where + " : RE (km) x 1000"),
        "j2": _value(constants["J2E"], src["de440-header"], where + " : J2E"),
        "j4": _value(constants["J4E"], src["de440-header"], where + " : J4E"),
        "shape": _shape_pair(*EARTH_SHAPE_KM, "399", src),
        "pole": _pole(variables, 399, 3, src),
    }


def _extra(extra: Extra, variables: dict, src: dict) -> dict:
    key = src[extra.key]
    product = {"hgm008": "HgM008 (MESSENGER, Genova et al. 2019), ggmes_100v08_sha",
               "mgnp180u": "MGNP180U (Magellan, Konopliv et al. 1999), shgj180u.a01"}[extra.key]
    where = (f"{CONST} § Zonaux et rayons de reference : {product} ; R_ref = {extra.r_ref_km} km ; "
             f"C20 normalise = {extra.c20_normalized}, J2 = -sqrt(5) C20 (drapeau de normalisation = 1)")
    return {
        "horizons_id": extra.horizons_id, "name": extra.name,
        "r_ref_m": _value(_km_to_m(extra.r_ref_km), key, where),
        "j2": _value(_pure(extra.j2), key, where + f" : J2 = {extra.j2}"),
        "c20_normalized": _value(_pure(extra.c20_normalized), key, where),
        "shape": _shape_pair(*extra.shape_km, extra.horizons_id, src),
        "pole": _pole(variables, int(extra.horizons_id), int(extra.horizons_id) // 100, src),
    }


def resolve_sources(sources: list[dict]) -> dict:
    return {key: bodies_mod.resolve_source(sources, key) for key in SOURCE_KEYS}


def build_document(constants: dict, variables: dict, sources: list[dict], header_date: str, pck_date: str,
                   epoch_states: dict | None = None) -> dict:
    """Document `subsystems.json`. Une clé de source absente de `sources.json` lève `KeyError` (ENF-12, aucun repli).

    `epoch_states` : `w` (m, m/s) de chaque planète, membre et repliée au JD 2461041,5, requêtes `500@b`."""
    src = resolve_sources(sources)
    bodies = []
    for system in SYSTEMS:
        for member in (system.planet, *system.members):
            bodies.append(_body(member, system, constants, variables, src))
    bodies.sort(key=lambda b: b["id"])
    mars_gm = bodies_mod.to_si(constants["GM4"])
    mercury, venus = (_extra(e, variables, src) for e in EXTRAS)
    return {
        "format": FORMAT, "version": VERSION,
        "note": "Fichier frere de bodies.json (E1.1, inchange) : corps ajoutes par E1.2 ; le lot 1a charge les 26 corps",
        "extracted_utc": header_date, "pck_extracted_utc": pck_date,
        "gm_source_url": bodies_mod.HEADER_URL, "pck_source_url": pck.PCK_URL,
        "constants": {"au_m": bodies_mod.AU_M, "emrat": constants["EMRAT"], "denum": constants["DENUM"]},
        "systems": [_system_entry(s, src, mars_gm, epoch_states) for s in SYSTEMS],
        "earth": _earth(constants, variables, src),
        "mercury": mercury, "venus": venus,
        "moon": {"horizons_id": "301", "name": "Moon", "pole": _pole(variables, 301, 3, src)},
        "orientations": [_orientation_only(*o, variables, src) for o in ORIENTATION_ONLY],
        "bodies": bodies,
    }


def write_document(document: dict, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = ["{"]
    for key, value in document.items():
        if key not in ("bodies", "systems", "orientations"):
            lines.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    for key in ("orientations", "systems", "bodies"):
        lines.append(f"  {json.dumps(key)}: [")
        lines.append(",\n".join("    " + json.dumps(b, ensure_ascii=False) for b in document[key]))
        lines.append("  ]" + ("" if key == "bodies" else ","))
    lines.append("}")
    path.write_bytes(("\n".join(lines) + "\n").encode("utf-8"))  # LF, comme les fichiers versionnés
