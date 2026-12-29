"""Visiteurs : une solution JPL différente de celle de la doc arrête l'extraction."""

from __future__ import annotations

import unittest

from data.visitors import VISITORS, SolutionChangedError, fixture_jds, solution_of


def _response(spec: dict, **changed: str) -> dict:
    values = {"A1": spec["a1"], "A2": spec["a2"], "A3": spec["a3"], "DT": spec["dt"],
              "ALN": 1.0, "NM": 2.0, "NK": 0.0, "R0": 1.0}
    values.update(changed)
    return {"orbit": {"orbit_id": spec["solution"], "soln_date": "d", "first_obs": "a", "last_obs": "b",
                      "model_pars": [{"name": k, "value": str(v), "sigma": "1"} for k, v in values.items()]}}


class VisitorsTest(unittest.TestCase):
    def test_solution_of_the_doc_is_read(self) -> None:
        for spec in VISITORS:
            self.assertEqual(solution_of(_response(spec), spec)["a1_au_per_d2"], spec["a1"])

    def test_changed_solution_stops(self) -> None:
        spec = VISITORS[2]
        with self.assertRaises(SolutionChangedError):
            solution_of(_response(spec, A1=spec["a1"] * 1.01), spec)

    def test_control_epochs_are_ordered(self) -> None:
        for spec in VISITORS:
            jds = fixture_jds(spec)
            self.assertEqual(jds, sorted(jds))
            self.assertLess(jds[0], spec["passage_jd"])


if __name__ == "__main__":
    unittest.main()
