"""Lancement de `pandora-proto` (§ 4.3) : marqueurs stdout, temps de démarrage, échantillonnage mémoire, sorties du scénario."""
from __future__ import annotations

import json
import subprocess
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path

from . import contracts, memcounters
from .errors import ContractViolation, HarnessError
from .results import FAIL, INFO, PASS, Check, verdict

STARTUP_MAX_S = 5.0
RAM_MAX_BYTES = 4 * 2 ** 30
VRAM_MAX_BYTES = 4 * 2 ** 30


@dataclass
class AppRun:
    exit_code: int | None
    startup_s: float | None  # lancement du processus -> PANDORA_FIRST_FRAME (horloge du harnais)
    done_seen: bool
    first_count: int
    done_count: int
    stdout: list[str]
    stderr: str
    wall_s: float
    killed_after_first_frame: bool = False
    memory: list[dict[str, float]] = field(default_factory=list)
    timed_out: bool = False

    @property
    def crashed(self) -> bool:
        return (not self.killed_after_first_frame) and (self.exit_code is None or self.exit_code != 0 or self.timed_out)


def build_args(scenario: str, out_dir: str | Path, *, duration_s: float = 60, warmup_s: float = 10,
               present: str = "immediate", validation: str = "off", scene: str = "r1",
               warp_years_per_s: float | None = None) -> list[str]:
    args = ["--scenario", scenario, "--scene", scene, "--duration-s", f"{duration_s:g}", "--warmup-s", f"{warmup_s:g}",
            "--present", present, "--validation", validation, "--out-dir", str(out_dir)]
    if warp_years_per_s is not None:
        args += ["--warp-years-per-s", repr(float(warp_years_per_s))]
    return args


def launch(exe: list[str], args: list[str], *, timeout_s: float, stop_after_first_frame: bool = False,
           sample_memory: bool = False, process_name: str = "pandora-proto",
           sampler: memcounters.Sampler | None = None, sample_period_s: float = 1.0,
           env: dict[str, str] | None = None) -> AppRun:
    """Lance l'application, horodate PANDORA_FIRST_FRAME, échantillonne la mémoire chaque seconde si demandé."""
    t_launch = time.perf_counter()
    try:
        proc = subprocess.Popen([*exe, *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                                encoding="utf-8", errors="replace", env=env)
    except OSError as exc:
        raise HarnessError(f"pandora-proto: lancement impossible ({exc})") from exc
    lines: list[str] = []
    marks: dict[str, float] = {}
    counts = {contracts.MARK_FIRST: 0, contracts.MARK_DONE: 0}
    first_evt = threading.Event()
    err_buf: list[str] = []

    def read_out() -> None:
        assert proc.stdout is not None
        for raw in proc.stdout:
            line = raw.rstrip("\r\n")
            lines.append(line)
            tok = line.strip()
            if tok in counts:
                counts[tok] += 1
                marks.setdefault(tok, time.perf_counter() - t_launch)
                if tok == contracts.MARK_FIRST:
                    first_evt.set()

    def read_err() -> None:
        assert proc.stderr is not None
        err_buf.append(proc.stderr.read())

    threads = [threading.Thread(target=read_out, daemon=True), threading.Thread(target=read_err, daemon=True)]
    for t in threads:
        t.start()
    mem: list[dict[str, float]] = []
    stop_mem = threading.Event()
    if sample_memory:
        smp = sampler or memcounters.default_sampler

        def sample_loop() -> None:
            while not stop_mem.wait(sample_period_s):
                try:
                    mem.append(smp(proc.pid, process_name))
                except (HarnessError, OSError, subprocess.TimeoutExpired):
                    pass

        mt = threading.Thread(target=sample_loop, daemon=True)
        mt.start()
    timed_out = killed = False
    deadline = t_launch + timeout_s
    if stop_after_first_frame:
        while time.perf_counter() < deadline and not first_evt.is_set() and proc.poll() is None:
            first_evt.wait(0.01)
        if first_evt.is_set() and proc.poll() is None:
            killed = True
            proc.kill()
    try:
        proc.wait(timeout=max(0.0, deadline - time.perf_counter()))
    except subprocess.TimeoutExpired:
        timed_out = True
        proc.kill()
        proc.wait()
    stop_mem.set()
    for t in threads:
        t.join(timeout=5)
    for pipe in (proc.stdout, proc.stderr):
        if pipe is not None:
            pipe.close()
    wall = time.perf_counter() - t_launch
    return AppRun(exit_code=proc.returncode, startup_s=marks.get(contracts.MARK_FIRST),
                  done_seen=counts[contracts.MARK_DONE] > 0, first_count=counts[contracts.MARK_FIRST],
                  done_count=counts[contracts.MARK_DONE], stdout=lines, stderr="".join(err_buf), wall_s=wall,
                  killed_after_first_frame=killed, memory=mem, timed_out=timed_out)


def check_markers(run: AppRun) -> list[Check]:
    """Contrat stdout: PANDORA_FIRST_FRAME une fois, puis PANDORA_DONE une fois, code de sortie 0."""
    order_ok = True
    toks = [ln.strip() for ln in run.stdout]
    if contracts.MARK_FIRST in toks and contracts.MARK_DONE in toks:
        order_ok = toks.index(contracts.MARK_FIRST) < toks.index(contracts.MARK_DONE)
    ok = run.first_count == 1 and run.done_count == 1 and order_ok
    return [
        Check("§4.3", "marqueurs stdout", verdict(ok), f"FIRST_FRAME x{run.first_count}, DONE x{run.done_count}",
              "FIRST_FRAME puis DONE, une fois chacun"),
        Check("CA-03", "pas de plantage (code de sortie 0)", verdict(not run.crashed),
              f"code {run.exit_code}" + (", délai dépassé" if run.timed_out else ""), "0", detail=run.stderr.strip()[-200:]),
    ]


def check_startup(durations_s: list[float]) -> list[Check]:
    from .stats import median
    m = median(durations_s)
    return [Check("CA-31", f"démarrage jusqu'à PANDORA_FIRST_FRAME (médiane de {len(durations_s)})", verdict(m <= STARTUP_MAX_S),
                  f"{m:.2f} s", f"<= {STARTUP_MAX_S:g} s", "ENF-03", data={"durationsS": durations_s})]


def check_memory(samples: list[dict[str, float]]) -> list[Check]:
    try:
        pk = memcounters.peaks(samples)
    except HarnessError as exc:
        return [Check("CA-30", "mémoire", FAIL, "", "", detail=str(exc))]
    vram_ok = pk.vram_bytes == pk.vram_bytes  # NaN = compteur indisponible
    out = [Check("CA-30", "pic RAM (Private Bytes)", verdict(pk.ram_bytes <= RAM_MAX_BYTES), f"{pk.ram_bytes / 2**20:.0f} Mo",
                 "<= 4 Go", "ENF-04", f"{pk.samples} échantillons")]
    if vram_ok:
        out.append(Check("CA-30", "pic VRAM (Dedicated Usage)", verdict(pk.vram_bytes <= VRAM_MAX_BYTES),
                         f"{pk.vram_bytes / 2**20:.0f} Mo", "<= 4 Go", "ENF-04"))
    else:
        out.append(Check("CA-30", "pic VRAM (Dedicated Usage)", FAIL, "compteur indisponible", "<= 4 Go", "ENF-04",
                         "typeperf n'a pas renvoyé \\GPU Process Memory ; à relancer"))
    return out


def load_app_outputs(out_dir: str | Path, expect_variant: str | None = None) -> tuple[dict, dict[str, list[float]]]:
    """Charge et valide run.json et frames.csv d'un dossier de sortie."""
    d = Path(out_dir)
    try:
        run = json.loads((d / "run.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ContractViolation(f"run.json illisible ({exc})") from exc
    contracts.validate_app_run_json(run)
    if expect_variant and run["variant"] != expect_variant:
        raise ContractViolation(f"run.json: variant {run['variant']} != {expect_variant}")
    return run, contracts.load_frames(d / "frames.csv")


def check_run_params(rj: dict, scenario: str, duration_s: float, warmup_s: float) -> Check:
    """run.json doit refléter les paramètres demandés (le harnais retire warmupS de frames.csv)."""
    ok = rj["scenario"] == scenario and abs(rj["durationS"] - duration_s) < 1e-6 and abs(rj["warmupS"] - warmup_s) < 1e-6
    return Check("§4.4", "run.json reflète scénario, durée et chauffe demandés", verdict(ok),
                 f"{rj['scenario']}, {rj['durationS']} s + {rj['warmupS']} s", f"{scenario}, {duration_s:g} s + {warmup_s:g} s")


def check_validation_counts(run_json: dict, label: str = "") -> Check:
    """CA-25: si la validation est demandée, la couche doit être réellement active (validation.layerActive) ; 0 erreur."""
    v = run_json["validation"]
    tag = " [" + label + "]" if label else ""
    if v["requested"] and not v["layerActive"]:
        return Check("CA-25", "couche de validation active" + tag, FAIL, "requested=true, layerActive=false",
                     "layerActive=true si requested", detail="la couche n'est pas chargée: 0 erreur n'aurait aucun sens")
    return Check("CA-25", "messages de validation de sévérité erreur" + tag, verdict(v["errors"] == 0),
                 f"{v['errors']} erreur(s), {v['warnings']} avertissement(s)", "0 erreur",
                 detail=f"build {run_json['build']}, validation {'active' if v['layerActive'] else 'non demandée'}"
                 + (f"; {v['firstMessages'][:2]}" if v["errors"] else ""))
