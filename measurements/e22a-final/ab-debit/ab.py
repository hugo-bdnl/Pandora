"""Comparaison E2.1 / E2.2a en alternance (D-6 de la recette d'E2.2a) : scène de référence, cran 1 an/s, mêmes gestes que la campagne.

    python measurements/e22a-final/ab-debit/ab.py            joue les passes manquantes puis affiche la table
    python measurements/e22a-final/ab-debit/ab.py --lire     table seule
"""
import json
import statistics as st
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools"))
from harness import contracts  # noqa: E402
from q3 import envinfo, gestures, procs  # noqa: E402

PORTABLES = Path(r"D:\Projects\Pandora-portable")
VERSIONS = {"e21": ("Pandora-0.0.0-e21f", (690, 1034)), "e22a": ("Pandora-0.0.0-e22f", (690, 965))}
ORDER = ("e21", "e22a", "e22a", "e21", "e21", "e22a", "e22a", "e21")
REST_S, YEAR_S = 30.0, 31_557_600.0


def play() -> None:
    blocking, _ = envinfo.classify_processes(envinfo.powershell("(Get-Process).Name").split())
    if blocking:
        sys.exit(f"à fermer : {', '.join(blocking)}")
    timing = gestures.OFFICIAL
    for k, version in enumerate(ORDER, 1):
        out = HERE / f"{k}-{version}"
        if (out / "run.json").exists():
            continue
        procs.rest(REST_S)
        folder, gestures.SPEED_1Y_CLICK = VERSIONS[version]
        script = gestures.reference_scene_script(timing, None, jump=False)
        run = procs.run_product_pass(PORTABLES / folder / "pandora.exe", ["--e21-scene", "reference"], out, script, timeout_s=300.0)
        print(k, version, "code", run.exit_code, flush=True)


def read() -> None:
    by = {v: [] for v in VERSIONS}
    print("passe | version | commit | débit an/s | images/s médiane | p99 ms | fil de rendu ms | GPU ms")
    for k, version in enumerate(ORDER, 1):
        out = HERE / f"{k}-{version}"
        f = contracts.load_frames(out / "frames.csv")
        t, s = f["t_wall_s"], f["sim_t_tdb_s"]
        fast = [i for i in range(1, len(t)) if 0.5 < (s[i] - s[i - 1]) / (t[i] - t[i - 1]) / YEAR_S < 5.0]
        a, b = fast[0], fast[-1]
        rate = (s[b] - s[a]) / (t[b] - t[a]) / YEAR_S
        gaps = sorted(t[i] - t[i - 1] for i in range(a + 1, b + 1))
        row = (rate, 1 / st.median(gaps), 1000 * gaps[int(0.99 * len(gaps))], st.median(f["cpu_active_ms"][a:b]),
               st.median(f["gpu_total_ms"][a:b]))
        by[version].append(row)
        commit = str(json.loads((out / "run.json").read_text(encoding="utf-8")).get("gitCommit"))[:7]
        print(k, version, commit, f"{t[b] - t[a]:.0f} s", *(f"{x:.5f}" if i == 0 else f"{x:.2f}" for i, x in enumerate(row)), sep=" | ")
    for v, rows in by.items():
        print("moyenne", v, *(f"{st.mean(c):.5f}" for c in zip(*rows)), sep=" | ")


if "--lire" not in sys.argv:
    play()
read()
