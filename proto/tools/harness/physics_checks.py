"""P-runs : séquences de `pandora-sim` qui vérifient CA-11 à CA-17 (le harnais n'écrit pas les tests TOL-10 à 19 des variantes)."""
from __future__ import annotations

import re
import tempfile
from pathlib import Path

from . import compare, procgen_oracle
from .errors import ContractViolation, HarnessError
from .results import ALERT, FAIL, INFO, PASS, SKIP, Check, verdict
from .simcli import SimCli
from .stats import median
from .statehash import load_json

GOLD_SEED, GOLD_VERSION = 42, 1
CA13_RATIO_MIN = 1.5
CA14_SPEEDUP_MIN = 3.0


def ts_throughput(ts_file: str | Path, scene_name: str) -> float:
    d = load_json(ts_file)
    try:
        return float(d["summary"][scene_name]["yearsPerS_median"])
    except KeyError as exc:
        raise HarnessError(f"{ts_file}: pas de summary.{scene_name}.yearsPerS_median") from exc


def check_cli_errors(cli: SimCli, scene: str | Path) -> list[Check]:
    """Codes de sortie du § 4.2 : arguments invalides -> 2, erreur d'exécution -> 1, aucun défaut silencieux."""
    base = ["run", "--scene", str(scene), "--years", "0.1", "--eps", "1e-9", "--pn", "on", "--kernel", "pairwise",
            "--threads", "1"]
    with tempfile.TemporaryDirectory(prefix="pandora-qa-") as tmp:
        out = str(Path(tmp) / "o.json")
        cases = [
            ("option inconnue", [*base, "--out", out, "--bogus", "1"], 2),
            ("--kernel invalide", ["run", "--scene", str(scene), "--years", "0.1", "--kernel", "nope", "--out", out], 2),
            ("--pn invalide", ["run", "--scene", str(scene), "--years", "0.1", "--pn", "maybe", "--out", out], 2),
            ("--years non numérique", ["run", "--scene", str(scene), "--years", "abc", "--out", out], 2),
            ("--years négatif", ["run", "--scene", str(scene), "--years", "-1", "--out", out], 2),
            ("--out absent", ["run", "--scene", str(scene), "--years", "0.1"], 2),
            ("sous-commande inconnue", ["frobnicate"], 2),
            ("scène inexistante (erreur d'exécution)",
             ["run", "--scene", str(Path(tmp) / "absente.json"), "--years", "0.1", "--eps", "1e-9", "--pn", "on",
              "--kernel", "pairwise", "--threads", "1", "--out", out], 1),
            ("procgen --order invalide", ["procgen", "--seed", "1", "--regions", "1", "--per-region", "1",
                                          "--version", "1", "--order", "sideways", "--out", out], 2),
        ]
        res = []
        for name, args, want in cases:
            cp = cli.raw(args)
            res.append(Check("§4.2", f"CLI: {name}", verdict(cp.returncode == want), f"code {cp.returncode}",
                             f"code {want}", "", "" if cp.returncode == want else cp.stderr.strip()[:200]))
        return res


def check_ca11_ca12(cli: SimCli, scene_path: str | Path, scene: dict, ts_ref: dict, *, years: float = 100.0) -> list[Check]:
    run = cli.run(scene_path, years, pn="on", kernel="pairwise", threads=1, sample_years=1.0)
    out = [compare.check_hashes(run, scene)]
    out += compare.check_vs_ts(run, ts_ref, scene["epochTdbS"])
    out += compare.check_cost_vs_ts(run, ts_ref, years)
    fixture = Path(scene_path).parents[1] / "fixtures" / "horizons" / "t0-plus-365.25d.json"
    if fixture.exists():
        out += compare.check_vs_horizons(compare.sample_at_year(run["samples"], scene["epochTdbS"], 1.0),
                                         load_json(fixture), "1y")
    return out


def ca13_sample(cli: SimCli, path: str | Path, years: float = 10.0) -> float:
    return cli.run(path, years, pn="on", kernel="pairwise", threads=1)["yearsPerS"]


def evaluate_ca13(speeds: dict[str, list[float]], ts_file: str | Path) -> list[Check]:
    """speeds: {"r1": [...], "bench": [...]} ; médiane contre le débit TS (même jour)."""
    out = []
    for name in ("r1", "bench"):
        m = median(speeds[name])
        ts = ts_throughput(ts_file, name)
        ratio = m / ts
        out.append(Check("CA-13", f"débit mono-fil {name} (médiane de {len(speeds[name])})", verdict(ratio >= CA13_RATIO_MIN),
                         f"{m:.4g} an/s = {ratio:.3g} x TS ({ts:.4g} an/s)", f">= {CA13_RATIO_MIN} x TS",
                         data={"yearsPerS": speeds[name], "tsYearsPerS": ts, "ratio": ratio}))
    return out


def check_ca13(cli: SimCli, r1_path: str | Path, bench_path: str | Path, ts_file: str | Path, *,
               reps: int = 5, years: float = 10.0) -> list[Check]:
    speeds = {"r1": [ca13_sample(cli, r1_path, years) for _ in range(reps)],
              "bench": [ca13_sample(cli, bench_path, years) for _ in range(reps)]}
    return evaluate_ca13(speeds, ts_file)


def ca14_sample(cli: SimCli, bench_path: str | Path, threads: int, years: float = 10.0) -> tuple[str, float]:
    r = cli.run(bench_path, years, pn="on", kernel="per-target", threads=threads)
    return r["final"]["stateSha256"], r["yearsPerS"]


def evaluate_ca14(hashes: dict[int, set[str]], speed: dict[int, list[float]]) -> list[Check]:
    threads = sorted(hashes)
    allh = set().union(*hashes.values())
    n = min(len(v) for v in speed.values())
    out = [Check("CA-14", f"final.stateSha256 identique pour {threads} fils ({n} répétitions)",
                 verdict(len(allh) == 1), f"{len(allh)} hachage(s) distinct(s)", "1 hachage", "D4")]
    lo, hi = threads[0], threads[-1]
    sp = median(speed[hi]) / median(speed[lo])
    out.append(Check("CA-14", f"accélération {hi} fils / {lo} fil (médianes de {n})", verdict(sp >= CA14_SPEEDUP_MIN),
                     f"{sp:.3g}", f">= {CA14_SPEEDUP_MIN}", data={"yearsPerS": speed}))
    return out


def check_ca14(cli: SimCli, bench_path: str | Path, *, reps: int = 5, years: float = 10.0,
               threads: tuple[int, ...] = (1, 2, 3, 6)) -> list[Check]:
    hashes: dict[int, set[str]] = {k: set() for k in threads}
    speed: dict[int, list[float]] = {k: [] for k in threads}
    for k in threads:
        for _ in range(reps):
            h, v = ca14_sample(cli, bench_path, k, years)
            hashes[k].add(h)
            speed[k].append(v)
    return evaluate_ca14(hashes, speed)


def check_ca15(cli: SimCli, r1_path: str | Path, bench_path: str | Path, *, r1_years: float = 100.0,
               bench_years: float = 10.0, slice_years: float = 10.0) -> list[Check]:
    out = []
    for name, path, yrs in (("r1", r1_path, r1_years), ("bench", bench_path, bench_years)):
        a = cli.run(path, yrs, sample_years=1.0, kernel="pairwise", threads=1)
        b = cli.run(path, yrs, sample_years=1.0, kernel="pairwise", threads=1)
        same, msg = compare.compare_hash_series(a["samples"], b["samples"])
        same = same and a["final"]["stateSha256"] == b["final"]["stateSha256"]
        out.append(Check("CA-15", f"deux exécutions identiques à chaque année ({name}, {yrs:g} ans)", verdict(same), msg,
                         "identique", "ENF-08"))
    ref = cli.run(r1_path, slice_years, kernel="pairwise", threads=1)
    sl = cli.run(r1_path, slice_years, kernel="pairwise", threads=1, slices=3600)
    out.append(Check("CA-15", f"--slices 3600 contre 1 appel (r1, {slice_years:g} ans)",
                     verdict(sl["final"]["stateSha256"] == ref["final"]["stateSha256"]),
                     "identique" if sl["final"]["stateSha256"] == ref["final"]["stateSha256"] else "hachages différents",
                     "identique", "ENF-08"))
    snap = cli.run(r1_path, slice_years, kernel="pairwise", threads=1, snapshot_at_years=slice_years / 2)
    out.append(Check("CA-15", "restauration d'un snapshot à mi-parcours: état final identique",
                     verdict(snap["final"]["stateSha256"] == ref["final"]["stateSha256"]),
                     "identique" if snap["final"]["stateSha256"] == ref["final"]["stateSha256"] else "hachages différents",
                     "identique", "ENF-08"))
    return out


_PASS_RE = re.compile(r"\bPASS \[|\bPassed\b|\.\.\. ok\b|\bOK \(")
_FAIL_RE = re.compile(r"\bFAIL(?:ED)? ?\[|\*\*\*Failed|\bFailed\b|\.\.\. FAILED|\bFAILED:")


def check_runner_tests(test_output: str) -> Check:
    """CA-15 volet runner (§ 4.4): résultat des tests dont le nom contient `runner`, relevé dans la sortie de la commande de test.

    Reconnaît nextest (`PASS [..] ... runner ...`), libtest, CTest et Catch2. Aucun test trouvé -> SKIP explicite.
    """
    ok = bad = 0
    names = []
    for ln in test_output.splitlines():
        if "runner" not in ln.lower():
            continue
        if _FAIL_RE.search(ln):
            bad += 1
            names.append(ln.strip()[:120])
        elif _PASS_RE.search(ln):
            ok += 1
    if bad:
        return Check("CA-15", "tests *runner* (P3: runner piloté par l'horloge)", FAIL, f"{bad} en échec, {ok} réussi(s)",
                     "tous verts", "ENF-08", "; ".join(names[:3]))
    if ok:
        return Check("CA-15", "tests *runner* (P3: runner piloté par l'horloge)", PASS, f"{ok} réussi(s)", "tous verts", "ENF-08")
    return Check("CA-15", "tests *runner* (P3: runner piloté par l'horloge)", SKIP, "aucun test *runner* dans la sortie", "tous verts",
                 "ENF-08", "à vérifier manuellement")


def check_debug_vs_release(cli_debug: SimCli, cli_release: SimCli, r1_path: str | Path, years: float = 10.0) -> Check:
    a = cli_debug.run(r1_path, years, threads=1)
    b = cli_release.run(r1_path, years, threads=1)
    same = a["final"]["stateSha256"] == b["final"]["stateSha256"]
    return Check("CA-15", f"debug contre release (r1, {years:g} ans), consigné", INFO,
                 "identique" if same else "hachages différents", "consigné")


def check_ca16(cli: SimCli, *, regions: int = 10, per_region: int = 1000) -> list[Check]:
    hashes = {}
    for order in ("forward", "reverse", "shuffle:42"):
        hashes[order] = cli.procgen(seed=GOLD_SEED, regions=regions, per_region=per_region, version=GOLD_VERSION,
                                    order=order)["paramsSha256"]
    again = cli.procgen(seed=GOLD_SEED, regions=regions, per_region=per_region, version=GOLD_VERSION,
                        order="forward")["paramsSha256"]
    bumped = cli.procgen(seed=GOLD_SEED, regions=regions, per_region=per_region, version=GOLD_VERSION + 1,
                         order="forward")["paramsSha256"]
    oracle = procgen_oracle.params_sha256(GOLD_SEED, regions, per_region, GOLD_VERSION)
    return [
        Check("CA-16", "paramsSha256 identique forward / reverse / shuffle:42", verdict(len(set(hashes.values())) == 1),
              f"{len(set(hashes.values()))} hachage(s) distinct(s)", "1", "ENF-23"),
        Check("CA-16", "deux lancements identiques", verdict(again == hashes["forward"]), "", "identique", "ENF-23"),
        Check("CA-16", "version + 1: hachage différent", verdict(bumped != hashes["forward"]), "", "différent", "ENF-23"),
        Check("CA-16", "concordance avec l'oracle du harnais (§ 2.3)", verdict(hashes["forward"] == oracle),
              "" if hashes["forward"] == oracle else f"{hashes['forward'][:12]} contre oracle {oracle[:12]}",
              "égalité", "", "informatif sur la lecture de la spec si rs = cpp != oracle"),
    ]


def check_ca17_procgen(cli_rs: SimCli, cli_cpp: SimCli, *, regions: int = 10, per_region: int = 1000) -> Check:
    a = cli_rs.procgen(seed=GOLD_SEED, regions=regions, per_region=per_region, version=GOLD_VERSION, order="forward")
    b = cli_cpp.procgen(seed=GOLD_SEED, regions=regions, per_region=per_region, version=GOLD_VERSION, order="forward")
    return Check("CA-17", "procgen: hachage rs = cpp", PASS if a["paramsSha256"] == b["paramsSha256"] else ALERT,
                 "identique" if a["paramsSha256"] == b["paramsSha256"] else "différent", "identique (attendu)")


def check_ca17_r1(run_rs: dict, run_cpp: dict) -> Check:
    same, msg = compare.compare_hash_series(run_rs["samples"], run_cpp["samples"])
    return Check("CA-17", "r1 100 ans: hachages rs et cpp comparés", PASS if same else INFO, msg, "informatif")
