"""Étape Q4 : indices du § 9 depuis les résultats Q2, Q3 et agent-metrics.csv.

    python proto/tools/harness/cli.py q4 --metrics proto/results/agent-metrics.csv --log-dir proto/results/agent-log \
        --q2-rs proto/results/acceptance-rs/q2.json --q2-cpp proto/results/acceptance-cpp/q2.json \
        --campaign proto/results/campaign-AAAA-MM-JJ --out proto/results/campaign-AAAA-MM-JJ
"""
from __future__ import annotations

import json
from dataclasses import asdict
from pathlib import Path

from . import agents, indices
from .errors import HarnessError
from .report import read_checks, write_results
from .results import Check, to_markdown

PERF_KEYS = ("yearsPerS_r1", "yearsPerS_bench", "yearsPerS_bench_6t", "gpuMedianMs", "submitMedianMs")
BUILD_KEYS = ("cleanBuildS", "incrementalS", "testSuiteS")


def run_q4(metrics_csv: Path, log_dir: Path, q2: dict[str, Path], campaign_dir: Path, out_dir: Path) -> dict:
    rows = agents.read_metrics(metrics_csv)
    ca40 = agents.check_complete(rows, log_dir)
    camp = json.loads((campaign_dir / "campaign.json").read_text(encoding="utf-8"))
    perf = camp["perf"]
    for v in ("rs", "cpp"):
        miss = [k for k in PERF_KEYS + BUILD_KEYS if k not in perf.get(v, {})]
        if miss:
            raise HarnessError(f"campaign.json: mesures manquantes pour {v}: {miss} (étapes builds/ca13/ca14/path/drawcalls requises)")
    all_checks: dict[str, list[Check]] = {}
    fails: dict[str, set[str]] = {}
    for v in ("rs", "cpp"):
        all_checks[v] = read_checks(q2[v]) + read_checks(campaign_dir / f"q3-{v}.json")
        fails[v] = indices.eliminatory_failures(all_checks[v], v)
    if ca40[0].status == "FAIL":  # CA-40 : sans relevé, pas de départage par C1 (retour owner)
        d = {"decision": None, "ca40": ca40[0].detail, "fails": {k: sorted(x) for k, x in fails.items()}}
        write_results(out_dir, "q4", ca40, {"decision": None, "reason": "CA-40 en échec: retour owner"})
        return d
    dec = indices.decide(fails["rs"], fails["cpp"], agents.totals(rows, "rs"), agents.totals(rows, "cpp"),
                         {k: perf["rs"][k] for k in BUILD_KEYS}, {k: perf["cpp"][k] for k in BUILD_KEYS},
                         {k: perf["rs"][k] for k in PERF_KEYS}, {k: perf["cpp"][k] for k in PERF_KEYS})
    summary = [
        Check("§9", "IA (agents)", "INFO", f"{dec.ia:.3f}", "notes C1 rs/cpp = %d/%d" % dec.notes["C1"]),
        Check("§9", "IT (tests / CI)", "INFO", f"{dec.it:.3f}", "notes C6 rs/cpp = %d/%d" % dec.notes["C6"]),
        Check("§9", "IP (performance)", "INFO", f"{dec.ip:.3f}", "notes C7 rs/cpp = %d/%d" % dec.notes["C7"]),
        Check("§9", "scores rs / cpp", "INFO", f"{dec.score_rs:g} / {dec.score_cpp:g}", "", detail=dec.verdict),
    ] + ca40
    write_results(out_dir, "q4", summary, {"decision": asdict(dec), "eliminatoryFailures": {k: sorted(x) for k, x in fails.items()}})
    return {"decision": dec, "fails": fails}
