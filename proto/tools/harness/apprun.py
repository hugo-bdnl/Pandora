"""Lancement de `pandora-proto` (§ 4.3) : marqueurs stdout, temps de démarrage, échantillonnage mémoire, sorties du scénario."""
from __future__ import annotations

import json
import subprocess
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path

from . import analysis, contracts, memcounters
from .errors import ContractViolation, HarnessError
from .results import FAIL, INFO, PASS, Check, verdict
from .stats import median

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


WARP_DEFAULT_YEARS_PER_S = {"path": 1.0, "jitter": 1.0, "free": 1.0}  # autres scénarios : 0 (convention commune, § 4.3)
JULIAN_YEAR_S = 31557600.0
WARP_TOL = 0.02


def check_warp_default(rj: dict, frames: dict[str, list[float]], scenario: str, warmup_s: float) -> Check:
    """Le harnais ne passe pas --warp-years-per-s : le temps simulé doit avancer au défaut du scénario (pente de
    sim_t_tdb_s sur la fenêtre mesurée), et run.json.warpYearsPerS, s'il existe, doit l'annoncer."""
    want = WARP_DEFAULT_YEARS_PER_S.get(scenario, 0.0)
    try:
        win, _ = analysis.select_window(frames, rj["durationS"], warmup_s)
    except ContractViolation:
        if scenario not in ("shots", "stars"):
            raise
        win = frames  # ces scénarios s'arrêtent sur leur contenu (< chauffe) : tout le fichier, physique en pause
    dt = win["t_wall_s"][-1] - win["t_wall_s"][0]
    got = (win["sim_t_tdb_s"][-1] - win["sim_t_tdb_s"][0]) / dt / JULIAN_YEAR_S
    ok = abs(got - want) <= (WARP_TOL * want if want else 1e-6)
    announced = rj.get("warpYearsPerS")
    if announced is not None and not (isinstance(announced, (int, float)) and abs(announced - want) < 1e-9):
        ok = False
    return Check("§4.3", f"warp par défaut du scénario {scenario}", verdict(ok), f"{got:.6g} an/s (annoncé {announced})",
                 f"{want:g} an/s" + (f" +/- {WARP_TOL:.0%}" if want else ""))


def check_physics_json(rj: dict, frames: dict[str, list[float]], scenario: str) -> list[Check]:
    """run.json.physics {clampCount, steps, busyRatio} et colonne sim_clamped (conventions communes G5)."""
    ph = rj.get("physics")
    if not isinstance(ph, dict) or any(k not in ph for k in ("clampCount", "steps", "busyRatio")):
        return [Check("§4.3", "run.json.physics", FAIL, str(ph), "{clampCount, steps, busyRatio}")]
    cc, st, br = ph["clampCount"], ph["steps"], ph["busyRatio"]
    ints = all(isinstance(v, int) and not isinstance(v, bool) and v >= 0 for v in (cc, st))
    br_ok = isinstance(br, (int, float)) and not isinstance(br, bool) and 0.0 <= br <= 1.0
    ran = scenario in ("path", "jitter", "free")
    ok = ints and br_ok and (st > 0 if ran else True) and (st == 0 if scenario == "drawcalls" else True)
    out = [Check("§4.3", f"run.json.physics [{scenario}]", verdict(ok), f"clampCount {cc}, steps {st}, busyRatio {br}",
                 "entiers >= 0, busyRatio dans [0 ; 1], steps > 0 si physique à 1 an/s, 0 pour drawcalls")]
    flagged = int(sum(frames["sim_clamped"]))
    if ints:
        # sim_clamped et le compteur du runner mesurent le même bornage : une frame bornée implique un compteur non nul
        out.append(Check("§4.3", f"sim_clamped cohérent avec physics.clampCount [{scenario}]",
                         verdict(flagged == 0 or cc >= 1),
                         f"{flagged} frame(s) bornée(s), clampCount {cc}", "frames bornées => clampCount >= 1"))
    return out


def check_submit_definition(frames: dict[str, list[float]], scenario: str) -> Check:
    """CA-28 amendé : cpu_submit_ms (préparation des instances -> retour de la soumission, présentation et UI exclues) est une
    sous-durée de la frame CPU ; nul partout = non mesuré. La borne ne prouve pas la définition, elle écarte les mesures absurdes."""
    sub, fr = frames["cpu_submit_ms"], frames["cpu_frame_ms"]
    over = sum(1 for a, b in zip(sub, fr) if a > b + 1e-6)
    m = median(sub)
    ok = over == 0 and m > 0.0
    return Check("CA-28", f"cpu_submit_ms plausible [{scenario}]", verdict(ok), f"médiane {m:.3f} ms, {over} frame(s) submit > frame",
                 "médiane > 0 et cpu_submit_ms <= cpu_frame_ms")
