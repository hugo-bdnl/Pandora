import contextlib
import io
import json
import os
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path
from unittest import mock

from harness import campaign
from harness.results import FAIL, INFO, PASS, Check
from q3 import config, power, run_q3, summary

ROOT = Path(__file__).resolve().parents[3]
T0 = datetime(2026, 11, 19, 5, 0, 0, tzinfo=timezone.utc)
T1 = T0 + timedelta(hours=1)
GIT = {"commit": "a" * 40, "branch": "b", "dirtyTracked": False, "dirtyFiles": []}


class Recorder:
    """Faux SetThreadExecutionState : consigne les appels, rend un état précédent non nul."""

    def __init__(self, ret=1):
        self.calls, self.ret = [], ret

    def __call__(self, flags):
        self.calls.append(flags)
        return self.ret


class KeepAwakeTest(unittest.TestCase):
    def test_flags_are_continuous_system_and_display_required(self):
        self.assertEqual(power.KEEP_AWAKE, 0x80000000 | 0x1 | 0x2)
        self.assertEqual(power.ES_CONTINUOUS, 0x80000000)

    def test_sleep_is_prevented_during_the_body_then_restored(self):
        rec, seen = Recorder(), []
        code = power.run_awake(lambda: seen.append(list(rec.calls)) or 7, rec)
        self.assertEqual(code, 7)
        self.assertEqual(seen, [[power.KEEP_AWAKE]])                          # actif pendant le corps
        self.assertEqual(rec.calls, [power.KEEP_AWAKE, power.ES_CONTINUOUS])  # rétabli ensuite

    def test_state_is_restored_even_when_the_body_raises(self):
        rec = Recorder()
        with self.assertRaises(ZeroDivisionError):
            power.run_awake(lambda: 1 / 0, rec)
        self.assertEqual(rec.calls, [power.KEEP_AWAKE, power.ES_CONTINUOUS])

    def test_a_failed_prevention_refuses_before_running_the_body(self):
        ran = []
        with self.assertRaises(power.PowerError):
            power.run_awake(lambda: ran.append(1) or 0, Recorder(ret=0))
        self.assertEqual(ran, [])

    @unittest.skipUnless(sys.platform == "win32", "Windows seulement")
    def test_the_real_api_accepts_the_flags_and_restores(self):
        self.assertNotEqual(power.windows_set_state(power.KEEP_AWAKE), 0)
        self.assertNotEqual(power.windows_set_state(power.ES_CONTINUOUS), 0)


class SleepLogTest(unittest.TestCase):
    def test_no_event_means_clean(self):
        chk = power.check_sleeps(T0, T1, lambda a, b: power.QUERY_OK + "\n")
        self.assertTrue(chk.clean)
        self.assertIn("aucune veille", chk.describe())

    def test_a_kernel_power_42_event_is_a_sleep(self):
        out = "2026-11-19T05:27:41.7088072Z\n" + power.QUERY_OK + "\n"      # événement de la campagne n° 1 (06:27:41 locale)
        chk = power.check_sleeps(T0, T1, lambda a, b: out)
        self.assertFalse(chk.clean)
        self.assertTrue(chk.proven)
        self.assertEqual(chk.sleeps, (datetime(2026, 11, 19, 5, 27, 41, 708807, tzinfo=timezone.utc),))
        self.assertIn("05:27:41Z", chk.describe())

    def test_an_unreadable_log_is_never_an_absence_of_sleep(self):
        for out in ("", "Get-WinEvent : accès refusé\n", "n'importe quoi\nQUERY-OK\n"):
            chk = power.check_sleeps(T0, T1, lambda a, b, o=out: o)
            self.assertFalse(chk.clean, out)
            self.assertFalse(chk.proven, out)

    def test_a_failing_query_process_is_reported_not_raised(self):
        def boom(a, b):
            raise FileNotFoundError("powershell")
        chk = power.check_sleeps(T0, T1, boom)
        self.assertFalse(chk.clean)
        self.assertIn("FileNotFoundError", chk.error)

    def test_the_query_targets_event_42_of_kernel_power_on_the_interval(self):
        cmd = " ".join(power.powershell_query(T0, T1))
        for part in ("Microsoft-Windows-Kernel-Power", "Id=42,506;", "LogName='System'", "NoMatchingEventsFound", power.QUERY_OK):
            self.assertIn(part, cmd)

    def test_modern_standby_entry_506_counts_but_exits_do_not(self):
        self.assertEqual(power.SLEEP_EVENT_IDS, (42, 506))
        cmd = " ".join(power.powershell_query(T0, T1))
        for exit_id in ("107", "507"):
            self.assertNotRegex(cmd, rf"Id=[^;]*{exit_id}")                 # une sortie de veille n'est pas une veille
        # une entrée 506 rendue par la requête est une veille
        out = "2026-11-19T05:10:00.1234567Z\n" + power.QUERY_OK + "\n"
        chk = power.check_sleeps(T0, T1, lambda a, b: out)
        self.assertFalse(chk.clean)
        self.assertIn("506", chk.describe())

    @unittest.skipUnless(sys.platform == "win32", "Windows seulement")
    def test_the_real_journal_can_be_queried_on_an_empty_interval(self):
        start = datetime(2001, 1, 1, tzinfo=timezone.utc)
        chk = power.check_sleeps(start, start + timedelta(minutes=1))
        self.assertTrue(chk.clean, chk.describe())

    @unittest.skipUnless(sys.platform == "win32", "Windows seulement")
    def test_the_real_journal_finds_the_sleep_of_campaign_one(self):
        # Kernel-Power 42 à 06:27:41 (heure locale, 05:27:41Z) le 2026-11-19 : journal de cette machine
        chk = power.check_sleeps(datetime(2026, 11, 19, 5, 27, 0, tzinfo=timezone.utc), datetime(2026, 11, 19, 5, 28, 30, tzinfo=timezone.utc))
        if chk.proven and not chk.sleeps:
            self.skipTest("événement absent du journal de cette machine (journal purgé ou autre poste)")
        self.assertTrue(chk.proven, chk.describe())
        self.assertEqual(len(chk.sleeps), 1)


class CampaignIntegrationTest(unittest.TestCase):
    def out_dir(self):
        return Path(tempfile.mkdtemp(prefix="q3-power-"))

    def cfg(self, out, official=True):
        make = config.official_config if official else config.rehearsal_config
        return make(ROOT, out / "portable", out, "m")

    def finish(self, out, sleep, stamp="S"):
        if not (out / "steps" / "probe").exists():
            campaign.write_step(out, "probe", [Check("Q3-portable", "x", PASS)], {"commit": "c"})
        with contextlib.redirect_stdout(io.StringIO()):
            code = run_q3.finish(self.cfg(out), {"commit": "c", "branch": "b"}, {}, 1.0, run_q3.steps.Context(), stamp, [], 1.0, sleep)
        return code, (out / "summary.md").read_text(encoding="utf-8")

    def test_a_sleep_makes_the_campaign_non_official_and_marks_the_folder(self):
        out = self.out_dir()
        code, text = self.finish(out, power.SleepCheck(T0, T1, (T0 + timedelta(minutes=27),)))
        self.assertEqual(code, 1)
        self.assertIn("NON OFFICIELLE", text)
        self.assertNotIn("mesures OFFICIELLES", text)
        self.assertIn("aucune mise en veille pendant la campagne", text)       # ligne FAIL de la synthèse
        self.assertTrue((out / run_q3.INVALID_MARKER).is_file())
        self.assertFalse(json.loads((out / "summary.json").read_text(encoding="utf-8"))["official"])

    def test_an_unreadable_journal_also_makes_it_non_official(self):
        out = self.out_dir()
        code, text = self.finish(out, power.SleepCheck(T0, T1, error="accès refusé"))
        self.assertEqual(code, 1)
        self.assertIn("NON OFFICIELLE", text)
        self.assertTrue((out / run_q3.INVALID_MARKER).is_file())

    def test_a_quiet_night_keeps_the_campaign_official(self):
        out = self.out_dir()
        _, text = self.finish(out, power.SleepCheck(T0, T1))
        self.assertIn("mesures OFFICIELLES", text)
        self.assertFalse((out / run_q3.INVALID_MARKER).exists())
        self.assertIn("aucune veille", text)                                    # consigné dans l'en-tête

    def test_non_official_campaign_downgrades_the_written_steps(self):
        out = self.out_dir()
        campaign.write_step(out, "probe", [Check("Q3-portable", "x", PASS)], {"commit": "c", "official": True})
        self.finish(out, power.SleepCheck(T0, T1, (T0,)))
        for name in ("measure.json", "campaign.json"):
            d = json.loads((out / "steps" / "probe" / name).read_text(encoding="utf-8"))
            self.assertIs(d["perf"]["official"], False, name)
            self.assertIs(d["official"], False, name)
            self.assertIn("NON OFFICIELLE", d["officialInvalidReason"], name)
        self.assertEqual(json.loads((out / "steps" / "probe" / "measure.json").read_text(encoding="utf-8"))["perf"]["commit"], "c")

    def test_a_quiet_night_leaves_the_steps_official(self):
        out = self.out_dir()
        campaign.write_step(out, "probe", [Check("Q3-portable", "x", PASS)], {"commit": "c", "official": True})
        self.finish(out, power.SleepCheck(T0, T1))
        d = json.loads((out / "steps" / "probe" / "measure.json").read_text(encoding="utf-8"))
        self.assertIs(d["perf"]["official"], True)
        self.assertNotIn("officialInvalidReason", d)

    def test_the_marker_survives_a_later_resume_and_blocks_it(self):
        out = self.out_dir()
        self.finish(out, power.SleepCheck(T0, T1, (T0,)))
        _, text = self.finish(out, power.SleepCheck(T0, T1), "S2")
        self.assertIn("NON OFFICIELLE", text)                                   # une reprise propre ne blanchit pas le dossier
        marker = run_q3.invalid_marker_text(out)
        for official in (True, False):
            problems, _ = run_q3.preflight(self.cfg(out, official), GIT, [], 1.0, "t", [], frozenset(), marker)
            self.assertTrue(any("campagne marquée NON OFFICIELLE" in p and "official-invalide" in p for p in problems), official)

    def test_main_prevents_sleep_for_the_whole_campaign_and_restores_on_exception(self):
        rec = Recorder()
        out = self.out_dir()
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), \
                mock.patch.object(power, "default_set_state", return_value=rec), \
                mock.patch.object(run_q3, "run_campaign", side_effect=RuntimeError("boom")):
            with self.assertRaises(RuntimeError):
                run_q3.main(["--rehearsal", "--out", str(out)])
        self.assertEqual(rec.calls, [power.KEEP_AWAKE, power.ES_CONTINUOUS])

    def test_main_refuses_when_sleep_cannot_be_prevented(self):
        out = self.out_dir()
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), \
                mock.patch.object(power, "default_set_state", return_value=Recorder(ret=0)), \
                mock.patch.object(run_q3, "run_campaign") as body, contextlib.redirect_stderr(io.StringIO()) as err:
            code = run_q3.main(["--rehearsal", "--out", str(out)])
        self.assertEqual(code, 2)
        body.assert_not_called()
        self.assertIn("veille", err.getvalue())

    def test_the_lock_covers_the_preflight_and_the_steps(self):
        # le corps de la campagne (pré-vérifications comprises) ne s'exécute que sous `run_awake`
        rec, seen = Recorder(), []
        out = self.out_dir()
        with mock.patch.dict(os.environ, {"PANDORA_MACHINE": "m"}), \
                mock.patch.object(power, "default_set_state", return_value=rec), \
                mock.patch.object(run_q3, "run_campaign", side_effect=lambda *a: seen.append(list(rec.calls)) or 0):
            self.assertEqual(run_q3.main(["--rehearsal", "--out", str(out)]), 0)
        self.assertEqual(seen, [[power.KEEP_AWAKE]])


class Ca85VerdictTest(unittest.TestCase):
    def test_ca85_verdict_depends_on_the_path_step_only(self):
        self.assertEqual(summary.REQUIRED_STEPS["CA-85"], ("ca85-lab-path",))
        info = Check("CA-85", "[produit] passe planètes, décade 10^8 m (consigné)", INFO, "0.9 (FAIL)")
        path = Check("CA-85", "[lab path] passe planètes, décade 10^8 m", PASS)
        v = {x.ca: x for x in summary.verdicts([info, path], ["ca85-lab-path"])}
        self.assertEqual(v["CA-85"].verdict, summary.PASS_V)                 # un INFO produit n'abaisse rien
        v = {x.ca: x for x in summary.verdicts([info, Check("CA-85", "y", FAIL)], ["ca85-lab-path"])}
        self.assertEqual(v["CA-85"].verdict, summary.FAIL_V)                 # un FAIL du path reste un FAIL
        v = {x.ca: x for x in summary.verdicts([info], ["ca80-scene", "ca85-lab-path"])}
        self.assertEqual(v["CA-85"].verdict, summary.MISSING_V)              # l'INFO produit seul ne suffit jamais à un PASS
        v = {x.ca: x for x in summary.verdicts([path], ["ca80-scene"])}
        self.assertEqual(v["CA-85"].verdict, summary.MISSING_V)              # sans l'étape path : non mesuré


if __name__ == "__main__":
    unittest.main()
