#!/usr/bin/env python3
"""Journaliseur de commandes du prototype de départage (spec 002, § 3.3).

Usage :
    python proto/tools/logged.py --variant rs|cpp --lot <lot> --agent <agent> \
        --kind build|check|test|lint|run -- <commande> [args...]

Lance la commande (sortie fusionnée stdout+stderr, relayée en direct), puis ajoute une
ligne JSON à proto/results/agent-log/<variante>-<lot>.jsonl. Le code de sortie de la
commande est propagé. Bibliothèque standard uniquement.

Répertoire d'exécution : proto/<variante>/ s'il existe (spec § 3.3), sinon le répertoire
courant ; --cwd force un répertoire.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path

KINDS = ("build", "check", "test", "lint", "run")
VARIANTS = ("rs", "cpp")
NAME_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_.-]*$")  # sûr pour un nom de fichier
MAX_FIRST_ERROR = 300
EXIT_NOT_FOUND = 127

ERROR_RES = [re.compile(p) for p in (
    r"^\s*error\[E\d+\]",                      # rustc
    r"^\s*error:",                             # rustc / cargo / clang
    r"\berror C\d+",                           # MSVC
    r"\berror LNK\d+",                         # MSVC linker
    r"\bfatal error\b",                        # MSVC / gcc / clang
    r"^\s*test .+ \.\.\. FAILED$",             # cargo test
    r"^\s*FAIL \[",                            # cargo nextest
    r"^\s*FAILED:",                            # Catch2
    r"\*\*\*Failed|\(Failed\)",                # CTest
)]
# Lignes de synthèse qui doubleraient une erreur déjà comptée.
ERROR_EXCLUDE_RE = re.compile(
    r"could not compile|aborting due to|build failed|test failed, to rerun",
    re.IGNORECASE,
)
WARNING_RES = [re.compile(p) for p in (
    r"^\s*warning(\[\w+\])?:",
    r"\bwarning C\d+",
    r"\bwarning LNK\d+",
)]
WARNING_EXCLUDE_RE = re.compile(r"generated \d+ warnings?|\d+ warnings? emitted")

_ANSI_RE = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")


def analyze_output(text: str) -> dict:
    """Compte erreurs / avertissements et extrait la première ligne d'erreur."""
    errors = warnings = 0
    first_error = ""
    for raw in text.splitlines():
        line = _ANSI_RE.sub("", raw).rstrip()
        if any(r.search(line) for r in ERROR_RES) and not ERROR_EXCLUDE_RE.search(line):
            errors += 1
            if not first_error:
                first_error = line.strip()[:MAX_FIRST_ERROR]
        elif any(r.search(line) for r in WARNING_RES) and not WARNING_EXCLUDE_RE.search(line):
            warnings += 1
    return {"errors": errors, "warnings": warnings, "first_error": first_error}


def repo_root() -> Path:
    return Path(__file__).resolve().parents[2]


def build_env(variant: str, agent: str, root: Path, base: dict | None = None) -> dict:
    env = dict(os.environ if base is None else base)
    env["PANDORA_AGENT"] = agent
    if variant == "rs":
        env["CARGO_TARGET_DIR"] = str(root / "proto" / "rs" / "target" / agent)
    return env


def _name(value: str) -> str:
    if not NAME_RE.match(value):
        raise argparse.ArgumentTypeError(f"nom invalide: {value!r} (lettres, chiffres, _ . -)")
    return value


def parse_args(argv: list[str]) -> argparse.Namespace:
    p = argparse.ArgumentParser(prog="logged.py", description=__doc__.split("\n")[0])
    p.add_argument("--variant", required=True, choices=VARIANTS)
    p.add_argument("--lot", required=True, type=_name)
    p.add_argument("--agent", required=True, type=_name)
    p.add_argument("--kind", required=True, choices=KINDS)
    p.add_argument("--cwd", default=None,
                   help="répertoire d'exécution (défaut: proto/<variante>/ s'il existe)")
    p.add_argument("command", nargs=argparse.REMAINDER, help="-- <commande> [args...]")
    ns = p.parse_args(argv)
    if ns.command and ns.command[0] == "--":
        ns.command = ns.command[1:]
    if not ns.command:
        p.error("commande manquante après --")
    return ns


def run_command(cmd: list[str], cwd: Path | None, env: dict) -> tuple[int, str]:
    """Exécute cmd, relaie la sortie en direct, renvoie (code, sortie décodée)."""
    out = getattr(sys.stdout, "buffer", None)
    chunks: list[bytes] = []
    try:
        proc = subprocess.Popen(cmd, cwd=cwd, env=env,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    except OSError as exc:
        msg = f"error: impossible de lancer {cmd[0]!r}: {exc}\n"
        sys.stderr.write(msg)
        return EXIT_NOT_FOUND, msg
    try:
        for chunk in iter(lambda: proc.stdout.read1(65536), b""):
            chunks.append(chunk)
            if out is not None:
                out.write(chunk)
                out.flush()
        code = proc.wait()
    except KeyboardInterrupt:
        proc.kill()
        proc.wait()
        code = 130
    return code, b"".join(chunks).decode("utf-8", errors="replace")


def main(argv: list[str] | None = None, root: Path | None = None) -> int:
    ns = parse_args(sys.argv[1:] if argv is None else argv)
    root = root or repo_root()
    if ns.cwd:
        cwd = Path(ns.cwd)
    else:
        vdir = root / "proto" / ns.variant
        cwd = vdir if vdir.is_dir() else None
    env = build_env(ns.variant, ns.agent, root)

    start = datetime.now().astimezone()
    t0 = time.perf_counter()
    code, output = run_command(ns.command, cwd, env)
    duration = time.perf_counter() - t0

    record = {
        "ts_start": start.isoformat(timespec="seconds"),
        "duration_s": round(duration, 3),
        "exit_code": code,
        "kind": ns.kind,
        "variant": ns.variant,
        "lot": ns.lot,
        "agent": ns.agent,
        "command": subprocess.list2cmdline(ns.command),
        **analyze_output(output),
    }
    log_dir = root / "proto" / "results" / "agent-log"
    log_dir.mkdir(parents=True, exist_ok=True)
    with open(log_dir / f"{ns.variant}-{ns.lot}.jsonl", "a", encoding="utf-8", newline="\n") as fh:
        fh.write(json.dumps(record, ensure_ascii=False) + "\n")
    return code


if __name__ == "__main__":
    sys.exit(main())
