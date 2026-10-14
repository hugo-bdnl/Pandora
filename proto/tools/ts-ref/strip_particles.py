#!/usr/bin/env python3
"""Retire le champ `particles` d'une scène de perf-prototype, au niveau des octets (spec 002 § 2.2).

Usage : python strip_particles.py <entrée> <sortie>
Aucune re-sérialisation : l'objet `"particles":{...}` (et la virgule qui le précède) est coupé
tel quel, tout le reste est conservé octet pour octet. Le contrôle d'équivalence est dans
check_scenes.py.
"""
import sys
from pathlib import Path

KEY = b',"particles":'


def object_end(data: bytes, start: int) -> int:
    """Indice après l'accolade fermante de l'objet JSON qui commence à data[start] == '{'."""
    assert data[start:start + 1] == b"{"
    depth, in_str, esc = 0, False, False
    for i in range(start, len(data)):
        c = data[i:i + 1]
        if in_str:
            if esc:
                esc = False
            elif c == b"\\":
                esc = True
            elif c == b'"':
                in_str = False
        elif c == b'"':
            in_str = True
        elif c == b"{":
            depth += 1
        elif c == b"}":
            depth -= 1
            if depth == 0:
                return i + 1
    raise ValueError("objet non terminé")


def strip(data: bytes) -> bytes:
    # Le champ de premier niveau précède `"provenance"` ; `provenance.particles` (description
    # du générateur, objet imbriqué) est conservé tel quel.
    i = data.find(KEY)
    prov = data.find(b',"provenance":')
    if i < 0 or prov < 0 or i > prov or data.count(KEY) != 2:
        raise ValueError("structure inattendue : `particles` de premier niveau avant `provenance`")
    j = object_end(data, i + len(KEY))
    return data[:i] + data[j:]


if __name__ == "__main__":
    src, dst = Path(sys.argv[1]), Path(sys.argv[2])
    out = strip(src.read_bytes())
    dst.write_bytes(out)
    print(f"{src.name}: {src.stat().st_size} -> {len(out)} octets")
