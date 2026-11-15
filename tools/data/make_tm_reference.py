"""Fichier de référence commun Python / Rust du format `.bin` des masses-tests (ADR-0019, risque « dérive du format »).

    python tools/data/make_tm_reference.py [--root .]

Écrit `crates/data/tests/fixtures/testmasses-reference.bin` et `testmasses-reference.expected.json` (valeurs attendues,
chaque flottant en motif binaire `0x…` pour un aller-retour exact sans dépendre de l'analyse décimale). Le test Python
(`tests/test_tmformat.py`) vérifie que les deux fichiers versionnés sont ceux que ce script produit ; le test Rust
(`crates/data/tests/testmasses_binary.rs`) lit les mêmes octets et compare aux mêmes valeurs.
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    from data import tmformat  # type: ignore[no-redef]
else:
    from . import tmformat

YEAR = 2000
RECIPE_VERSION = 1
SUBNORMAL = 5e-324
# t_tdb_s : 00:00 TDB du 2000-01-01 (-43200) puis des jours suivants. Valeurs choisies pour piéger une lecture inexacte :
# zéro négatif, plus petit dénormalisé, plus grand fini, 1 + epsilon, nombres sans représentation décimale courte.
REFERENCE_OBJECTS = (
    tmformat.ObjectStates(
        1048576, 1,
        (
            (-43200.0, 1.0000000000000002, -0.0, SUBNORMAL, 0.1, -1.7976931348623157e308, 3.141592653589793),
            (43200.0, -1.4959787070000000e11, 2.2250738585072014e-308, 123456789.12345679, -29780.0, 1e-7, 6.0e-7),
            (129600.0, 0.30000000000000004, 1.0e22, -2.5e-9, 7.0, 8.0, 9.0),
        ),
    ),
    tmformat.ObjectStates(
        1048577, 2,
        ((-756043200.0, 1.0e8, 2.0e8, 3.0e8, -4.0, 5.0, -6.0),),
    ),
)


def bits(value: float) -> str:
    return "0x%016x" % struct.unpack("<Q", struct.pack("<d", value))[0]


def reference_bytes() -> bytes:
    return tmformat.encode_year(YEAR, RECIPE_VERSION, REFERENCE_OBJECTS)


def expected_document() -> dict:
    data = reference_bytes()
    return {
        "year": YEAR,
        "recipe_version": RECIPE_VERSION,
        "file_sha256": tmformat.sha256_hex(data),
        "payload_sha256": tmformat.sha256_hex(data[tmformat.HEADER_SIZE:]),
        "total_bytes": len(data),
        "objects": [
            {"id": o.id, "source": o.source, "states": [[bits(v) for v in s] for s in o.states]}
            for o in REFERENCE_OBJECTS
        ],
    }


def expected_text() -> str:
    return json.dumps(expected_document(), indent=1) + "\n"


def main(argv: list[str] | None = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".")
    root = Path(parser.parse_args(argv).root)
    out = root / "crates" / "data" / "tests" / "fixtures"
    out.mkdir(parents=True, exist_ok=True)
    (out / "testmasses-reference.bin").write_bytes(reference_bytes())
    (out / "testmasses-reference.expected.json").write_text(expected_text(), encoding="utf-8", newline="\n")
    print(f"{out}: référence écrite ({len(reference_bytes())} octets)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
