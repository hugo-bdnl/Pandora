"""`pandora-proto` factice conforme à la spec § 4.3 (tests du harnais). Temps simulé: les frames sont synthétiques, pas de sleep.

Modes (PANDORA_FAKE_MODE): ok | slow | clamp | jitter | zfight | crash | nomarker | badcsv | valerr | nolayer | starsoff | badshots
Env: PANDORA_FAKE_STARTUP (s avant FIRST_FRAME, défaut 0.2), PANDORA_FAKE_CATALOG (hyg-subset.csv), PANDORA_FAKE_VARIANT.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import random
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import numpy as np  # noqa: E402
from harness import analysis, png  # noqa: E402

MODE = os.environ.get("PANDORA_FAKE_MODE", "ok")
VARIANT = os.environ.get("PANDORA_FAKE_VARIANT", "rs")
if len(sys.argv) > 1 and sys.argv[1] in ("@rs", "@cpp"):  # étiquette de variante (hors contrat), retirée avant le parsing
    VARIANT = sys.argv.pop(1)[1:]
PASSES = ["atmosphere_lut", "planets", "atmosphere", "stars", "galaxy", "tonemap", "ui"]


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--scenario", required=True, choices=("path", "free", "jitter", "zfight", "drawcalls", "shots", "stars"))
    p.add_argument("--scene", default="r1")
    p.add_argument("--duration-s", type=float, default=60)
    p.add_argument("--warmup-s", type=float, default=10)
    p.add_argument("--present", default="immediate", choices=("immediate", "fifo"))
    p.add_argument("--validation", default="off", choices=("on", "off"))
    p.add_argument("--warp-years-per-s", type=float, default=None)
    p.add_argument("--out-dir", required=True)
    ns = p.parse_args()
    out = Path(ns.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    (out / "argv.txt").write_text(" ".join(sys.argv[1:]), encoding="utf-8")
    ran = ns.scenario in ("path", "jitter", "free")  # défaut commun du warp : 1 an/s pour ces scénarios, 0 sinon
    warp = ns.warp_years_per_s if ns.warp_years_per_s is not None else (1.0 if ran else 0.0)
    if MODE == "badwarp":
        warp = 1.0
    time.sleep(float(os.environ.get("PANDORA_FAKE_STARTUP", "0.2")))
    print("PANDORA_FIRST_FRAME", flush=True)
    if MODE == "crash":
        sys.stderr.write("panic: fake crash\n")
        return 3
    rnd = random.Random(7)
    dt = 0.030 if MODE == "slow" else 1 / 144
    n = int((ns.duration_s + ns.warmup_s) / dt)
    rows = ["frame,t_wall_s,cpu_frame_ms,cpu_submit_ms,gpu_total_ms," + ",".join(f"gpu_{q}_ms" for q in PASSES)
            + ",sim_t_tdb_s,sim_clamped,cam_altitude_m"]
    for i in range(n):
        t = i * dt
        u = (1 - math.cos(2 * math.pi * (t % ns.duration_s) / ns.duration_s)) / 2
        alt = 2.0 * (5e25 ** u)
        passes = [0.2, 0.6, 0.3, 0.2, 0.2, 0.1, 0.1]
        clamped = 1 if (MODE == "clamp" and i == 500) else 0
        rows.append(f"{i},{t:.6f},3.1,1.2,{sum(passes) + 0.1:.3f}," + ",".join(f"{x:.3f}" for x in passes)
                    + f",{820497600 + t * 31557600 * warp:.3f},{clamped},{alt:.6e}")
    if MODE == "badcsv":
        rows[0] = rows[0].replace("cpu_submit_ms,", "")
    (out / "frames.csv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    on = ns.validation == "on"
    run = {"schema": "pandora-run/1", "variant": VARIANT, "build": "debug" if on else "release", "gitCommit": "deadbeef",
           "adapter": "AMD Radeon RX 6700 (fake)", "driver": "0.0", "presentMode": ns.present, "resolution": [1920, 1080],
           "validation": {"requested": on, "layerActive": on and MODE != "nolayer", "errors": 2 if MODE == "valerr" else 0,
                          "warnings": 1, "firstMessages": ["fake error"] if MODE == "valerr" else []},
           "warmupS": ns.warmup_s, "durationS": ns.duration_s, "scenario": ns.scenario, "extra": "toléré",
           "warpYearsPerS": warp, "physics": {"clampCount": 0, "steps": 0 if ns.scenario in ("zfight", "drawcalls") else 12345, "busyRatio": 0.4}}
    if MODE == "nophysics":
        del run["physics"]
    if MODE == "clamp" and "physics" in run:
        run["physics"]["clampCount"] = 1
    (out / "run.json").write_text(json.dumps(run), encoding="utf-8")
    nframes = int(ns.duration_s / dt)
    if ns.scenario == "jitter":
        amp = 2.0 if MODE == "jitter" else 0.05
        c = ["frame,cx_px,cy_px,mask_px"] + [f"{i},{960 + rnd.uniform(-amp, amp):.4f},{540 + rnd.uniform(-amp, amp):.4f},380000" for i in range(nframes)]
        (out / "centroid.csv").write_text("\n".join(c) + "\n", encoding="utf-8")
    elif ns.scenario == "zfight":
        z = ["frame,phase,blue_px,red_px,footprint_px"] + [f"{i},{'origin' if i < nframes // 2 else 'far'},"
                                       f"{3 if (MODE == 'zfight' and i > nframes // 2) else 0},177000,177000" for i in range(nframes)]
        (out / "zfight.csv").write_text("\n".join(z) + "\n", encoding="utf-8")
    elif ns.scenario == "stars":
        cat = os.environ["PANDORA_FAKE_CATALOG"]
        off = 5.0 if MODE == "starsoff" else 0.2
        s = ["star_id,x_px,y_px"] + [f"{st['id']},{960 + rnd.uniform(-off, off):.3f},{540 + rnd.uniform(-off, off):.3f}"
                                      for st in analysis.brightest_stars(cat)]
        (out / "stars.csv").write_text("\n".join(s) + "\n", encoding="utf-8")
        if os.environ.get("PANDORA_FAKE_OFFAXIS"):  # variante cpp : visée décalée, pixels calculés par la projection de référence
            lines = ["star_id,x_px,y_px,aim_x,aim_y,aim_z"]
            for k, st in enumerate(analysis.brightest_stars(cat)):
                d = analysis.star_direction(st["pc"])
                ang = math.radians(6.0 * (k % 4 + 1))
                helper = [0.0, 0.0, 1.0] if abs(d[2]) < 0.9 else [1.0, 0.0, 0.0]
                e1 = [d[1] * helper[2] - d[2] * helper[1], d[2] * helper[0] - d[0] * helper[2], d[0] * helper[1] - d[1] * helper[0]]
                n1 = math.sqrt(sum(x * x for x in e1))
                e1 = [x / n1 for x in e1]
                aim = [math.cos(ang) * a + math.sin(ang) * b for a, b in zip(d, e1)]
                px = analysis._project(d, aim, 1920, 1080)
                bias = 5.0 if os.environ["PANDORA_FAKE_OFFAXIS"] == "bad" else 0.0
                lines.append(f"{st['id']},{px[0] + bias:.4f},{px[1]:.4f},{aim[0]:.9f},{aim[1]:.9f},{aim[2]:.9f}")
            (out / "stars-offaxis.csv").write_text("\n".join(lines) + "\n", encoding="utf-8")
    elif ns.scenario == "shots":
        for k in range(1, 7):
            img = np.zeros((1080, 1920, 3), dtype=np.uint8) if (MODE == "badshots" and k == 3) else \
                np.random.default_rng(k).integers(0, 255, (1080, 1920, 3), dtype=np.uint8)
            if MODE == "badshots" and k == 4:
                continue
            png.write_rgb(out / f"shot-{k}.png", img)
    time.sleep(float(os.environ.get("PANDORA_FAKE_RUNTIME", "0")))
    if MODE != "nomarker":
        print("PANDORA_DONE", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
