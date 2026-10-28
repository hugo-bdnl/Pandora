"""Génération des fichiers de `data/` depuis JPL Horizons / SBDB (au build, jamais à l'exécution), depuis la racine :

    python tools/data/cli.py bodies    [--root .] [--cache DIR]        data/bodies/bodies.json (en-tête header.440)
    python tools/data/cli.py ephemeris [--root .] [--cache DIR] [--first-year 1976 --last-year 2076]
                                                                       data/ephemeris/<année>.json (14 corps, journalier)
    python tools/data/cli.py testmasses [--min-interval-s 1.0] [--offline]
                                                                       jeu complet : data/testmasses/full.tmp/ puis full/ + manifeste
    python tools/data/cli.py testmasses --sample [--per-population 2] [--include 99942,101955,433,65803]
                                                                       échantillon versionné data/testmasses/ (.bin + index.json)
    python tools/data/cli.py dump FICHIER.bin [--object ID]            texte d'un <année>.bin (revue)
    python tools/data/cli.py verify [--root .] [--rust]                 règles de l'index, empreintes, manifeste, échantillon sous-ensemble ; --rust : chargeur Rust sur full/

Le cache conserve chaque réponse brute : relancer ne refait aucune requête déjà faite (défaut `target/data-cache/`, ignoré
par git ; masses-tests : `.cache/horizons/`, ADR-0019). Requêtes séquentielles, une par seconde au plus (point ouvert O-4).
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
    from data import tmdataset, tmformat  # type: ignore[no-redef]
    from data.horizons import Client  # type: ignore[no-redef]
else:
    from . import bodies as bodies_mod
    from . import ephemeris as ephemeris_mod
    from . import testmasses as testmasses_mod
    from . import tmdataset, tmformat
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


SAMPLE_PER_POPULATION = 2
SAMPLE_INCLUDE = "99942,101955,433,65803"


class OfflineMiss(RuntimeError):
    """`--offline` : la requête n'est pas dans le cache."""


def _offline(url: str) -> str:
    raise OfflineMiss(f"requête absente du cache (--offline) : {url[:200]}")


def cmd_testmasses(args: argparse.Namespace) -> int:
    root = Path(args.root)
    cache = Path(args.cache)
    cache = cache if cache.is_absolute() else root / cache
    if not args.sample and (args.per_population is not None or args.include is not None):
        print("--per-population et --include ne valent que pour --sample", file=sys.stderr)
        return 2
    client = Client(cache_dir=cache / "horizons", min_interval_s=args.min_interval_s,
                    **({"transport": _offline} if args.offline else {}))
    by_key = {s["key"]: s["id"] for s in load_sources(root)}
    source_ids = {"horizons": by_key["jpl-horizons"], "sbdb": by_key["jpl-sbdb"]}
    if args.sample:
        per_population = SAMPLE_PER_POPULATION if args.per_population is None else args.per_population
        include = tuple(d for d in (SAMPLE_INCLUDE if args.include is None else args.include).split(",") if d)
    else:
        per_population, include = None, ()
    selection = testmasses_mod.build(client, per_population, include)
    if args.sample:
        tmdataset.write_sample(selection.fetched, root, selection.list_info, source_ids, selection.exclusions)
        where = tmdataset.SAMPLE_DIR
    else:
        tmdataset.write_full(selection.fetched, root, selection.list_info, source_ids, selection.exclusions)
        where = tmdataset.FULL_DIR
    print(f"{len(selection.fetched)} masses-tests dans {where}, {client.network_requests} requêtes réseau, "
          f"{len(selection.exclusions)} exclusion(s)")
    return 0


def cmd_dump(args: argparse.Namespace) -> int:
    try:
        sys.stdout.write(tmformat.dump_text(Path(args.file).read_bytes(), args.object))
    except (OSError, tmformat.FormatError) as error:
        print(f"{args.file} : {error}", file=sys.stderr)
        return 2
    return 0


RUST_FULL_CHECK = ["cargo", "test", "-p", "pandora-data", "--test", "testmasses_full", "--locked", "--", "--ignored", "--nocapture"]


def _rust_full_check(root: Path) -> int:
    """Le chargeur de production charge `full/` et ses 101 années (test ignoré par défaut de crates/data)."""
    import subprocess

    print("contrôle Rust : " + " ".join(RUST_FULL_CHECK))
    return subprocess.run(RUST_FULL_CHECK, cwd=root).returncode


def cmd_verify(args: argparse.Namespace) -> int:
    root = Path(args.root)
    sample, full = root / tmdataset.SAMPLE_DIR, root / tmdataset.FULL_DIR
    try:
        print(f"échantillon : {tmdataset.verify_dataset(sample, 'sample')}")
        if (full / "index.json").is_file():
            print(f"jeu complet : {tmdataset.verify_dataset(full, 'full')}")
            tmdataset.verify_against_manifest(full, root / tmdataset.MANIFEST_PATH)
            print("jeu complet conforme au manifeste")
            print(f"échantillon sous-ensemble bit à bit du jeu complet : {tmdataset.check_sample_subset(sample, full)}")
            if args.rust:
                return _rust_full_check(root)
        else:
            print("jeu complet absent : manifeste et sous-ensemble non vérifiés")
    except tmdataset.DatasetError as error:
        print(f"ÉCHEC : {error}", file=sys.stderr)
        return 1
    return 0


def main(argv: list[str] | None = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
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
    tm.add_argument("--sample", action="store_true", help="échantillon versionné de data/testmasses/ (18 objets)")
    tm.add_argument("--per-population", type=int, default=None, help=f"avec --sample : N par population ({SAMPLE_PER_POPULATION})")
    tm.add_argument("--include", default=None, help=f"avec --sample : désignations ajoutées ({SAMPLE_INCLUDE})")
    tm.add_argument("--min-interval-s", type=float, default=1.0)
    tm.add_argument("--offline", action="store_true", help="aucune requête réseau : tout vient du cache (reconversion)")
    tm.set_defaults(run=cmd_testmasses, cache=".cache")
    dump = sub.add_parser("dump")
    dump.add_argument("file")
    dump.add_argument("--object", type=int, default=None, help="id d'un seul objet")
    dump.set_defaults(run=cmd_dump)
    verify = sub.add_parser("verify")
    verify.add_argument("--root", default=".")
    verify.add_argument("--rust", action="store_true", help="en plus, charge full/ avec le chargeur Rust (cargo test --ignored)")
    verify.set_defaults(run=cmd_verify)
    args = parser.parse_args(argv)
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
