"""Lancement de `pandora` / `pandora-lab` : marqueurs stdout, démarrage (CA-81), mémoire (CA-82), séries d'exécutions (CA-13)."""
from __future__ import annotations

import json
import subprocess
import threading
import time
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

from . import contracts, memcounters
from .errors import ContractViolation, HarnessError
from .results import FAIL, PASS, Check, verdict
from .stats import median

STARTUP_MAX_S = 5.0            # CA-81 : médiane de 5
MEMORY_MAX_BYTES = 4 * 2 ** 30  # CA-82 : RAM et VRAM
MIN_MEM_SAMPLES, MIN_MEM_WALL_S = 60, 60.0   # CA-82 : 60 s de scène de référence
CA13_MIN_RUNS = 50


@dataclass
class AppRun:
    exit_code: int | None
    startup_s: float | None   # lancement du processus -> PANDORA_FIRST_FRAME (horloge du harnais)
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


def launch(exe: list[str], args: list[str], *, timeout_s: float, stop_after_first_frame: bool = False,
           sample_memory: bool = False, process_name: str = "pandora", sampler: memcounters.Sampler | None = None,
           sample_period_s: float = 1.0, env: dict[str, str] | None = None,
           during: Callable[[int], None] | None = None, on_exit: Callable[[], None] | None = None) -> AppRun:
    """Lance l'application, horodate PANDORA_FIRST_FRAME, échantillonne la mémoire chaque seconde si demandé.

    `during(pid)` (lot Q3) : appelé dans un fil dès PANDORA_FIRST_FRAME (pilotage de la fenêtre par un script externe) ;
    `launch` attend sa fin avant de rendre la main. Une exception de `during` tue l'application et lève HarnessError.
    `on_exit()` : appelé dès que l'application est terminée (ou tuée), avant d'attendre `during` : sert à tuer un pilote externe."""
    t_launch = time.perf_counter()
    try:
        proc = subprocess.Popen([*exe, *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                                encoding="utf-8", errors="replace", env=env)
    except OSError as exc:
        raise HarnessError(f"lancement impossible: {exe} ({exc})") from exc
    lines: list[str] = []
    marks: dict[str, float] = {}
    counts = {contracts.MARK_FIRST: 0, contracts.MARK_DONE: 0}
    first_evt = threading.Event()
    err_buf: list[str] = []

    def read_out() -> None:
        for raw in proc.stdout:  # type: ignore[union-attr]
            line = raw.rstrip("\r\n")
            lines.append(line)
            tok = line.strip()
            if tok in counts:
                counts[tok] += 1
                marks.setdefault(tok, time.perf_counter() - t_launch)
                if tok == contracts.MARK_FIRST:
                    first_evt.set()

    threads = [threading.Thread(target=read_out, daemon=True),
               threading.Thread(target=lambda: err_buf.append(proc.stderr.read()), daemon=True)]  # type: ignore[union-attr]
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
                    pass   # échantillon manqué : le nombre d'échantillons est rapporté par check_memory

        threading.Thread(target=sample_loop, daemon=True).start()
    timed_out = killed = False
    deadline = t_launch + timeout_s
    during_errors: list[BaseException] = []
    during_thread: threading.Thread | None = None
    if during is not None:
        def run_during() -> None:
            if not first_evt.wait(max(0.0, deadline - time.perf_counter())):
                return   # jamais de première frame : rien à piloter (le délai ou la sortie du processus tranchent)
            try:
                during(proc.pid)
            except BaseException as exc:  # noqa: BLE001 - relayé à l'appelant après l'arrêt du processus
                during_errors.append(exc)
                proc.kill()

        during_thread = threading.Thread(target=run_during, daemon=True)
        during_thread.start()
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
    if on_exit is not None:
        on_exit()
    if during_thread is not None:
        during_thread.join(timeout=60)
    for t in threads:
        t.join(timeout=5)
    for pipe in (proc.stdout, proc.stderr):
        if pipe is not None:
            pipe.close()
    if during_errors:
        err = "".join(err_buf).strip()
        raise HarnessError(f"pilotage (during) en échec : {during_errors[0]}" + (f" ; stderr : {err[-1000:]}" if err else "")) from during_errors[0]
    return AppRun(proc.returncode, marks.get(contracts.MARK_FIRST), counts[contracts.MARK_FIRST], counts[contracts.MARK_DONE],
                  lines, "".join(err_buf), time.perf_counter() - t_launch, killed, mem, timed_out)


def check_markers(run: AppRun, ca: str = "CA-13") -> list[Check]:
    """FIRST_FRAME une fois, puis DONE une fois, code de sortie 0, pas d'arrêt (délai dépassé)."""
    toks = [ln.strip() for ln in run.stdout]
    order_ok = (toks.index(contracts.MARK_FIRST) < toks.index(contracts.MARK_DONE)
                if contracts.MARK_FIRST in toks and contracts.MARK_DONE in toks else True)
    ok = run.first_count == 1 and run.done_count == 1 and order_ok
    return [
        Check(ca, "marqueurs stdout", verdict(ok), f"FIRST_FRAME x{run.first_count}, DONE x{run.done_count}", "une fois chacun, dans l'ordre"),
        Check(ca, "pas d'arrêt ni de plantage (code 0)", verdict(not run.crashed),
              f"code {run.exit_code}" + (", délai dépassé" if run.timed_out else ""), "0", detail=run.stderr.strip()[-200:]),
    ]


def check_startup(durations_s: list[float], max_s: float = STARTUP_MAX_S) -> Check:
    """CA-81 : du lancement à la première frame interactive, médiane (5 mesures) <= 5 s."""
    m = median(durations_s)
    return Check("CA-81", f"démarrage jusqu'à PANDORA_FIRST_FRAME (médiane de {len(durations_s)})", verdict(m <= max_s),
                 f"{m:.2f} s", f"<= {max_s:g} s", "ENF-03", data={"durationsS": durations_s})


def check_memory(samples: list[dict[str, float]], max_bytes: int = MEMORY_MAX_BYTES, wall_s: float | None = None,
                 min_samples: int = MIN_MEM_SAMPLES, min_wall_s: float = MIN_MEM_WALL_S) -> list[Check]:
    """CA-82 : pics RAM (Private Bytes) et VRAM (Dedicated Usage) <= 4 Go sur >= 60 échantillons ou >= 60 s de mur.
    VRAM indisponible = FAIL (non prouvé)."""
    try:
        pk = memcounters.peaks(samples)
    except HarnessError as exc:
        return [Check("CA-82", "mémoire", FAIL, "", "", detail=str(exc))]
    long_enough = len(samples) >= min_samples or (wall_s is not None and wall_s >= min_wall_s)
    out = [Check("CA-82", "durée de la mesure", verdict(long_enough),
                 f"{len(samples)} échantillons" + (f", {wall_s:.0f} s" if wall_s is not None else ""),
                 f">= {min_samples} échantillons ou >= {min_wall_s:g} s")]
    out += [Check("CA-82", "pic RAM (Private Bytes)", verdict(pk.ram_bytes <= max_bytes), f"{pk.ram_bytes / 2**20:.0f} Mo",
                 "<= 4 Go", "ENF-04", f"{pk.samples} échantillons")]
    if pk.vram_bytes == pk.vram_bytes:  # NaN = compteur indisponible
        out.append(Check("CA-82", "pic VRAM (Dedicated Usage)", verdict(pk.vram_bytes <= max_bytes), f"{pk.vram_bytes / 2**20:.0f} Mo",
                         "<= 4 Go", "ENF-04"))
    else:
        out.append(Check("CA-82", "pic VRAM (Dedicated Usage)", FAIL, "compteur indisponible", "<= 4 Go", "ENF-04",
                         "typeperf n'a pas renvoyé \\GPU Process Memory ; à relancer"))
    return out


def run_series(exe: list[str], args: list[str], n: int, out_dir: str | Path, timeout_s: float = 300.0,
               out_flag: str = "--metrics", expected_build: str = "release", expected_scenario: str | None = "drawcalls",
               min_runs: int = CA13_MIN_RUNS) -> list[Check]:
    """CA-13 : n exécutions consécutives ; stdout, stderr et run.json de chacune conservés sous out_dir/run-<i>/.
    `args` ne contient pas out_flag : le dossier de sortie de chaque exécution est ajouté ici. Chaque run.json est validé
    (obligatoire), build et scénario contrôlés. Synthèse : n >= min_runs et 0 arrêt sur n."""
    checks: list[Check] = []
    stops = 0
    for i in range(n):
        d = Path(out_dir) / f"run-{i + 1:03d}"
        d.mkdir(parents=True, exist_ok=True)
        r = launch(exe, [*args, out_flag, str(d)], timeout_s=timeout_s)
        (d / "stdout.txt").write_text("\n".join(r.stdout), encoding="utf-8")
        (d / "stderr.txt").write_text(r.stderr, encoding="utf-8")
        tag = f"[exécution {i + 1}] "
        per = [Check(c.ca, tag + c.name, c.status, c.measured, c.threshold, c.tol, c.detail) for c in check_markers(r)]
        try:
            rj = contracts.validate_run_json(json.loads((d / "run.json").read_text(encoding="utf-8")))
            per.append(Check("CA-13", tag + "run.json valide", PASS, "", "contrat pandora-run/2"))
            per.append(Check("CA-13", tag + "build", verdict(rj["build"] == expected_build), rj["build"], expected_build))
            per.append(Check("CA-13", tag + "scénario", verdict(rj["scenario"] == expected_scenario), str(rj["scenario"]),
                             str(expected_scenario)))
        except (OSError, ValueError, ContractViolation) as exc:
            per.append(Check("CA-13", tag + "run.json valide", FAIL, "", "contrat pandora-run/2", detail=str(exc)))
        stops += any(c.status == FAIL for c in per)
        checks += per
    checks.append(Check("CA-13", "nombre d'exécutions consécutives", verdict(n >= min_runs), str(n), f">= {min_runs}"))
    checks.append(Check("CA-13", "arrêts / exécutions", verdict(stops == 0), f"{stops} / {n}", "0"))
    return checks
