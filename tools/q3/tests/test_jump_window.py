"""Fenêtre de débit CA-80 et saut de date : trace synthétique de la répétition q3-jump (saut vers 1980 à 4,6 s, cran 1 an/s à 6,0 s)."""
import json
import tempfile
import unittest
from pathlib import Path

from harness import contracts
from harness.results import ALERT, FAIL, PASS
from q3 import config, product

Y = product.JULIAN_YEAR_S
DT = 0.0075
T0_2026, T1980 = 0.0, (1980.0 - 2000.0) * Y


def trace(jump_at=4.6, notch_at=6.0, end=21.9, notch_rate=1.0, jump_to=T1980, jitter=True):
    """(t_wall_s, sim_t_tdb_s) : 2026 à l'arrêt, saut à `jump_at`, arrêt jusqu'au cran, puis `notch_rate` an/s ; gigue de ±1e5 s (la vraie, <= 2,6e6 s, est une borne de l.écart d.image à image)."""
    rows, sim, t, i = [], (2026.0 - 2000.0) * Y, 0.0, 0
    while t <= end:
        if jump_at is not None and abs(t - jump_at) < DT / 2:
            sim = jump_to
        elif t >= notch_at:
            sim += DT * notch_rate * Y
        shown = sim + (1.0e5 * (1 if i % 7 == 3 else -1 if i % 11 == 5 else 0) if jitter else 0.0)
        rows.append((round(t, 6), shown))
        t, i = t + DT, i + 1
    return rows


def write_pass(rows):
    d = Path(tempfile.mkdtemp(prefix="q3-jump-"))
    head = "frame,t_wall_s,cpu_frame_ms,cpu_active_ms,cpu_wait_ms,cpu_submit_ms,gpu_total_ms,sim_t_tdb_s,sim_clamped,cam_altitude_m,sim_stale"
    lines = [head] + [f"{i},{t},6,3,3,1,3,{s!r},0,1e7,0" for i, (t, s) in enumerate(rows)]
    (d / "frames.csv").write_text("\n".join(lines) + "\n", encoding="utf-8")
    run = {"schema": contracts.RUN_SCHEMA, "build": "release", "profiling": False, "gitCommit": "abc", "adapter": {}, "driver": {},
           "presentModeRequested": "fifo", "presentModeObtained": "fifo", "resolution": [1920, 1080],
           "validation": {"requested": False, "layerActive": False, "errors": 0, "warnings": 0, "firstMessages": []},
           "warmupS": 0, "durationS": 0, "scenario": None}
    (d / "run.json").write_text(json.dumps(run), encoding="utf-8")
    return d


def names(cs, frag):
    return [c for c in cs if frag in c.name]


class JumpWindowTest(unittest.TestCase):
    def test_the_old_window_before_the_jump_gave_a_negative_rate(self):
        # reproduit la répétition : chauffe de 3 s, le saut (4,6 s) est dans la fenêtre ; sans tronquer, le débit est
        # négatif (-1,59 an/s entre bords, environ -0,2 an/s en pente par moindres carrés) et échoue
        rows = trace()
        w = [r for r in rows if r[0] >= 3.0]
        raw = product.years_per_s({"t_wall_s": [r[0] for r in w], "sim_t_tdb_s": [r[1] for r in w]})
        self.assertLess(raw, 0.0)

    def test_the_part_before_the_jump_is_excluded_and_the_rate_is_about_one_year_per_second(self):
        p = product.analyze_pass(write_pass(trace()), "passe 1", warmup_s=3.0)
        # la fenêtre commence juste après le saut (4,6 s) : il reste 1,4 s à l'arrêt avant le cran, d'où ~0,92 : jamais négatif
        self.assertGreater(p.years_per_s, 0.9)
        self.assertGreaterEqual(p.sim_start_tdb_s, T1980 - 2e6)
        self.assertLess(p.sim_end_tdb_s, product.RANGE_MAX_TDB_S)
        self.assertEqual(p.jumps, 1)
        self.assertAlmostEqual(p.trimmed_s, 1.6, delta=0.05)

    def test_a_window_that_starts_on_the_notch_measures_one_year_per_second(self):
        p = product.analyze_pass(write_pass(trace()), "passe 1", warmup_s=8.0)
        self.assertAlmostEqual(p.years_per_s, 1.0, delta=0.002)
        self.assertEqual((p.jumps, p.trimmed_s), (0, 0.0))
        self.assertEqual(product.RATE_MIN_YEARS_PER_S <= p.years_per_s, True)

    def test_a_jump_in_the_window_is_reported_never_swallowed(self):
        cs = product.ca80_checks([product.analyze_pass(write_pass(trace()), "passe 1", warmup_s=3.0)], min_passes=1, min_window_s=8.0)
        c = names(cs, "discontinuité de date")
        self.assertEqual([x.status for x in c], [ALERT])
        self.assertIn("1 discontinuité", c[0].measured)

    def test_a_backward_step_is_reported_too(self):
        rows = trace(jump_at=None, notch_at=0.0)
        k = next(i for i, r in enumerate(rows) if r[0] >= 12.0)
        rows = [(t, s - 5.0 * Y if i >= k else s) for i, (t, s) in enumerate(rows)]
        p = product.analyze_pass(write_pass(rows), "passe 1", warmup_s=3.0)
        self.assertEqual(p.jumps, 1)
        self.assertGreater(p.years_per_s, 0.99)

    def test_jitter_alone_is_not_a_discontinuity(self):
        p = product.analyze_pass(write_pass(trace(jump_at=None, notch_at=0.0)), "passe 1", warmup_s=3.0)
        self.assertEqual(p.jumps, 0)
        self.assertEqual(product.ca80_checks([p], 1, 8.0).count(None), 0)
        self.assertEqual(names(product.ca80_checks([p], 1, 8.0), "discontinuité"), [])

    def test_a_missed_click_on_the_notch_still_fails(self):
        for warm in (3.0, 8.0):
            p = product.analyze_pass(write_pass(trace(notch_rate=0.0)), "passe 1", warmup_s=warm)
            cs = product.ca80_checks([p], min_passes=1, min_window_s=8.0)
            self.assertEqual(names(cs, "débit physique")[0].status, FAIL, warm)

    def test_a_missed_jump_still_fails_the_range_check(self):
        # « Go » manqué : départ 2026 à 1 an/s sur 21 s ne sort pas de la plage, mais une trace qui atteint la borne échoue
        rows = trace(jump_at=None, notch_at=0.0)
        rows = [(t, min(s, product.RANGE_MAX_TDB_S) if t > 10 else s) for t, s in rows]
        rows = [(t, s + 50.0 * Y if t > 10 else s) for t, s in rows]
        p = product.analyze_pass(write_pass(rows), "passe 1", warmup_s=3.0)
        cs = product.ca80_checks([p], min_passes=1, min_window_s=8.0)
        self.assertEqual(names(cs, "plage de simulation")[0].status, FAIL)

    def test_rehearsal_window_now_starts_after_the_jump_and_the_notch(self):
        c = config.rehearsal_config(Path("."), Path("."), Path("."), "m")
        self.assertGreater(c.warmup_s, 6.0)       # cran 1 an/s vers 6,0 s dans la répétition
        p = product.analyze_pass(write_pass(trace()), "passe 1", warmup_s=c.warmup_s)
        cs = product.ca80_checks([p], min_passes=1, min_window_s=c.min_window_s)
        self.assertEqual(names(cs, "débit physique")[0].status, PASS)
        self.assertEqual(names(cs, "discontinuité"), [])

    def test_official_warmup_is_after_the_jump_and_the_notch(self):
        # durées officielles : saut ~4,6 s et cran ~6,0 s après la première image (même script, mêmes pauses) ; chauffe de 10 s
        p = product.analyze_pass(write_pass(trace(end=80.0)), "passe 1", warmup_s=10.0)
        self.assertEqual(p.jumps, 0)
        self.assertAlmostEqual(p.years_per_s, 1.0, delta=0.001)


class StaleEdgeFrameTest(unittest.TestCase):
    """Une image de bord périmée (25 j de retard, D93) ne doit pas faire tomber le débit sous le seuil."""

    def test_a_stale_last_frame_does_not_fail_the_rate(self):
        n, dt = 9901, 60.0 / 9900
        t = [i * dt for i in range(n)]
        sim = [x * Y for x in t]
        sim[-1] -= 25 * 86_400.0
        rate = product.years_per_s({"t_wall_s": t, "sim_t_tdb_s": sim})
        self.assertGreaterEqual(rate, product.RATE_MIN_YEARS_PER_S)
        self.assertAlmostEqual(rate, 1.0, places=4)

    def test_a_missed_notch_still_fails(self):
        t = [i * 0.01 for i in range(6000)]
        self.assertEqual(product.years_per_s({"t_wall_s": t, "sim_t_tdb_s": [0.0] * 6000}), 0.0)


if __name__ == "__main__":
    unittest.main()
