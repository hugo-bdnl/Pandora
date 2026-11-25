"""Banc B0 (lot 0d) : extraction Horizons des états des sous-systèmes, `CENTER='500@b'` (docs/physics/validation.md
« Extraction Horizons des sous-systèmes »). Ce n'est PAS le pipeline du lot 0c (données régénérables) : un script
jetable, versé avec les mesures pour que le rapport soit reproductible.

Usage : python -I measurements/b0/extract_horizons.py [sortie.json]

Époques (TDB) : T0 = 2026-01-01 00:00 (JD 2461041.5, première époque de data/ephemeris/2026.json), T0 + 1 an julien
(365,25 j), T0 + 10 ans (3652,5 j). Les états sont lus en km et km/s, multipliés une fois par 1000 (m, m/s), comme
`tools/data/horizons.py`. Les barycentres DE441 (`500@0`) ne sont PAS demandés ici : ils viennent de
data/ephemeris/2026.json (E1.1, inchangé, ADR-0029 § 6).
"""

from __future__ import annotations

import json
import re
import sys
import time
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

API_URL = "https://ssd.jpl.nasa.gov/api/horizons.api"
USER_AGENT = "pandora-b0-extraction/1 (script jetable, requêtes séquentielles)"
T0_JD = 2461041.5
EPOCHS_JD = [T0_JD, T0_JD + 365.25, T0_JD + 3652.5]

# (barycentre, membres, repliées) : validation.md, tableau « Extraction Horizons des sous-systèmes ».
SYSTEMS = {
    5: (["599", "501", "502", "503", "504"], ["505", "514", "515", "516"]),
    6: (["699", "606"], ["601", "602", "603", "604", "605", "612"]),
    7: (["799", "705", "701", "702", "703", "704"], ["715"]),
    8: (["899", "801"], ["803", "804", "805", "806", "807", "808"]),
    9: (["999", "901"], []),
}

BASE_PARAMS = {
    "format": "json",
    "MAKE_EPHEM": "YES",
    "EPHEM_TYPE": "VECTORS",
    "REF_SYSTEM": "ICRF",
    "REF_PLANE": "FRAME",
    "VEC_TABLE": "2",
    "VEC_CORR": "NONE",
    "OUT_UNITS": "KM-S",
    "TIME_TYPE": "TDB",
    "CSV_FORMAT": "YES",
    "OBJ_DATA": "YES",
    "TLIST_TYPE": "JD",
}


def fetch(command: str, centre: str) -> dict:
    params = dict(BASE_PARAMS)
    params["COMMAND"] = f"'{command}'"
    params["CENTER"] = f"'{centre}'"
    params["TLIST"] = "'" + " ".join(repr(jd) for jd in EPOCHS_JD) + "'"
    url = API_URL + "?" + urllib.parse.urlencode(params, quote_via=urllib.parse.quote)
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=60) as response:
        payload = json.load(response)
    text = payload.get("result", "")
    if "$$SOE" not in text:
        raise RuntimeError(f"{command}@{centre} : pas de tableau : {text[:400]!r}")
    source = re.search(r"\{source:\s*([^}]+)\}", text)
    rows = []
    for line in text.split("$$SOE")[1].split("$$EOE")[0].strip().splitlines():
        fields = [f.strip() for f in line.split(",")]
        jd = float(fields[0])
        km = [float(v) for v in fields[2:8]]
        rows.append({"jd_tdb": jd, "state_m": [v * 1000.0 for v in km]})
    if [r["jd_tdb"] for r in rows] != EPOCHS_JD:
        raise RuntimeError(f"{command}@{centre} : époques reçues {[r['jd_tdb'] for r in rows]}")
    return {
        "source": source.group(1).strip() if source else "NON DÉCLARÉE",
        "api_version": payload.get("signature", {}).get("version", ""),
        "rows": rows,
    }


def main() -> None:
    out_path = Path(sys.argv[1] if len(sys.argv) > 1 else "measurements/b0/data/horizons-500b.json")
    out_path.parent.mkdir(parents=True, exist_ok=True)
    result = {
        "format": "pandora-b0-horizons",
        "version": 1,
        "request": {
            "url": API_URL,
            "params": {k: v for k, v in BASE_PARAMS.items() if k not in ("format", "OBJ_DATA")},
            "tlist_jd_tdb": EPOCHS_JD,
            "centre": "'500@b' pour le barycentre b = 5 à 9 (b = numéro de barycentre de système)",
        },
        "units": "m et m/s (km et km/s de Horizons multipliés par 1000)",
        "frame": "ICRF, plan FRAME, TDB",
        "fetched_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "systems": {},
    }
    for barycentre, (members, folded) in SYSTEMS.items():
        centre = f"500@{barycentre}"
        entry = {"members": {}, "folded": {}}
        for group, targets in (("members", members), ("folded", folded)):
            for command in targets:
                entry[group][command] = fetch(command, centre)
                print(f"{command}@{centre} : {entry[group][command]['source']}", flush=True)
                time.sleep(1.0)  # requêtes séquentielles, au plus une par seconde (horizons.py)
        result["systems"][str(barycentre)] = entry
    out_path.write_text(json.dumps(result, indent=1), encoding="utf-8")
    print(f"écrit : {out_path}")


if __name__ == "__main__":
    main()
