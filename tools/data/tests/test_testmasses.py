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
        self.assertEqual(fetched.requests, 3)  # jambe avant, segment arriere, fenetre (la fenetre porte l'en-tete : pas de sonde)
        self.assertEqual(len(fetched.epochs), 101 + 5 - 0)

    def test_a_window_straddling_e_sol_is_split_at_e_sol(self) -> None:
        window = (2459213.5, 2459217.5)  # E_sol (2459215.5) est le 3e des 5 jours
        requests = testmasses.plan_requests(testmasses.asteroid_epoch_jds(), "1 y", self.E_SOL, [window])
        days = [r for r in requests if r.kind == "list" and window[0] <= r.jds[0] <= window[1]]
        self.assertEqual([r.jds for r in days], [(2459213.5, 2459214.5), (2459215.5, 2459216.5, 2459217.5)])
        self.assertTrue(all(day >= self.E_SOL for day in days[1].jds))  # jambe directe : aucun aller-retour

    def test_a_window_entirely_after_e_sol_or_before_it_is_one_request_from_its_first_day(self) -> None:
        after = testmasses.plan_requests(testmasses.asteroid_epoch_jds(), "1 y", self.E_SOL, [(2462238.5, 2462242.5)])
        self.assertIn((2462238.5, 2462239.5, 2462240.5, 2462241.5, 2462242.5), [r.jds for r in after])
        before = testmasses.plan_requests(testmasses.asteroid_epoch_jds(), "1 y", self.E_SOL, [(2447994.5, 2447998.5)])
        self.assertIn((2447994.5, 2447995.5, 2447996.5, 2447997.5, 2447998.5), [r.jds for r in before])

    def test_e_sol_before_1976_makes_one_forward_request_and_one_per_window(self) -> None:
        grid = testmasses.asteroid_epoch_jds()
        e_sol = 2439875.5  # 1968, comme 1P
        requests = testmasses.plan_requests(grid, "1 y", e_sol, self.WINDOWS)
        self.assertEqual(len(requests), 1 + len(self.WINDOWS))
        self.assertEqual((requests[0].kind, requests[0].jds), ("step", tuple(grid)))
        self.assertEqual([r.jds[0] for r in requests[1:]], [w[0] for w in self.WINDOWS])

    def test_e_sol_after_2076_has_no_forward_leg_and_cuts_the_backward_leg_at_windows(self) -> None:
        grid = testmasses.asteroid_epoch_jds()
        e_sol = 2480000.5
        self.assertEqual(testmasses.plan_requests(grid, "1 y", e_sol, [])[0].jds, tuple(grid))
        self.assertEqual(len(testmasses.plan_requests(grid, "1 y", e_sol, [])), 1)
        requests = testmasses.plan_requests(grid, "1 y", e_sol, self.WINDOWS)
        self.assertTrue(all(r.jds[-1] < e_sol for r in requests))
        steps = [r for r in requests if r.jds[0] in grid]
        self.assertEqual(sum(len(r.jds) for r in steps), len(grid) - len([d for d in grid if self._in_window(d)]))
        for r in steps:
            for w0, w1 in self.WINDOWS:
                self.assertFalse(any(a < w1 and b > w0 for a, b in zip(r.jds, r.jds[1:])))

    def _in_window(self, jd: float) -> bool:
        return any(a <= jd <= b for a, b in self.WINDOWS)

    def test_a_comet_with_windows_requests_every_date_with_the_32_day_step(self) -> None:
        grid = testmasses.comet_epoch_jds()
        e_sol = 2460462.5  # Encke
        windows = [(2455000.5, 2455003.5), (2470000.5, 2470002.5)]
        requests = testmasses.plan_requests(grid, "32 d", e_sol, windows)
        forward = requests[0]
        self.assertEqual((forward.kind, forward.step), ("step", "32 d"))
        self.assertGreaterEqual(forward.jds[0], e_sol)
        self.assertEqual(forward.jds, tuple(d for d in grid if d >= e_sol))
        requested = {d for r in requests for d in r.jds}
        outside = [d for d in grid if not any(a <= d <= b for a, b in windows)]
        self.assertTrue(set(outside) <= requested)
        for r in requests:
            for w0, w1 in windows:
                self.assertFalse(r.kind == "step" and r.jds[0] < e_sol and any(a < w1 and b > w0 for a, b in zip(r.jds, r.jds[1:])))
        self.assertEqual(len([r for r in requests if r.kind == "list" and r.jds[0] in (w[0] for w in windows)]), 2)

    def test_adjacent_windows_leave_the_date_between_them_as_a_request_of_its_own(self) -> None:
        grid = testmasses.asteroid_epoch_jds()
        d = testmasses.jd_july_2(1990)
        windows = [(d - 3.0, d - 1.0), (d + 1.0, d + 3.0)]
        requests = testmasses.plan_requests(grid, "1 y", 2480000.5, windows)
        self.assertIn((d,), [r.jds for r in requests])
        before = [r for r in requests if r.jds[-1] == testmasses.jd_july_2(1989)]
        after = [r for r in requests if r.jds[0] == testmasses.jd_july_2(1991)]
        self.assertEqual((len(before), len(after)), (1, 1))
        # deux fenêtres collées (aucun jour entre elles) : deux requêtes de jours, aucune date de grille perdue
        touching = testmasses.plan_requests(grid, "1 y", 2480000.5, [(d - 3.0, d - 1.0), (d, d + 2.0)])
        self.assertTrue({e for r in touching for e in r.jds} >= {x for x in grid if not (d - 3.0 <= x <= d + 2.0)})

    def test_no_probe_when_the_first_useful_request_carries_the_header(self) -> None:
        server = SmartServer("JPL#220", self.E_SOL, NONGRAV)
        candidate = Candidate("99942", "Apophis", "pha", "asteroid", 19.1, False, None)
        encounters = [2462240.407091969, 2462241.105770423]
        fetched = testmasses.fetch_object(horizons.Client(min_interval_s=0.0, transport=server), candidate, encounters)
        self.assertEqual(len(server.requests), 3)  # jambe avant, segment arrière, fenêtre ; plus de sonde
        self.assertEqual(server.requests[0][1], tuple(2462238.5 + k for k in range(5)))  # 1re requête = la fenêtre
        self.assertEqual((fetched.requests, fetched.e_sol_jd, fetched.candidate.nongravitational), (3, self.E_SOL, True))
        plain = SmartServer("JPL#220", self.E_SOL)
        again = testmasses.fetch_object(
            horizons.Client(min_interval_s=0.0, transport=plain), Candidate("433", "Eros", "neo", "asteroid", 10.0, False, None), []
        )
        self.assertEqual((len(plain.requests), again.requests), (3, 3))  # sans fenêtre : la sonde reste (E_sol inconnu)
        self.assertEqual(plain.requests[0][1], (testmasses.asteroid_epoch_jds()[-1],))

    def test_the_straddling_window_rows_come_from_the_direct_legs(self) -> None:
        server = SmartServer("JPL#220", self.E_SOL)
        candidate = Candidate("1", "n", "pha", "asteroid", 10.0, False, None)
        fetched = testmasses.fetch_object(
            horizons.Client(min_interval_s=0.0, transport=server), candidate, [2459215.1]
        )
        window = fetched.windows[0]
        self.assertTrue(window[0] < self.E_SOL <= window[1])
        starts = [r[1][0] for r in server.requests if r[1][0] >= window[0] and r[1][-1] <= window[1]]
        # la requête de tête (fenêtre entière, lue avant de connaître E_sol) est perdue : une requête de plus, rare ; les
        # deux requêtes retenues commencent à w0 et à E_sol
        self.assertEqual(sorted(set(starts)), [window[0], self.E_SOL])
        self.assertEqual(starts.count(window[0]), 2)
        self.assertEqual(fetched.requests, len(server.requests))

    def test_nongravitational_model_reads_the_coefficients_and_the_g_constants_of_an_asteroid(self) -> None:
        header = (
            "Asteroid non-gravitational force model (AMRAT= m^2/kg;A1,A2,A3=au/d^2;R0=au):\n"
            "   AMRAT=  0.\n   A1= 0.                  A2= 5.481450443767E-14  A3= 0.\n"
            " Non-standard or simulated/proxy model:\n"
            "   ALN=  1.            NK=  0.       NM=  2.       NN=  5.093    R0=  1.\n\n"
            "ASTEROID comments: \n1: soln ref.= JPL#76\n"
        )
        self.assertEqual(
            horizons.nongravitational_model(header),
            {
                "amrat_m2_per_kg": 0.0, "a1_au_per_d2": 0.0, "a2_au_per_d2": 5.481450443767e-14, "a3_au_per_d2": 0.0,
                "dt_d": None, "model": {"aln": 1.0, "nk": 0.0, "nm": 2.0, "nn": 5.093, "r0_au": 1.0},
            },
        )
        self.assertTrue(horizons.nongravitational(header))

    def test_nongravitational_model_reads_a_comet_with_dt(self) -> None:
        header = (
            "Comet non-gravitational force model (AMRAT=m^2/kg;A1-A3=au/d^2;DT=days;R0=au):\n"
            "   AMRAT=  0.                                      DT=  0.\n"
            "   A1= 4.013138711452E-9   A2= 3.122973255813E-10  A3= 0.\n Standard model:\n"
            "   ALN=  .1112620426   NK=  4.6142   NM=  2.15     NN=  5.093    R0=  2.808\n\n"
            "COMET comments \n1: soln ref.= JPL#K233/28, data arc: 2009-09-10 to 2024-04-12\n"
        )
        got = horizons.nongravitational_model(header)
        self.assertEqual((got["a1_au_per_d2"], got["a2_au_per_d2"], got["dt_d"]), (4.013138711452e-9, 3.122973255813e-10, 0.0))
        self.assertEqual(got["model"], {"aln": 0.1112620426, "nk": 4.6142, "nm": 2.15, "nn": 5.093, "r0_au": 2.808})

    def test_nongravitational_model_is_none_without_the_block_and_has_no_model_without_its_constants(self) -> None:
        self.assertIsNone(horizons.nongravitational_model("EPOCH= 1\n"))
        got = horizons.nongravitational_model("x non-gravitational force model\n AMRAT= 1.0E-4\n A1= 0.\n")
        self.assertEqual((got["amrat_m2_per_kg"], got["a2_au_per_d2"], got["model"]), (1.0e-4, 0.0, None))

    def test_fetch_object_keeps_the_parameters_of_the_header(self) -> None:
        server = SmartServer("JPL#220", self.E_SOL, NONGRAV)
        candidate = Candidate("99942", "Apophis", "pha", "asteroid", 19.1, False, None)
        fetched = testmasses.fetch_object(
            horizons.Client(min_interval_s=0.0, transport=server), candidate, [2462240.407091969, 2462241.105770423]
        )
        self.assertEqual((fetched.candidate.nongrav["a1_au_per_d2"], fetched.candidate.nongrav["a2_au_per_d2"]), (4.9e-13, -2.9e-14))

    def test_nongravitational_flag_from_the_header_block(self) -> None:
        self.assertFalse(horizons.nongravitational("EPOCH= 1\n"))
        self.assertTrue(horizons.nongravitational("x non-gravitational force model\n AMRAT= 1.0E-4\n A1= 0.\n"))
        self.assertFalse(horizons.nongravitational("x non-gravitational force model\n AMRAT= 0.\n A1= 0. A2= 0. A3= 0.\n"))




class DirectBackLegTests(unittest.TestCase):
    """CA-26, décision D59 (R3) : pour une liste d'objets, chaque date < E_sol est une requête d'une seule date (§ 3.6),
    sans aller-retour d'Horizons vers le début d'un segment."""

    E_SOL = 2459215.5
    WINDOWS = [(2447994.5, 2447998.5), (2462238.5, 2462242.5)]

    def test_the_six_objects_of_the_arbitrage_are_listed(self) -> None:
        self.assertEqual(
            set(testmasses.DIRECT_BACK_LEG), {"244P", "345P", "360P", "321P", "5786", "242643"},
        )

    def test_every_date_before_e_sol_is_its_own_request_and_the_rest_is_unchanged(self) -> None:
        grid = testmasses.asteroid_epoch_jds()
        normal = testmasses.plan_requests(grid, "1 y", self.E_SOL, self.WINDOWS)
        direct = testmasses.plan_requests(grid, "1 y", self.E_SOL, self.WINDOWS, direct_back=True)
        self.assertEqual(direct[0], normal[0])  # jambe avant identique
        before = [r for r in direct[1:] if r.jds[0] < self.E_SOL]
        self.assertTrue(all(len(r.jds) == 1 and r.kind == "list" for r in before))
        wanted = {d for d in grid if d < self.E_SOL}
        wanted |= {w0 + k for w0, w1 in self.WINDOWS if w0 < self.E_SOL for k in range(5)}
        self.assertEqual({r.jds[0] for r in before}, wanted)
        after = [r for r in direct[1:] if r.jds[0] >= self.E_SOL]
        self.assertEqual(after, [r for r in normal[1:] if r.jds[0] >= self.E_SOL])

    def test_a_window_straddling_e_sol_keeps_its_forward_part_in_one_request(self) -> None:
        window = (2459213.5, 2459217.5)
        direct = testmasses.plan_requests(testmasses.asteroid_epoch_jds(), "1 y", self.E_SOL, [window], direct_back=True)
        days = [r.jds for r in direct if window[0] <= r.jds[0] <= window[1]]
        self.assertEqual(days, [(2459213.5,), (2459214.5,), (2459215.5, 2459216.5, 2459217.5)])

    def test_a_listed_object_is_planned_directly_and_the_others_are_not(self) -> None:
        for designation, direct in (("5786", True), ("433", False)):
            server = SmartServer("JPL#289", self.E_SOL)
            candidate = Candidate(designation, "n", "neo", "asteroid", 15.0, False, None)
            testmasses.fetch_object(horizons.Client(min_interval_s=0.0, transport=server), candidate, [])
            singles = [r for r in server.requests if len(r[1]) == 1]
            # une sonde d'une date dans tous les cas ; une requête par date antérieure à E_sol pour les objets listés
            self.assertEqual(len(singles) > 5, direct, designation)

    def test_a_changed_solution_of_a_listed_object_aborts_instead_of_excluding_it(self) -> None:
        class Switching(SmartServer):
            def __call__(self, url: str) -> str:  # la solution change à la 3e requête
                if len(self.requests) == 2:
                    self.source = "JPL#290"
                return super().__call__(url)

        candidate = Candidate("5786", "n", "neo", "asteroid", 15.0, False, None)
        client = horizons.Client(min_interval_s=0.0, transport=Switching("JPL#289", self.E_SOL))
        with self.assertRaises(testmasses.SolutionChangedError):
            testmasses.fetch_object(client, candidate, [])
        # un objet non listé reste exclu comme avant (HorizonsError)
        other = Candidate("433", "n", "neo", "asteroid", 15.0, False, None)
        client = horizons.Client(min_interval_s=0.0, transport=Switching("JPL#289", self.E_SOL))
        with self.assertRaises(horizons.HorizonsError):
            testmasses.fetch_object(client, other, [])


if __name__ == "__main__":
    unittest.main()
