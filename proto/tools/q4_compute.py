"""Q4 : indices du § 9 depuis les fichiers réels (q3.json, agent-metrics.csv, journaux) + sensibilités. Calcul seul.

    cd proto/tools && python -I q4_compute.py            (écrit rien ; imprime un JSON)
"""
import json
import statistics as st
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from harness import agents, indices  # noqa: E402

R = Path(__file__).resolve().parents[1] / "results"
CA01 = {"rs": 24.9, "cpp": 70.5}  # gates-{rs,cpp}.md : commande unique de test sur arbre propre (CA-01)


def perf(q3: dict, v: str, test_s: float) -> tuple[dict, dict]:
    d = q3["variants"][v]
    p = {
        "yearsPerS_r1": d["CA-13-r1"]["median"], "yearsPerS_bench": d["CA-13-bench"]["median"],
        "yearsPerS_bench_6t": d["CA-14"]["perThreads"]["6"]["median"],
        "gpuMedianMs": st.median(x["gpu"] for x in d["path"]), "submitMedianMs": st.median(x["submit"] for x in d["drawcalls"]),
    }
    b = {k: d["builds"][k] for k in ("cleanBuildS", "incrementalS")}
    b["testSuiteS"] = test_s
    return p, b


def log_failed(v: str) -> float:
    return sum(agents.summarize_log(R / "agent-log" / f"{v}-{lot}.jsonl")["failed"] for lot in agents.COMPARABLE_LOTS)


def main() -> None:
    q3 = json.loads((R / "campaign-2026-10-20" / "q3.json").read_text(encoding="utf-8"))
    rows = agents.read_metrics(R / "agent-metrics.csv")
    prs, brs = perf(q3, "rs", CA01["rs"])
    pcpp, bcpp = perf(q3, "cpp", CA01["cpp"])
    trs, tcpp = agents.totals(rows, "rs"), agents.totals(rows, "cpp")
    out = {"inputs": {"totals_rs": trs, "totals_cpp": tcpp, "perf_rs": prs, "perf_cpp": pcpp, "build_rs": brs, "build_cpp": bcpp}}
    dec = indices.decide(set(), set(), trs, tcpp, brs, bcpp, prs, pcpp)
    out["base"] = {"IA": dec.ia, "IT": dec.it, "IP": dec.ip, "notes": dec.notes, "score_rs": dec.score_rs,
                   "score_cpp": dec.score_cpp, "verdict": dec.verdict, "parts": dec.parts}

    def ia_of(a: dict, b: dict) -> float:
        return indices.index_ia(a, b)[0]

    sc = {}
    sc["IA_csv"] = ia_of(trs, tcpp)
    a, b = dict(trs), dict(tcpp)  # échecs de build relus dans les journaux (règle § 6.1) au lieu du CSV
    a["builds_failed"], b["builds_failed"] = log_failed("rs"), log_failed("cpp") + 2  # +2 : échecs L0-cpp journalisés à tort en code 0
    sc["IA_builds_failed_from_logs"] = ia_of(a, b)
    sc["builds_failed_logs"] = [a["builds_failed"], b["builds_failed"]]
    like = tuple(l for l in agents.COMPARABLE_LOTS if l not in ("P3", "G3"))  # lots dont jetons et appels existent des deux côtés
    lr, lc = agents.totals(rows, "rs", like), agents.totals(rows, "cpp", like)
    a, b = dict(trs), dict(tcpp)
    for k in ("tokens", "calls"):
        a[k], b[k] = lr[k], lc[k]
    sc["IA_tokens_calls_like_for_like_excl_P3_G3"] = ia_of(a, b)
    a, b = dict(trs), dict(tcpp)
    b["calls"] += 1
    b["tokens"] += trs["tokens"] * 0 + 392821  # P3-cpp imputé comme P3-rs (hypothèse haute)
    sc["IA_P3cpp_imputed_as_P3rs"] = ia_of(a, b)
    a = dict(trs)
    a["crashes"] += 1  # arrêt chien de garde rs compté comme plantage
    sc["IA_rs_watchdog_counted_as_crash"] = ia_of(a, tcpp)
    for name, who, n in (("IA_rs_plus1_major", "rs", 1), ("IA_rs_plus2_major", "rs", 2), ("IA_cpp_plus1_major_gitCommit_test", "cpp", 1)):
        a, b = dict(trs), dict(tcpp)
        (a if who == "rs" else b)["defects_major"] += n
        sc[name] = ia_of(a, b)
    out["IA_boundaries"] = {"3/5 si IA <=": 1 / 1.2, "5/3 si IA >=": 1.2}
    out["sensitivityIA"] = sc
    out["notesIA"] = {k: indices.notes_c1(v) for k, v in sc.items() if k.startswith("IA_")}
    # IT avec les durées de la campagne (reconstruction incluse) et IP sans les deux termes d'implémentation G3
    b1, b2 = dict(brs, testSuiteS=30.1555), dict(bcpp, testSuiteS=122.4458)
    out["IT_with_builds_step_test_durations"] = indices.index_it(b1, b2)[0]
    parts = dec.parts["IP"]
    mech = [parts[k] for k in ("yearsPerS_r1", "yearsPerS_bench", "yearsPerS_bench_6t")]
    out["IP_throughput_only"] = indices.geometric_mean(mech)
    out["IP_without_gpu_only"] = indices.geometric_mean(mech + [parts["invSubmitMs"]])
    out["IP_without_submit_only"] = indices.geometric_mean(mech + [parts["invGpuMs"]])
    out["IP_notes"] = {k: indices.notes_c7(out[k]) for k in ("IP_throughput_only", "IP_without_gpu_only", "IP_without_submit_only")}
    grid = {}
    for c1 in ((5, 2), (5, 3), (4, 4), (3, 5), (2, 5)):
        for c7 in ((4, 5), (5, 5), (3, 5)):
            s = indices.scores(c1, dec.notes["C6"], c7)
            grid[f"C1={c1} C7={c7}"] = [s[0], s[1], indices.verdict_from_scores(*s)]
    out["scoreGrid"] = grid
    print(json.dumps(out, indent=1, ensure_ascii=False, default=str))


if __name__ == "__main__":
    main()
