"""Lancement des processus de la campagne : commandes journalisées, passe pilotée du produit (fenêtre + gestes)."""
from __future__ import annotations

import hashlib
import os
import re
import subprocess
import threading
import time
from dataclasses import dataclass
from pathlib import Path

from harness import apprun
from harness.errors import HarnessError

DRIVE_PS1 = Path(__file__).resolve().parent / "drive.ps1"
MEASURE_SIZE_ENV = "PANDORA_MEASURE_SIZE"   # shell.rs : fenêtre client 1920 x 1080 non redimensionnable


@dataclass(frozen=True)
class Logged:
    returncode: int
    elapsed_s: float
    text: str


def run_logged(cmd: list[str], log: Path, cwd: Path, timeout_s: float, env: dict[str, str] | None = None) -> Logged:
    """Exécute `cmd`, écrit `$ commande`, la sortie (stdout et stderr fusionnés) et le code dans `log`. Un délai dépassé
    donne le code 124 (jamais d'exception : l'étape consigne l'échec)."""
    log.parent.mkdir(parents=True, exist_ok=True)
    t0 = time.perf_counter()
    try:
        cp = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, encoding="utf-8", errors="replace",
                            timeout=timeout_s)
        code, text = cp.returncode, (cp.stdout or "") + (cp.stderr or "")
    except subprocess.TimeoutExpired as exc:
        code = 124
        text = f"DÉLAI DÉPASSÉ ({timeout_s:g} s)\n" + _as_text(exc.stdout) + _as_text(exc.stderr)
    except OSError as exc:
        code, text = 127, f"lancement impossible : {exc}"
    elapsed = time.perf_counter() - t0
    log.write_text(f"$ {' '.join(cmd)}\n{text}\n[code {code}, {elapsed:.1f} s]\n", encoding="utf-8")
    return Logged(code, elapsed, text)


def _as_text(x: object) -> str:
    return x.decode("utf-8", "replace") if isinstance(x, bytes) else (x or "")  # type: ignore[return-value]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


class Driver:
    """Pilote externe (drive.ps1) d'une passe. `during(pid)` le lance et attend sa fin ; `kill()` l'arrête (application terminée,
    fin de passe). Un code 6 (garde) ou tout autre code non nul, hors arrêt volontaire, lève HarnessError."""

    def __init__(self, build_cmd, log: Path, timeout_s: float):
        self.build_cmd, self.log, self.timeout_s = build_cmd, log, timeout_s
        self.proc: subprocess.Popen | None = None
        self.killed = False
        self.lock = threading.Lock()

    def during(self, pid: int) -> None:
        self.log.parent.mkdir(parents=True, exist_ok=True)
        with self.lock:
            if self.killed:
                return
            fh = open(self.log, "w", encoding="utf-8")
            self.proc = subprocess.Popen(self.build_cmd(pid), stdout=fh, stderr=subprocess.STDOUT, text=True)
        try:
            try:
                code = self.proc.wait(timeout=self.timeout_s)
            except subprocess.TimeoutExpired:
                self.kill()
                raise HarnessError(f"drive.ps1 : délai de {self.timeout_s:g} s dépassé (voir {self.log})") from None
        finally:
            fh.close()
        text = self.log.read_text(encoding="utf-8", errors="replace")
        size = re.search(r"client=(\d+x\d+)", text)
        if code == 6:
            raise HarnessError(f"drive.ps1 : garde déclenchée (code 6, aucun geste hors de la fenêtre du produit), voir {self.log} : "
                               f"{text.strip()[-200:]}")
        if size and size.group(1) != "1920x1080":
            raise HarnessError(f"zone client {size.group(1)} au lieu de 1920x1080 (voir {self.log})")
        if self.killed:
            return   # application terminée ou fin de passe : le pilote a été arrêté volontairement
        if code != 0:
            raise HarnessError(f"drive.ps1 a rendu le code {code} (voir {self.log}) : {text.strip()[-200:]}")
        if size is None:
            raise HarnessError(f"zone client non relevée (voir {self.log}) : {text.strip()[:120]}")

    def kill(self) -> None:
        with self.lock:
            self.killed = True
            proc = self.proc
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()


def powershell_driver(script: str, log: Path, timeout_s: float) -> Driver:
    def build(pid: int) -> list[str]:
        return ["powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", str(DRIVE_PS1),
                "-ProcId", str(pid), "-Do", script, "-Close"]
    return Driver(build, log, timeout_s)


def run_product_pass(exe: Path, extra_args: list[str], out_dir: Path, script: str, *, timeout_s: float,
                     sample_memory: bool = False) -> apprun.AppRun:
    """Une passe du produit : lancement avec `--metrics`, fenêtre 1080p (PANDORA_MEASURE_SIZE), gestes joués dès la première
    frame, fermeture propre. stdout, stderr, journal du pilote conservés dans `out_dir`."""
    out_dir.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, MEASURE_SIZE_ENV: "1"}
    driver = powershell_driver(script, out_dir / "drive.log", timeout_s)
    try:
        run = apprun.launch([str(exe)], ["--metrics", str(out_dir), *extra_args], timeout_s=timeout_s, sample_memory=sample_memory,
                            env=env, during=driver.during, on_exit=driver.kill)
    finally:
        driver.kill()
    (out_dir / "stdout.txt").write_text("\n".join(run.stdout), encoding="utf-8")
    (out_dir / "stderr.txt").write_text(run.stderr, encoding="utf-8")
    return run


def rest(seconds: float, note: str = "") -> None:
    """Repos entre deux exécutions (spec 002 § 7.1 : 30 s)."""
    if seconds > 0:
        print(f"  repos {seconds:g} s {note}".rstrip(), flush=True)
        time.sleep(seconds)
