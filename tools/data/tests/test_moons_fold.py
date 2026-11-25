"""Lot 0c, suivi de revue : `a_f` et `ΔJ_n` figés, Mars, Mercure et Vénus, régression contre B0, manifeste. Sans réseau."""

import hashlib
import json
import math
import re
import tempfile
import unittest
from pathlib import Path

from .. import moonbodies, moonfold, moons, moonspec
from ..horizons import Client
from .test_moons import HEADER_CONSTANTS, PCK_SAMPLE_FULL, SOURCES, ServerBySystem, circular_states

ROOT = Path(__file__).resolve().parents[3]
SUPERSCRIPTS = str.maketrans("⁰¹²³⁴⁵⁶⁷⁸⁹⁻", "0123456789-")


def system(barycentre: str) -> moonspec.System:
    return next(s for s in moonspec.SYSTEMS if s.barycentre == barycentre)


class FoldTests(unittest.TestCase):
    def test_a_f_of_a_circular_orbit_is_its_radius_and_dj_follow_the_formulas(self) -> None:
        jupiter = system("5")
        result = moonfold.fold_constants(jupiter, circular_states())
        mu_p = moonspec.gm_si(jupiter.planet.gm_km3)
        for k, (f, out) in enumerate(zip(jupiter.folded, result["folded"])):
            self.assertAlmostEqual(out["a_f_m"], 0.9e8 * (k + 1), delta=1e-3)
            self.assertEqual(out["in_delta_j"], out["a_f_m"] <= 0.5 * result["r_min_m"])
        self.assertEqual(result["r_min_m"], 4.0e8)
        kept = [(moonspec.gm_si(f.gm_km3), o["a_f_m"]) for f, o in zip(jupiter.folded, result["folded"]) if o["in_delta_j"]]
        self.assertEqual([o["in_delta_j"] for o in result["folded"]], [True, True, False, False])  # a_f <= 2e8, radii 0.9e8 k m
        r_ref = 71492.0e3
        self.assertAlmostEqual(result["delta_j2"], sum(m / (2 * mu_p) * (a / r_ref) ** 2 for m, a in kept), places=20)
        self.assertAlmostEqual(result["delta_j4"], -sum(3 * m / (8 * mu_p) * (a / r_ref) ** 4 for m, a in kept), places=20)

    def test_a_system_without_folded_moons_has_no_fold_constants(self) -> None:
        self.assertIsNone(moonfold.fold_constants(system("9"), circular_states()))
        self.assertIsNone(moonfold.fold_constants(system("4"), circular_states()))

    def test_the_document_carries_the_frozen_constants_with_epoch_and_relative_state(self) -> None:
        doc = moonbodies.build_document(HEADER_CONSTANTS, PCK_SAMPLE_FULL, SOURCES, "2026-11-25", "2026-11-25",
                                        circular_states())
        jupiter = next(s for s in doc["systems"] if s["name"] == "Jupiter")
        self.assertEqual(jupiter["folded_epoch_jd_tdb"], 2461041.5)
        first = jupiter["folded"][0]
        self.assertEqual(first["w_minus_planet_m_and_m_per_s"][1], 0.9e8)
        self.assertTrue(first["a_f_m"]["source"] > 0 and first["a_f_m"]["origin"])
        self.assertIsNone(jupiter["folded"][3]["delta_j2"])
        self.assertEqual(jupiter["delta_j2"]["value"], first["delta_j2"]["value"] + jupiter["folded"][1]["delta_j2"]["value"])
        with self.assertRaises(ValueError):
            moonbodies.build_document(HEADER_CONSTANTS, PCK_SAMPLE_FULL, SOURCES, "2026-11-25", "2026-11-25")

    def test_mars_derived_gms_carry_the_de440_source(self) -> None:
        doc = moonbodies.build_document(HEADER_CONSTANTS, PCK_SAMPLE_FULL, SOURCES, "2026-11-25", "2026-11-25",
                                        circular_states())
        mars = next(s for s in doc["systems"] if s["name"] == "Mars")
        de440 = next(s["id"] for s in SOURCES if s["key"] == "de440-header")
        self.assertEqual(mars["planet_effective_gm_m3_per_s2"]["source"], de440)
        self.assertEqual(mars["system_gm_m3_per_s2"]["source"], de440)
        jup = next(s for s in doc["systems"] if s["name"] == "Jupiter")
        self.assertEqual(jup["system_gm_m3_per_s2"]["source"], next(s["id"] for s in SOURCES if s["key"] == "naif-jup365"))

    def test_mercury_venus_moon_blocks(self) -> None:
        doc = moonbodies.build_document(HEADER_CONSTANTS, PCK_SAMPLE_FULL, SOURCES, "2026-11-25", "2026-11-25",
                                        circular_states())
        for name, r_ref, shape in (("mercury", 2440000.0, (2440530.0, 2438260.0)), ("venus", 6051000.0, (6051800.0, 6051800.0))):
            block = doc[name]
            self.assertEqual(block["r_ref_m"]["value"], r_ref)
            self.assertEqual((block["shape"]["equatorial_m"]["value"], block["shape"]["polar_m"]["value"]), shape)
            c20 = block["c20_normalized"]["value"]
            self.assertAlmostEqual(block["j2"]["value"], -math.sqrt(5.0) * c20, delta=2e-9 * block["j2"]["value"])
            self.assertTrue(block["pole"]["source"] > 0)
        self.assertEqual(doc["moon"]["horizons_id"], "301")
        self.assertEqual(doc["earth"]["shape"]["polar_m"]["value"], 6356751.9)


class DocumentTableTests(unittest.TestCase):
    """Données versionnées contre le tableau de constantes.md § « Lunes repliées : a_f et ΔJ_n figés »."""

    def test_a_f_within_one_metre_and_dj_within_the_displayed_digits(self) -> None:
        data = json.loads((ROOT / "data" / "bodies" / "subsystems.json").read_text(encoding="utf-8"))
        text = (ROOT / "docs" / "physics" / "constantes.md").read_text(encoding="utf-8")
        section = text.split("### Lunes repliées : `a_f`")[1].split("### Zonaux")[0]
        folded = {f["horizons_id"]: f for s in data["systems"] for f in s["folded"] if "a_f_m" in f}
        checked = 0
        for line in section.splitlines():
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            match = re.search(r"\((\d{3})\)", cells[1]) if len(cells) > 6 else None
            if match is None:
                continue
            f = folded[match.group(1)]
            self.assertLessEqual(abs(f["a_f_m"]["value"] / 1000.0 - float(cells[2].replace(" ", "").replace(",", "."))), 1.0e-3,
                                 match.group(1))
            self.assertEqual(f["in_delta_j"], cells[4].startswith("oui"), match.group(1))
            if f["in_delta_j"]:
                for key, cell in (("delta_j2", cells[5]), ("delta_j4", cells[6])):
                    self.assertLessEqual(abs(f[key]["value"] - displayed(cell)[0]), displayed(cell)[1], (match.group(1), key))
            checked += 1
        self.assertEqual(checked, 17)
        sums = {s["name"]: s for s in data["systems"] if "delta_j2" in s}
        for name, j2, j4 in (("Jupiter", "4,242965 × 10⁻⁹", "−2,054061 × 10⁻⁸"), ("Saturn", "2,075180 × 10⁻⁴", "−1,023813 × 10⁻²"),
                             ("Neptune", "4,566850 × 10⁻⁶", "−7,392250 × 10⁻⁵"), ("Uranus", None, None)):
            if j2 is None:
                self.assertEqual((sums[name]["delta_j2"]["value"], sums[name]["delta_j4"]["value"]), (0.0, 0.0))
                continue
            for key, cell in (("delta_j2", j2), ("delta_j4", j4)):
                self.assertLessEqual(abs(sums[name][key]["value"] - displayed(cell)[0]), displayed(cell)[1], (name, key))


def displayed(cell: str) -> tuple[float, float]:
    """Valeur affichée `-1,234 × 10⁻⁵` et demi-unité de son dernier chiffre."""
    cell = cell.replace("*", "").replace("−", "-")
    mantissa, exponent = re.match(r"(-?[\d,]+) × 10([⁰¹²³⁴⁵⁶⁷⁸⁹⁻]+)", cell).groups()
    digits = len(mantissa.split(",")[1])
    scale = 10 ** int(exponent.translate(SUPERSCRIPTS))
    return float(mantissa.replace(",", ".")) * scale, 0.5 * 10 ** -digits * scale * (1 + 1e-9)


class B0RegressionTests(unittest.TestCase):
    """Référence indépendante : les états bruts `500@b` du banc B0 (JD 2461041,5), recentrés, égalent le nœud 0 de 2026.json."""

    def test_rho_from_the_b0_rows_equals_node_0_of_2026(self) -> None:
        b0 = json.loads((ROOT / "measurements" / "b0" / "data" / "horizons-500b.json").read_text(encoding="utf-8"))
        year = json.loads((ROOT / "data" / "ephemeris-subsystems" / "2026.json").read_text(encoding="utf-8"))
        stored = {b["horizons_id"]: b["states"][0] for b in year["bodies"]}
        checked = 0
        for sys_ in moonspec.SYSTEMS:
            if sys_.offset_only:
                continue
            raw = {**b0["systems"][sys_.barycentre]["members"], **b0["systems"][sys_.barycentre]["folded"]}
            series = {}
            for hid, entry in raw.items():
                row = next(r for r in entry["rows"] if r["jd_tdb"] == 2461041.5)
                series[hid] = moons.Series(hid, "", "", "", "", "", "", "", "", [row["state_m"]])
            rho = moons.system_states(sys_, series, moons.system_gms(sys_), 0)
            for hid, state in zip(moons.stored_ids(sys_), rho):
                self.assertEqual(state, stored[hid], hid)
                checked += 1
        self.assertEqual(checked, 17)
        mars = next(r for r in b0["systems"]["4"]["members"]["499"]["rows"] if r["jd_tdb"] == 2461041.5) if "4" in b0["systems"] else None
        if mars is not None:
            self.assertEqual(mars["state_m"], stored["499"])


class ManifestTests(unittest.TestCase):
    def test_manifest_has_input_hashes_and_the_year_headers_list_members(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, cache = Path(tmp) / "root", Path(tmp) / "cache"
            (root / "data" / "bodies").mkdir(parents=True)
            cache.mkdir()
            (root / "data" / "bodies" / "subsystems.json").write_bytes(b"{}")
            (cache / "header.440").write_bytes(b"h")
            (cache / "pck00011.tpc").write_bytes(b"p")
            inputs = moons.input_hashes(root, cache)
            self.assertEqual(inputs["pck00011.tpc"], hashlib.sha256(b"p").hexdigest())
            self.assertEqual(set(inputs), {"data/bodies/subsystems.json", "header.440", "pck00011.tpc"})
            client = Client(cache_dir=cache / "horizons", min_interval_s=0.0, transport=ServerBySystem(), sleep=lambda s: None)
            out = root / "data" / "ephemeris-subsystems"
            manifest = moons.build_all(client, out, 1, 1.0e13, 2000, 2000, log=lambda m: None, inputs=inputs)
            self.assertEqual(manifest["inputs_sha256"], inputs)
            year = json.loads((out / "2000.json").read_text(encoding="utf-8"))
            saturn = next(s for s in year["systems"] if s["barycentre_horizons_id"] == "6")
            self.assertEqual((saturn["planet_horizons_id"], saturn["member_horizons_ids"]), ("699", ["606"]))
            (root / "data" / "bodies" / "subsystems.json").write_bytes(b"{ }")
            self.assertTrue(moons.update_manifest_inputs(out / moons.MANIFEST_NAME, moons.input_hashes(root, cache)))
            updated = json.loads((out / moons.MANIFEST_NAME).read_text(encoding="utf-8"))
            self.assertEqual(updated["inputs_sha256"]["data/bodies/subsystems.json"], hashlib.sha256(b"{ }").hexdigest())
            self.assertFalse(moons.update_manifest_inputs(root / "absent.json", inputs))


if __name__ == "__main__":
    unittest.main()
