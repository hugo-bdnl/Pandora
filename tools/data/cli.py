"""Génération des fichiers de `data/` depuis JPL Horizons / SBDB (au build, jamais à l'exécution), depuis la racine :

    python tools/data/cli.py bodies    [--root .] [--cache DIR]        data/bodies/bodies.json (en-tête header.440)
    python tools/data/cli.py ephemeris [--root .] [--cache DIR] [--first-year 1976 --last-year 2076]
                                                                       data/ephemeris/<année>.json (14 corps, journalier)
    python tools/data/cli.py moons [--offline] [--sources PATH]        lot 0c : data/bodies/subsystems.json + data/ephemeris-subsystems/
    python tools/data/cli.py moons-bodies | moons-ephemeris            l'un ou l'autre ; moons-check-b0 : ecart au banc B0
    python tools/data/cli.py testmasses [--min-interval-s 1.0] [--offline]
                                                                       jeu complet : data/testmasses/full.tmp/ puis full/ + manifeste
    python tools/data/cli.py testmasses --sample [--per-population 2] [--include 99942,101955,433,65803]
                                                                       échantillon versionné data/testmasses/ (.bin + index.json)
    python tools/data/cli.py stars [--root .] [--cache .cache] [--offline] [--async]
                                                                       data/stars/stars.bin + stars.json (Gaia DR3 G <= 10 + Hipparcos 1997, ADR-0025)
    python tools/data/cli.py stars-dump FICHIER.bin [--limit N] [--hip ID] [--gaia ID] [--check [--manifest stars.json]]
                                                                       texte d'un stars.bin ; --check : empreintes, comptes, CA-63
    python tools/data/cli.py stars-reference [--root .]                crates/data/tests/fixtures/stars-reference.{bin,expected.json}
    python tools/data/cli.py visitors [--root .] [--offline]           data/visitors/visitors.json (1I, 2I, 3I) et états de
                                                                       contrôle de crates/world/tests/fixtures/visitors/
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
    from data import moonbodies, moonfold, moons, moonscheck, pck  # type: ignore[no-redef]
    from data import ephemeris as ephemeris_mod  # type: ignore[no-redef]
    from data import starformat, tmdataset, tmformat  # type: ignore[no-redef]
    from data import stars as stars_mod  # type: ignore[no-redef]
    from data import visitors as visitors_mod  # type: ignore[no-redef]
    from data import testmasses as testmasses_mod  # type: ignore[no-redef]
    from data.horizons import Client  # type: ignore[no-redef]
else:
    from . import bodies as bodies_mod
    from . import moonbodies, moonfold, moons, moonscheck, pck
    from . import ephemeris as ephemeris_mod
    from . import starformat, tmdataset, tmformat
    from . import stars as stars_mod
    from . import visitors as visitors_mod
    from . import testmasses as testmasses_mod
    from .horizons import Client


def load_sources(root: Path, path: str | None = None) -> list[dict]:
    return json.loads((Path(path) if path else root / "data" / "sources.json").read_text(encoding="utf-8"))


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


class OfflineMiss(RuntimeError):
    """`--offline` : la requête (ou le fichier) n'est pas dans le cache."""


def _offline(url: str) -> str:
    raise OfflineMiss(f"requête absente du cache (--offline) : {url[:200]}")


def _moons_client(args: argparse.Namespace) -> Client:
    cache = Path(args.cache)
    return Client(cache_dir=cache / "horizons", min_interval_s=args.min_interval_s,
                  **({"transport": _offline} if args.offline else {}))


def _cached_text(fetch, cache: Path, offline: bool) -> tuple[str, str]:
    if offline and not (cache.is_file() and cache.with_name(cache.name + ".date").is_file()):
        raise OfflineMiss(f"fichier absent du cache (--offline) : {cache}")
    return fetch(cache)


def cmd_moons_bodies(args: argparse.Namespace) -> int:
    root = Path(args.root)
    cache = Path(args.cache)
    header, header_date = _cached_text(bodies_mod.fetch_header, cache / "header.440", args.offline)
    tpc, pck_date = _cached_text(pck.fetch_pck, cache / "pck00011.tpc", args.offline)
    # a_f et dJ_n figés : états 500@b du 2026-01-01 (JD 2461041,5), relus dans le cache Horizons des 35 requêtes
    epoch_states = moons.states_at(_moons_client(args), moonfold.EPOCH_JD_TDB, args.first_year, args.last_year)
    document = moonbodies.build_document(bodies_mod.parse_header(header), pck.parse_variables(tpc),
                                         load_sources(root, args.sources), header_date, pck_date, epoch_states)
    path = root / moonbodies.BODIES_PATH
    moonbodies.write_document(document, path)
    moons.update_manifest_inputs(root / moons.OUT_DIR / moons.MANIFEST_NAME, moons.input_hashes(root, Path(args.cache)))
    print(f"{path} : {len(document['bodies'])} corps, header.440 du {header_date}, pck00011.tpc du {pck_date}")
    return 0


def cmd_moons_ephemeris(args: argparse.Namespace) -> int:
    root = Path(args.root)
    client = _moons_client(args)
    source_id = bodies_mod.resolve_source(load_sources(root, args.sources), bodies_mod.KEY_STATES)
    header, _ = _cached_text(bodies_mod.fetch_header, Path(args.cache) / "header.440", args.offline)
    mars_gm = bodies_mod.to_si(bodies_mod.parse_header(header)["GM4"])
    manifest = moons.build_all(client, root / moons.OUT_DIR, source_id, mars_gm, args.first_year, args.last_year,
                               inputs=moons.input_hashes(root, Path(args.cache)))
    print(f"{len(manifest['files_sha256'])} fichiers et manifeste dans {root / moons.OUT_DIR}, "
          f"{client.network_requests} requêtes réseau")
    return 0


def cmd_moons(args: argparse.Namespace) -> int:
    return cmd_moons_bodies(args) or cmd_moons_ephemeris(args)


def cmd_moons_check_b0(args: argparse.Namespace) -> int:
    report = moonscheck.run(_moons_client(args), Path(args.b0), args.first_year, args.last_year)
    for hid, entry in report["bodies"].items():
        print(f"{hid:>4} : {entry['epochs']} époque(s), position {entry['max_position_m']:.3e} m, "
              f"vitesse {entry['max_velocity_m_per_s']:.3e} m/s")
    print(f"écart maximal : position {report['max_position_m']:.3e} m, vitesse {report['max_velocity_m_per_s']:.3e} m/s")
    return 0


SAMPLE_PER_POPULATION = 2
SAMPLE_INCLUDE = "99942,101955,433,65803"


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


def cmd_visitors(args: argparse.Namespace) -> int:
    root = Path(args.root)
    cache = Path(args.cache)
    cache = cache if cache.is_absolute() else root / cache
    client = Client(cache_dir=cache / "horizons", **({"transport": _offline} if args.offline else {}))
    by_key = {s["key"]: s["id"] for s in load_sources(root)}
    try:
        document, fixture = visitors_mod.build(client, {"horizons": by_key["jpl-horizons"], "sbdb": by_key["jpl-sbdb"]})
    except visitors_mod.SolutionChangedError as error:
        print(f"ÉCHEC : {error}", file=sys.stderr)
        return 1
    visitors_mod.write(document, root / visitors_mod.DATA_PATH)
    path = root / visitors_mod.FIXTURE_PATH
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(fixture, indent=1) + "\n", encoding="utf-8", newline="\n")
    print(f"{root / visitors_mod.DATA_PATH} et {path} écrits, {client.network_requests} requêtes réseau")
    return 0


def _offline_tap(tap_url: str, query: str) -> "stars_mod.FetchResult":
    raise stars_mod.ExtractionError(f"requête absente du cache (--offline) : {query[:160]}")


def cmd_stars(args: argparse.Namespace) -> int:
    root = Path(args.root)
    cache = Path(args.cache)
    cache = cache if cache.is_absolute() else root / cache
    try:
        fetcher = _offline_tap if args.offline else (stars_mod.tap_async if args.use_async else stars_mod.tap_sync)
        document = stars_mod.extract(root, cache, fetcher)
    except (stars_mod.ExtractionError, starformat.FormatError) as error:
        print(f"ÉCHEC : {error}", file=sys.stderr)
        return 1
    entry = document["stars_bin"]
    print(f"{entry['path']} : {entry['stars']} étoiles (Gaia {entry['gaia']}, Hipparcos {entry['hipparcos']}), "
          f"{entry['bytes']} octets, SHA-256 {entry['file_sha256']}")
    return 0


def cmd_stars_dump(args: argparse.Namespace) -> int:
    path = Path(args.file)
    if args.check:
        manifest = Path(args.manifest) if args.manifest else path.with_name("stars.json")
        problems = stars_mod.verify_files(path, manifest)
        for problem in problems:
            print(f"ÉCHEC : {problem}", file=sys.stderr)
        if not problems:
            print(f"{path} conforme à {manifest} ; CA-63 : 20 plus brillantes présentes, aucun doublon Gaia - Hipparcos à 3\"")
        return 1 if problems else 0
    try:
        sys.stdout.write(starformat.dump_text(path.read_bytes(), args.limit, args.hip, args.gaia))
    except (OSError, starformat.FormatError) as error:
        print(f"{args.file} : {error}", file=sys.stderr)
        return 2
    return 0


def cmd_stars_reference(args: argparse.Namespace) -> int:
    out = Path(args.root) / "crates" / "data" / "tests" / "fixtures"
    out.mkdir(parents=True, exist_ok=True)
    (out / "stars-reference.bin").write_bytes(starformat.reference_bytes())
    (out / "stars-reference.expected.json").write_text(starformat.reference_expected_text(), encoding="utf-8", newline="\n")
    print(f"{out}: référence écrite ({len(starformat.reference_bytes())} octets)")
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
    mo = argparse.ArgumentParser(add_help=False)
    mo.add_argument("--root", default=".")
    mo.add_argument("--cache", default="target/data-cache")
    mo.add_argument("--offline", action="store_true", help="aucune requête réseau : tout vient du cache")
    mo.add_argument("--sources", default=None, help="data/sources.json de remplacement (clés des lots E1.2 à ajouter)")
    mo.add_argument("--first-year", type=int, default=ephemeris_mod.FIRST_YEAR)
    mo.add_argument("--last-year", type=int, default=ephemeris_mod.LAST_YEAR)
    mo.add_argument("--min-interval-s", type=float, default=1.0)
    sub.add_parser("moons", parents=[mo]).set_defaults(run=cmd_moons)
    sub.add_parser("moons-bodies", parents=[mo]).set_defaults(run=cmd_moons_bodies)
    sub.add_parser("moons-ephemeris", parents=[mo]).set_defaults(run=cmd_moons_ephemeris)
    cb = sub.add_parser("moons-check-b0", parents=[mo])
    cb.add_argument("--b0", default="measurements/b0/data/horizons-500b.json")
    cb.set_defaults(run=cmd_moons_check_b0)
    tm = sub.add_parser("testmasses", parents=[common])
    tm.add_argument("--sample", action="store_true", help="échantillon versionné de data/testmasses/ (18 objets)")
    tm.add_argument("--per-population", type=int, default=None, help=f"avec --sample : N par population ({SAMPLE_PER_POPULATION})")
    tm.add_argument("--include", default=None, help=f"avec --sample : désignations ajoutées ({SAMPLE_INCLUDE})")
    tm.add_argument("--min-interval-s", type=float, default=1.0)
    tm.add_argument("--offline", action="store_true", help="aucune requête réseau : tout vient du cache (reconversion)")
    tm.set_defaults(run=cmd_testmasses, cache=".cache")
    st = sub.add_parser("stars", parents=[common])
    st.add_argument("--offline", action="store_true", help="aucune requête réseau : tout vient du cache")
    st.add_argument("--async", dest="use_async", action="store_true", help="jobs TAP asynchrones au lieu de /sync (MAXREC)")
    st.set_defaults(run=cmd_stars, cache=".cache")
    sd = sub.add_parser("stars-dump")
    sd.add_argument("file")
    sd.add_argument("--limit", type=int, default=None, help="nombre maximal d'enregistrements affichés")
    sd.add_argument("--hip", type=int, default=None, help="un seul numéro HIP")
    sd.add_argument("--gaia", type=int, default=None, help="un seul identifiant Gaia DR3")
    sd.add_argument("--check", action="store_true", help="empreintes, comptes et contrôles CA-63 au lieu du texte")
    sd.add_argument("--manifest", default=None, help="avec --check : stars.json (défaut : à côté du .bin)")
    sd.set_defaults(run=cmd_stars_dump)
    sr = sub.add_parser("stars-reference")
    sr.add_argument("--root", default=".")
    sr.set_defaults(run=cmd_stars_reference)
    vis = sub.add_parser("visitors", parents=[common])
    vis.add_argument("--offline", action="store_true", help="aucune requête réseau : tout vient du cache")
    vis.set_defaults(run=cmd_visitors, cache=".cache")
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
