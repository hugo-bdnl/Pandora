"""T-E3 / CA-13 : n executions consecutives de `pandora-lab --scenario drawcalls` (release), journaux conserves.

Usage : python -I run_series.py --exe PATH --n 50 --out DIR [--timeout-s 120] [--duration-s 60 --warmup-s 10] [--label X]
Par execution (DIR/run-NNN/) : stdout.txt, stderr.txt (ecrits en direct dans des fichiers : un arret garde le partiel),
frames.csv + run.json (ecrits par l'application), result.json (code, duree, delai depasse, marqueurs).
DIR/summary.json et DIR/summary.md : bilan. Un arret = delai depasse, code != 0, marqueurs FIRST_FRAME / DONE absents.
Stdlib seule ; n'importe rien du harnais (le CLI `runs` du harnais ajoute `--metrics`, pas `--out`).
"""
import argparse
import json
import subprocess
import sys
import time
from pathlib import Path


def run_one(exe, d, args, timeout_s):
    d.mkdir(parents=True, exist_ok=True)
    t0 = time.perf_counter()
    with open(d / "stdout.txt", "wb") as so, open(d / "stderr.txt", "wb") as se:
        proc = subprocess.Popen([exe, *args, "--out", str(d)], stdout=so, stderr=se)
        timed_out = False
        try:
            proc.wait(timeout=timeout_s)
        except subprocess.TimeoutExpired:
            timed_out = True
            proc.kill()
            proc.wait()
    wall = time.perf_counter() - t0
    out = (d / "stdout.txt").read_text(encoding="utf-8", errors="replace").split()
    err = (d / "stderr.txt").read_text(encoding="utf-8", errors="replace")
    last_phase = frames = None
    try:
        rj = json.loads((d / "run.json").read_text(encoding="utf-8"))
        last_phase, frames = rj.get("lastPhase"), rj.get("frames")
    except (OSError, ValueError):
        pass
    res = {
        "exitCode": proc.returncode, "timedOut": timed_out, "wallS": round(wall, 2),
        "firstFrame": out.count("PANDORA_FIRST_FRAME"), "done": out.count("PANDORA_DONE"),
        "runJson": (d / "run.json").exists(), "lastPhaseRunJson": last_phase, "frames": frames,
        "stderrTail": err.strip()[-300:],
    }
    res["stopped"] = bool(timed_out or proc.returncode != 0 or res["firstFrame"] != 1 or res["done"] != 1
                          or not res["runJson"])
    (d / "result.json").write_text(json.dumps(res, indent=2), encoding="utf-8")
    return res


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--exe", required=True)
    p.add_argument("--n", type=int, default=50)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--timeout-s", type=float, default=120.0)
    p.add_argument("--duration-s", type=float, default=60.0)
    p.add_argument("--warmup-s", type=float, default=10.0)
    p.add_argument("--label", default="")
    p.add_argument("--first", type=int, default=1, help="numero de la premiere execution (reprise)")
    ns = p.parse_args()
    args = ["--scenario", "drawcalls", "--duration-s", str(ns.duration_s), "--warmup-s", str(ns.warmup_s)]
    results = []
    for i in range(ns.first, ns.first + ns.n):
        r = run_one(ns.exe, ns.out / f"run-{i:03d}", args, ns.timeout_s)
        results.append({"run": i, **r})
        print(f"run-{i:03d} code={r['exitCode']} timedOut={r['timedOut']} wall={r['wallS']}s "
              f"frames={r['frames']} lastPhase={r['lastPhaseRunJson']} stopped={r['stopped']}", flush=True)
    stops = [r for r in results if r["stopped"]]
    summary = {"label": ns.label, "exe": ns.exe, "args": args, "n": len(results), "stops": len(stops),
               "exitCodes": sorted({r["exitCode"] for r in results}, key=str), "runs": results}
    (ns.out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    lines = [f"# {ns.label or 'serie'}", "", f"- executions : {len(results)}, arrets : {len(stops)}",
             f"- codes de sortie : {summary['exitCodes']}", f"- arguments : {' '.join(args)}", "",
             "| run | code | delai depasse | duree (s) | frames | derniere phase | arret |", "|---|---|---|---|---|---|---|"]
    lines += [f"| {r['run']:03d} | {r['exitCode']} | {r['timedOut']} | {r['wallS']} | {r['frames']} | "
              f"{r['lastPhaseRunJson']} | {r['stopped']} |" for r in results]
    (ns.out / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return 1 if stops else 0


if __name__ == "__main__":
    sys.exit(main())
