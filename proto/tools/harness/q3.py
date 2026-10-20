"""Étape Q3 : campagne de performance (§ 7), les deux variantes alternées, résultats dans proto/results/campaign-<date>/.

    python proto/tools/harness/cli.py q3 --shared proto/shared --out proto/results/campaign-AAAA-MM-JJ \
        --rs-root <proto/rs> --cpp-root <proto/cpp> --rs-sim <exe> --cpp-sim <exe> --rs-app <exe> --cpp-app <exe> \
        [--ts-cmd <commande qui écrit --out>] [--only builds,ts,ca13,ca14,path,startup,drawcalls] [--dry-run]
"""
from __future__ import annotations

import json
import subprocess
import time
from collections.abc import Callable
from pathlib import Path

from . import analysis, apprun, buildmeasure, loc, physics_checks
from .errors import ContractViolation, HarnessError
from .report import write_results
from .results import ALERT, FAIL, INFO, Check, verdict
from .simcli import SimCli
from .stats import median, stdev
from .statehash import load_json

STEPS = ("builds", "ts", "ca13", "ca14", "path", "startup", "drawcalls")
VARIANTS = ("rs", "cpp")


def alternate(reps: int, fn: Callable[[str, int], object], rest_s: float = 0.0, order: tuple[str, ...] = VARIANTS) -> dict[str, list]:
    """rs / cpp / rs / cpp… : pour chaque répétition, chaque variante à son tour ; repos entre deux exécutions."""
    out: dict[str, list] = {v: [] for v in order}
    first = True
    for i in range(reps):
        for v in order:
            if not first and rest_s:
                time.sleep(rest_s)
            first = False
            out[v].append(fn(v, i))
    return out


def _after_rest(rest_s: float, wait: bool, fn: Callable, *args):
    """30 s de repos entre deux exécutions, y compris à l'intérieur d'une répétition (§ 7.1)."""
    if wait and rest_s:
        time.sleep(rest_s)
    return fn(*args)


def machine_config() -> dict:
    """Relevé de configuration (CPU, GPU, pilote, RAM, Windows, écran, alimentation) via PowerShell/CIM."""
    ps = ("$o=[ordered]@{};"
          "$o.cpu=(Get-CimInstance Win32_Processor|Select -First 1 -Expand Name);"
          "$o.gpu=(Get-CimInstance Win32_VideoController|Select Name,DriverVersion,CurrentHorizontalResolution,"
          "CurrentVerticalResolution,CurrentRefreshRate);"
          "$o.ramGiB=[math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB,1);"
          "$o.os=(Get-CimInstance Win32_OperatingSystem|Select Caption,Version);"
          "$o.power=(powercfg /getactivescheme);$o|ConvertTo-Json -Depth 4")
    try:
        cp = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True, timeout=60)
        return json.loads(cp.stdout) if cp.returncode == 0 else {"error": cp.stderr.strip()[:300]}
    except (OSError, ValueError, subprocess.TimeoutExpired) as exc:
        return {"error": str(exc)}


def ts_reference(shared: Path, today: str, ts_cmd: list[str] | None, out_dir: Path) -> tuple[Path, Check]:
    """Débit TS du jour (S1: measure-throughput.ts) ; sinon dernier fichier partagé, signalé comme non daté du jour."""
    if ts_cmd:
        target = out_dir / f"throughput-{today}.json"
        cp = subprocess.run([*ts_cmd, f"--out={target}"], capture_output=True, text=True)
        if cp.returncode != 0 or not target.exists():
            raise HarnessError(f"mesure TS en échec: {cp.stderr.strip()[:300]}")
        return target, Check("CA-13", "référence TS re-mesurée le même jour", INFO, target.name, "même jour")
    files = sorted((shared / "reference" / "ts").glob("throughput-*.json"))
    if not files:
        raise HarnessError("aucune référence de débit TS")
    return files[-1], Check("CA-13", "référence TS re-mesurée le même jour", ALERT, files[-1].name,
                            f"throughput-{today}.json", detail="réutilisation d'un fichier plus ancien (--ts-cmd non fourni)")


def run_q3(*, shared: Path, out_dir: Path, roots: dict[str, Path], sims: dict[str, list[str]], apps: dict[str, list[str]],
           ts_cmd: list[str] | None = None, only: tuple[str, ...] = STEPS, reps: int = 5, path_passes: int = 3,
           rest_s: float = 30.0, today: str | None = None, build_dirs: dict[str, str] | None = None,
           target_dirs: dict[str, str] | None = None, duration_scale: float = 1.0,
           sampler=None) -> dict:
    today = today or time.strftime("%Y-%m-%d")
    out_dir.mkdir(parents=True, exist_ok=True)
    scenes = shared / "data" / "scenes"
    r1, bench = scenes / "r1-massive.json", scenes / "bench-massive.json"
    clis = {v: SimCli(tuple(sims[v]), v) for v in VARIANTS}
    checks: dict[str, list[Check]] = {v: [] for v in VARIANTS}
    perf: dict[str, dict] = {v: {} for v in VARIANTS}
    camp: dict = {"date": today, "config": machine_config() if "config" not in only else {}}

    if "builds" in only:
        plans = {"rs": buildmeasure.rs_plan(roots["rs"], buildmeasure.rs_workspace_packages(roots["rs"]),
                                            (target_dirs or {}).get("rs", str(roots["rs"] / "target" / "qa"))),
                 "cpp": buildmeasure.cpp_plan(roots["cpp"], (build_dirs or {}).get("cpp", str(roots["cpp"] / "build" / "qa-release")))}
        integ = {"rs": buildmeasure.find_integrator(roots["rs"], "ias15.rs"), "cpp": buildmeasure.find_integrator(roots["cpp"], "ias15.cpp")}
        full = {v: buildmeasure.measure_full_build(plans[v]) for v in VARIANTS}
        clean = alternate(reps, lambda v, i: buildmeasure.measure_clean_build(plans[v], 1)["runsS"][0], rest_s)
        incr = alternate(reps, lambda v, i: buildmeasure.measure_incremental(plans[v], integ[v], 1)["runsS"][0], rest_s)
        tests = alternate(1, lambda v, i: buildmeasure.measure_test_suite(plans[v])["runsS"][0])
        for v in VARIANTS:
            perf[v].update(cleanBuildS=median(clean[v]), incrementalS=median(incr[v]), testSuiteS=tests[v][0], fullBuildS=full[v]["medianS"])
            inc = perf[v]["incrementalS"]
            checks[v].append(Check("CA-41", "build incrémental (médiane)", INFO if inc <= buildmeasure.INCR_TARGET_S else ALERT,
                                   f"{inc:.1f} s", f"cible indicative <= {buildmeasure.INCR_TARGET_S:g} s", data={"runsS": incr[v]}))
            checks[v].append(Check("CA-41", "build propre du projet / complet / suite de tests", INFO,
                                   f"{perf[v]['cleanBuildS']:.1f} s / {perf[v]['fullBuildS']:.1f} s / {perf[v]['testSuiteS']:.1f} s", "consigné",
                                   data={"cleanRunsS": clean[v]}))
            code = loc.count_loc(roots[v])
            bin_dir = Path((target_dirs or {}).get("rs", roots["rs"] / "target")) / "release" if v == "rs" else                 Path((build_dirs or {}).get("cpp", roots["cpp"] / "build"))
            footprint = {"loc": code, "binaries": loc.binary_sizes(bin_dir, recursive=(v == "cpp"))}
            if v == "rs":
                footprint["unsafe"] = loc.count_unsafe_rs(roots[v])
            perf[v]["footprint"] = footprint
            checks[v].append(Check("CA-32", "empreinte (lignes de code, binaires)", INFO,
                                   f"{code['codeTotal']} lignes de code, {footprint['binaries']['totalBytes'] / 2**20:.1f} Mo", "consigné"))

    ts_file = None
    if {"ts", "ca13"} & set(only):
        ts_file, ts_check = ts_reference(shared, today, ts_cmd, out_dir)
        for v in VARIANTS:
            checks[v].append(ts_check)
        camp["tsThroughput"] = str(ts_file)

    if "ca13" in only:
        sp = alternate(reps, lambda v, i: {n: _after_rest(rest_s, n != "r1", physics_checks.ca13_sample, clis[v], pth)
                                           for n, pth in (("r1", r1), ("bench", bench))}, rest_s)
        for v in VARIANTS:
            speeds = {n: [x[n] for x in sp[v]] for n in ("r1", "bench")}
            checks[v] += physics_checks.evaluate_ca13(speeds, ts_file)
            perf[v]["yearsPerS_r1"], perf[v]["yearsPerS_bench"] = median(speeds["r1"]), median(speeds["bench"])
    if "ca14" in only:
        cfg = (1, 2, 3, 6)
        sp = alternate(reps, lambda v, i: {k: _after_rest(rest_s, k != cfg[0], physics_checks.ca14_sample, clis[v], bench, k)
                                           for k in cfg}, rest_s)
        for v in VARIANTS:
            hashes = {k: {x[k][0] for x in sp[v]} for k in cfg}
            speed = {k: [x[k][1] for x in sp[v]] for k in cfg}
            checks[v] += physics_checks.evaluate_ca14(hashes, speed)
            for k in cfg:
                checks[v].append(Check("CA-14", f"débit bench per-target {k} fil(s), {len(speed[k])} répétitions", INFO,
                                       f"médiane {median(speed[k]):.4g} an/s, écart-type {stdev(speed[k]):.3g}", "consigné",
                                       detail=", ".join(f"{x:.4g}" for x in speed[k]),
                                       data={"yearsPerS": speed[k], "sha": sorted(hashes[k])}))
            perf[v]["ca14"] = {str(k): {"yearsPerS": speed[k], "median": median(speed[k]), "stdev": stdev(speed[k])} for k in cfg}
            perf[v]["yearsPerS_bench_6t"] = median(speed[6])

    def app_pass(v: str, scenario: str, tag: str, memory: bool, i: int):
        """Une exécution ; stdout et stderr conservés. Un plantage ou une sortie illisible ne stoppe pas la campagne."""
        d = out_dir / "raw" / f"{v}-{scenario}-{i}"
        d.mkdir(parents=True, exist_ok=True)
        args = apprun.build_args(scenario, d, duration_s=60 * duration_scale, warmup_s=10 * duration_scale, present="immediate",
                                 validation="off")
        r = apprun.launch(apps[v], args, timeout_s=(70 * duration_scale) + 120, sample_memory=memory, sampler=sampler)
        (d / "stdout.txt").write_text("\n".join(r.stdout), encoding="utf-8")
        (d / "stderr.txt").write_text(r.stderr, encoding="utf-8")
        try:
            rj, frames = apprun.load_app_outputs(d, v)
            rp = apprun.check_run_params(rj, scenario, 60 * duration_scale, 10 * duration_scale)
            if rp.status == "FAIL":
                raise HarnessError(rp.detail)
            win, _ = analysis.select_window(frames, rj["durationS"], rj["warmupS"])
            return r, rj, analysis.frame_stats(win), win
        except (HarnessError, ContractViolation) as exc:
            return r, None, None, str(exc)

    def failed_pass(v: str, scenario: str, i: int, r, why: str) -> list[Check]:
        return [Check("CA-03", f"exécution {scenario} {i + 1} inexploitable", FAIL, f"code {r.exit_code}", "exécution complète",
                      detail=f"{why}; stderr: {r.stderr.strip()[-300:]}; sortie: raw/{v}-{scenario}-{i}")]

    if "path" in only:
        res = alternate(path_passes, lambda v, i: app_pass(v, "path", "path", True, i), rest_s)
        for v in VARIANTS:
            gpu = []
            mem: list[dict] = []
            decades: list[dict] = []
            for i, (r, rj, st, win) in enumerate(res[v]):
                checks[v] += apprun.check_markers(r)
                mem += r.memory
                if st is None:
                    checks[v] += failed_pass(v, "path", i, r, win)
                    continue
                checks[v] += analysis.check_path_run(st, f"passe {i + 1}")
                checks[v].append(analysis.check_path_altitude(st))
                gpu.append(st["gpuTotalMsMedian"])
                decades.append(analysis.gpu_by_decade(win))
            if mem:
                checks[v] += apprun.check_memory(mem)
            if gpu:
                perf[v]["gpuMedianMs"] = median(gpu)
                checks[v].append(Check("CA-21", f"temps GPU médian ({len(gpu)} passes)", INFO if median(gpu) <= analysis.GPU_ALERT_MS else ALERT,
                                       f"{median(gpu):.2f} ms", f"cible <= {analysis.GPU_TARGET_MS:g} ms, alerte > {analysis.GPU_ALERT_MS:g}"))
                perf[v]["gpuByDecade"] = {
                    str(d): {k: (sum(p[d][k] for p in decades if d in p) if k == "frames" else median([p[d][k] for p in decades if d in p]))
                             for k in next(p[d] for p in decades if d in p)}
                    for d in sorted({d for p in decades for d in p})}
    if "startup" in only:
        def start(v: str, i: int) -> float:
            d = out_dir / "raw" / f"{v}-startup-{i}"
            d.mkdir(parents=True, exist_ok=True)
            r = apprun.launch(apps[v], apprun.build_args("path", d, duration_s=60, warmup_s=10), timeout_s=120,
                              stop_after_first_frame=True)
            if r.startup_s is None:
                raise HarnessError(f"{v}: PANDORA_FIRST_FRAME jamais reçu")
            return r.startup_s
        res = alternate(reps, start, rest_s)
        for v in VARIANTS:
            checks[v] += apprun.check_startup(res[v])
    if "drawcalls" in only:
        res = alternate(path_passes, lambda v, i: app_pass(v, "drawcalls", "drawcalls", False, i), rest_s)
        for v in VARIANTS:
            subs = []
            for i, (r, rj, st, win) in enumerate(res[v]):
                checks[v] += apprun.check_markers(r)
                if st is None:
                    checks[v] += failed_pass(v, "drawcalls", i, r, win)
                    continue
                checks[v].append(apprun.check_submit_definition(win, f"drawcalls passe {i + 1}"))
                subs.append(st["cpuSubmitMsMedian"])
            if subs:
                perf[v]["submitMedianMs"] = median(subs)
                checks[v].append(Check("CA-28", f"temps CPU de soumission médian (drawcalls, {len(subs)} passes)", INFO,
                                       f"{median(subs):.3f} ms", "consigné", detail="passes: " + ", ".join(f"{x:.3f}" for x in subs)))
    for v in VARIANTS:
        write_results(out_dir, f"q3-{v}", checks[v], {"variant": v, "perf": perf[v]})
    camp["perf"] = perf
    (out_dir / "campaign.json").write_text(json.dumps(camp, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
    return {"checks": checks, "perf": perf}
