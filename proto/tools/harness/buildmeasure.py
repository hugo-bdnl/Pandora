"""Mesures de build et de test (spec § 6.1, CA-41) : chronométrage, médiane de répétitions, build propre / incrémental.

Les commandes sont des données (listes d'arguments) : les plans sont inspectables sans rien lancer.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import time
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from pathlib import Path

from .errors import HarnessError
from .stats import median

INCR_TARGET_S = 15.0


@dataclass(frozen=True)
class Timed:
    seconds: float
    returncode: int
    tail: str
    output: str = ""


def run_timed(cmd: Sequence[str], cwd: str | Path, env: dict[str, str] | None = None, timeout_s: float = 3600.0) -> Timed:
    t0 = time.perf_counter()
    try:
        cp = subprocess.run(list(cmd), cwd=str(cwd), env={**os.environ, **(env or {})}, capture_output=True, text=True,
                            encoding="utf-8", errors="replace", timeout=timeout_s)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise HarnessError(f"commande impossible ou trop longue: {list(cmd)} ({exc})") from exc
    dt = time.perf_counter() - t0
    return Timed(dt, cp.returncode, (cp.stdout + cp.stderr)[-400:], cp.stdout + cp.stderr)


def repeat_median(n: int, step: Callable[[int], Timed], rest_s: float = 0.0) -> dict:
    """Exécute `step(i)` n fois (échec = HarnessError), repos `rest_s` entre deux, renvoie les durées et leur médiane."""
    vals = []
    for i in range(n):
        if i and rest_s:
            time.sleep(rest_s)
        t = step(i)
        if t.returncode != 0:
            raise HarnessError(f"répétition {i + 1}: code {t.returncode}: {t.tail}")
        vals.append(t.seconds)
    return {"runsS": vals, "medianS": median(vals)}


def rs_workspace_packages(rs_root: str | Path) -> list[str]:
    """Noms des paquets du workspace via `cargo metadata` (aucune lecture de source)."""
    t = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"], cwd=str(rs_root),
                       capture_output=True, text=True, encoding="utf-8")
    if t.returncode != 0:
        raise HarnessError(f"cargo metadata: {t.stderr.strip()[:300]}")
    meta = json.loads(t.stdout)
    members = set(meta["workspace_members"])
    return [p["name"] for p in meta["packages"] if p["id"] in members]


@dataclass(frozen=True)
class BuildPlan:
    """Commandes d'une variante pour les mesures de § 6.1 (toutes lancées depuis `cwd`)."""

    cwd: str
    clean_project: list[list[str]]      # remet le projet à zéro, dépendances conservées
    build: list[str]
    clean_all: list[list[str]]          # build complet dépendances comprises
    test: list[str]                     # commande unique de test (§ 3.3)
    env: dict[str, str]


def rs_plan(rs_root: str | Path, packages: list[str], target_dir: str | Path) -> BuildPlan:
    clean = [["cargo", "clean", "--release", "-p", p] for p in packages]
    return BuildPlan(str(rs_root), clean, ["cargo", "build", "--workspace", "--release", "--locked"],
                     [["cargo", "clean", "--release"]], ["cargo", "nextest", "run", "--workspace", "--locked"],
                     {"CARGO_TARGET_DIR": str(target_dir)})


def cpp_plan(cpp_root: str | Path, build_dir: str | Path, agent: str = "qa") -> BuildPlan:
    """Build propre = cible `clean` du générateur (objets des cibles du projet ; vcpkg_installed conservé)."""
    x = ["cmd", "/c", r".\x.cmd"]  # x.cmd charge vcvars64 : sans lui, ninja ne trouve pas cl
    return BuildPlan(str(cpp_root), [[*x, "cmake", "--build", str(build_dir), "--target", "clean"]],
                     [*x, "cmake", "--build", str(build_dir)], [[*x, "cmake", "--build", str(build_dir), "--target", "clean"]],
                     [*x, "workflow", "dev"], {"PANDORA_AGENT": agent})


def measure_clean_build(plan: BuildPlan, reps: int, rest_s: float = 0.0, run: Callable = run_timed) -> dict:
    """Build propre du projet, dépendances déjà compilées : seule la compilation est chronométrée, pas le nettoyage."""
    def step(_: int) -> Timed:
        for c in plan.clean_project:
            r = run(c, plan.cwd, plan.env)
            if r.returncode != 0:
                raise HarnessError(f"nettoyage: {c}: {r.tail}")
        return run(plan.build, plan.cwd, plan.env)
    return repeat_median(reps, step, rest_s)


def measure_incremental(plan: BuildPlan, integrator_file: str | Path, reps: int, rest_s: float = 0.0,
                        run: Callable = run_timed) -> dict:
    """Ajoute une ligne de commentaire au fichier de l'intégrateur puis reconstruit ; restaure le fichier à l'octet près."""
    path = Path(integrator_file)
    original = path.read_bytes()
    comment = "//" if path.suffix in (".rs", ".cpp", ".cc", ".h", ".hpp") else "#"

    def step(i: int) -> Timed:
        path.write_bytes(original + f"\n{comment} qa-incremental-touch {i} {time.time_ns()}\n".encode())
        return run(plan.build, plan.cwd, plan.env)

    try:
        res = repeat_median(reps, step, rest_s)
    finally:
        path.write_bytes(original)
    res["targetS"] = INCR_TARGET_S
    return res


def find_integrator(variant_root: str | Path, name: str) -> Path:
    hits = [p for p in Path(variant_root).rglob(name)
            if not any(part in ("target", "build", "vcpkg_installed") for part in p.parts)]
    if len(hits) != 1:
        raise HarnessError(f"{name}: {len(hits)} fichier(s) trouvé(s) sous {variant_root} (un seul attendu)")
    return hits[0]


def measure_test_suite(plan: BuildPlan, reps: int = 1, rest_s: float = 0.0, run: Callable = run_timed) -> dict:
    return repeat_median(reps, lambda _: run(plan.test, plan.cwd, plan.env), rest_s)


def measure_full_build(plan: BuildPlan, run: Callable = run_timed) -> dict:
    for c in plan.clean_all:
        r = run(c, plan.cwd, plan.env)
        if r.returncode != 0:
            raise HarnessError(f"nettoyage complet: {c}: {r.tail}")
    t = run(plan.build, plan.cwd, plan.env)
    if t.returncode != 0:
        raise HarnessError(f"build complet: code {t.returncode}: {t.tail}")
    return {"runsS": [t.seconds], "medianS": t.seconds, "informative": True}


def purge_dir(path: str | Path) -> None:
    shutil.rmtree(path, ignore_errors=True)
