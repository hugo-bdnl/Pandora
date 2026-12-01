"""Données statiques du lot 0c (E1.2) : sous-systèmes, GM, rayons, zonaux, figure des Galiléennes.

Aucune valeur de mémoire : chaque nombre est copié, avec tous ses chiffres, de `docs/physics/constantes.md`
§ « Corps d'E1.2 : planètes au corps, lunes, aplatissement » (sources [JUP365], [SAT441], [URA182], [NEP098], [PLU060],
[MAR099], [PCK11], [SATS], consultées le 2026-11-23) ; les GM sont en km^3 s^-2 comme dans le document, convertis en
m^3 s^-2 par une multiplication décimale exacte puis un seul arrondi (`gm_si`). La recette d'extraction (centres,
membres, repliées) est celle de `docs/physics/validation.md` § « Extraction Horizons des sous-systèmes ».
Un test relit le tableau de constantes.md et compare (tools/data/tests/test_moons.py).
"""

from __future__ import annotations

from dataclasses import dataclass
from decimal import Decimal
from typing import Optional


def gm_si(km3_per_s2: str) -> float:
    """GM en m^3 s^-2 depuis la chaîne décimale de constantes.md (km^3 s^-2) : exact en décimal, arrondi une fois."""
    return float(Decimal(km3_per_s2) * Decimal(10**9))


@dataclass(frozen=True)
class Member:
    horizons_id: str
    name: str
    object_id: int
    category: str
    gm_km3: str
    radius_km: Optional[str]  # rayon moyen [SATS] pour une lune ; None pour une planète (rayon repris d'E1.1)
    radius_key: str  # clé de data/sources.json


@dataclass(frozen=True)
class Folded:
    horizons_id: str
    gm_km3: str


@dataclass(frozen=True)
class System:
    barycentre: str  # numéro NAIF du barycentre de système : « 5 » pour CENTER='500@5'
    name: str
    planet: Member
    members: tuple[Member, ...]  # lunes membres, ordre des numéros NAIF croissants
    folded: tuple[Folded, ...]  # lunes repliées dans la planète effective, ordre NAIF croissant
    omitted: tuple[Folded, ...]  # lunes abandonnées (GM pour les lunes omises, lot 1a) ; hors de `mu_S`
    gm_key: str  # source des GM (clé de sources.json)
    mu_system_km3: Optional[str]  # « Système simulé » de constantes.md (contrôle de la somme)
    mu_system_tolerance: float  # écart relatif admis entre la somme calculée et la valeur du document
    barycentre_state: bool = False  # Mars : Phobos et Deimos replies, l'etat de la planete effective est celui du barycentre (w_P' = 0, § 4.1) : rien n'est stocke

    @property
    def centre(self) -> str:
        return f"500@{self.barycentre}"


SATS = "jpl-satellite-phys-par"
PLAN = "jpl-planetary-phys-par"


def _moon(hid: str, name: str, oid: int, gm: str, radius: str) -> Member:
    return Member(hid, name, oid, "moon", gm, radius, SATS)


def _planet(hid: str, name: str, oid: int, gm: str, category: str = "planet") -> Member:
    return Member(hid, name, oid, category, gm, None, PLAN)


# Identifiants d'objet : les planètes reprennent ceux des barycentres d'E1.1 (5 à 10, le barycentre devient le corps) ;
# les lunes prennent 14 à 25 dans l'ordre de la spec 004 (Io, Europe, Ganymède, Callisto, Titan, Miranda, Ariel, Umbriel,
# Titania, Obéron, Triton, Charon). Choix de 0c, à confirmer par le lot 1a.
SYSTEMS: tuple[System, ...] = (
    System(
        "5", "Jupiter", _planet("599", "Jupiter", 6, "126686531.9003704"),
        (
            _moon("501", "Io", 14, "5959.915466180539", "1821.49"),
            _moon("502", "Europa", 15, "3202.712099607295", "1560.80"),
            _moon("503", "Ganymede", 16, "9887.832752719638", "2631.20"),
            _moon("504", "Callisto", 17, "7179.283402579837", "2410.30"),
        ),
        (Folded("505", "0.1645634534798259"), Folded("514", "0.030148"), Folded("515", "0.000139"),
         Folded("516", "0.002501")),
        (), "naif-jup365", "126712761.8414429", 1e-12,
    ),
    System(
        "6", "Saturn", _planet("699", "Saturn", 7, "37931206.23436167"),
        (_moon("606", "Titan", 18, "8978.137095521046", "2574.76"),),
        (Folded("601", "2.503488768152587"), Folded("602", "7.210366688598896"), Folded("603", "41.21352885489587"),
         Folded("604", "73.11607172482067"), Folded("605", "153.9417519146563"),
         Folded("612", "0.0004757419551776972")),
        (Folded("607", "0.3704913747932265"), Folded("608", "120.5151060137642"), Folded("609", "0.5547860052791678")),
        "naif-sat441", "37940462.35714", 1e-10,  # « 3,794046235714 × 10⁷ (calcul) » : 13 chiffres
    ),
    System(
        "7", "Uranus", _planet("799", "Uranus", 8, "5793950.610340896"),
        (
            _moon("701", "Ariel", 20, "83.43074677282458", "578.9"),
            _moon("702", "Umbriel", 21, "85.40300422326412", "584.7"),
            _moon("703", "Titania", 22, "222.8006351879754", "788.9"),
            _moon("704", "Oberon", 23, "214.2098399407347", "761.4"),
            _moon("705", "Miranda", 19, "4.105527241181560", "235.8"),
        ),
        (Folded("715", "0.1275"),), (), "naif-ura182", "5794560.687594262", 1e-11,  # GM de Puck à 4 chiffres
    ),
    System(
        "8", "Neptune", _planet("899", "Neptune", 9, "6835099.968446816"),
        (_moon("801", "Triton", 24, "1428.495462910464", "1352.60"),),
        (Folded("803", "0.008530281246540886"), Folded("804", "0.02358873197992170"),
         Folded("805", "0.1167318403814998"), Folded("806", "0.1898985039060690"),
         Folded("807", "0.2548437405693583"), Folded("808", "2.583422379120727")),
        (), "naif-nep098", "6836531.640925204", 1e-12,
    ),
    System(
        "9", "Pluto", _planet("999", "Pluto", 10, "869.3261226311508", "dwarf_planet"),
        (_moon("901", "Charon", 25, "106.1011388236118", "606.0"),),
        (),
        (Folded("902", "1.496e-3"), Folded("903", "2.008e-3"), Folded("904", "6.04e-5"), Folded("905", "4.05e-5")),
        "naif-plu060", "975.4272615", 1e-9,  # « 975,4272615 (calcul) » : 10 chiffres
    ),
    # Mars : GM dynamique `GM4` de DE440 lu dans header.440 (constantes.md : Phobos et Déimos repliés, reflet < 1 m) ;
    # GM d'affichage [MAR099] ci-dessous. Phobos et Déimos sont repliés (lunes-et-aplatissement.md § 2) : l'état de la planète
    # effective est celui du barycentre DE441 `4` (§ 4.1, `w_P' = 0`), sans le vecteur 499 de Horizons (reflet de Phobos).
    System("4", "Mars", _planet("499", "Mars", 5, "42828.37485735626"), (), (), (), "naif-mar099", None, 0.0, True),
)

MARS_GM_DISPLAY_KM3 = "42828.37485735626"  # [MAR099], constantes.md (« Mars (affichage) »)

# Zonaux non normalisés avec le rayon de référence de la même éphéméride (constantes.md § « Zonaux et rayons de
# référence »). Clé : numéro NAIF de la planète -> (R_ref km, J2, J4 ou None, clé de source).
ZONALS: dict[str, tuple[str, str, Optional[str], str]] = {
    "599": ("71492", "1.46965063e-2", "-5.866085e-4", "naif-jup365"),
    "699": ("60330", "1.629061510215236e-2", "-9.351185734877162e-4", "naif-sat441"),
    "799": ("25559", "3.508966976546036e-3", "-3.579347133056984e-5", "naif-ura182"),
    "899": ("24764", "3.536205996177839e-3", "-3.595236402334314e-5", "naif-nep098"),
    "499": ("3396.0", "1.956608633534895e-3", None, "naif-mar099"),
}
# Pluton : J902 = 0 [PLU060], pas de rayon de référence dans le document.
PLUTO_J2 = "0"

# Ellipsoïdes de révolution [PCK11] (BODY*_RADII), équatorial / polaire en km (constantes.md § « Formes et rayons »).
SHAPES_KM: dict[str, tuple[str, str]] = {
    "499": ("3396.19", "3376.20"), "599": ("71492", "66854"), "699": ("60268", "54364"),
    "799": ("25559", "24973"), "899": ("24764", "24341"), "999": ("1188.3", "1188.3"),
}

# Figure des Galiléennes [JUP365] (constantes.md § « Figure des Galiléennes ») : R_s km, J2_s, C22_s.
GALILEAN_FIGURE: dict[str, tuple[str, str, str]] = {
    "501": ("1829.4", "1.8236e-3", "5.497e-4"),
    "502": ("1562.6", "4.389e-4", "1.324e-4"),
    "503": ("2631.2", "1.335e-4", "4.0e-5"),
    "504": ("2410.3", "3.66e-5", "1.0e-5"),
}

@dataclass(frozen=True)
class Extra:
    """Planète d'E1.1 dont E1.2 ajoute J2, R_ref, forme et pôle (Mercure, Vénus : D104)."""

    horizons_id: str
    name: str
    r_ref_km: str  # rayon de référence du modèle de gravité (pas le rayon de forme)
    j2: str  # J2 = -sqrt(5) C20 normalisé, valeur de constantes.md
    c20_normalized: str
    key: str  # clé de data/sources.json
    shape_km: tuple[str, str]  # équatorial, polaire [PCK11]


# constantes.md § Zonaux et rayons de référence (Mercure [HGM008], Vénus [MGN180]) et § Formes et rayons.
EXTRAS = (
    Extra("199", "Mercury", "2440.0", "5.029142693e-5", "-2.2491009859417e-5", "hgm008", ("2440.53", "2438.26")),
    Extra("299", "Venus", "6051.0", "4.404435325e-6", "-1.96972335776e-6", "mgnp180u", ("6051.8", "6051.8")),
)
EARTH_SHAPE_KM = ("6378.1366", "6356.7519")  # [PCK11] BODY399_RADII, constantes.md § Formes et rayons

MOON_COUNT = 12
EXTRACTED_NAIF_IDS = ("399",)  # Terre : pôle (précession) et zonaux de header.440, seuls « non nouveaux » inclus


def all_requests() -> list[tuple[str, str, str]]:
    """(COMMAND, CENTER, rôle) dans l'ordre d'extraction : par système, planète, membres, puis repliées."""
    out = []
    for system in SYSTEMS:
        if not system.barycentre_state:  # Mars : l'etat est celui du barycentre DE441, aucune requete 500@4
            out.append((system.planet.horizons_id, system.centre, "member"))
        out += [(m.horizons_id, system.centre, "member") for m in system.members]
        out += [(f.horizons_id, system.centre, "folded") for f in system.folded]
    return out
