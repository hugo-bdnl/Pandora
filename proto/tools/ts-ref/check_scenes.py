#!/usr/bin/env python3
"""Contrôle des scènes massives (spec 002 § 2.2) : elles ne diffèrent de l'original que par le
retrait du champ `particles` de premier niveau.

Usage : python check_scenes.py [--branch feat/perf-prototype] [--repo <racine>]

L'original est lu depuis git (`git show <branche>:<chemin>`), sans passer par le worktree.
Vérifie, pour r1 et bench :
  1. l'original contient `particles` de premier niveau, la copie non ;
  2. objets JSON égaux en ordre des clés et jetons numériques bruts (parse_float/parse_int = str,
     donc aucune différence d'arrondi ou de format possible) une fois `particles` retiré de l'original ;
  3. la copie est un sous-ensemble contigu d'octets de l'original (original = préfixe + particles + suffixe).
Code de sortie 0 si tout passe.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

SCENES = {
    "r1-massive.json": "public/data/perf/scene-r1.json",
    "bench-massive.json": "public/data/perf/scene-bench.json",
}


def raw_load(data: bytes):
    return json.loads(data.decode("utf-8"), parse_float=str, parse_int=str, object_pairs_hook=lambda p: p)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--branch", default="feat/perf-prototype")
    ap.add_argument("--repo", default=str(Path(__file__).resolve().parents[3]))
    ns = ap.parse_args()
    repo = Path(ns.repo)
    ok = True
    for name, src in SCENES.items():
        orig = subprocess.run(["git", "-C", str(repo), "show", f"{ns.branch}:{src}"],
                              check=True, capture_output=True).stdout
        copy = (repo / "proto/shared/data/scenes" / name).read_bytes()
        o, c = raw_load(orig), raw_load(copy)  # listes de paires (ordre des clés conservé)
        okeys, ckeys = [k for k, _ in o], [k for k, _ in c]
        removed = [k for k in okeys if k not in ckeys]
        added = [k for k in ckeys if k not in okeys]
        o_wo = [(k, v) for k, v in o if k != "particles"]
        same_objects = o_wo == c
        # niveau octets : la copie = original sans le segment `,"particles":{...}` (avant `,"provenance":`)
        i = orig.find(b',"particles":')
        j = orig.find(b',"provenance":')
        seg = orig[i:j] if 0 <= i < j else b""
        bytes_ok = bool(seg) and orig[:i] + orig[j:] == copy
        seg_ok = seg.startswith(b',"particles":{') and seg.endswith(b"}")
        cut = len(seg)
        res = (removed == ["particles"] and not added and same_objects and bytes_ok and seg_ok)
        ok &= res
        print(f"{name}: clés retirées={removed} ajoutées={added} objets_égaux_hors_particles={same_objects} "
              f"octets: original {len(orig)} = copie {len(copy)} + segment {cut} "
              f"(segment commence par ,\"particles\":{{ et finit par }}: {seg_ok}) -> {'PASS' if res else 'FAIL'}")
    print("RESULTAT:", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
