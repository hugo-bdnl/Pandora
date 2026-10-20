"""Lancement de l'application factice, analyse de frames/centroid/zfight/stars/captures, compteurs mémoire."""
import os
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

from harness import analysis, apprun, contracts, memcounters, png
from harness.errors import ContractViolation, HarnessError
from harness.results import ALERT, FAIL, INFO, PASS

from .helpers import CATALOG, FAKE_APP, SHARED, fake_env, set_env

FAST = 0.05  # échelle de durée: 60 s -> 3 s de frames synthétiques


def run_scn(testcase, scn, mode="ok", scale=FAST, validation="off", **kw):
    old = fake_env(mode)
    testcase.addCleanup(set_env, **old)
    tmp = tempfile.TemporaryDirectory()
    testcase.addCleanup(tmp.cleanup)
    d = Path(tmp.name)
    args = apprun.build_args(scn, d, duration_s=60 * scale, warmup_s=10 * scale, validation=validation)
    return d, apprun.launch(FAKE_APP, args, timeout_s=60, **kw)


class LaunchTests(unittest.TestCase):
    def test_markers_and_outputs_conform(self):
        d, r = run_scn(self, "path", validation="on")
        self.assertTrue(all(c.status == PASS for c in apprun.check_markers(r)))
        rj, _ = apprun.load_app_outputs(d, "rs")
        self.assertEqual(apprun.check_validation_counts(rj).status, PASS)
        self.assertGreaterEqual(r.startup_s, 0.05)
        self.assertLess(r.startup_s, 5)

    def test_startup_stop_after_first_frame(self):
        old = fake_env("ok", PANDORA_FAKE_STARTUP="0.3")
        self.addCleanup(set_env, **old)
        with tempfile.TemporaryDirectory() as t:
            r = apprun.launch(FAKE_APP, apprun.build_args("path", t, duration_s=60, warmup_s=10), timeout_s=30,
                              stop_after_first_frame=True)
        self.assertTrue(0.3 <= r.startup_s < 3)
        self.assertTrue(r.killed_after_first_frame and not r.crashed)
        self.assertEqual(apprun.check_startup([r.startup_s] * 5)[0].status, PASS)
        self.assertEqual(apprun.check_startup([6.0, 7.0, 4.0])[0].status, FAIL)

    def test_crash_detected(self):
        _, r = run_scn(self, "path", "crash")
        self.assertTrue(r.crashed)
        self.assertEqual(r.exit_code, 3)
        self.assertEqual([c.status for c in apprun.check_markers(r)], [FAIL, FAIL])

    def test_missing_done_marker(self):
        _, r = run_scn(self, "path", "nomarker")
        self.assertEqual(apprun.check_markers(r)[0].status, FAIL)

    def test_validation_errors_fail_ca25(self):
        d, _ = run_scn(self, "path", "valerr", validation="on")
        rj, _ = apprun.load_app_outputs(d)
        c = apprun.check_validation_counts(rj, "x")
        self.assertEqual(c.status, FAIL)
        self.assertIn("2 erreur", c.measured)

    def test_requested_but_layer_inactive_fails_ca25(self):
        d, _ = run_scn(self, "path", "nolayer", validation="on")
        rj, _ = apprun.load_app_outputs(d)
        c = apprun.check_validation_counts(rj)
        self.assertEqual(c.status, FAIL)
        self.assertIn("layerActive=false", c.measured)
        d2, _ = run_scn(self, "path", validation="off")  # non demandée: 0 erreur suffit
        self.assertEqual(apprun.check_validation_counts(apprun.load_app_outputs(d2)[0]).status, PASS)

    def test_run_json_contract(self):
        d, _ = run_scn(self, "path", validation="on")
        rj, _ = apprun.load_app_outputs(d)
        self.assertEqual(apprun.check_run_params(rj, "path", 3.0, 0.5).status, PASS)
        self.assertEqual(apprun.check_run_params(rj, "jitter", 3.0, 0.5).status, FAIL)
        for key, bad in (("schema", "pandora-run/0"), ("resolution", {"width": 1}), ("build", "dev"), ("validation", {"requested": True})):
            with self.assertRaises(ContractViolation, msg=key):
                contracts.validate_app_run_json({**rj, key: bad})
        old_style = {k: v for k, v in rj.items() if k not in ("gitCommit", "build")}
        with self.assertRaisesRegex(ContractViolation, "gitCommit"):
            contracts.validate_app_run_json(old_style)

    def test_non_conformant_frames_csv(self):
        d, _ = run_scn(self, "path", "badcsv")
        with self.assertRaisesRegex(ContractViolation, "cpu_submit_ms"):
            apprun.load_app_outputs(d)

    def test_memory_sampling_with_injected_sampler(self):
        def sampler(pid, name):
            return {"vram": 1.0 * 2 ** 30, "ram": 0.5 * 2 ** 30}

        old = fake_env("ok", PANDORA_FAKE_STARTUP="0.6")
        self.addCleanup(set_env, **old)
        with tempfile.TemporaryDirectory() as t:
            r = apprun.launch(FAKE_APP, apprun.build_args("path", t, duration_s=1, warmup_s=1), timeout_s=30,
                              sample_memory=True, sampler=sampler, sample_period_s=0.1)
        self.assertGreaterEqual(len(r.memory), 2)
        self.assertTrue(all(c.status == PASS for c in apprun.check_memory(r.memory)))
        over = apprun.check_memory([{"vram": 5 * 2 ** 30, "ram": 1.0}])
        self.assertEqual(over[1].status, FAIL)
        self.assertEqual(apprun.check_memory([{"vram": float("nan"), "ram": 1.0}])[1].status, FAIL)

    def test_launch_missing_exe(self):
        with self.assertRaises(HarnessError):
            apprun.launch(["definitely-not-an-exe-xyz"], [], timeout_s=5)


class FrameAnalysisTests(unittest.TestCase):
    def frames(self, mode="ok", scn="path"):
        d, _ = run_scn(self, scn, mode, scale=0.25)  # 15 s + 2,5 s de chauffe
        return contracts.load_frames(d / "frames.csv")

    def test_warmup_detection_and_stats(self):
        fr = self.frames()
        win, dropped = analysis.select_window(fr, 15.0, 2.5)
        self.assertTrue(dropped)
        self.assertLess(len(win["t_wall_s"]), len(fr["t_wall_s"]))
        self.assertAlmostEqual(win["t_wall_s"][-1] - win["t_wall_s"][0], 15.0, delta=0.05)
        st = analysis.frame_stats(win)
        self.assertAlmostEqual(st["fpsMedian"], 144.0, delta=0.5)
        self.assertLess(st["frameMsP99"], 7.1)
        self.assertEqual([c.status for c in analysis.check_path_run(st)], [PASS, PASS, PASS, INFO])
        self.assertEqual(analysis.check_path_altitude(st).status, PASS)

    def test_warmup_is_always_removed_by_default_and_detection_is_optional(self):
        fr = self.frames()
        _, dropped = analysis.select_window(fr, 15.0, 2.5)
        self.assertTrue(dropped)
        win, dropped2 = analysis.select_window(fr, 17.5, 2.5, warmup_in_file=None)  # ancien fichier sans chauffe
        self.assertFalse(dropped2)
        self.assertEqual(win, fr)

    def test_slow_run_fails_ca20(self):
        c = analysis.check_path_run(analysis.frame_stats(self.frames("slow")))
        self.assertEqual([x.status for x in c[:3]], [FAIL, FAIL, PASS])  # 33 fps ; p99 30 ms ; 0 bornage

    def test_clamp_fails_ca20(self):
        st = analysis.frame_stats(self.frames("clamp"))
        self.assertEqual(st["clampCount"], 1)
        self.assertEqual(analysis.check_path_run(st)[2].status, FAIL)

    def test_gpu_alert_over_9ms(self):
        st = analysis.frame_stats(self.frames())
        st["gpuTotalMsMedian"] = 9.5
        self.assertEqual(analysis.check_path_run(st)[3].status, ALERT)

    def test_drawcalls_reports_submit_time(self):
        c = analysis.check_drawcalls(analysis.frame_stats(self.frames(scn="drawcalls")))
        self.assertEqual(c.status, INFO)
        self.assertIn("1.200", c.measured)

    def test_p99_nearest_rank_is_not_interpolated(self):
        fr = {"t_wall_s": [0.0], "cpu_frame_ms": [1.0], "cpu_submit_ms": [1.0], "gpu_total_ms": [1.0], "sim_clamped": [0.0],
              "cam_altitude_m": [2.0]}
        t = 0.0
        for i in range(200):
            t += 0.030 if i == 0 else 0.010  # un seul intervalle de 30 ms sur 200: p99 = rang 198 -> 10 ms
            fr["t_wall_s"].append(t)
            for k in ("cpu_frame_ms", "cpu_submit_ms", "gpu_total_ms", "sim_clamped", "cam_altitude_m"):
                fr[k].append(fr[k][0])
        self.assertAlmostEqual(analysis.frame_stats(fr)["frameMsP99"], 10.0, places=6)


class ScenarioFileTests(unittest.TestCase):
    def test_jitter_ok_and_fail(self):
        d, _ = run_scn(self, "jitter", scale=0.05)
        self.assertEqual(analysis.check_jitter(d / "centroid.csv").status, PASS)
        d2, _ = run_scn(self, "jitter", "jitter", scale=0.05)
        self.assertEqual(analysis.check_jitter(d2 / "centroid.csv").status, FAIL)

    def test_jitter_empty_mask(self):
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "c.csv"
            p.write_text("frame,cx_px,cy_px\n0,960,540\n1,nan,nan\n", encoding="utf-8")
            c = analysis.check_jitter(p)
        self.assertEqual(c.status, FAIL)
        self.assertIn("masque vide", c.detail)

    def test_zfight_ok_and_fail(self):
        d, _ = run_scn(self, "zfight", scale=0.1)
        self.assertEqual([c.status for c in analysis.check_zfight(d / "zfight.csv")], [PASS, PASS, PASS])
        d2, _ = run_scn(self, "zfight", "zfight", scale=0.1)
        self.assertEqual([c.status for c in analysis.check_zfight(d2 / "zfight.csv")], [PASS, FAIL, PASS])

    def test_zfight_missing_phase_is_failure(self):
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "z.csv"
            p.write_text("frame,phase,blue_px\n0,origin,0\n1,origin,0\n", encoding="utf-8")
            cs = analysis.check_zfight(p)
        self.assertEqual([c.status for c in cs], [PASS, FAIL, FAIL])  # phase far absente ; colonnes de couverture absentes

    def test_zfight_low_red_coverage_fails(self):
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "z.csv"
            p.write_text("frame,phase,blue_px,red_px,footprint_px\n0,origin,0,10,1000\n1,far,0,1000,1000\n", encoding="utf-8")
            cs = analysis.check_zfight(p)
        self.assertEqual([c.status for c in cs], [PASS, PASS, FAIL])

    def test_jitter_without_mask_column_fails(self):
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "c.csv"
            p.write_text("frame,cx_px,cy_px\n0,960,540\n1,960,540\n", encoding="utf-8")
            self.assertEqual(analysis.check_jitter(p).status, FAIL)

    def test_stars_ok_and_offset(self):
        d, _ = run_scn(self, "stars", scale=0.05)
        self.assertEqual([c.status for c in analysis.check_stars(d / "stars.csv", CATALOG)], [PASS, INFO])
        d2, _ = run_scn(self, "stars", "starsoff", scale=0.05)
        self.assertEqual(analysis.check_stars(d2 / "stars.csv", CATALOG)[1].status, ALERT)

    def test_brightest_stars_exclude_sun_and_sorted(self):
        st = analysis.brightest_stars(CATALOG)
        self.assertEqual(len(st), 20)
        self.assertEqual(st[0]["id"], "32263")  # Sirius
        self.assertEqual([s["mag"] for s in st], sorted(s["mag"] for s in st))
        self.assertTrue(all(s["mag"] > -20 for s in st))

    def test_star_direction_is_unit_and_px_angle(self):
        v = analysis.star_direction([1.0, 2.0, 2.0])
        self.assertAlmostEqual(sum(x * x for x in v), 1.0)
        # f = 540 / tan(30 deg) = 935,3 px ; un pixel au centre = atan(1/f) = 0,0613 degré
        self.assertAlmostEqual(np.degrees(analysis.px_angle_rad(1080)), 0.0613, delta=0.0005)

    def test_shots_ok_and_defects(self):
        d, _ = run_scn(self, "shots", scale=0.05)
        self.assertTrue(all(c.status == PASS for c in analysis.check_shots(d)))
        d2, _ = run_scn(self, "shots", "badshots", scale=0.05)
        st = [c.status for c in analysis.check_shots(d2)]
        self.assertEqual(st, [PASS, PASS, FAIL, FAIL, PASS, PASS])  # 3 uniforme, 4 absente


class PngAndCountersTests(unittest.TestCase):
    def test_png_roundtrip(self):
        img = np.random.default_rng(1).integers(0, 255, (8, 9, 3), dtype=np.uint8)
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "a.png"
            png.write_rgb(p, img)
            np.testing.assert_array_equal(png.read(p), img)
            p.write_bytes(b"not a png")
            with self.assertRaises(ContractViolation):
                png.read(p)

    def test_png_real_asset_with_filters(self):
        info = png.stats(SHARED / "assets" / "textures" / "sun_2k.png")
        self.assertGreater(info["width"], 100)
        self.assertGreater(info["stddev"], 0)

    def test_typeperf_parser(self):
        text = ('"(PDH-CSV 4.0)","\\\\H\\GPU Process Memory(pid_12_luid_0_phys_0)\\Dedicated Usage",'
                '"\\\\H\\GPU Process Memory(pid_12_luid_0_phys_1)\\Dedicated Usage","\\\\H\\Process(pandora-proto)\\Private Bytes"\n'
                '"10/15/2026 12:00:01.000","1000","500","3000"\n'
                '"10/15/2026 12:00:02.000"," ","700","4000"\n'
                'Exiting, please wait...\nThe command completed successfully.\n')
        rows = memcounters.parse_typeperf_csv(text)
        self.assertEqual(rows, [{"vram": 1500.0, "ram": 3000.0}, {"vram": 700.0, "ram": 4000.0}])
        self.assertEqual(memcounters.peaks(rows).ram_bytes, 4000.0)
        with self.assertRaises(HarnessError):
            memcounters.parse_typeperf_csv("garbage")
        self.assertEqual(memcounters.vram_counter(7), r"\GPU Process Memory(pid_7*)\Dedicated Usage")

    def test_peaks_ignore_nan_vram_whatever_the_order(self):
        nan = float("nan")
        for rows in ([{"vram": nan, "ram": 1.0}, {"vram": 5.0, "ram": 2.0}], [{"vram": 5.0, "ram": 2.0}, {"vram": nan, "ram": 1.0}]):
            self.assertEqual(memcounters.peaks(rows).vram_bytes, 5.0)
        self.assertNotEqual(memcounters.peaks([{"vram": nan, "ram": 1.0}]).vram_bytes, memcounters.peaks([{"vram": nan, "ram": 1.0}]).vram_bytes)

    def test_default_sampler_uses_gpu_counter_only_and_ctypes_ram(self):
        calls = []
        old = memcounters.typeperf_once
        memcounters.typeperf_once = lambda c, timeout_s=10.0: calls.append(c) or {"vram": 42.0, "ram": 0.0}
        self.addCleanup(setattr, memcounters, "typeperf_once", old)
        if sys.platform != "win32":
            self.skipTest("Windows seulement")
        s = memcounters.default_sampler(os.getpid(), "python")
        self.assertEqual(calls, [[memcounters.vram_counter(os.getpid())]])
        self.assertEqual(s["vram"], 42.0)
        self.assertGreater(s["ram"], 1_000_000)

    def test_private_bytes_of_own_process(self):
        if sys.platform != "win32":
            self.skipTest("Windows seulement")
        self.assertGreater(memcounters.private_bytes_ctypes(os.getpid()), 1_000_000)


if __name__ == "__main__":
    unittest.main()


class ConventionTests(unittest.TestCase):
    """Conventions communes G5 : warp par défaut, run.json.physics, sim_clamped, cpu_submit_ms (CA-28 amendé), stars-offaxis."""

    def outputs(self, scn, mode="ok", **extra):
        old = fake_env(mode, **extra)
        self.addCleanup(set_env, **old)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        d = Path(tmp.name)
        apprun.launch(FAKE_APP, apprun.build_args(scn, d, duration_s=3.0, warmup_s=0.5), timeout_s=60)
        rj, frames = apprun.load_app_outputs(d, "rs")
        return d, rj, frames

    def test_harness_never_passes_warp_flag(self):
        d, _, _ = self.outputs("path")
        self.assertNotIn("--warp-years-per-s", (d / "argv.txt").read_text(encoding="utf-8"))

    def test_warp_defaults_per_scenario(self):
        for scn in ("path", "jitter", "free", "zfight", "drawcalls", "shots", "stars"):
            _, rj, fr = self.outputs(scn)
            self.assertEqual(apprun.check_warp_default(rj, fr, scn, 0.5).status, PASS, scn)

    def test_wrong_warp_fails(self):
        _, rj, fr = self.outputs("drawcalls", "badwarp")  # le fake avance à 1 an/s au lieu de 0
        self.assertEqual(apprun.check_warp_default(rj, fr, "drawcalls", 0.5).status, FAIL)
        _, rj, fr = self.outputs("path")
        self.assertEqual(apprun.check_warp_default(rj, fr, "shots", 0.5).status, FAIL)  # path n'est pas figé

    def test_physics_block(self):
        _, rj, fr = self.outputs("path")
        self.assertEqual([c.status for c in apprun.check_physics_json(rj, fr, "path")], [PASS, PASS])
        _, rj, fr = self.outputs("drawcalls")
        self.assertEqual(apprun.check_physics_json(rj, fr, "drawcalls")[0].status, PASS)
        _, rj, fr = self.outputs("path", "nophysics")
        self.assertEqual(apprun.check_physics_json(rj, fr, "path")[0].status, FAIL)

    def test_physics_values_are_validated(self):
        _, rj, fr = self.outputs("path")
        for bad in ({"clampCount": 0, "steps": 0, "busyRatio": 0.4}, {"clampCount": 0, "steps": 5, "busyRatio": 1.5},
                    {"clampCount": -1, "steps": 5, "busyRatio": 0.1}, {"clampCount": 0, "steps": 5}):
            self.assertEqual(apprun.check_physics_json({**rj, "physics": bad}, fr, "path")[0].status, FAIL, bad)

    def test_sim_clamped_without_counter_fails(self):
        _, rj, fr = self.outputs("path", "clamp")
        self.assertEqual(sum(fr["sim_clamped"]), 1)
        self.assertEqual(apprun.check_physics_json(rj, fr, "path")[1].status, PASS)
        rj2 = {**rj, "physics": {**rj["physics"], "clampCount": 0}}
        self.assertEqual(apprun.check_physics_json(rj2, fr, "path")[1].status, FAIL)

    def test_submit_definition(self):
        _, _, fr = self.outputs("drawcalls")
        self.assertEqual(apprun.check_submit_definition(fr, "drawcalls").status, PASS)
        self.assertEqual(apprun.check_submit_definition({**fr, "cpu_submit_ms": [9.9] * len(fr["cpu_frame_ms"])}, "drawcalls").status, FAIL)
        self.assertEqual(apprun.check_submit_definition({**fr, "cpu_submit_ms": [0.0] * len(fr["cpu_frame_ms"])}, "drawcalls").status, FAIL)

    def test_stars_offaxis_ok_and_biased(self):
        d, _, _ = self.outputs("stars", PANDORA_FAKE_OFFAXIS="1")
        self.assertEqual([c.status for c in analysis.check_stars_offaxis(d / "stars-offaxis.csv", CATALOG)], [PASS, INFO, PASS])
        d2, _, _ = self.outputs("stars", PANDORA_FAKE_OFFAXIS="bad")
        self.assertEqual(analysis.check_stars_offaxis(d2 / "stars-offaxis.csv", CATALOG)[1].status, ALERT)

    def test_stars_offaxis_on_axis_file_is_flagged_and_missing_columns_fail(self):
        d, _, _ = self.outputs("stars", PANDORA_FAKE_OFFAXIS="1")
        p = d / "stars-offaxis.csv"
        self.assertEqual(analysis.check_stars_offaxis(d / "stars.csv", CATALOG)[0].status, FAIL)  # pas d'aim_*
        lines = p.read_text(encoding="utf-8").splitlines()
        rows = [lines[0]]
        for ln in lines[1:]:  # visée remplacée par la direction de l'étoile : décalage 0
            sid = ln.split(",")[0]
            st = next(s for s in analysis.brightest_stars(CATALOG) if s["id"] == sid)
            dd = analysis.star_direction(st["pc"])
            rows.append(f"{sid},960,540,{dd[0]:.9f},{dd[1]:.9f},{dd[2]:.9f}")
        p.write_text("\n".join(rows) + "\n", encoding="utf-8")
        self.assertEqual(analysis.check_stars_offaxis(p, CATALOG)[2].status, FAIL)

    def test_reference_projection_hand_computed(self):
        import math
        t = math.radians(10.0)
        x, y = analysis._project([math.cos(t), math.sin(t), 0.0], [1.0, 0.0, 0.0], 1920, 1080)  # visée +X, haut +Z, +Y à gauche
        self.assertAlmostEqual(x, (1 - (1 / math.tan(math.radians(30))) / (16 / 9) * math.tan(t)) / 2 * 1920, places=6)
        self.assertAlmostEqual(x, 795.08, delta=0.01)
        self.assertAlmostEqual(y, 540.0, places=6)
        z = analysis._project([math.cos(t), 0.0, math.sin(t)], [1.0, 0.0, 0.0], 1920, 1080)  # au-dessus : y image plus petit
        self.assertLess(z[1], 540.0)


class DecadeTests(unittest.TestCase):
    def test_gpu_by_decade_and_stdev(self):
        from harness import analysis, stats
        fr = {"cam_altitude_m": [2.0, 5.0, 50.0, 1e26, 0.0], "gpu_total_ms": [1.0, 3.0, 7.0, 9.0, 99.0], "gpu_planets_ms": [1.0] * 5}
        d = analysis.gpu_by_decade(fr)
        self.assertEqual(sorted(d), [0, 1, 26])
        self.assertEqual(d[0], {"frames": 2, "planets": 1.0, "total": 2.0})
        self.assertEqual(d[26]["total"], 9.0)
        self.assertAlmostEqual(stats.stdev([1.0, 3.0]), 2 ** 0.5)
        self.assertEqual(stats.stdev([4.0]), 0.0)
