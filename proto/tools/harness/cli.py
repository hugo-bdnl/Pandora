"""Point d'entrée unique du harnais : une commande par étape.

    python proto/tools/harness/cli.py q2 ...   recette hors performance d'une variante
    python proto/tools/harness/cli.py q3 ...   campagne de performance (deux variantes alternées)
    python proto/tools/harness/cli.py q4 ...   indices du § 9 et verdict

Code de sortie: 0 si aucun contrôle FAIL, 1 si au moins un FAIL, 2 pour un usage invalide / une erreur du harnais.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

if __package__ in (None, ""):  # exécution directe: python proto/tools/harness/cli.py
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    __package__ = "harness"

from harness import q2, q3, q4  # noqa: E402
from harness.errors import HarnessError  # noqa: E402
from harness.results import any_fail, to_markdown  # noqa: E402


def _parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="harness", description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="step", required=True)

    a = sub.add_parser("q2", help="recette d'une variante")
    a.add_argument("--variant", required=True, choices=("rs", "cpp"))
    a.add_argument("--root", required=True, type=Path, help="racine de la variante (clone propre)")
    a.add_argument("--shared", required=True, type=Path)
    a.add_argument("--sim-exe", required=True, nargs="+", help="pandora-sim (release)")
    a.add_argument("--sim-debug", nargs="+")
    a.add_argument("--app-release", nargs="+")
    a.add_argument("--app-debug", nargs="+")
    a.add_argument("--out", required=True, type=Path)
    a.add_argument("--compile-commands")
    a.add_argument("--skip-gates", action="store_true", help="ne pas lancer CA-01 / CA-02 (mise au point seulement)")
    a.add_argument("--r1-years", type=float, default=100.0)
    a.add_argument("--bench-years", type=float, default=10.0)
    a.add_argument("--duration-scale", type=float, default=1.0)

    b = sub.add_parser("q3", help="campagne de performance")
    b.add_argument("--shared", required=True, type=Path)
    b.add_argument("--out", required=True, type=Path)
    for v in ("rs", "cpp"):
        b.add_argument(f"--{v}-root", required=True, type=Path)
        b.add_argument(f"--{v}-sim", required=True, nargs="+")
        b.add_argument(f"--{v}-app", required=True, nargs="+")
    b.add_argument("--ts-cmd", nargs="+", help="commande de mesure TS (reçoit --out=<fichier>)")
    b.add_argument("--only", default=",".join(q3.STEPS))
    b.add_argument("--reps", type=int, default=5)
    b.add_argument("--path-passes", type=int, default=3)
    b.add_argument("--rest-s", type=float, default=30.0)
    b.add_argument("--duration-scale", type=float, default=1.0)
    b.add_argument("--dry-run", action="store_true")

    c = sub.add_parser("q4", help="indices et verdict")
    c.add_argument("--metrics", required=True, type=Path)
    c.add_argument("--log-dir", required=True, type=Path)
    c.add_argument("--q2-rs", required=True, type=Path)
    c.add_argument("--q2-cpp", required=True, type=Path)
    c.add_argument("--campaign", required=True, type=Path)
    c.add_argument("--out", required=True, type=Path)
    return p


def main(argv: list[str] | None = None) -> int:
    ns = _parser().parse_args(argv)
    try:
        if ns.step == "q2":
            checks = q2.run_q2(ns.variant, ns.root, ns.shared, ns.sim_exe, ns.sim_debug, ns.app_release, ns.app_debug, ns.out,
                               skip_gates=ns.skip_gates, compile_commands=ns.compile_commands, r1_years=ns.r1_years,
                               bench_years=ns.bench_years, duration_scale=ns.duration_scale)
            print(to_markdown(checks))
            return 1 if any_fail(checks) else 0
        if ns.step == "q3":
            only = tuple(s for s in ns.only.split(",") if s)
            bad = [s for s in only if s not in q3.STEPS]
            if bad:
                raise HarnessError(f"--only: étapes inconnues {bad} (parmi {q3.STEPS})")
            if ns.dry_run:
                print(f"campagne {ns.out}: étapes {only}, {ns.reps} répétitions, {ns.path_passes} passes, repos {ns.rest_s:g} s, alternance rs/cpp")
                return 0
            res = q3.run_q3(shared=ns.shared, out_dir=ns.out, roots={"rs": ns.rs_root, "cpp": ns.cpp_root},
                            sims={"rs": ns.rs_sim, "cpp": ns.cpp_sim}, apps={"rs": ns.rs_app, "cpp": ns.cpp_app},
                            ts_cmd=ns.ts_cmd, only=only, reps=ns.reps, path_passes=ns.path_passes, rest_s=ns.rest_s,
                            duration_scale=ns.duration_scale)
            failed = False
            for v, cs in res["checks"].items():
                print(f"## {v}\n{to_markdown(cs)}")
                failed = failed or any_fail(cs)
            return 1 if failed else 0
        out = q4.run_q4(ns.metrics, ns.log_dir, {"rs": ns.q2_rs, "cpp": ns.q2_cpp}, ns.campaign, ns.out)
        if out["decision"] is None:
            print(f"CA-40 en échec: {out['ca40']}")
            return 1
        d = out["decision"]
        print(f"IA={d.ia:.3f} IT={d.it:.3f} IP={d.ip:.3f}  notes={d.notes}\nscores rs/cpp = {d.score_rs:g} / {d.score_cpp:g}\n{d.verdict}")
        return 0
    except HarnessError as exc:
        print(f"erreur: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
