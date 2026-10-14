#!/usr/bin/env python3
"""Génère proto/shared/data/MANIFEST.json (spec 002 § 2.2) : SHA-256, origine, date, transformation
de chaque fichier de proto/shared/data/ et proto/shared/reference/ (chemins relatifs à proto/shared).

Usage : python make_manifest.py [--branch feat/perf-prototype] [--date AAAA-MM-JJ]
"""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SHARED = ROOT / "proto" / "shared"

TS = "node proto/tools/ts-ref/gen-reference.ts --ts-root=<worktree feat/perf-prototype> --scene=proto/shared/data/scenes/{scene}-massive.json --years={years} --eps=1e-9 --pn=on"
STRIP = "retrait du champ de premier niveau `particles` (proto/tools/ts-ref/strip_particles.py, coupe d'octets, rien d'autre modifié) ; contrôle : proto/tools/ts-ref/check_scenes.py"
COPY = "copie binaire du blob git (git show <commit>:<chemin>), fins de ligne LF préservées, aucune modification"

# fichier -> (origine : chemin dans la branche ou None, transformation)
ENTRIES = {
    "data/scenes/r1-massive.json": ("public/data/perf/scene-r1.json", STRIP),
    "data/scenes/bench-massive.json": ("public/data/perf/scene-bench.json", STRIP),
    "data/fixtures/horizons/t0-2026-01-01.json": ("tests/fixtures/horizons/t0-2026-01-01.json", COPY),
    "data/fixtures/horizons/t0-plus-365.25d.json": ("tests/fixtures/horizons/t0-plus-365.25d.json", COPY),
    "data/body-parameters.json": ("tests/fixtures/body-parameters.json", COPY),
    "reference/ts/r1-100y.json": (None, "calculé : " + TS.format(scene="r1", years=100)),
    "reference/ts/bench-10y.json": (None, "calculé : " + TS.format(scene="bench", years=10)),
    "reference/ts/throughput-2026-10-15.json": (
        None,
        "mesuré : node proto/tools/ts-ref/measure-throughput.ts --ts-root=<worktree feat/perf-prototype> "
        "--scene-dir=proto/shared/data/scenes (10 ans, 5 répétitions, médiane) ; non régénérable à l'identique (durées)",
    ),
}


def git(*args: str) -> str:
    return subprocess.run(["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True).stdout.strip()


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--branch", default="feat/perf-prototype")
    ap.add_argument("--date", default="2026-10-15")
    ns = ap.parse_args()
    tip = git("rev-parse", ns.branch)
    files = {}
    for rel, (origin, transform) in ENTRIES.items():
        data = (SHARED / rel).read_bytes()
        entry = {"sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data), "date": ns.date, "transformation": transform}
        if origin:
            entry["origin"] = {
                "branch": ns.branch,
                "path": origin,
                "commit": tip,
                "lastChangeCommit": git("log", "-1", "--format=%H", ns.branch, "--", origin),
                "originSha256": hashlib.sha256(subprocess.run(["git", "-C", str(ROOT), "show", f"{ns.branch}:{origin}"],
                                                              check=True, capture_output=True).stdout).hexdigest(),
            }
        else:
            entry["origin"] = {"branch": ns.branch, "path": None, "commit": tip, "note": "produit au lot S1 à partir du code TS de ce commit"}
        files[rel] = entry
    doc = {"schema": "pandora-shared-manifest/1", "root": "proto/shared", "generatedBy": "proto/tools/ts-ref/make_manifest.py", "files": files}
    (SHARED / "data" / "MANIFEST.json").write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(files)} fichiers, commit TS {tip[:7]}")


if __name__ == "__main__":
    main()
