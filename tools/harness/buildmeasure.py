"""Mesures de build (CA-12) : build incrémental du binaire `pandora`, profil de dev, sans `lab`.

Correction D5 du prototype : après la dernière mesure, le fichier est restauré à l'octet près PUIS le binaire est
reconstruit (hors chronométrage) sur arbre propre ; l'arbre git doit être propre et le binaire ne doit pas porter « -dirty ».
"""
from __future__ import annotations

import os
import re
import subprocess
import time
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from pathlib import Path

from .errors import HarnessError
from .results import FAIL, Check, verdict
from .stats import median

INCR_TARGET_S = 15.0
BUILD_ARGS = ["cargo", "build", "-p", "pandora-app", "--bin", "pandora", "--locked"]   # CA-12, ADR-0017 point 7


def build_cmd(target_dir: str | Path) -> list[str]:
    """Le répertoire cible est toujours explicite : l'exécutable mesuré est celui qu'on cherche."""
    return [*BUILD_ARGS, "--target-dir", str(target_dir)]
DEFAULT_INTEGRATOR = "crates/sim/src/ias15.rs"   # contient une ligne d'ancre `// qa-touch` (à placer par P1)
DIRTY_RE = re.compile(rb"[0-9a-f]{7,40}-dirty")


@dataclass(frozen=True)
class Timed:
    seconds: float
    returncode: int
    tail: str


def run_timed(cmd: Sequence[str], cwd: str | Path, env: dict[str, str] | None = None, timeout_s: float = 3600.0) -> Timed:
    t0 = time.perf_counter()
    try:
        cp = subprocess.run(list(cmd), cwd=str(cwd), env={**os.environ, **(env or {})}, capture_output=True, text=True,
                            encoding="utf-8", errors="replace", timeout=timeout_s)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise HarnessError(f"commande impossible ou trop longue: {list(cmd)} ({exc})") from exc
    return Timed(time.perf_counter() - t0, cp.returncode, (cp.stdout + cp.stderr)[-400:])


ANCHOR_RE = re.compile(r"^([ \t]*)// qa-touch\b.*$", re.MULTILINE)


def _replace_anchor(original: bytes, line: str) -> bytes:
    text = original.decode("utf-8")
    if not ANCHOR_RE.search(text):
        raise HarnessError("ancre `// qa-touch` absente du fichier de l'intégrateur : P1 doit la placer dans une fonction "
                           "réellement appelée (CA-12 ne peut pas être mesuré sans)")
    return ANCHOR_RE.sub(lambda m: m.group(1) + line, text, count=1).encode("utf-8")


def touch_comment(original: bytes, i: int) -> bytes:
    """(a) le commentaire d'ancre change."""
    return _replace_anchor(original, f"// qa-touch {i} {time.time_ns()}")


def touch_instruction(original: bytes, i: int) -> bytes:
    """(b) l'ancre devient une instruction exécutée."""
    return _replace_anchor(original, f"std::hint::black_box({time.time_ns() + i}_u64);")


def measure_incremental(root: str | Path, integrator: str | Path, touch: Callable[[bytes, int], bytes], reps: int,
                        cmd: Sequence[str], env: dict[str, str] | None = None, run: Callable = run_timed) -> dict:
    """Modifie le fichier, reconstruit (chronométré), `reps` fois ; médiane. Restaure le fichier quoi qu'il arrive."""
    path = Path(root) / integrator
    original = path.read_bytes()
    runs: list[float] = []
    try:
        for i in range(reps):
            path.write_bytes(touch(original, i))
            t = run(cmd, root, env)
            if t.returncode != 0:
                raise HarnessError(f"répétition {i + 1}: code {t.returncode}: {t.tail}")
            runs.append(t.seconds)
    finally:
        path.write_bytes(original)
    return {"runsS": runs, "medianS": median(runs), "targetS": INCR_TARGET_S}


def tree_is_clean(root: str | Path) -> bool | None:
    """True/False pour les fichiers suivis (hors non suivis) ; None si `root` n'est pas un dépôt git."""
    cp = subprocess.run(["git", "status", "--porcelain", "--untracked-files=no"], cwd=str(root), capture_output=True, text=True)
    return (cp.stdout.strip() == "") if cp.returncode == 0 else None


def git_head(root: str | Path) -> str | None:
    cp = subprocess.run(["git", "rev-parse", "HEAD"], cwd=str(root), capture_output=True, text=True)
    h = cp.stdout.strip()
    return h if cp.returncode == 0 and re.fullmatch(r"[0-9a-f]{40}", h) else None


def exe_path(target_dir: str | Path) -> Path:
    return Path(target_dir) / "debug" / ("pandora.exe" if os.name == "nt" else "pandora")


def check_exe_commit(exe: Path, head: str | None) -> Check:
    """Contrôle positif (M1) : le hash de HEAD est dans le binaire et « -dirty » n'y est pas. Tout le reste est FAIL."""
    name = "binaire : gitCommit = HEAD, sans « -dirty »"
    if head is None:
        return Check("CA-12", name, FAIL, "HEAD indéterminable", "hash de HEAD", detail="pas un dépôt git")
    if not exe.is_file():
        return Check("CA-12", name, FAIL, "exécutable introuvable", "présent", detail=str(exe))
    data = exe.read_bytes()
    has_head, dirty = head.encode() in data, DIRTY_RE.search(data) is not None
    return Check("CA-12", name, verdict(has_head and not dirty), f"HEAD {'présent' if has_head else 'ABSENT'}, -dirty {'PRÉSENT' if dirty else 'absent'}",
                 "HEAD présent, -dirty absent", detail=str(exe) + ("" if has_head else " : le binaire n'embarque pas gitCommit (R0)"))


def run_ca12(root: str | Path, integrator: str | Path = DEFAULT_INTEGRATOR, reps: int = 5, target_dir: str | Path | None = None,
             run: Callable = run_timed) -> tuple[list[Check], dict]:
    """CA-12 complet : amorce (build non mesuré), (a) commentaire, (b) instruction, reconstruction propre, vérifications."""
    target = Path(target_dir) if target_dir else Path(root) / "target"
    cmd = build_cmd(target)
    first = run(cmd, root, None)
    if first.returncode != 0:
        raise HarnessError(f"build initial: code {first.returncode}: {first.tail}")
    res = {name: measure_incremental(root, integrator, fn, reps, cmd=cmd, run=run)
           for name, fn in (("commentaire", touch_comment), ("instruction", touch_instruction))}
    final = run(cmd, root, None)   # D5 : binaire reconstruit sur le fichier restauré
    if final.returncode != 0:
        raise HarnessError(f"reconstruction finale: code {final.returncode}: {final.tail}")
    clean = tree_is_clean(root)
    checks = [Check("CA-12", f"build incrémental, {name} (médiane de {reps})", verdict(r["medianS"] <= INCR_TARGET_S),
                    f"{r['medianS']:.1f} s", f"<= {INCR_TARGET_S:g} s", detail="runs: " + ", ".join(f"{x:.1f}" for x in r["runsS"]),
                    data=r) for name, r in res.items()]
    checks.append(Check("CA-12", "arbre git propre après mesure", FAIL if clean is None else verdict(clean),
                        {None: "pas un dépôt git", True: "propre", False: "fichiers suivis modifiés"}[clean], "propre"))
    checks.append(check_exe_commit(exe_path(target), git_head(root)))
    return checks, res
