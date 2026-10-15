"""`pandora-sim` factice conforme à la spec § 4.2 (sert aux tests du harnais, rien de physique).

États: repris de la référence TS (PANDORA_FAKE_REF_DIR contient r1-100y.json et bench-10y.json), hachés par D7.
Modes (PANDORA_FAKE_MODE): ok | ts-drift | nondet | threads-diff | procgen-order | bad-schema | wrong-codes | slow
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import random
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from harness import procgen_oracle  # noqa: E402
from harness.statehash import scene_gm, state_hash  # noqa: E402

MODE = os.environ.get("PANDORA_FAKE_MODE", "ok")
VARIANT = os.environ.get("PANDORA_FAKE_VARIANT", "rs")
if len(sys.argv) > 1 and sys.argv[1] in ("@rs", "@cpp"):  # étiquette de variante (hors contrat), retirée avant le parsing
    VARIANT = sys.argv.pop(1)[1:]
BASE_SPEED = float(os.environ.get("PANDORA_FAKE_SPEED", "100"))


class Parser(argparse.ArgumentParser):
    def error(self, message):  # code 2 pour tout argument invalide (spec § 4.2)
        sys.stderr.write(f"error: {message}\n")
        sys.exit(2 if MODE != "wrong-codes" else 1)


def positive(s: str) -> float:
    v = float(s)
    if not v > 0:
        raise argparse.ArgumentTypeError("doit être > 0")
    return v


def build_parser() -> Parser:
    p = Parser(prog="pandora-sim")
    sub = p.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--scene", required=True)
    r.add_argument("--years", required=True, type=positive)
    r.add_argument("--eps", default=None)
    r.add_argument("--pn", choices=("on", "off"), default=None)
    r.add_argument("--kernel", choices=("pairwise", "per-target"), default=None)
    r.add_argument("--threads", type=int, default=None)
    r.add_argument("--sample-years", type=positive, default=None)
    r.add_argument("--slices", type=int, default=None)
    r.add_argument("--snapshot-at-years", type=positive, default=None)
    r.add_argument("--out", required=True)
    g = sub.add_parser("procgen")
    g.add_argument("--seed", required=True, type=int)
    g.add_argument("--regions", required=True, type=int)
    g.add_argument("--per-region", required=True, type=int)
    g.add_argument("--version", required=True, type=int)
    g.add_argument("--order", required=True)
    g.add_argument("--out", required=True)
    return p


def main() -> int:
    ns = build_parser().parse_args()
    if ns.cmd == "procgen":
        if not (ns.order in ("forward", "reverse") or ns.order.startswith("shuffle:")):
            sys.stderr.write("error: --order invalide\n")
            return 2
        h = procgen_oracle.params_sha256(ns.seed, ns.regions, ns.per_region, ns.version)
        if MODE == "procgen-order" and ns.order != "forward":
            h = hashlib.sha256((h + ns.order).encode()).hexdigest()
        out = {"schema": "pandora-procgen/1", "seed": ns.seed, "regions": ns.regions, "perRegion": ns.per_region,
               "version": ns.version, "order": ns.order, "count": ns.regions * ns.per_region, "paramsSha256": h,
               "generationWallS": 0.01}
        Path(ns.out).write_text(json.dumps(out), encoding="utf-8")
        return 0
    for need in ("eps", "pn", "kernel", "threads"):  # pas de valeur par défaut silencieuse
        if getattr(ns, need) is None:
            sys.stderr.write(f"error: --{need} requis\n")
            return 2
    try:
        scene = json.loads(Path(ns.scene).read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        sys.stderr.write(f"error: scène illisible: {exc}\n")
        return 1
    ref_name = {"r1": "r1-100y.json", "bench": "bench-10y.json"}.get(scene.get("name"), "r1-100y.json")
    ref = json.loads((Path(os.environ["PANDORA_FAKE_REF_DIR"]) / ref_name).read_text(encoding="utf-8"))
    gm = scene_gm(scene)
    step_years = ns.sample_years or ns.years
    n_years = int(min(ns.years, ref["years"]))
    wanted = sorted({int(round(k * step_years)) for k in range(1, int(ns.years / step_years) + 1)} | {n_years})
    salt = 0.0
    if MODE == "nondet":
        salt = random.random() * 1e-3
    elif MODE == "threads-diff":
        salt = ns.threads * 1e-4

    def make(yr: int) -> dict:
        s = ref["samples"][min(yr, len(ref["samples"]) - 1)]
        drift = 5000.0 if (MODE == "ts-drift" and yr >= 100) else 0.0
        bodies = [{"id": b["id"], "positionM": [b["positionM"][0] + drift + salt, b["positionM"][1], b["positionM"][2]],
                   "velocityMPerS": b["velocityMPerS"]} for b in s["bodies"]]
        return {"tTdbS": s["tTdbS"], "stateSha256": state_hash(s["tTdbS"], bodies, gm), "bodies": bodies}

    samples = [make(y) for y in wanted if y <= n_years]
    speed = BASE_SPEED * (min(ns.threads, 6) * 0.85 if ns.kernel == "per-target" else 1.0)
    if MODE == "slow":
        speed = 1.0
    out = {"schema": "pandora-state/1" if MODE != "bad-schema" else "pandora-state/0", "variant": VARIANT, "build": "release",
           "gitCommit": "deadbeef", "scene": scene.get("name", "?"), "eps": float(ns.eps), "pn": ns.pn,
           "kernel": ns.kernel, "threads": ns.threads, "samples": samples, "final": samples[-1],
           "stepCount": int(round(ref["stepsPerYearMean"] * ns.years)), "meanIterations": ref["meanIterations"],
           "integrationWallS": ns.years / speed, "yearsPerS": speed}
    Path(ns.out).write_text(json.dumps(out), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
