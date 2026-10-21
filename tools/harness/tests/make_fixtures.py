"""Régénère tests/fixtures/ (données synthétiques déterministes : format et mécanique, pas des mesures)."""
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent / "fixtures"
N, DT_S, WARMUP_S = 300, 0.010, 0.5


def frames() -> str:
    head = ("frame,t_wall_s,cpu_frame_ms,cpu_active_ms,cpu_wait_ms,cpu_submit_ms,gpu_total_ms,gpu_planets_ms,gpu_stars_ms,"
            "sim_t_tdb_s,sim_clamped,cam_altitude_m")
    rows = [head]
    for i in range(N):
        u = i / (N - 1)
        alt = 2.0 * (1.5e26 ** u)   # 2 m -> 3e26 m : la décade 10^26 compte >= 2 frames
        jitter = (i % 7) * 0.01                      # 0 à 0,06 ms, déterministe
        planets = 0.70 if alt < 1e7 else 0.011 + jitter / 10
        rows.append(f"{i},{i * DT_S:.6f},{4.0 + jitter:.3f},{0.60 + jitter:.3f},{3.2:.3f},{0.30 + jitter:.3f},"
                    f"{planets + 0.20:.4f},{planets:.4f},0.0500,{7.9e8 + i * 3155.76:.2f},0,{alt:.6e}")
    return "\n".join(rows) + "\n"


RUN = {
    "schema": "pandora-run/2", "build": "release", "profiling": False,
    "gitCommit": "ac4f38e0000000000000000000000000000000aa", "adapter": "FIXTURE GPU (Vulkan)", "driver": "fixture 1.0",
    "presentModeRequested": "immediate", "presentModeObtained": "immediate", "resolution": [1920, 1080],
    "validation": {"requested": False, "layerActive": False, "errors": 0, "warnings": 0, "firstMessages": []},
    "warmupS": WARMUP_S, "durationS": N * DT_S - WARMUP_S, "scenario": "path",
    "physics": {"clampCount": 0, "steps": 1234, "busyRatio": 0.12},
}


def state(dx: float) -> dict:
    bodies = [{"id": "sun", "positionM": [0.0, 0.0, 0.0], "velocityMPerS": [0.0, 0.0, 0.0]},
              {"id": "earth", "positionM": [1.4959787e11 + dx, 0.0, 0.0], "velocityMPerS": [0.0, 29780.0, 0.0]}]
    return {"tTdbS": 7.9e8, "bodies": bodies}


if __name__ == "__main__":
    import hashlib, struct
    OUT.mkdir(exist_ok=True)
    (OUT / "frames_ok.csv").write_text(frames(), encoding="utf-8")
    (OUT / "run_ok.json").write_text(json.dumps(RUN, indent=2), encoding="utf-8")
    gm = {"sun": 1.32712440041279419e20, "earth": 3.986004418e14}
    for name, dx in (("state_a", 0.0), ("state_b", 0.5)):
        s = state(dx)
        h = hashlib.sha256(struct.pack("<d", s["tTdbS"]))
        for b in s["bodies"]:
            h.update(struct.pack("<7d", *b["positionM"], *b["velocityMPerS"], gm[b["id"]]))
        s["stateSha256"] = h.hexdigest()
        (OUT / f"{name}.json").write_text(json.dumps(s, indent=2), encoding="utf-8")
