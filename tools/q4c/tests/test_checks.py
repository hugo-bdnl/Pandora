import json
import math
import tempfile
import unittest
from pathlib import Path

from harness.results import ALERT, FAIL, INFO, PASS
from q4c import checks, parsers


def sc(scene, med, lo=None, hi=None, passes=3):
    return parsers.ShadowCost(scene, med, med if lo is None else lo, med if hi is None else hi, passes)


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
    row = {"threads": "1", "e11_s_per_year": "0.461", "e12_s_per_year": "0.497", "j2_earth": "true", "test_masses": "10000"}

    def rows(self, **over):
        return [{**self.row, **over}, {**self.row, **over, "threads": "6", "e11_s_per_year": "0.112", "e12_s_per_year": "0.126"}]

    def test_ratio_within_d111_passes(self):
        cs = checks.testmass_cost_checks(self.rows())
        self.assertTrue(all(c.status == PASS for c in cs), [(c.name, c.status) for c in cs])

    def test_ratio_over_1_2_fails_and_exactly_1_2_passes(self):
        self.assertEqual(by_name(checks.testmass_cost_checks(self.rows(e12_s_per_year="0.6")), "[1 fil(s)] coût").status, FAIL)
        self.assertEqual(by_name(checks.testmass_cost_checks([{**self.row, "e12_s_per_year": "0.5532"}]), "[1 fil(s)] coût").status, PASS)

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

    def test_a_slow_moon_event_fails_and_the_threshold_is_inclusive(self):
        self.assertEqual(by_name(checks.latency_checks(self.full(Lune=[0.51] * 20)), "[Lune] latence").status, FAIL)
        self.assertEqual(by_name(checks.latency_checks(self.full(Lune=[0.5] * 20)), "[Lune] latence").status, PASS)

    def test_trials_without_a_frame_count_as_infinite_and_fail(self):
        v = [0.1] * 9 + [math.inf] * 11
        c = by_name(checks.latency_checks(self.full(Massif=v)), "[Massif] latence")
        self.assertEqual((c.status, c.measured), (FAIL, "infinie"))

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
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": True}}, "x").status, PASS)
        self.assertEqual(checks.shadows_active_check({}, "x").status, ALERT)
        self.assertEqual(checks.shadows_active_check(None, "x").status, ALERT)
        self.assertEqual(checks.shadows_active_check({"shadows": {"enabled": False}}, "x").status, FAIL)

    def test_the_lab_path_scene_is_proven_by_scene_json_and_the_shadows_flag(self):
        on, good = {"shadows": {"enabled": True}}, {"scene": "e12", "bodies": 26, "moons": 12, "flattened": 7}
        self.assertEqual(checks.lab_scene_check(good, on, "p1").status, PASS)
        self.assertEqual(checks.lab_scene_check(None, on, "p1").status, ALERT)                       # lab ancien : preuve absente
        self.assertEqual(checks.lab_scene_check({**good, "bodies": 14, "moons": 0, "flattened": 0}, on, "p1").status, FAIL)   # r1
        self.assertEqual(checks.lab_scene_check(good, {"shadows": {"enabled": False}}, "p1").status, FAIL)
        self.assertEqual(checks.lab_scene_check(good, {}, "p1").status, FAIL)
        self.assertEqual(checks.lab_scene_check(good, on, "p1").ca, "CA-152")

    def test_read_scene_json_tolerates_missing_or_broken_files(self):
        with tempfile.TemporaryDirectory() as t:
            self.assertIsNone(checks.read_scene_json(Path(t)))
            (Path(t) / "scene.json").write_text("{pas du json", encoding="utf-8")
            self.assertIsNone(checks.read_scene_json(Path(t)))
            (Path(t) / "scene.json").write_text('{"bodies": 26}', encoding="utf-8")
            self.assertEqual(checks.read_scene_json(Path(t)), {"bodies": 26})


class ShotTests(unittest.TestCase):
    stats = {"gpuPassMsMedian": {"planets": 0.2}, "gpuTotalMsMedian": 4.0, "fpsMedian": 120.0, "frameMsP99": 9.0, "windowS": 20.0,
             "altitudeMinM": 2.4e8, "altitudeMaxM": 2.6e8}

    def test_a_framed_capture_is_recorded_and_the_planets_pass_is_info_not_a_threshold(self):
        with tempfile.TemporaryDirectory() as t:
            png = Path(t) / "c.png"
            png.write_bytes(b"x" * 100)
            cs = checks.shot_checks("Saturne", self.stats, png, {"shadows": {"enabled": True}})
        self.assertEqual(by_name(cs, "passe planètes").status, INFO)
        self.assertTrue(all(c.status in (PASS, INFO) for c in cs), [(c.name, c.status) for c in cs])

    def test_missing_capture_far_camera_or_short_window_fail(self):
        with tempfile.TemporaryDirectory() as t:
            cs = checks.shot_checks("Jupiter", {**self.stats, "altitudeMaxM": 5e12, "windowS": 3.0}, Path(t) / "absent.png", None)
        self.assertEqual(by_name(cs, "capture plein écran").status, FAIL)
        self.assertEqual(by_name(cs, "caméra est près").status, FAIL)
        self.assertEqual(by_name(cs, "fenêtre mesurée").status, FAIL)
        self.assertEqual(by_name(cs, "ombres actives").status, ALERT)

    def test_unreadable_frames_fail(self):
        with tempfile.TemporaryDirectory() as t:
            cs = checks.shot_checks("Jupiter", None, Path(t) / "x.png", None)
        self.assertEqual(cs[-1].status, FAIL)


if __name__ == "__main__":
    unittest.main()
