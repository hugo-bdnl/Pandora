"""Point d'entrée du harnais, depuis la racine du dépôt :

    python tools/harness/cli.py build   [--root .] [--reps 5] [--integrator crates/sim/src/ias15.rs]   CA-12
    python tools/harness/cli.py startup --exe EXE [--reps 5] [--run-json RUN.json] [-- ARGS...]       CA-81
    python tools/harness/cli.py memory  --exe EXE [--timeout-s 90] [-- ARGS...]                        CA-82
    python tools/harness/cli.py runs    --exe EXE --n 50 --out DIR [-- ARGS...]                        CA-13
    python tools/harness/cli.py analyze OUT_DIR --criteria ca10,ca11,ca80,... [options]               CA-10/11/14/67/80/84/85
    python tools/harness/cli.py compare A.json B.json --limit-m X --ca CA-.. --tol TOL-..              états

`--out-campaign DIR` écrit l'étape sous DIR/steps/<étape>/ (campaign.py). Code de sortie : 0 aucun FAIL, 1 au moins un
FAIL, 2 usage invalide ou erreur du harnais.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

if __package__ in (None, ""):  # exécution directe
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    __package__ = "harness"

from harness import analysis, apprun, buildmeasure, campaign, contracts, states  # noqa: E402
from harness.errors import HarnessError  # noqa: E402
from harness.results import Check, any_fail, to_markdown  # noqa: E402
from harness.stats import median  # noqa: E402

CRITERIA = ("ca10", "ca11", "ca14", "ca67", "ca80", "ca84", "ca85")
# (build, scénarios admis ; None = tous) par critère : le run analysé doit être du bon type
RUN_KIND = {"ca10": ("release", ("path",)), "ca11": ("release", ("path",)), "ca84": ("release", ("path",)),
            "ca85": ("release", ("path",)), "ca14": ("release", ("drawcalls",)), "ca80": ("release", None),
            "ca67": ("debug", ("path", "jitter", "zfight"))}


def _split(argv: list[str]) -> tuple[list[str], list[str]]:
    return (argv, []) if "--" not in argv else (argv[:argv.index("--")], argv[argv.index("--") + 1:])


def _parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="harness", description=__doc__.split("\n")[0])
    p.add_argument("--out-campaign", type=Path)
    p.add_argument("--step-name", help="nom de l'étape sous steps/ (défaut : commande, ou analyze-<critères>) ; jamais écrasée")
    sub = p.add_subparsers(dest="step", required=True)
    a = sub.add_parser("build")
    a.add_argument("--root", type=Path, default=Path("."))
    a.add_argument("--reps", type=int, default=5)
    a.add_argument("--integrator", default=buildmeasure.DEFAULT_INTEGRATOR)
    a.add_argument("--target-dir", type=Path)
    for name in ("startup", "memory", "runs"):
        s = sub.add_parser(name)
        s.add_argument("--exe", required=True, nargs="+")
        s.add_argument("--timeout-s", type=float, default=120.0)
        if name == "startup":
            s.add_argument("--reps", type=int, default=5)
            s.add_argument("--run-json", type=Path, help="run.json d'un run complet du même exécutable et des mêmes données "
                           "(testMassSet, ENF-03) ; absent = FAIL non prouvé")
        if name == "runs":
            s.add_argument("--n", type=int, default=apprun.CA13_MIN_RUNS)
            s.add_argument("--scenario", default="drawcalls", help="scénario attendu dans run.json")
            s.add_argument("--out", required=True, type=Path)
    z = sub.add_parser("analyze")
    z.add_argument("out_dir", type=Path)
    z.add_argument("--criteria", required=True, help=",".join(CRITERIA))
    z.add_argument("--base-b-ms", type=float, help="base B du temps CPU actif (§ 5.2)")
    z.add_argument("--refresh-hz", type=float, help="fréquence de l'écran (CA-14), prioritaire sur displayRefreshHz de run.json")
    z.add_argument("--profiling", action="store_true", help="le build mesuré est le build profiling")
    c = sub.add_parser("compare")
    c.add_argument("a", type=Path)
    c.add_argument("b", type=Path)
    c.add_argument("--limit-m", required=True, type=float)
    c.add_argument("--ca", required=True)
    c.add_argument("--tol", required=True, help="identifiant de tolérance de docs/physics/tolerances.md")
    return p


def _analyze(ns: argparse.Namespace) -> list[Check]:
    crit = [c for c in ns.criteria.split(",") if c]
    bad = [c for c in crit if c not in CRITERIA]
    if bad:
        raise HarnessError(f"--criteria inconnus {bad} (parmi {CRITERIA})")
    run, frames = contracts.load_outputs(ns.out_dir)
    win = analysis.select_window(frames, run["warmupS"])
    st = analysis.frame_stats(win)
    out = analysis.check_run_clean(run, ns.profiling) + [analysis.check_cpu_split(win)]
    for c in crit:
        build, scen = RUN_KIND[c]
        out += analysis.check_run_kind(run, c.upper().replace("CA", "CA-"), build, scen)
    if "ca67" in crit:
        out += analysis.check_validation(run, explicit=True)
    if "ca10" in crit:
        out += analysis.check_decades(analysis.gpu_by_decade(win), "CA-10")
    if "ca85" in crit:
        out += analysis.check_decades(analysis.gpu_by_decade(win), "CA-85", min_decade=8)
    if "ca11" in crit:
        out += analysis.check_cpu_active(st, "CA-11", base_b_ms=ns.base_b_ms)
    if "ca84" in crit:
        out += analysis.check_cpu_active(st, "CA-84", analysis.CPU_ACTIVE_REF_MEDIAN_MS, None, ns.base_b_ms)
    if "ca80" in crit:
        out += analysis.check_fps(st, "CA-80", run)
        out.append(analysis.check_test_mass_set(run, "CA-80", "ENF-01"))
    if "ca14" in crit:
        hz, src = ns.refresh_hz, "--refresh-hz"
        if hz is None:
            hz, src = run.get("displayRefreshHz"), "run.json (displayRefreshHz)"
        out += analysis.check_presentation(run, st, hz, src)
    return out


def _startup_mass_set(path: Path | None) -> Check:
    """ENF-03 : le démarrage est tué à la première frame (pas de run.json) ; le jeu vient d'un run.json fourni."""
    if path is None:
        return analysis.check_test_mass_set(None, "CA-81", "ENF-03")
    try:
        run = contracts.validate_run_json(json.loads(path.read_text(encoding="utf-8")))
    except (OSError, ValueError, contracts.ContractViolation) as exc:
        raise HarnessError(f"--run-json {path} illisible ou invalide : {exc}") from exc
    return analysis.check_test_mass_set(run, "CA-81", "ENF-03")


def _run(ns: argparse.Namespace, app_args: list[str]) -> tuple[list[Check], dict]:
    if ns.step == "build":
        return buildmeasure.run_ca12(ns.root, ns.integrator, ns.reps, ns.target_dir)
    if ns.step == "startup":
        durs = []
        for _ in range(ns.reps):
            r = apprun.launch(ns.exe, app_args, timeout_s=ns.timeout_s, stop_after_first_frame=True)
            if r.startup_s is None:
                raise HarnessError("PANDORA_FIRST_FRAME jamais reçu : " + r.stderr.strip()[-200:])
            durs.append(r.startup_s)
        return [apprun.check_startup(durs), _startup_mass_set(ns.run_json)], {"startupMedianS": median(durs)}
    if ns.step == "memory":
        r = apprun.launch(ns.exe, app_args, timeout_s=ns.timeout_s, sample_memory=True)
        return apprun.check_memory(r.memory, wall_s=r.wall_s) + apprun.check_markers(r, "CA-82"), {}
    if ns.step == "runs":
        return apprun.run_series(ns.exe, app_args, ns.n, ns.out, ns.timeout_s, expected_scenario=ns.scenario), {}
    if ns.step == "analyze":
        return _analyze(ns), {}
    a, b = states.load_json(ns.a), states.load_json(ns.b)
    return [states.check_positions(a, b, ns.limit_m, ns.ca, ns.tol)], {}


def main(argv: list[str] | None = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")   # tableaux en UTF-8 même sur console cp1252
    head, app_args = _split(list(sys.argv[1:] if argv is None else argv))
    ns = _parser().parse_args(head)
    step = ns.step_name or (f"analyze-{ns.criteria.replace(',', '-')}" if ns.step == "analyze" else ns.step)
    try:
        if ns.out_campaign:
            campaign.ensure_new_step(ns.out_campaign, step)   # avant la mesure : on ne perd pas une heure pour un refus
        checks, perf = _run(ns, app_args)
    except HarnessError as exc:
        print(f"erreur: {exc}", file=sys.stderr)
        return 2
    print(to_markdown(checks))
    if ns.out_campaign:
        campaign.write_step(ns.out_campaign, step, checks, perf)
    return 1 if any_fail(checks) else 0


if __name__ == "__main__":
    sys.exit(main())
