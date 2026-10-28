import json
import unittest
import urllib.parse

from .. import horizons, testmasses
from ..testmasses import Candidate, Fetched
from .helpers import SmartServer, fake_result, fake_result_jds


class GridTests(unittest.TestCase):
    def test_asteroid_epochs_are_july_2_at_midnight_tdb(self) -> None:
        jds = testmasses.asteroid_epoch_jds()
        self.assertEqual(len(jds), 101)
        self.assertEqual(jds[0], 2442961.5)  # 1976-07-02 00:00
        self.assertEqual(jds[-1], 2479486.5)  # 2076-07-02 00:00

    def test_comet_epochs_follow_the_32_day_grid_to_2076_12_21(self) -> None:
        jds = testmasses.comet_epoch_jds()
        self.assertEqual((jds[0], jds[-1], len(jds)), (2442794.5, 2479658.5, 1153))
        self.assertEqual(horizons.jd_to_tdb_s(jds[0]), -756_043_200.0)


class WindowTests(unittest.TestCase):
    def test_apophis_2029_earth_and_moon_encounters_make_one_window_of_five_days(self) -> None:
        windows = testmasses.encounter_windows([2462240.407091969, 2462241.105770423])
        self.assertEqual(windows, [(2462238.5, 2462242.5)])  # 2029-04-12 .. 2029-04-16

    def test_distant_encounters_make_separate_windows(self) -> None:
        self.assertEqual(len(testmasses.encounter_windows([2447996.36, 2450918.32])), 2)


class YearEpochTests(unittest.TestCase):
    def _fetched(self, kind: str, jds: list[float], windows: list[tuple[float, float]]) -> Fetched:
        candidate = Candidate("1", "n", "pha", kind, 10.0, False, None)
        return Fetched(candidate, "JPL#1", "2026-10-28", [(jd, [0.0] * 6) for jd in jds], windows)

    def test_asteroid_without_window_keeps_only_its_year_epoch(self) -> None:
        f = self._fetched("asteroid", testmasses.asteroid_epoch_jds(), [])
        self.assertEqual([e[0] for e in testmasses.year_epochs(f, 2029)], [testmasses.jd_july_2(2029)])

    def test_asteroid_with_a_window_in_the_year_adds_the_neighbour_year_epochs(self) -> None:
        window = (2462238.5, 2462242.5)
        days = [window[0] + k for k in range(5)]
        f = self._fetched("asteroid", sorted(testmasses.asteroid_epoch_jds() + days), [window])
        got = [e[0] for e in testmasses.year_epochs(f, 2029)]
        self.assertEqual(got, [testmasses.jd_july_2(2028), *days, testmasses.jd_july_2(2029), testmasses.jd_july_2(2030)])

    def test_comet_always_carries_the_border_epochs(self) -> None:
        f = self._fetched("comet", testmasses.comet_epoch_jds(), [])
        got = [e[0] for e in testmasses.year_epochs(f, 2026)]
        self.assertLess(got[0], 2461041.5)  # avant le 1er janvier 2026
        self.assertGreaterEqual(got[-1], 2461406.5)  # après le 31 décembre 2026


class RequestTests(unittest.TestCase):
    def test_tlist_beyond_80_epochs_is_refused_because_horizons_truncates_silently(self) -> None:
        with self.assertRaises(ValueError):
            horizons.url_for_list("433;", [2442778.5 + k for k in range(81)])
        horizons.url_for_list("433;", [2442778.5 + k for k in range(80)])

    def test_a_truncated_answer_is_detected(self) -> None:
        server = SmartServer("JPL#75")

        def truncating(url: str) -> str:
            response = json.loads(server(url))
            if "START_TIME" in url:
                lines = response["result"].split(chr(10))
                i = max(k for k, line in enumerate(lines) if line.startswith("$$EOE"))
                del lines[i - 1]
                response["result"] = chr(10).join(lines)
            return json.dumps(response)

        candidate = Candidate("1P", "1P/Halley", "comet", "comet", 10.0, False, None)
        client = horizons.Client(min_interval_s=0.0, transport=truncating)
        with self.assertRaisesRegex(horizons.HorizonsError, "lignes re"):
            testmasses.fetch_object(client, candidate, [])

    def test_a_non_jpl_source_excludes_the_object_bennu_rule(self) -> None:
        candidate = Candidate("1P", "1P/Halley", "comet", "comet", 10.0, False, None)
        ok = testmasses.fetch_object(horizons.Client(min_interval_s=0.0, transport=SmartServer("JPL#75")), candidate, [])
        self.assertEqual((ok.source, len(ok.epochs)), ("JPL#75", 1153))
        bad = horizons.Client(min_interval_s=0.0, transport=SmartServer("ORX_merged_DE424"))
        with self.assertRaisesRegex(horizons.HorizonsError, "JPL#"):
            testmasses.fetch_object(bad, candidate, [])


NONGRAV = "Asteroid non-gravitational force model (AMRAT=..):\n   AMRAT=  0.\n   A1= 4.9E-13  A2= -2.9E-14 A3= 0.\n"


class RecipeTests(unittest.TestCase):
    """Recette de masses-tests-donnees.md 3.6 : Horizons integre de E_sol a la PREMIERE date demandee."""

    E_SOL = 2459215.5  # 2021-01-01, Apophis
    WINDOWS = [(2447994.5, 2447998.5), (2462238.5, 2462242.5)]  # 1990-04 et 2029-04

    def test_forward_leg_starts_after_e_sol_and_backward_segments_hold_no_encounter(self) -> None:
        grid = testmasses.asteroid_epoch_jds()
        requests = testmasses.plan_requests(grid, "1 y", self.E_SOL, self.WINDOWS)
        forward = requests[0]
        self.assertGreaterEqual(forward.jds[0], self.E_SOL)
        self.assertEqual(forward.jds[-1], grid[-1])
        segments = [r for r in requests[1:] if r.jds[-1] < self.E_SOL and r.jds[0] not in (w[0] for w in self.WINDOWS)]
        self.assertGreaterEqual(len(segments), 2)
        for request in segments:
            for w0, w1 in self.WINDOWS:
                self.assertFalse(any(a < w1 and b > w0 for a, b in zip(request.jds, request.jds[1:])))
        starts = [r.jds[0] for r in requests if r.kind == "list"]
        for w0, _ in self.WINDOWS:
            self.assertIn(w0, starts)

    def test_every_grid_date_and_window_day_is_requested(self) -> None:
        grid = testmasses.asteroid_epoch_jds()
        requested = {d for r in testmasses.plan_requests(grid, "1 y", self.E_SOL, self.WINDOWS) for d in r.jds}
        self.assertTrue(set(grid) <= requested)
        self.assertTrue({self.WINDOWS[1][0] + k for k in range(5)} <= requested)

    def test_request_count_without_encounters(self) -> None:
        grid = testmasses.asteroid_epoch_jds()
        self.assertEqual(len(testmasses.plan_requests(grid, "1 y", self.E_SOL, [])), 2)
        self.assertEqual(len(testmasses.plan_requests(grid, "1 y", 2439875.5, [])), 1)  # 1P : E_sol en 1968

    def test_fetch_object_reads_e_sol_and_the_nongravitational_flag_from_the_header(self) -> None:
        server = SmartServer("JPL#220", self.E_SOL, NONGRAV)
        candidate = Candidate("99942", "Apophis", "pha", "asteroid", 19.1, False, None)
        encounters = [2462240.407091969, 2462241.105770423]
        fetched = testmasses.fetch_object(horizons.Client(min_interval_s=0.0, transport=server), candidate, encounters)
        self.assertEqual(fetched.e_sol_jd, self.E_SOL)
        self.assertTrue(fetched.candidate.nongravitational)
        self.assertEqual(fetched.requests, 4)  # sonde, jambe avant, segment arriere, fenetre
        self.assertEqual(len(fetched.epochs), 101 + 5 - 0)

    def test_nongravitational_flag_from_the_header_block(self) -> None:
        self.assertFalse(horizons.nongravitational("EPOCH= 1\n"))
        self.assertTrue(horizons.nongravitational("x non-gravitational force model\n AMRAT= 1.0E-4\n A1= 0.\n"))
        self.assertFalse(horizons.nongravitational("x non-gravitational force model\n AMRAT= 0.\n A1= 0. A2= 0. A3= 0.\n"))


if __name__ == "__main__":
    unittest.main()
