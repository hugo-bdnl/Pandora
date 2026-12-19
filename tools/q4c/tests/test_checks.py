import json
import math
import tempfile
import unittest
from pathlib import Path

from harness.results import ALERT, FAIL, INFO, PASS
from q4c import checks, parsers


def sc(scene, med, lo=None, hi=None, passes=3):
    return parsers.ShadowCost(scene, med, med if lo is None else lo, med if hi is None else hi, passes)


ON = {"shadows": {"enabled": True, "participants": 7}}


def by_name(cs, needle):
    hits = [c for c in cs if needle in c.name]
    assert len(hits) == 1, (needle, [c.name for c in cs])
    return hits[0]


class ShadowTests(unittest.TestCase):
    def test_worst_scene_decides_ca127_and_ca155_is_only_recorded(self):
        cs = checks.shadow_checks([sc("a", 2.087), sc("b", 1.818), sc("c", 0.04)])
        self.assertEqual(by_name(cs, "pire scène").status, PASS)
        self.assertEqual({c.status for c in cs if c.ca == "CA-155"}, {INFO})
        self.assertEqual(sum(1 for c in cs if c.ca == "CA-155"), 1)

    def test_a_scene_over_the_sub_budget_fails_ca127_but_never_ca155(self):
        cs = checks.shadow_checks([sc("a", 2.61), sc("b", 1.0)])
        c = by_name(cs, "pire scène")
        self.assertEqual((c.status, c.measured), (FAIL, "+2.610 ms (a)"))
        self.assertTrue(all(x.status == INFO for x in cs if x.ca == "CA-155"))

    def test_the_budget_is_inclusive_and_the_negative_control_flips(self):
        self.assertEqual(by_name(checks.shadow_checks([sc("a", 2.6)]), "pire scène").status, PASS)
        self.assertEqual(by_name(checks.shadow_checks([sc("a", 2.6001)]), "pire scène").status, FAIL)

    def test_no_measure_line_is_a_fail_for_both_criteria_not_a_pass(self):
        cs = checks.shadow_checks([])
        self.assertEqual({(c.ca, c.status) for c in cs}, {("CA-127", FAIL), ("CA-155", FAIL)})

    def test_fewer_than_three_passes_fails(self):
        self.assertEqual(by_name(checks.shadow_checks([sc("a", 1.0, passes=2)]), "passes de mesure").status, FAIL)


class FollowUpTests(unittest.TestCase):
    def test_atmosphere_records_limb_and_needs_the_limb_scene(self):
        cs = checks.atmosphere_checks([("limbe 400 km", 2.63, 800), ("disque", 0.4, 800)])
        self.assertTrue(all(c.status == INFO for c in cs))
        self.assertEqual(by_name(cs, "sous-budget à inscrire").measured, "2.630 ms au limbe")
        self.assertEqual(by_name(checks.atmosphere_checks([("disque", 0.4, 10)]), "limbe à 400 km").status, FAIL)
        self.assertEqual(checks.atmosphere_checks([])[0].status, FAIL)

    def test_label_cost_is_recorded_or_fails_when_absent(self):
        self.assertEqual(checks.label_checks((26, 18, 41.2, 80.1))[0].status, INFO)
        self.assertEqual(checks.label_checks(None)[0].status, FAIL)


class PublishTests(unittest.TestCase):
    base = {"objects": 26, "testMasses": 10000, "medianMs": 0.3, "p99Ms": 0.5, "minMs": 0.2}

    def test_median_threshold_and_content(self):
        cs = checks.publish_checks(self.base)
        self.assertEqual([c.status for c in cs], [PASS, PASS])
        self.assertEqual(checks.publish_checks({**self.base, "medianMs": 0.451})[0].status, FAIL)
        self.assertEqual(checks.publish_checks({**self.base, "medianMs": 0.45})[0].status, PASS)
        self.assertEqual(checks.publish_checks({**self.base, "objects": 14})[1].status, FAIL)

    def test_missing_line_is_a_fail(self):
        self.assertEqual(checks.publish_checks(None)[0].status, FAIL)


class TestMassCostTests(unittest.TestCase):
    row = {"threads": "1", "e11_s_per_year": "0.461", "e12_s_per_year": "0.497", "j2_earth": "true", "test_masses": "10000", "rounds": "5",
           "ratio_min": "1.05", "ratio_max": "1.12", "invalid_rounds": "0"}

    def rows(self, **over):
        return [{**self.row, **over}, {**self.row, **over, "threads": "6", "e11_s_per_year": "0.112", "e12_s_per_year": "0.126"}]

    def test_ratio_within_d111_passes(self):
        cs = checks.testmass_cost_checks(self.rows())
        self.assertTrue(all(c.status == PASS for c in cs), [(c.name, c.status) for c in cs])

    def verdict_of(self, rmin, rmax):
        return by_name(checks.testmass_cost_checks([{**self.row, "ratio_min": rmin, "ratio_max": rmax}]), "[1 fil(s)] coût").status

    def test_pass_needs_every_round_under_1_2_and_the_bound_is_inclusive(self):
        self.assertEqual(self.verdict_of("1.05", "1.2"), PASS)
        self.assertEqual(self.verdict_of("1.05", "1.2001"), ALERT)

    def test_fail_needs_every_round_over_1_2(self):
        self.assertEqual(self.verdict_of("1.2001", "1.4"), FAIL)
        self.assertEqual(self.verdict_of("1.2", "1.4"), ALERT)         # min = 1,2 : une ronde au seuil ne tranche pas

    def test_an_interval_straddling_1_2_is_an_alert_even_with_a_median_under_it(self):
        c = by_name(checks.testmass_cost_checks([{**self.row, "ratio_min": "1.05", "ratio_max": "1.31"}]), "[1 fil(s)] coût")
        self.assertEqual(c.status, ALERT)
        self.assertIn("chevauche", c.detail)
        self.assertEqual(c.measured, "min x1.050, médiane x1.078, max x1.310")      # min, médiane (e12/e11 = 0,497 / 0,461) et max rapportés

    def test_the_median_alone_no_longer_decides(self):
        # médiane 1,078 (sous le seuil) mais toutes les rondes au-dessus : FAIL ; avant M1 c'était un PASS
        self.assertEqual(self.verdict_of("1.25", "1.4"), FAIL)

    def invalid(self, k, rounds="5"):
        return by_name(checks.testmass_cost_checks([{**self.row, "invalid_rounds": k, "rounds": rounds}]), "[1 fil(s)] rondes exclues")

    def test_invalid_rounds_alert_up_to_a_third_then_fail(self):
        self.assertEqual(self.invalid("0").status, PASS)
        self.assertEqual(self.invalid("1").status, ALERT)
        self.assertIn("1 ronde(s) exclue(s) sur 5", self.invalid("1").measured)
        self.assertEqual(self.invalid("1", "3").status, ALERT)       # 1 <= 3/3
        self.assertEqual(self.invalid("2", "5").status, FAIL)        # 2 > 5/3
        self.assertEqual(self.invalid("5").status, FAIL)

    def test_absent_invalid_rounds_fails(self):
        row = {k: v for k, v in self.row.items() if k != "invalid_rounds"}
        self.assertEqual(by_name(checks.testmass_cost_checks([row]), "rondes exclues").status, FAIL)
        self.assertEqual(self.invalid("x").status, FAIL)

    def test_missing_or_incoherent_bounds_fail_never_pass(self):
        row = {k: v for k, v in self.row.items() if not k.startswith("ratio_")}
        c = by_name(checks.testmass_cost_checks([row]), "[1 fil(s)] coût")
        self.assertEqual(c.status, FAIL)
        self.assertEqual(self.verdict_of("1.3", "1.1"), FAIL)
        self.assertEqual(self.verdict_of("nan", "1.1"), FAIL)
        self.assertEqual(self.verdict_of("-1", "1.1"), FAIL)

    def test_without_j2_or_with_a_small_set_fails(self):
        self.assertEqual(by_name(checks.testmass_cost_checks(self.rows(j2_earth="false")), "[1 fil(s)] J2").status, FAIL)
        self.assertEqual(by_name(checks.testmass_cost_checks(self.rows(test_masses="2000")), "[6 fil(s)] jeu").status, FAIL)

    def test_a_single_thread_count_fails_the_coverage(self):
        self.assertEqual(by_name(checks.testmass_cost_checks([self.row]), "fils mesurés").status, FAIL)

    def test_no_line_is_a_fail_never_a_pass(self):
        (c,) = checks.testmass_cost_checks([], "nextest : aucun test")
        self.assertEqual(c.status, FAIL)
        self.assertIn("I-2", c.detail)

    def test_a_non_positive_cost_is_noise_and_fails(self):
        self.assertEqual(checks.testmass_cost_checks([{**self.row, "e12_s_per_year": "-0.02"}])[0].status, FAIL)
        self.assertEqual(checks.testmass_cost_checks([{**self.row, "e12_s_per_year": "0"}])[0].status, FAIL)

    def test_unreadable_numbers_fail(self):
        self.assertEqual(checks.testmass_cost_checks([{**self.row, "e11_s_per_year": "nan"}])[0].status, FAIL)


class RateTests(unittest.TestCase):
    def test_proxy_is_recorded_and_the_missing_requested_measure_fails(self):
        cs = checks.rate_checks([], {6: (2.1, 3.18)})
        self.assertEqual(by_name(cs, "banc e12_1d, 6 fil").status, INFO)
        self.assertEqual(by_name(cs, "par l'hôte").status, FAIL)

    def test_contract_rows_are_recorded_and_the_moons_checked(self):
        row = {"threads": "6", "warp_years_per_s": "5", "achieved_years_per_s": "3.1", "moons": "12", "test_masses": "10000"}
        cs = checks.rate_checks([row], {6: (2.1, 3.18)})
        self.assertEqual(by_name(cs, "débit atteint").measured, "3.100 an/s")
        self.assertEqual(by_name(cs, "avec les 12 lunes").status, PASS)
        self.assertEqual(by_name(checks.rate_checks([{**row, "moons": "0"}], {6: (1, 1)}), "avec les 12 lunes").status, FAIL)

    def test_the_requested_warp_must_be_five_years_per_second(self):
        row = {"threads": "6", "warp_years_per_s": "5", "achieved_years_per_s": "3.1", "moons": "12", "test_masses": "10000"}
        self.assertEqual(by_name(checks.rate_checks([row], {}), "débit demandé").status, PASS)
        for bad in ("1", "4.99", "10"):
            self.assertEqual(by_name(checks.rate_checks([{**row, "warp_years_per_s": bad}], {}), "débit demandé").status, FAIL, bad)

    def test_no_proxy_line_fails(self):
        self.assertEqual(by_name(checks.rate_checks([], {}), "banc e12_1d_throughput").status, FAIL)


class LatencyTests(unittest.TestCase):
    def full(self, **over):
        d = {"MasseTest": [0.1] * 20, "Massif": [0.13] * 20, "Lune": [0.2] * 20}
        d.update(over)
        return d

    def test_three_classes_within_half_a_second_pass(self):
        cs = checks.latency_checks(self.full())
        self.assertTrue(all(c.status == PASS for c in cs), [(c.name, c.status) for c in cs])

    def test_missing_moon_class_fails(self):
        d = self.full()
        del d["Lune"]
        cs = checks.latency_checks(d)
        self.assertEqual(by_name(cs, "sur une lune").status, FAIL)
        self.assertIn("I-4", by_name(cs, "sur une lune").detail)
        self.assertNotIn("E1.1", by_name(cs, "sur une lune").detail)

    def test_each_missing_class_fails(self):
        for cls in ("MasseTest", "Massif", "Lune"):
            d = self.full()
            del d[cls]
            cs = checks.latency_checks(d)
            self.assertTrue(any(c.status == FAIL and cls in c.measured + c.name for c in cs), cls)
            self.assertEqual(sum(1 for c in cs if c.status == FAIL), 1, [(c.name, c.status) for c in cs])

    def test_a_slow_moon_event_fails_and_the_threshold_is_inclusive(self):
        self.assertEqual(by_name(checks.latency_checks(self.full(Lune=[0.51] * 20)), "[Lune] latence").status, FAIL)
        self.assertEqual(by_name(checks.latency_checks(self.full(Lune=[0.5] * 20)), "[Lune] latence").status, PASS)

    def test_trials_without_a_frame_count_as_infinite_and_fail(self):
        v = [0.1] * 9 + [math.inf] * 11
        c = by_name(checks.latency_checks(self.full(Massif=v)), "[Massif] latence")
        self.assertEqual((c.status, c.measured), (FAIL, "infinie"))

    def test_unplayed_trials_do_not_count_and_fail(self):
        # 11 joués et bons, 9 non joués : la médiane des 20 serait finie, ce n'est pas un PASS
        v = [0.1] * 11 + [math.inf] * 9
        ops = ["spawn-body"] * 11 + ["non-joue-plage-epuisee"] * 9
        cs = checks.latency_checks(self.full(Massif=v), operations={"Massif": ops})
        self.assertEqual(by_name(cs, "[Massif] nombre").status, FAIL)
        self.assertEqual(by_name(cs, "[Massif] nombre").measured, "11")
        c = by_name(cs, "essais non joués")
        self.assertEqual((c.status, c.measured), (FAIL, "9 essai(s)"))
        self.assertIn("plage", c.detail)

    def test_invalid_presentation_trials_fail_and_a_clean_run_still_passes(self):
        ops = ["spawn-body"] * 18 + ["invalide-presentation-bloquee"] * 2
        cs = checks.latency_checks(self.full(Lune=[0.2] * 20), operations={"Lune": ops})
        self.assertEqual(by_name(cs, "invalide-presentation-bloquee").status, FAIL)
        clean = checks.latency_checks(self.full(), operations={c: ["modify-body"] * 20 for c in ("MasseTest", "Massif", "Lune")})
        self.assertTrue(all(c.status == PASS for c in clean), [(c.name, c.status) for c in clean])

    def test_fewer_than_twenty_trials_fail(self):
        self.assertEqual(by_name(checks.latency_checks(self.full(Lune=[0.1] * 19)), "[Lune] nombre").status, FAIL)

    def test_empty_measure_fails_and_unknown_class_alerts(self):
        self.assertEqual(checks.latency_checks({})[0].status, FAIL)
        self.assertEqual(by_name(checks.latency_checks(self.full(Etoile=[0.1] * 20)), "inconnues").status, ALERT)


class SceneTests(unittest.TestCase):
    def write(self, root: Path, members, bodies=14, grid=True):
        (root / "bodies").mkdir(parents=True)
        (root / "bodies" / "bodies.json").write_text(json.dumps({"bodies": [{}] * bodies}), encoding="utf-8")
        (root / "bodies" / "subsystems.json").write_text(json.dumps({"systems": [{"member_horizons_ids": ["x"] * m} for m in members]}), encoding="utf-8")
        if grid:
            (root / "ephemeris-subsystems").mkdir()

    def test_real_repository_data_is_the_26_body_scene(self):
        c = checks.e12_content_check(Path(__file__).resolve().parents[3] / "data")
        self.assertEqual(c.status, PASS, c.measured)
        self.assertIn("26 corps dont 12 lunes", c.measured)

    def test_fewer_moons_or_a_missing_grid_fail(self):
        with tempfile.TemporaryDirectory() as t:
            self.write(Path(t) / "a", [4, 1, 1, 1, 5, 0])
            self.assertEqual(checks.e12_content_check(Path(t) / "a").status, PASS)
            self.write(Path(t) / "b", [4, 1, 1, 1, 4, 0])
            self.assertEqual(checks.e12_content_check(Path(t) / "b").status, FAIL)
            self.write(Path(t) / "c", [4, 1, 1, 1, 5, 0], grid=False)
            self.assertEqual(checks.e12_content_check(Path(t) / "c").status, FAIL)
            self.assertEqual(checks.e12_content_check(Path(t) / "absent").status, FAIL)

    def test_shadows_flag_pass_alert_or_fail(self):
        self.assertEqual(checks.shadows_active_check(ON, "x").status, PASS)
        self.assertEqual(checks.shadows_active_check({}, "x").status, ALERT)
        self.assertEqual(checks.shadows_active_check(None, "x").status, ALERT)
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": False, "participants": 0}}, "x").status, FAIL)
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": False}}, "x").status, FAIL)

    def test_enabled_without_a_participant_fails_and_an_absent_count_is_an_alert(self):
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": True, "participants": 0}}, "x").status, FAIL)
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": True, "participants": -1}}, "x").status, FAIL)
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": True}}, "x").status, ALERT)           # binaire ancien
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": True, "participants": True}}, "x").status, ALERT)
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": True, "participants": 1}}, "x").status, PASS)

    def test_every_pass_folder_is_judged_alone(self):
        with tempfile.TemporaryDirectory() as t:
            for k, run in enumerate((ON, {"shadows": {"enabled": True, "participants": 0}}, {}), start=1):
                d = Path(t) / f"pass-{k}"
                d.mkdir()
                if run is not None:
                    (d / "run.json").write_text(json.dumps(run), encoding="utf-8")
            (Path(t) / "pass-4").mkdir()                 # sans run.json : preuve absente
            (Path(t) / "autre").mkdir()
            cs = checks.pass_shadow_checks(Path(t), "tracy ")
        self.assertEqual([c.status for c in cs], [PASS, FAIL, ALERT, ALERT])
        self.assertEqual([c.name.split("]")[0] for c in cs], ["[tracy pass-1", "[tracy pass-2", "[tracy pass-3", "[tracy pass-4"])
        self.assertEqual(checks.pass_shadow_checks(Path(t) / "absent"), [])

    def test_the_lab_path_scene_is_proven_by_scene_json_and_the_shadows_flag(self):
        on, good = ON, {"scene": "e12", "bodies": 26, "moons": 12, "flattened": 7, "shadowParticipants": 9}
        self.assertEqual(checks.lab_scene_check(good, on, "p1").status, PASS)
        self.assertEqual(checks.lab_scene_check(None, on, "p1").status, ALERT)                       # lab ancien : preuve absente
        self.assertEqual(checks.lab_scene_check({**good, "bodies": 14, "moons": 0, "flattened": 0}, on, "p1").status, FAIL)   # r1
        self.assertEqual(checks.lab_scene_check(good, {"shadows": {"enabled": False}}, "p1").status, FAIL)
        self.assertEqual(checks.lab_scene_check(good, {}, "p1").status, ALERT)       # run.json sans `shadows` : binaire ancien
        self.assertEqual(checks.lab_scene_check(good, on, "p1").ca, "CA-152")

    def test_the_lab_fails_on_zero_shadow_participants_on_either_side(self):
        on, good = ON, {"scene": "e12", "bodies": 26, "moons": 12, "flattened": 7, "shadowParticipants": 9}
        self.assertEqual(checks.lab_scene_check({**good, "shadowParticipants": 0}, on, "p1").status, FAIL)
        self.assertEqual(checks.lab_scene_check(good, {"shadows": {"enabled": True, "participants": 0}}, "p1").status, FAIL)
        self.assertEqual(checks.lab_scene_check({**good, "shadowParticipants": 0}, {"shadows": {"enabled": True, "participants": 0}}, "p1").status, FAIL)

    def test_the_lab_alerts_on_absent_fields_but_never_passes(self):
        good = {"scene": "e12", "bodies": 26, "moons": 12, "flattened": 7, "shadowParticipants": 9}
        no_count = {k: v for k, v in good.items() if k != "shadowParticipants"}
        self.assertEqual(checks.lab_scene_check(no_count, ON, "p1").status, ALERT)
        self.assertEqual(checks.lab_scene_check(good, {"shadows": {"enabled": True}}, "p1").status, ALERT)
        self.assertEqual(checks.lab_scene_check(no_count, {"shadows": {"enabled": True}}, "p1").status, ALERT)
        # un échec sûr l'emporte sur une preuve absente
        self.assertEqual(checks.lab_scene_check({**no_count, "bodies": 14}, ON, "p1").status, FAIL)
        self.assertEqual(checks.lab_scene_check(no_count, {"shadows": {"enabled": False}}, "p1").status, FAIL)

    def test_read_scene_json_tolerates_missing_or_broken_files(self):
        with tempfile.TemporaryDirectory() as t:
            self.assertIsNone(checks.read_scene_json(Path(t)))
            (Path(t) / "scene.json").write_text("{pas du json", encoding="utf-8")
            self.assertIsNone(checks.read_scene_json(Path(t)))
            (Path(t) / "scene.json").write_text('{"bodies": 26}', encoding="utf-8")
            self.assertEqual(checks.read_scene_json(Path(t)), {"bodies": 26})


class MoonTextureTests(unittest.TestCase):
    ROOT = Path(__file__).resolve().parents[3]

    def make(self, t: Path, keys, table_keys=None):
        src = t / checks.MOON_TEXTURES_SOURCE
        src.parent.mkdir(parents=True)
        table_keys = table_keys or ["io", "miranda"]
        lines = "".join(f'    {"exception" if k == "miranda" else "standard"}("{k}"{"" if k == "miranda" else ", true"}),\n' for k in table_keys)
        src.write_text(f"pub const MOON_TEXTURES: [BodyTexture; {len(table_keys)}] = [\n{lines}];\n", encoding="utf-8")
        tex = t / "portable" / "assets" / "textures"
        tex.mkdir(parents=True)
        for k in keys:
            (tex / f"{k}.ktx2").write_bytes(k.encode())
        return tex

    def test_the_real_render_table_lists_the_thirteen_moon_textures(self):
        keys = checks.moon_texture_keys(self.ROOT)
        self.assertEqual(len(keys), 13)
        self.assertIn("io", keys)
        self.assertIn("oberon", keys)
        self.assertIn("pluto", keys)

    def test_all_present_passes_and_records_the_hashes(self):
        with tempfile.TemporaryDirectory() as t:
            tex = self.make(Path(t), ["io", "miranda"])
            cs = checks.moon_texture_checks(Path(t), tex, lambda p: "ab" * 32 + p.stem)
        self.assertEqual(cs[0].status, PASS)
        self.assertEqual(cs[0].measured, "2/2 présentes")
        self.assertEqual(cs[1].status, INFO)
        self.assertIn("io abababababababab", cs[1].detail)
        self.assertIn("miranda abababababababab", cs[1].detail)

    def test_a_missing_texture_fails_and_is_named(self):
        with tempfile.TemporaryDirectory() as t:
            tex = self.make(Path(t), ["io"])
            cs = checks.moon_texture_checks(Path(t), tex, lambda p: "00" * 32)
        self.assertEqual(cs[0].status, FAIL)
        self.assertIn("absentes : miranda", cs[0].measured)
        self.assertNotIn("miranda", cs[1].detail)         # pas de hachage d'un fichier absent

    def test_an_absent_directory_or_an_unreadable_table_fails(self):
        with tempfile.TemporaryDirectory() as t:
            self.make(Path(t), [])
            self.assertEqual(checks.moon_texture_checks(Path(t), Path(t) / "absent", lambda p: "0")[0].status, FAIL)
            src = Path(t) / checks.MOON_TEXTURES_SOURCE
            src.write_text("pub const MOON_TEXTURES: [BodyTexture; 3] = [\n    standard(\"io\", true),\n];\n", encoding="utf-8")   # 1 clé pour 3
            self.assertEqual(checks.moon_texture_checks(Path(t), Path(t), lambda p: "0")[0].status, FAIL)
            self.assertEqual(checks.moon_texture_checks(Path(t) / "nulle part", Path(t), lambda p: "0")[0].status, FAIL)


class ShotTests(unittest.TestCase):
    stats = {"gpuPassMsMedian": {"planets": 0.2}, "gpuTotalMsMedian": 4.0, "fpsMedian": 120.0, "frameMsP99": 9.0, "windowS": 20.0,
             "altitudeMinM": 2.4e8, "altitudeMaxM": 2.6e8}

    def test_a_framed_capture_is_recorded_and_the_planets_pass_is_info_not_a_threshold(self):
        with tempfile.TemporaryDirectory() as t:
            png = Path(t) / "c.png"
            png.write_bytes(b"x" * 100)
            cs = checks.shot_checks("Saturne", self.stats, png, ON)
        self.assertEqual(by_name(cs, "passe planètes").status, INFO)
        self.assertTrue(all(c.status in (PASS, INFO) for c in cs), [(c.name, c.status) for c in cs])

    def test_missing_capture_far_camera_or_short_window_fail(self):
        with tempfile.TemporaryDirectory() as t:
            cs = checks.shot_checks("Jupiter", {**self.stats, "altitudeMaxM": 5e12, "windowS": 3.0}, Path(t) / "absent.png", None)
        self.assertEqual(by_name(cs, "capture plein écran").status, FAIL)
        self.assertEqual(by_name(cs, "caméra est près").status, FAIL)
        self.assertEqual(by_name(cs, "fenêtre mesurée").status, FAIL)
        self.assertEqual(by_name(cs, "ombres actives").status, ALERT)

    def test_the_full_screen_threshold_is_ten_planet_radii(self):
        for planet, radius in (("Saturne", 60_268_000.0), ("Jupiter", 71_492_000.0)):
            def status(alt_max):
                return by_name([checks.altitude_check(planet, {**self.stats, "altitudeMaxM": alt_max})], "caméra est près").status
            self.assertEqual(status(10 * radius), PASS, planet)
            self.assertEqual(status(10.01 * radius), FAIL, planet)
        # l'ancien seuil absolu de 10^10 m (140 à 166 rayons) laissait passer un cadrage raté
        self.assertEqual(by_name([checks.altitude_check("Saturne", {**self.stats, "altitudeMaxM": 5e9})], "caméra est près").status, FAIL)
        self.assertEqual(by_name([checks.altitude_check("Pluton", self.stats)], "caméra est près").status, FAIL)     # rayon inconnu : jamais un PASS

    def test_unreadable_frames_fail(self):
        with tempfile.TemporaryDirectory() as t:
            cs = checks.shot_checks("Jupiter", None, Path(t) / "x.png", None)
        self.assertEqual(cs[-1].status, FAIL)


if __name__ == "__main__":
    unittest.main()
