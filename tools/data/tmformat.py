"""Fichier binaire `<année>.bin` des masses-tests (ADR-0019, point 2) : écriture, lecture, `dump` texte.

Tout en little-endian, IEEE 754 binary64 (module `struct`, aucun ordre natif). Disposition :

    0-7     magie `PANDTMSY`          64-127  réservé, zéros
    8-11    version de format u32 = 1  table   par objet 16 o : id u64, count u32 (>= 1), source u32
    12-15   0x01020304 (04 03 02 01)   états   56 o : t_tdb_s, x, y, z (m), vx, vy, vz (m/s)
    16-19   année i32
    20-23   nombre d'objets u32
    24-27   nombre d'états u32
    28-31   version de recette u32
    32-63   SHA-256 de tout ce qui suit l'octet 127

Le lecteur Rust (`crates/data/src/testmasses/binary.rs`) applique les mêmes règles ; le fichier de référence
`crates/data/tests/fixtures/testmasses-reference.bin` est testé des deux côtés.
"""

from __future__ import annotations

import hashlib
import math
import struct
from dataclasses import dataclass
from typing import Sequence

MAGIC = b"PANDTMSY"
FORMAT_VERSION = 1
ENDIAN_MARK = 0x01020304
HEADER_SIZE = 128
ENTRY_SIZE = 16
STATE_SIZE = 56
SECONDS_PER_DAY = 86400.0
MIDNIGHT_TDB_MOD_S = 43200.0  # t_tdb_s (depuis J2000, 12:00) d'un 00:00 TDB vaut 43200 modulo 86400

_HEAD = struct.Struct("<8sIIiIII32s64s")
_ENTRY = struct.Struct("<QII")
_STATE = struct.Struct("<7d")
assert (_HEAD.size, _ENTRY.size, _STATE.size) == (HEADER_SIZE, ENTRY_SIZE, STATE_SIZE)


class FormatError(ValueError):
    """Fichier `.bin` invalide ou états non écrivables."""


@dataclass(frozen=True)
class ObjectStates:
    id: int
    source: int
    states: tuple[tuple[float, ...], ...]  # (t_tdb_s, x, y, z, vx, vy, vz)


@dataclass(frozen=True)
class YearFile:
    year: int
    recipe_version: int
    payload_sha256: str  # hexadécimal, ce que dit l'en-tête
    objects: tuple[ObjectStates, ...]


def _check_objects(objects: Sequence[ObjectStates]) -> None:
    previous = -1
    for o in objects:
        if o.id <= previous or not 0 <= o.id < 1 << 64:
            raise FormatError(f"ids non strictement croissants ou hors u64 : {o.id}")
        previous = o.id
        if not o.states:
            raise FormatError(f"id {o.id} : aucun état")
        if not 0 <= o.source < 1 << 32:
            raise FormatError(f"id {o.id} : source hors u32")
        last = -math.inf
        for s in o.states:
            if len(s) != 7 or not all(math.isfinite(v) for v in s):
                raise FormatError(f"id {o.id} : état non fini ou de longueur {len(s)}")
            if not s[0] > last:
                raise FormatError(f"id {o.id} : temps non strictement croissants")
            if s[0] % SECONDS_PER_DAY != MIDNIGHT_TDB_MOD_S:
                raise FormatError(f"id {o.id} : t = {s[0]} n'est pas un 00:00 TDB")
            last = s[0]


def encode_year(year: int, recipe_version: int, objects: Sequence[ObjectStates]) -> bytes:
    """Octets du fichier d'une année ; déterministe (mêmes états, mêmes octets, même SHA-256)."""
    _check_objects(objects)
    body = bytearray()
    for o in objects:
        body += _ENTRY.pack(o.id, len(o.states), o.source)
    for o in objects:
        for s in o.states:
            body += _STATE.pack(*s)
    digest = hashlib.sha256(body).digest()
    states = sum(len(o.states) for o in objects)
    head = _HEAD.pack(MAGIC, FORMAT_VERSION, ENDIAN_MARK, year, len(objects), states, recipe_version, digest, bytes(64))
    return head + bytes(body)


def decode_year(data: bytes) -> YearFile:
    """Lecture avec toutes les validations propres au fichier (le Rust y ajoute celles qui exigent l'index)."""
    if len(data) < HEADER_SIZE:
        raise FormatError(f"{len(data)} octets, en-tête de {HEADER_SIZE} attendu")
    magic, version, mark, year, n_objects, n_states, recipe, digest, reserved = _HEAD.unpack_from(data)
    if magic != MAGIC:
        raise FormatError("magie incorrecte")
    if version != FORMAT_VERSION:
        raise FormatError(f"version de format {version}")
    if mark != ENDIAN_MARK:
        raise FormatError("ordre des octets")
    if any(reserved):
        raise FormatError("zone réservée non nulle")
    expected = HEADER_SIZE + n_objects * ENTRY_SIZE + n_states * STATE_SIZE
    if len(data) != expected:
        raise FormatError(f"{len(data)} octets, {expected} attendus")
    if hashlib.sha256(data[HEADER_SIZE:]).digest() != digest:
        raise FormatError("SHA-256 du contenu différent de l'en-tête")
    entries = [_ENTRY.unpack_from(data, HEADER_SIZE + i * ENTRY_SIZE) for i in range(n_objects)]
    if sum(e[1] for e in entries) != n_states:
        raise FormatError("nombre d'états différent de la somme de la table")
    offset = HEADER_SIZE + n_objects * ENTRY_SIZE
    objects = []
    for object_id, count, source in entries:
        states = tuple(_STATE.unpack_from(data, offset + k * STATE_SIZE) for k in range(count))
        offset += count * STATE_SIZE
        objects.append(ObjectStates(object_id, source, states))
    _check_objects(objects)
    return YearFile(year, recipe, digest.hex(), tuple(objects))


def pack_states(states: Sequence[Sequence[float]]) -> bytes:
    """Les 56 octets par état, tels qu'écrits dans le fichier (comparaison bit à bit)."""
    return b"".join(_STATE.pack(*s) for s in states)


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def dump_text(data: bytes, only_id: int | None = None) -> str:
    """Texte lisible d'un `.bin` (revue, ADR-0019) : en-tête, table, puis les états en `%.17g` (aller-retour exact)."""
    f = decode_year(data)
    lines = [
        f"magic PANDTMSY  format {FORMAT_VERSION}  year {f.year}  recipe {f.recipe_version}",
        f"objects {len(f.objects)}  states {sum(len(o.states) for o in f.objects)}  bytes {len(data)}",
        f"file_sha256 {sha256_hex(data)}",
        f"payload_sha256 {f.payload_sha256}",
    ]
    for o in f.objects:
        if only_id is not None and o.id != only_id:
            continue
        lines.append(f"object {o.id}  source {o.source}  states {len(o.states)}")
        lines += ["  " + " ".join(f"{v:.17g}" for v in s) for s in o.states]
    return "\n".join(lines) + "\n"
