import http.client
import json
import tempfile
import unittest
import urllib.error
from pathlib import Path

from .. import horizons
from .helpers import FakeServer, fake_result


class ParseTests(unittest.TestCase):
    def test_parse_result_reads_source_target_and_exact_text(self) -> None:
        target, source, rows = horizons.parse_result(fake_result("399", 2442778.5, 2442779.5, "DE441"))
        self.assertEqual(source, "DE441")
        self.assertIn("Body 399", target)
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[0].jd_tdb, 2442778.5)
        self.assertEqual(rows[0].text[0], "1.234567890123450E-01")

    def test_state_si_is_one_multiplication_by_1000(self) -> None:
        _, _, rows = horizons.parse_result(fake_result("10", 2442778.5, 2442778.5))
        self.assertEqual(rows[0].state_si, [float(t) * 1000.0 for t in rows[0].text])

    def test_missing_table_is_an_error_with_the_horizons_message(self) -> None:
        with self.assertRaisesRegex(horizons.HorizonsError, "ambigu"):
            horizons.parse_result("Multiple major-bodies match string, ambigu")

    def test_epoch_conversion_matches_the_t0_bounds_of_validation_md(self) -> None:
        self.assertEqual(horizons.jd_to_tdb_s(2442778.5), -757_425_600.0)
        self.assertEqual(horizons.jd_to_tdb_s(2479668.5), 2_429_870_400.0)

    def test_urls_carry_the_documented_parameters(self) -> None:
        url = horizons.url_for_range("1;", 2442778.5, 2446431.5)
        for needle in ("CENTER=%27500%400%27", "REF_SYSTEM=%27ICRF%27", "VEC_CORR=%27NONE%27", "OUT_UNITS=%27KM-S%27",
                       "TIME_TYPE=%27TDB%27", "VEC_TABLE=%272%27", "COMMAND=%271%3B%27"):
            self.assertIn(needle, url)


class ClientTests(unittest.TestCase):
    def test_requests_are_spaced_by_the_minimum_interval(self) -> None:
        now = [0.0]
        sleeps: list[float] = []

        def sleep(s: float) -> None:
            sleeps.append(s)
            now[0] += s

        server = FakeServer()
        client = horizons.Client(min_interval_s=1.0, transport=server, sleep=sleep, clock=lambda: now[0])
        for first in (2442778.5, 2442780.5):
            client.table(horizons.url_for_range("10", first, first + 1))
        self.assertEqual(len(server.requests), 2)
        self.assertEqual(sleeps, [1.0])

    def test_cache_replays_without_network_and_keeps_the_fetch_date(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            server = FakeServer()
            url = horizons.url_for_range("10", 2442778.5, 2442779.5)
            first = horizons.Client(Path(tmp), 0.0, transport=server).table(url)
            second = horizons.Client(Path(tmp), 0.0, transport=lambda u: 1 / 0).table(url)
            self.assertEqual(first.rows, second.rows)
            self.assertEqual(first.fetched_utc, second.fetched_utc)
            self.assertEqual(len(server.requests), 1)

    def test_invalid_answers_are_never_cached(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            url = horizons.url_for_range("10", 2442778.5, 2442779.5)
            bad = horizons.Client(Path(tmp), 0.0, transport=lambda u: json.dumps({"result": "Multiple matches"}))
            with self.assertRaises(horizons.HorizonsError):
                bad.table(url)
            self.assertEqual(list(Path(tmp).glob("*.json")), [])
            good = horizons.Client(Path(tmp), 0.0, transport=FakeServer())
            self.assertEqual(len(good.table(url).rows), 2)
            self.assertEqual(len(list(Path(tmp).glob("*.json"))), 1)

    def test_a_corrupted_cache_entry_is_redone_instead_of_raising(self) -> None:
        url = horizons.url_for_range("10", 2442778.5, 2442779.5)
        entries = {
            "json illisible": "{ pas du json",
            "fichier vide": "",
            "octets invalides": b"\xff\xfe\x00",
            "cle response absente": json.dumps({"fetched_utc": "2026-01-01", "url": url}),
            "cle fetched_utc absente": json.dumps({"response": {"result": "x"}}),
            "racine non objet": json.dumps([1, 2]),
            "reponse invalide": json.dumps({"fetched_utc": "2026-01-01", "response": {"result": "Multiple matches"}}),
        }
        for what, content in entries.items():
            with self.subTest(what), tempfile.TemporaryDirectory() as tmp:
                server = FakeServer()
                client = horizons.Client(Path(tmp), 0.0, transport=server)
                path = client._cache_path(url)
                assert path is not None
                path.write_bytes(content if isinstance(content, bytes) else content.encode("utf-8"))
                self.assertEqual(len(client.table(url).rows), 2)
                self.assertEqual(len(server.requests), 1, "refait une fois")
                replay = horizons.Client(Path(tmp), 0.0, transport=lambda u: 1 / 0)
                self.assertEqual(len(replay.table(url).rows), 2)  # l'entrée refaite est valide

    def test_the_api_version_of_the_answer_is_exposed(self) -> None:
        url = horizons.url_for_range("10", 2442778.5, 2442779.5)
        self.assertEqual(horizons.Client(min_interval_s=0.0, transport=FakeServer()).table(url).api_version, "1.2")
        bare = horizons.Client(min_interval_s=0.0, transport=lambda u: json.dumps({"result": fake_result("10", 2442778.5, 2442778.5)}))
        self.assertEqual(bare.table(url).api_version, "")

    def test_transient_errors_are_retried_then_reported(self) -> None:
        calls = [0]

        def flaky(url: str) -> str:
            calls[0] += 1
            if calls[0] < 3:
                raise urllib.error.HTTPError(url, 503, "busy", {}, None)  # type: ignore[arg-type]
            return json.dumps({"result": fake_result("10", 2442778.5, 2442778.5)})

        client = horizons.Client(min_interval_s=0.0, transport=flaky, sleep=lambda s: None)
        self.assertEqual(len(client.table("u").rows), 1)
        self.assertEqual(calls[0], 3)

        def broken(url: str) -> str:
            raise urllib.error.HTTPError(url, 404, "nope", {}, None)  # type: ignore[arg-type]

        with self.assertRaises(horizons.HorizonsError):
            horizons.Client(min_interval_s=0.0, transport=broken, sleep=lambda s: None).table("u")


    def test_a_dropped_connection_is_retried(self) -> None:
        calls = [0]

        def dropping(url: str) -> str:
            calls[0] += 1
            if calls[0] == 1:
                raise http.client.RemoteDisconnected("Remote end closed connection without response")
            if calls[0] == 2:
                raise ConnectionResetError("reset")
            return json.dumps({"result": fake_result("10", 2442778.5, 2442778.5)})

        client = horizons.Client(min_interval_s=0.0, transport=dropping, sleep=lambda s: None)
        self.assertEqual(len(client.table("u").rows), 1)
        self.assertEqual(calls[0], 3)


if __name__ == "__main__":
    unittest.main()
