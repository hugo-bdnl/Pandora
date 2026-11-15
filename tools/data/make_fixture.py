"""Fixture de test `crates/data/tests/fixtures/horizons-epochs.csv` : texte brut de Horizons pour quelques époques.

Requêtes indépendantes de celles qui produisent `data/ephemeris/` (liste d'époques `TLIST`, pas de plage), jamais
générées par le simulateur (skill physics-validation). Le test Rust compare `float(texte) * 1000` aux états chargés.

    python tools/data/make_fixture.py [--root .] [--cache target/data-cache]
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    from data import bodies as bodies_mod  # type: ignore[no-redef]
    from data.horizons import API_URL, BASE_PARAMS, Client, url_for_list  # type: ignore[no-redef]
else:
    from . import bodies as bodies_mod
    from .horizons import API_URL, BASE_PARAMS, Client, url_for_list

# 1976-01-01 (premier nœud), 1976-02-29 (jour bissextile), 2026-01-01, 2076-12-31 (dernier nœud).
EPOCHS_JD = [2442778.5, 2442837.5, 2461041.5, 2479668.5]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".")
    parser.add_argument("--cache", default="target/data-cache")
    args = parser.parse_args()
    client = Client(cache_dir=Path(args.cache) / "horizons", min_interval_s=1.0)
    out = Path(args.root) / "crates" / "data" / "tests" / "fixtures" / "horizons-epochs.csv"
    lines = [
        f"# Horizons {API_URL} ; paramètres {sorted((k, v) for k, v in BASE_PARAMS.items() if k != 'format')} ; "
        "TLIST = époques ci-dessous (JD TDB)",
        "# colonnes : COMMAND, JD TDB, x, y, z (km), vx, vy, vz (km/s) : texte tel que renvoyé par Horizons",
        "# source : ligne « {source: ...} » de chaque réponse, une ligne `source` par corps",
    ]
    for spec in bodies_mod.BODIES:
        table = client.table(url_for_list(spec.horizons_id, EPOCHS_JD))
        if [r.jd_tdb for r in table.rows] != EPOCHS_JD:
            raise SystemExit(f"{spec.horizons_id} : époques inattendues")
        lines.append(f"source,{spec.horizons_id},{table.source},{table.fetched_utc}")
        for row in table.rows:
            lines.append(",".join([spec.horizons_id, f"{row.jd_tdb:.1f}", *row.text]))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{out} : {len(bodies_mod.BODIES) * len(EPOCHS_JD)} états")
    print(f"{make_direct_fixture(Path(args.root), Path(args.cache))} états directs de masses-tests")
    return 0


# Fixture des masses-tests : états de requêtes DIRECTES (une date par requête, donc E_sol -> date sans aller-retour), contre
# lesquels le test Rust compare les états stockés (masses-tests-donnees.md 3.6). Apophis (rencontre de 2029) et Eros.
DIRECT = {
    "99942;": [2442961.5, 2446248.5, 2455379.5, 2459032.5, 2447996.5, 2461954.5, 2462238.5, 2462239.5, 2462240.5, 2462241.5,
               2462242.5, 2462319.5, 2462684.5, 2479486.5],
    "433;": [2442961.5, 2455379.5, 2461954.5, 2462319.5, 2479486.5],
}


def make_direct_fixture(root: Path, cache: Path) -> int:
    client = Client(cache_dir=cache / "horizons", min_interval_s=1.0)
    lines = ["# Horizons : une requete par date (TLIST d'une date) ; colonnes : COMMAND, JD TDB, x, y, z (km), vx, vy, vz (km/s)"]
    for command, jds in DIRECT.items():
        for jd in jds:
            table = client.table(url_for_list(command, [jd]))
            lines.append(",".join([command, f"{jd:.1f}", *table.rows[0].text]))
    out = root / "crates" / "data" / "tests" / "fixtures" / "horizons-testmasses-direct.csv"
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return len(lines) - 1



if __name__ == "__main__":
    sys.exit(main())
