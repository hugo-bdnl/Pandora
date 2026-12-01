"""Fixture de test `crates/data/tests/fixtures/horizons-500b-t0.csv` : texte brut de Horizons, centre `500@b`, aux trois T0 de CA-101.

Pour chaque planète, membre et lune repliée de `moonspec.all_requests()` (Mars 499 comprise, centre `500@4`) : un état par T0
(1976-01-01, 2026-01-01 = T0 de la scène de référence, 2076-12-30), plus Mars 499 depuis le centre `500@0` (TOL-31). Requêtes
indépendantes de celles qui produisent `data/ephemeris-subsystems/` (liste d'époques `TLIST`, pas de plage) et jamais
produites par le simulateur (skill physics-validation). Le test Rust (`crates/data/tests/ca101.rs`) refait la construction de
`docs/physics/lunes-et-aplatissement.md` § 4.1 sur ce texte et compare aux états chargés (`TOL-61`).

    python tools/data/make_fixture_subsystems.py [--root .] [--cache target/data-cache]
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    from data import moonspec  # type: ignore[no-redef]
    from data.horizons import API_URL, BASE_PARAMS, Client, request_url  # type: ignore[no-redef]
else:
    from . import moonspec
    from .horizons import API_URL, BASE_PARAMS, Client, request_url

# 1976-01-01 (premier nœud), 2026-01-01 (T0 du produit, 820 497 600 s TDB), 2076-12-30 (avant-dernier nœud).
EPOCHS_JD = [2442778.5, 2461041.5, 2479667.5]
MARS_BODY = "499"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".")
    parser.add_argument("--cache", default="target/data-cache")
    args = parser.parse_args()
    client = Client(cache_dir=Path(args.cache) / "horizons", min_interval_s=1.0)
    out = Path(args.root) / "crates" / "data" / "tests" / "fixtures" / "horizons-500b-t0.csv"
    lines = [
        f"# Horizons {API_URL} ; paramètres {sorted((k, v) for k, v in BASE_PARAMS.items() if k not in ('format', 'CENTER'))} ; "
        "CENTER = 500@b (b = numéro NAIF du barycentre du système, colonne CENTER) ; TLIST = époques ci-dessous (JD TDB)",
        "# colonnes : COMMAND, CENTER, JD TDB, x, y, z (km), vx, vy, vz (km/s) : texte tel que renvoyé par Horizons",
        "# source : ligne « {source: ...} » de chaque réponse, une ligne `source` par corps et centre",
    ]
    requests = [(c, centre, role) for c, centre, role in moonspec.all_requests()]
    # Mars : plus de requête du simulateur (état = barycentre 4), mais le texte 500@4 reste dans la fixture comme preuve du reflet de
    # Phobos (le vecteur w, non utilisé) et le texte 500@0 comme référence directe.
    requests.append((MARS_BODY, "500@4", "member"))
    requests.append((MARS_BODY, "500@0", "direct"))
    count = 0
    for command, centre, role in requests:
        url = request_url(command, centre, TLIST=" ".join(f"{jd:.1f}" for jd in EPOCHS_JD))
        table = client.table(url)
        if [r.jd_tdb for r in table.rows] != EPOCHS_JD:
            raise SystemExit(f"{command}@{centre} : époques inattendues")
        lines.append(f"source,{command},{centre},{role},{table.source},{table.fetched_utc}")
        for row in table.rows:
            lines.append(",".join([command, centre, f"{row.jd_tdb:.1f}", *row.text]))
            count += 1
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{out} : {count} états ({len(requests)} requêtes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
