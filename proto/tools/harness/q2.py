"""Étape Q2 : recette hors performance d'une variante (CA de type T, R, D) ; une commande, un tableau.

    python proto/tools/harness/cli.py q2 --variant rs --root <clone>/proto/rs --shared proto/shared \
        --sim-exe <release pandora-sim> --app-release <exe> --app-debug <exe> [--sim-debug <exe>] --out proto/results/acceptance-rs
"""
from __future__ import annotations

import time
from pathlib import Path

from . import analysis, apprun, buildmeasure, physics_checks, staticchecks
from .errors import ContractViolation, HarnessError
from .report import write_results
from .results import FAIL, INFO, Check, any_fail, verdict
from .simcli import SimCli
from .statehash import load_json

TEST_LIMIT_S = 300.0
APP_TIMEOUT_MARGIN_S = 120.0


def gate_commands(variant: str, root: Path, build_dir: str | None) -> dict[str, list[list[str]]]:
    """Commandes des CA-01 et CA-02 (§ 3.3)."""
    if variant == "rs":
        return {"CA-01": [["cargo", "nextest", "run", "--workspace", "--locked"]],
                "CA-02": [["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
                          ["cargo", "fmt", "--check"]]}
    files = [str(p) for p in sorted(root.rglob("*")) if p.suffix in (".cpp", ".h", ".hpp", ".cc", ".cxx")
             and not any(part in ("build", "vcpkg_installed", ".git", "third_party") for part in p.relative_to(root).parts)]
    # `.\x.cmd` : cmd /c ne cherche pas x.cmd dans le répertoire courant sur cette machine ; clang-format n'est pas dans le PATH
    # (x.cmd l'ajoute) ; cmd /c limite la ligne à 8191 caractères : fichiers répartis en lots.
    x = ["cmd", "/c", r".\x.cmd"]
    lint = [x + ["cmake", "--build", "--preset", "dev"]]  # /W4 /WX /permissive- : le preset dev est le build de lint (§ 3.3)
    batch, size = [], 0
    for f in files:
        if batch and size + len(f) + 3 > 6000:
            lint.append(x + ["clang-format", "--dry-run", "--Werror", *batch])
            batch, size = [], 0
        batch.append(f)
        size += len(f) + 3
    if batch:
        lint.append(x + ["clang-format", "--dry-run", "--Werror", *batch])
    return {"CA-01": [x + ["workflow", "dev"]], "CA-02": lint}


def run_gates(variant: str, root: Path, run=buildmeasure.run_timed) -> list[Check]:
    out = []
    g = gate_commands(variant, root, None)
    for cmd in g["CA-01"]:
        r = run(cmd, root)
        ok = r.returncode == 0 and r.seconds <= TEST_LIMIT_S
        out.append(Check("CA-01", "commande unique de test", verdict(ok), f"code {r.returncode}, {r.seconds:.1f} s",
                         f"code 0, <= {TEST_LIMIT_S:g} s", detail="" if ok else r.tail[-200:]))
        out.append(physics_checks.check_runner_tests(r.output))
    bad = []
    for cmd in g["CA-02"]:
        r = run(cmd, root)
        if r.returncode != 0:
            bad.append(f"{cmd[0]} {cmd[1] if len(cmd) > 1 else ''}: code {r.returncode}")
    out.append(Check("CA-02", "lint", verdict(not bad), f"{len(bad)} commande(s) en échec", "0 avertissement", detail="; ".join(bad)))
    return out


def static_checks(variant: str, root: Path, compile_commands: str | None) -> list[Check]:
    if variant == "rs":
        return staticchecks.check_rs_flags(root) + staticchecks.check_rs_d3(root) + staticchecks.check_rs_unsafe(root)
    cc = compile_commands or str(root / "build" / "compile_commands.json")
    return staticchecks.check_cpp_flags(cc) + [staticchecks.check_cpp_d3(root)]


def sim_checks(cli: SimCli, shared: Path, cli_debug: SimCli | None, r1_years: float, bench_years: float) -> list[Check]:
    scenes = shared / "data" / "scenes"
    r1, bench = scenes / "r1-massive.json", scenes / "bench-massive.json"
    scene = load_json(r1)
    ts = load_json(shared / "reference" / "ts" / "r1-100y.json")
    out = physics_checks.check_cli_errors(cli, r1)
    out += physics_checks.check_ca11_ca12(cli, r1, scene, ts, years=r1_years)
    out += physics_checks.check_ca15(cli, r1, bench, r1_years=r1_years, bench_years=bench_years)
    out += physics_checks.check_ca16(cli)
    if cli_debug is not None:
        out.append(physics_checks.check_debug_vs_release(cli_debug, cli, r1))
    return out


SCENARIOS = {  # scénario -> (durée s, chauffe s)
    "path": (60, 10), "jitter": (60, 10), "zfight": (20, 5), "drawcalls": (60, 10), "shots": (10, 5), "stars": (10, 5),
}


def app_checks(variant: str, exe: list[str], profile: str, out_root: Path, shared: Path, validation: str,
               duration_scale: float = 1.0) -> list[Check]:
    out: list[Check] = []
    tag = f"{profile}"
    for scn, (dur, warm) in SCENARIOS.items():
        d = out_root / f"{profile}-{scn}"
        d.mkdir(parents=True, exist_ok=True)
        args = apprun.build_args(scn, d, duration_s=dur * duration_scale, warmup_s=warm * duration_scale,
                                 present="immediate", validation=validation)
        try:
            run = apprun.launch(exe, args, timeout_s=(dur + warm) * duration_scale + APP_TIMEOUT_MARGIN_S)
        except HarnessError as exc:
            out.append(Check("CA-03", f"{scn} [{tag}]", FAIL, "", "", detail=str(exc)))
            continue
        out += [Check(c.ca, f"{c.name} [{tag} {scn}]", c.status, c.measured, c.threshold, c.tol, c.detail) for c in apprun.check_markers(run)]
        try:
            rj, frames = apprun.load_app_outputs(d, variant)
        except ContractViolation as exc:
            out.append(Check("§4.3", f"sorties {scn} [{tag}]", FAIL, "", "run.json + frames.csv conformes", detail=str(exc)))
            continue
        out.append(apprun.check_run_params(rj, scn, dur * duration_scale, warm * duration_scale))
        out += _guard_list(lambda: [apprun.check_warp_default(rj, frames, scn, warm * duration_scale)]
                           + apprun.check_physics_json(rj, frames, scn), "§4.3", scn)
        if scn == "drawcalls":
            out.append(apprun.check_submit_definition(frames, scn))
        if validation == "on" and scn in ("path", "jitter", "zfight", "shots"):
            out.append(apprun.check_validation_counts(rj, f"{tag} {scn}"))
        if scn == "jitter":
            out.append(_guard(lambda: analysis.check_jitter(d / "centroid.csv"), "CA-23", scn))
        elif scn == "zfight":
            out += _guard_list(lambda: analysis.check_zfight(d / "zfight.csv"), "CA-24", scn)
        elif scn == "shots":
            out += analysis.check_shots(d)
        elif scn == "stars":
            out += _guard_list(lambda: analysis.check_stars(d / "stars.csv", shared / "assets" / "catalog" / "hyg-subset.csv"), "CA-27", scn)
            if (d / "stars-offaxis.csv").exists():  # fourni par cpp seulement ; la spec ne l'exige pas
                out += _guard_list(lambda: analysis.check_stars_offaxis(d / "stars-offaxis.csv", shared / "assets" / "catalog" / "hyg-subset.csv"), "CA-27", scn)
    return out


def _guard(fn, ca: str, scn: str) -> Check:
    try:
        return fn()
    except ContractViolation as exc:
        return Check(ca, f"{scn}", FAIL, "", "fichier conforme", detail=str(exc))


def _guard_list(fn, ca: str, scn: str) -> list[Check]:
    try:
        return fn()
    except ContractViolation as exc:
        return [Check(ca, f"{scn}", FAIL, "", "fichier conforme", detail=str(exc))]


def run_q2(variant: str, root: Path, shared: Path, sim_exe: list[str], sim_debug: list[str] | None,
           app_release: list[str] | None, app_debug: list[str] | None, out_dir: Path, *, skip_gates: bool = False,
           compile_commands: str | None = None, r1_years: float = 100.0, bench_years: float = 10.0,
           duration_scale: float = 1.0) -> list[Check]:
    checks: list[Check] = []
    if skip_gates:
        checks.append(physics_checks.check_runner_tests(""))
    else:
        checks += run_gates(variant, root)
    checks += static_checks(variant, root, compile_commands)
    cli = SimCli(tuple(sim_exe), variant)
    checks += sim_checks(cli, shared, SimCli(tuple(sim_debug), variant) if sim_debug else None, r1_years, bench_years)
    if app_debug:
        checks += app_checks(variant, app_debug, "debug", out_dir / "raw", shared, "on", duration_scale)
    if app_release:
        checks += app_checks(variant, app_release, "release", out_dir / "raw", shared, "off", duration_scale)
    write_results(out_dir, "q2", checks, {"variant": variant, "date": time.strftime("%Y-%m-%d")})
    return checks
