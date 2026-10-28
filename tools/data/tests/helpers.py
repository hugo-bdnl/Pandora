"""Faux serveur Horizons pour les tests : aucune requête réseau."""

from __future__ import annotations

import json
import urllib.parse

from .. import ephemeris


def fake_result_jds(
    command: str, jds: list[float], source: str = "DE441", e_sol: float = 2459215.5, nongrav: str = ""
) -> str:
    lines = [
        "JPL/HORIZONS  fake",
        f"  EPOCH=  {e_sol} ! fake (TDB)",
        nongrav,
        "*******************************************************************************",
        f"Target body name: Body {command} ({command})             {{source: {source}}}",
        "$$SOE",
    ]
    for jd in jds:
        n = int(jd - 2442778.5)
        values = [f"{n + k + 0.123456789012345:.15E}" for k in range(6)]
        lines.append(f"{jd:.9f}, {ephemeris.calendar_label(jd)}, " + ", ".join(values) + ",")
    lines.append("$$EOE")
    return chr(10).join(lines)


def fake_result(command: str, first_jd: float, last_jd: float, source: str = "DE441") -> str:
    count = int(last_jd - first_jd) + 1
    return fake_result_jds(command, [first_jd + k for k in range(count)], source)


class FakeServer:
    def __init__(self, source: str = "DE441") -> None:
        self.requests: list[str] = []
        self.source = source

    def __call__(self, url: str) -> str:
        self.requests.append(url)
        query = urllib.parse.parse_qs(urllib.parse.urlparse(url).query)
        command = query["COMMAND"][0].strip("'")
        first = float(query["START_TIME"][0].strip("'").removeprefix("JD "))
        last = float(query["STOP_TIME"][0].strip("'").removeprefix("JD "))
        return json.dumps({"signature": {"version": "1.2"}, "result": fake_result(command, first, last, self.source)})


class SmartServer:
    """Faux Horizons pour les masses-tests : sert exactement les dates demandees (TLIST ou START/STOP/STEP)."""

    def __init__(self, source: str = "JPL#1", e_sol: float = 2459215.5, nongrav: str = "") -> None:
        self.requests: list[tuple[str, tuple[float, ...]]] = []
        self.source, self.e_sol, self.nongrav = source, e_sol, nongrav

    def __call__(self, url: str) -> str:
        from .. import testmasses

        query = urllib.parse.parse_qs(urllib.parse.urlparse(url).query)
        command = query["COMMAND"][0].strip("'")
        if "TLIST" in query:
            jds = [float(x) for x in query["TLIST"][0].strip("'").split()]
        else:
            first = float(query["START_TIME"][0].strip("'").removeprefix("JD "))
            last = float(query["STOP_TIME"][0].strip("'").removeprefix("JD "))
            step = query["STEP_SIZE"][0].strip("'")
            if step == "1 y":
                jds = [d for d in testmasses.asteroid_epoch_jds() if first <= d <= last]
            else:
                days = float(step.split()[0])
                jds = [first + days * k for k in range(int((last - first) / days) + 1)]
        self.requests.append((command, tuple(jds)))
        return json.dumps({"result": fake_result_jds(command, jds, self.source, self.e_sol, self.nongrav)})
