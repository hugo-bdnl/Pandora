"""Fichier binaire `stars.bin` du catalogue d'étoiles (ADR-0025, points 2 et 3) : écriture, lecture, `dump` texte, référence.

Tout en little-endian (module `struct`, jamais d'ordre natif). En-tête de 128 octets :

    0-7     magie `PANDSTAR`            32-63   SHA-256 de tout ce qui suit l'octet 127
    8-11    version de format u32 = 1   64-67   G limite f32
    12-15   0x01020304 (04 03 02 01)    68-71   nombre d'étoiles Gaia u32
    16-19   nombre d'étoiles u32        72-75   nombre d'étoiles Hipparcos u32
    20-23   version de recette u32      76-127  zéros
    24-31   époque f64, s TDB depuis J2000 (= STAR_EPOCH_TDB_S, J2016,0)

Enregistrement de 56 octets, trié par `v_mag` (f32) croissante, puis catalogue, puis identifiant :

    0-7 gaia_dr3_id u64 (0 = aucun)   16-31 ra_rad, dec_rad f64 (ICRS, J2016,0)   44-47 v_mag f32
    8-11 hip_id u32 (0 = aucun)       32-39 pm_ra_cosdec, pm_dec f32 (mas/an)      48-51 g_mag f32 (NaN = absente)
    12 catalogue u8 (1 Gaia, 2 Hip)   40-43 distance_pc f32                         52-55 indice de couleur f32 (NaN = absent)
    13 drapeaux u8   14 type de couleur u8 (0 aucune, 1 BP - RP, 2 B - V)   15 réservé

Le lecteur Rust (`pandora_data::stars`) applique les mêmes règles ; `crates/data/tests/fixtures/stars-reference.bin` est
testé des deux côtés.
"""

from __future__ import annotations

import hashlib
import json
import math
import struct
from typing import NamedTuple, Optional, Sequence

MAGIC = b"PANDSTAR"
FORMAT_VERSION = 1
ENDIAN_MARK = 0x01020304
HEADER_SIZE = 128
RECORD_SIZE = 56
RECIPE_VERSION = 2  # 2 : distances estimées en tranches de V, union des catalogues (catalogue-etoiles.md § 5.1)
STAR_EPOCH_TDB_S = 504_921_600.0  # J2016,0 = JD 2457389,0 (crates/data/src/stars.rs, catalogue-etoiles.md § 8)
G_LIMIT = 10.0

CATALOGUE_GAIA = 1
CATALOGUE_HIPPARCOS = 2
FLAG_COLOUR_ABSENT = 1
FLAG_COLOUR_OUT_OF_DOMAIN = 2
FLAG_DISTANCE_ESTIMATED = 4
FLAG_PM_ABSENT = 8
_FLAGS_MASK = 15
COLOUR_NONE = 0
COLOUR_BP_RP = 1
COLOUR_B_V = 2

_HEAD = struct.Struct("<8sIIIId32sfII52s")
_RECORD = struct.Struct("<QIBBBBddffffff")
assert (_HEAD.size, _RECORD.size) == (HEADER_SIZE, RECORD_SIZE)


class FormatError(ValueError):
    """Fichier `.bin` invalide ou étoiles non écrivables."""


class Star(NamedTuple):
    gaia_id: int
    hip_id: int
    catalogue: int
    flags: int
    colour_type: int
    ra_rad: float
    dec_rad: float
    pm_ra: float  # mas/an julien, mu_alpha cos(delta)
    pm_dec: float
    distance_pc: float
    v_mag: float
    g_mag: float  # NaN = absente
    colour: float  # NaN = absent


class StarFile(NamedTuple):
    stars: tuple[Star, ...]
    recipe_version: int
    payload_sha256: str
    g_limit: float
    gaia_count: int
    hip_count: int


def f32(value: float) -> float:
    """Arrondi à binary32 (valeur stockée dans le fichier)."""
    return struct.unpack("<f", struct.pack("<f", value))[0]


def identifier(star: Star) -> int:
    return star.gaia_id if star.catalogue == CATALOGUE_GAIA else star.hip_id


def sort_key(star: Star) -> tuple[float, int, int]:
    return (f32(star.v_mag), star.catalogue, identifier(star))


def sort_stars(stars: Sequence[Star]) -> list[Star]:
    return sorted(stars, key=sort_key)


def _check_star(index: int, s: Star) -> None:
    where = f"étoile {index}"
    if s.catalogue not in (CATALOGUE_GAIA, CATALOGUE_HIPPARCOS):
        raise FormatError(f"{where} : catalogue {s.catalogue} inconnu")
    if not 0 <= s.gaia_id < 1 << 64 or not 0 <= s.hip_id < 1 << 32:
        raise FormatError(f"{where} : identifiant hors domaine")
    if (s.gaia_id if s.catalogue == CATALOGUE_GAIA else s.hip_id) == 0:
        raise FormatError(f"{where} : identifiant du catalogue d'origine absent")
    if not 0 <= s.flags <= _FLAGS_MASK:
        raise FormatError(f"{where} : drapeaux {s.flags}")
    if s.colour_type not in (COLOUR_NONE, COLOUR_BP_RP, COLOUR_B_V):
        raise FormatError(f"{where} : type de couleur {s.colour_type}")
    if not all(math.isfinite(v) for v in (s.ra_rad, s.dec_rad, s.pm_ra, s.pm_dec, s.distance_pc, s.v_mag)):
        raise FormatError(f"{where} : valeur non finie")
    if not (0.0 <= s.ra_rad < 2.0 * math.pi and -math.pi / 2 <= s.dec_rad <= math.pi / 2):
        raise FormatError(f"{where} : ra/dec hors domaine")
    if not s.distance_pc > 0.0:
        raise FormatError(f"{where} : distance non positive")
    for name, value in (("g_mag", s.g_mag), ("colour", s.colour)):
        if math.isinf(value):
            raise FormatError(f"{where} : {name} infinie")
    if (s.colour_type == COLOUR_NONE) != math.isnan(s.colour):
        raise FormatError(f"{where} : type de couleur et indice incohérents")


def _check_stars(stars: Sequence[Star]) -> None:
    previous: Optional[tuple[float, int, int]] = None
    for i, s in enumerate(stars):
        _check_star(i, s)
        key = sort_key(s)
        if previous is not None and not previous < key:
            raise FormatError(f"étoile {i} : tri par (v_mag, catalogue, identifiant) non respecté")
        previous = key


def _pack_record(s: Star) -> bytes:
    return _RECORD.pack(s.gaia_id, s.hip_id, s.catalogue, s.flags, s.colour_type, 0, s.ra_rad, s.dec_rad,
                        s.pm_ra, s.pm_dec, s.distance_pc, s.v_mag, s.g_mag, s.colour)


def encode(stars: Sequence[Star], recipe_version: int = RECIPE_VERSION, g_limit: float = G_LIMIT) -> bytes:
    """Octets du fichier ; déterministe (mêmes étoiles, mêmes octets, même SHA-256). Refuse un tri faux."""
    _check_stars(stars)
    body = b"".join(_pack_record(s) for s in stars)
    gaia = sum(1 for s in stars if s.catalogue == CATALOGUE_GAIA)
    head = _HEAD.pack(MAGIC, FORMAT_VERSION, ENDIAN_MARK, len(stars), recipe_version, STAR_EPOCH_TDB_S,
                      hashlib.sha256(body).digest(), g_limit, gaia, len(stars) - gaia, bytes(52))
    return head + body


def decode(data: bytes) -> StarFile:
    """Lecture avec toutes les validations propres au fichier."""
    if len(data) < HEADER_SIZE:
        raise FormatError(f"{len(data)} octets, en-tête de {HEADER_SIZE} attendu")
    magic, version, mark, count, recipe, epoch, digest, g_limit, gaia, hip, reserved = _HEAD.unpack_from(data)
    if magic != MAGIC:
        raise FormatError("magie incorrecte")
    if version != FORMAT_VERSION:
        raise FormatError(f"version de format {version}")
    if mark != ENDIAN_MARK:
        raise FormatError("ordre des octets")
    if epoch != STAR_EPOCH_TDB_S:
        raise FormatError(f"époque {epoch}, {STAR_EPOCH_TDB_S} attendue")
    if any(reserved):
        raise FormatError("zone réservée non nulle")
    if len(data) != HEADER_SIZE + count * RECORD_SIZE:
        raise FormatError(f"{len(data)} octets, {HEADER_SIZE + count * RECORD_SIZE} attendus")
    if hashlib.sha256(data[HEADER_SIZE:]).digest() != digest:
        raise FormatError("SHA-256 du contenu différent de l'en-tête")
    stars = tuple(Star(g, h, c, fl, ct, ra, dec, pa, pd, dist, v, gm, col)
                  for g, h, c, fl, ct, _r, ra, dec, pa, pd, dist, v, gm, col in _RECORD.iter_unpack(data[HEADER_SIZE:]))
    if sum(1 for s in stars if s.catalogue == CATALOGUE_GAIA) != gaia or count - gaia != hip:
        raise FormatError("comptes Gaia / Hipparcos de l'en-tête différents du contenu")
    _check_stars(stars)
    return StarFile(stars, recipe, digest.hex(), g_limit, gaia, hip)


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def bits64(value: float) -> str:
    return "0x%016x" % struct.unpack("<Q", struct.pack("<d", value))[0]


def bits32(value: float) -> str:
    return "0x%08x" % struct.unpack("<I", struct.pack("<f", value))[0]


def bits_of(s: Star) -> tuple:
    """Motifs binaires de tous les champs (comparaison exacte, NaN et -0,0 compris)."""
    return (s.gaia_id, s.hip_id, s.catalogue, s.flags, s.colour_type, bits64(s.ra_rad), bits64(s.dec_rad),
            *(bits32(v) for v in (s.pm_ra, s.pm_dec, s.distance_pc, s.v_mag, s.g_mag, s.colour)))


def dump_text(data: bytes, limit: Optional[int] = None, hip_id: Optional[int] = None, gaia_id: Optional[int] = None) -> str:
    """Texte lisible d'un `stars.bin` (revue) : en-tête puis les enregistrements, f64 en `%.17g`, f32 en `%.9g`."""
    f = decode(data)
    lines = [
        f"magic PANDSTAR  format {FORMAT_VERSION}  recipe {f.recipe_version}  epoch_tdb_s {STAR_EPOCH_TDB_S!r}",
        f"stars {len(f.stars)}  gaia {f.gaia_count}  hipparcos {f.hip_count}  g_limit {f.g_limit:g}  bytes {len(data)}",
        f"file_sha256 {sha256_hex(data)}",
        f"payload_sha256 {f.payload_sha256}",
        "star_id gaia_dr3_id hip_id catalogue flags colour_type ra_rad dec_rad pm_ra pm_dec distance_pc v_mag g_mag colour",
    ]
    shown = 0
    for rank, s in enumerate(f.stars, start=1):
        if (hip_id is not None and s.hip_id != hip_id) or (gaia_id is not None and s.gaia_id != gaia_id):
            continue
        if limit is not None and shown >= limit:
            break
        shown += 1
        lines.append(f"{rank} {s.gaia_id} {s.hip_id} {s.catalogue} {s.flags} {s.colour_type} {s.ra_rad:.17g} {s.dec_rad:.17g} "
                     + " ".join(f"{v:.9g}" for v in (s.pm_ra, s.pm_dec, s.distance_pc, s.v_mag, s.g_mag, s.colour)))
    return "\n".join(lines) + "\n"


def _reference_star(gaia_id: int, hip_id: int, catalogue: int, flags: int, colour_type: int, ra: float, dec: float,
                    pm_ra: float, pm_dec: float, distance: float, v: float, g: float, colour: float) -> Star:
    return Star(gaia_id, hip_id, catalogue, flags, colour_type, ra, dec, f32(pm_ra), f32(pm_dec), f32(distance), f32(v),
                f32(g), f32(colour))


_NAN = math.nan
# Valeurs de parité de format, pas des mesures : elles piègent une lecture inexacte (identifiants aux bornes de u64 et u32,
# zéro négatif, plus grand f32 fini, plus petit dénormalisé f32, NaN, ra juste sous 2 pi, delta aux pôles, V à égalité).
REFERENCE_STARS = tuple(sort_stars([
    _reference_star(0, 32349, 2, 0, COLOUR_B_V, 1.7703636, -0.2917, -546.01, -1223.08, 2.637, -1.44, _NAN, 0.009),
    _reference_star(0, 30438, 2, FLAG_PM_ABSENT, COLOUR_B_V, 1.6753, -0.9197, -0.0, 0.0, 95.9, -0.62, _NAN, 0.164),
    _reference_star(1000000000000000001, 0, 1, FLAG_COLOUR_ABSENT | FLAG_DISTANCE_ESTIMATED, COLOUR_NONE, 4.7, 0.5,
                    1.0, -1.0, 250.5, 3.0, 3.0, _NAN),
    _reference_star(2**64 - 1, 0, 1, FLAG_COLOUR_OUT_OF_DOMAIN, COLOUR_BP_RP, 6.283185307179586 - 1e-12, math.pi / 2,
                    3.4028234663852886e38, -3.4028234663852886e38, 1.4012984643248171e-45, 8.2, 8.19, 5.0),
    _reference_star(4472832130942575872, 0, 1, 0, COLOUR_BP_RP, 4.7030, 0.0819, -798.58, 10328.12, 1.8282, 8.19 + 0.2, 8.19, 2.84),
    _reference_star(0, 2**32 - 1, 2, FLAG_DISTANCE_ESTIMATED, COLOUR_B_V, 0.0, -math.pi / 2, 12.5, -7.25, 1.0e5, 8.2, _NAN, -0.4),
    _reference_star(6000000000000000001, 0, 1, FLAG_COLOUR_ABSENT | FLAG_PM_ABSENT, COLOUR_NONE, 0.1, -0.1, 0.0, 0.0, 33.3, 9.7, 9.7, _NAN),
    _reference_star(3, 0, 1, 15, COLOUR_BP_RP, 3.0, 1.0, 0.5, 0.25, 10.0, 9.7, 9.7, -0.5),
    _reference_star(0, 7, 2, 0, COLOUR_B_V, 2.0, 0.3, 100.0, -100.0, 20.0, 9.7, _NAN, 1.9),
    _reference_star(9000000000000000000, 0, 1, 0, COLOUR_BP_RP, 5.0, -0.7, -3.5, 4.5, 400.0, 10.0, 10.0, 0.82),
]))
REFERENCE_RECIPE_VERSION = 1


def reference_bytes() -> bytes:
    return encode(REFERENCE_STARS, REFERENCE_RECIPE_VERSION, G_LIMIT)


def reference_expected_text() -> str:
    """Valeurs attendues par le test Rust : chaque flottant en motif binaire `0x…` (aller-retour exact)."""
    data = reference_bytes()
    document = {
        "recipe_version": REFERENCE_RECIPE_VERSION,
        "epoch_tdb_s_bits": bits64(STAR_EPOCH_TDB_S),
        "g_limit_bits": bits32(G_LIMIT),
        "file_sha256": sha256_hex(data),
        "payload_sha256": sha256_hex(data[HEADER_SIZE:]),
        "total_bytes": len(data),
        "gaia_count": sum(1 for s in REFERENCE_STARS if s.catalogue == CATALOGUE_GAIA),
        "hip_count": sum(1 for s in REFERENCE_STARS if s.catalogue == CATALOGUE_HIPPARCOS),
        "stars": [
            {"star_id": rank, "gaia_dr3_id": s.gaia_id, "hip_id": s.hip_id, "catalogue": s.catalogue, "flags": s.flags,
             "colour_type": s.colour_type, "ra_rad_bits": bits64(s.ra_rad), "dec_rad_bits": bits64(s.dec_rad),
             "pm_ra_bits": bits32(s.pm_ra), "pm_dec_bits": bits32(s.pm_dec), "distance_pc_bits": bits32(s.distance_pc),
             "v_mag_bits": bits32(s.v_mag), "g_mag_bits": bits32(s.g_mag), "colour_bits": bits32(s.colour)}
            for rank, s in enumerate(REFERENCE_STARS, start=1)
        ],
    }
    return json.dumps(document, indent=1) + "\n"
