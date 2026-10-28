import json
import struct
import unittest
from pathlib import Path

from .. import make_tm_reference as ref
from .. import tmformat
from ..tmformat import FormatError, ObjectStates

FIXTURES = Path(__file__).resolve().parents[3] / "crates" / "data" / "tests" / "fixtures"


def _obj(object_id: int = 1, times: tuple[float, ...] = (43200.0,), source: int = 1) -> ObjectStates:
    return ObjectStates(object_id, source, tuple((t, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0) for t in times))


class EncodeDecodeTests(unittest.TestCase):
    def test_header_layout_is_the_one_of_adr_0019(self) -> None:
        data = tmformat.encode_year(2029, 7, [_obj(1048576, (43200.0, 129600.0)), _obj(1048577)])
        self.assertEqual(data[:8], b"PANDTMSY")
        self.assertEqual(data[8:16], bytes([1, 0, 0, 0, 4, 3, 2, 1]))  # version 1, 0x01020304 en little-endian
        self.assertEqual(struct.unpack_from("<iIII", data, 16), (2029, 2, 3, 7))
        self.assertEqual(data[32:64], tmformat.hashlib.sha256(data[128:]).digest())
        self.assertEqual(data[64:128], bytes(64))
        self.assertEqual(struct.unpack_from("<QII", data, 128), (1048576, 2, 1))
        self.assertEqual(len(data), 128 + 2 * 16 + 3 * 56)

    def test_roundtrip_is_exact_and_deterministic(self) -> None:
        a = tmformat.encode_year(2000, 1, ref.REFERENCE_OBJECTS)
        self.assertEqual(a, tmformat.encode_year(2000, 1, ref.REFERENCE_OBJECTS))
        decoded = tmformat.decode_year(a)
        self.assertEqual(decoded.objects, ref.REFERENCE_OBJECTS)
        self.assertEqual(struct.pack("<d", decoded.objects[0].states[0][2]), struct.pack("<d", -0.0))

    def test_unwritable_states_are_refused(self) -> None:
        for objects in (
            [_obj(2), _obj(1)],  # ids décroissants
            [_obj(1), _obj(1)],  # ids en double
            [ObjectStates(1, 1, ())],  # aucun état
            [_obj(1, (129600.0, 43200.0))],  # temps décroissants
            [_obj(1, (43200.0, 43200.0))],  # temps égaux
            [_obj(1, (0.0,))],  # pas un 00:00 TDB
            [ObjectStates(1, 1, ((43200.0, float("nan"), 0, 0, 0, 0, 0),))],
            [ObjectStates(1, 1, ((43200.0, float("inf"), 0, 0, 0, 0, 0),))],
        ):
            with self.assertRaises(FormatError, msg=str(objects)):
                tmformat.encode_year(2000, 1, objects)

    def test_every_corruption_of_a_file_is_detected(self) -> None:
        good = tmformat.encode_year(2000, 1, ref.REFERENCE_OBJECTS)

        def patched(offset: int, value: bytes) -> bytes:
            return good[:offset] + value + good[offset + len(value):]

        for what, data in {
            "magie": patched(0, b"PANDTMSX"),
            "version": patched(8, struct.pack("<I", 2)),
            "endianness": patched(12, struct.pack(">I", 0x01020304)),
            "reserve": patched(100, b"\x01"),
            "sha": patched(32, bytes(32)),
            "contenu": patched(len(good) - 1, bytes([good[-1] ^ 1])),
            "tronque": good[:-1],
            "trop long": good + b"\x00",
            "en-tete tronque": good[:100],
        }.items():
            with self.assertRaises(FormatError, msg=what):
                tmformat.decode_year(data)

    def test_dump_is_text_with_header_table_and_round_trip_values(self) -> None:
        text = tmformat.dump_text(tmformat.encode_year(2000, 1, ref.REFERENCE_OBJECTS))
        self.assertIn("year 2000", text)
        self.assertIn("object 1048576  source 1  states 3", text)
        self.assertIn("1.0000000000000002", text)
        only = tmformat.dump_text(tmformat.encode_year(2000, 1, ref.REFERENCE_OBJECTS), only_id=1048577)
        self.assertNotIn("1048576", only)


class ReferenceFileTests(unittest.TestCase):
    """Même octets que le test Rust `testmasses_binary.rs` : le fichier versionné est celui que produit le script."""

    def test_committed_reference_is_what_the_script_produces(self) -> None:
        self.assertEqual((FIXTURES / "testmasses-reference.bin").read_bytes(), ref.reference_bytes())
        committed = (FIXTURES / "testmasses-reference.expected.json").read_bytes().decode("utf-8")
        self.assertEqual(committed, ref.expected_text())

    def test_decoding_the_committed_bytes_gives_the_expected_values(self) -> None:
        data = (FIXTURES / "testmasses-reference.bin").read_bytes()
        expected = json.loads((FIXTURES / "testmasses-reference.expected.json").read_text(encoding="utf-8"))
        decoded = tmformat.decode_year(data)
        self.assertEqual((decoded.year, decoded.recipe_version), (expected["year"], expected["recipe_version"]))
        self.assertEqual(tmformat.sha256_hex(data), expected["file_sha256"])
        self.assertEqual(decoded.payload_sha256, expected["payload_sha256"])
        got = [
            {"id": o.id, "source": o.source, "states": [[ref.bits(v) for v in s] for s in o.states]}
            for o in decoded.objects
        ]
        self.assertEqual(got, expected["objects"])


if __name__ == "__main__":
    unittest.main()
