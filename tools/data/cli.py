"""Génération des fichiers de `data/` depuis JPL Horizons / SBDB (au build, jamais à l'exécution), depuis la racine :

    python tools/data/cli.py bodies    [--root .] [--cache DIR]        data/bodies/bodies.json (en-tête header.440)
    python tools/data/cli.py ephemeris [--root .] [--cache DIR] [--first-year 1976 --last-year 2076]
                                                                       data/ephemeris/<année>.json (14 corps, journalier)
    python tools/data/cli.py testmasses [--per-population N] [--include 99942,1P]
                                                                       data/testmasses/ (liste complète sans option)

Le cache (défaut : `target/data-cache/`, ignoré par git) conserve chaque réponse brute : relancer ne refait aucune requête
déjà faite. Requêtes séquentielles, une par seconde au plus (point ouvert O-4).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    from data import bodies as bodies_mod  # type: ignore[no-redef]
    from data import ephemeris as ephemeris_mod  # type: ignore[no-redef]
    from data import testmasses as testmasses_mod  # type: ignore[no-redef]
    from data.horizons import Client  # type: ignore[no-redef]
else:
    from . import bodies as bodies_mod
    from . import ephemeris as ephemeris_mod
    from . import testmasses as testmasses_mod
    from .horizons import Client


def load_sources(root: Path) -> list[dict]:
    return json.loads((root / "data" / "sources.json").read_text(encoding="utf-8"))


def cmd_bodies(args: argparse.Namespace) -> int:
    root = Path(args.root)
    text, header_date = bodies_mod.fetch_header(Path(args.cache) / "header.440")
    document = bodies_mod.build_document(bodies_mod.parse_header(text), load_sources(root), header_date)
    path = root / "data" / "bodies" / "bodies.json"
    bodies_mod.write_document(document, path)
    print(f"{path} : {len(document['bodies'])} corps, header.440 du {header_date}")
    return 0


def cmd_ephemeris(args: argparse.Namespace) -> int:
    root = Path(args.root)
    client = Client(cache_dir=Path(args.cache) / "horizons", min_interval_s=args.min_interval_s)
    count = ephemeris_mod.build_all(
        client, root / "data" / "ephemeris", load_sources(root), args.first_year, args.last_year
    )
    print(f"{count} fichiers écrits, {client.network_requests} requêtes réseau")
    return 0


def cmd_testmasses(args: argparse.Namespace) -> int:
    root = Path(args.root)
    client = Client(cache_dir=Path(args.cache) / "horizons", min_interval_s=args.min_interval_s)
    by_key = {s["key"]: s["id"] for s in load_sources(root)}
    source_ids = {"horizons": by_key["jpl-horizons"], "sbdb": by_key["jpl-sbdb"]}
    include = tuple(d for d in args.include.split(",") if d)
    fetched = testmasses_mod.build(
        client, root / "data" / "testmasses", source_ids, args.per_population, include
    )
    print(f"{len(fetched)} masses-tests, {client.network_requests} requêtes réseau")
    return 0


def main(argv: list[str] | None = None) -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--root", default=".")
    common.add_argument("--cache", default="target/data-cache")
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("bodies", parents=[common]).set_defaults(run=cmd_bodies)
    eph = sub.add_parser("ephemeris", parents=[common])
    eph.add_argument("--first-year", type=int, default=ephemeris_mod.FIRST_YEAR)
    eph.add_argument("--last-year", type=int, default=ephemeris_mod.LAST_YEAR)
    eph.add_argument("--min-interval-s", type=float, default=1.0)
    eph.set_defaults(run=cmd_ephemeris)
    tm = sub.add_parser("testmasses", parents=[common])
    tm.add_argument("--per-population", type=int, default=None, help="échantillon : au plus N objets par population")
    tm.add_argument("--include", default="", help="désignations ajoutées à la liste (ex. 99942,1P)")
    tm.add_argument("--min-interval-s", type=float, default=1.0)
    tm.set_defaults(run=cmd_testmasses)
    args = parser.parse_args(argv)
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
