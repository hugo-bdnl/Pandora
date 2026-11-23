"""Fabrication de transcripts SYNTHÉTIQUES (jamais de vraies données) et de petits dépôts git pour les tests."""
from __future__ import annotations

import json
import os
import subprocess
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path

T0 = datetime(2026, 11, 20, 8, 0, 0, tzinfo=timezone.utc)
SECRET = "SECRET-DO-NOT-EXPORT-4242"  # doit n'apparaître dans aucune sortie de l'outil


def at(minutes: float) -> datetime:
    return T0 + timedelta(minutes=minutes)


def iso(dt: datetime) -> str:
    return dt.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.000Z")


def tool_use(tid: str, name: str, **inp) -> dict:
    return {"type": "tool_use", "id": tid, "name": name, "input": inp}


MAIN_CWD = "D:/work/repo"
WORKTREE_CWD = "D:/work/repo/.claude/worktrees/agent-x"


def assistant(minute: float, branch: str, blocks: list, msg_id: str, usage: dict | None = None, text: str | None = None,
              cwd: str = MAIN_CWD) -> dict:
    content = ([{"type": "text", "text": text}] if text is not None else []) + blocks
    msg = {"id": msg_id, "role": "assistant", "content": content}
    if usage is not None:
        msg["usage"] = usage
    return {"type": "assistant", "timestamp": iso(at(minute)), "gitBranch": branch, "cwd": cwd, "message": msg}


def result(minute: float, branch: str, tid: str, text: str = "ok", is_error: bool | None = None) -> dict:
    block = {"type": "tool_result", "tool_use_id": tid, "content": text}
    if is_error is not None:
        block["is_error"] = is_error
    return {"type": "user", "timestamp": iso(at(minute)), "gitBranch": branch,
            "message": {"role": "user", "content": [block]}}


def usage(inp=0, out=0, cache_creation=0, cache_read=0) -> dict:
    return {"input_tokens": inp, "output_tokens": out, "cache_creation_input_tokens": cache_creation,
            "cache_read_input_tokens": cache_read}


def write_jsonl(path: Path, records: list, raw_extra: list[str] | None = None) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = [json.dumps(r) for r in records] + list(raw_extra or [])
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def write_agent(projects: Path, session: str, agent_id: str, agent_type: str, tool_use_id: str | None,
                records: list) -> Path:
    path = projects / session / "subagents" / f"agent-{agent_id}.jsonl"
    write_jsonl(path, records)
    meta = {"agentType": agent_type}
    if tool_use_id is not None:
        meta["toolUseId"] = tool_use_id
    path.with_suffix(".meta.json").write_text(json.dumps(meta), encoding="utf-8")
    return path


def tmpdir(prefix: str = "agent-metrics-test-") -> Path:
    return Path(tempfile.mkdtemp(prefix=prefix)).resolve()


def git_available() -> bool:
    try:
        subprocess.run(["git", "--version"], capture_output=True, check=True)
        return True
    except (OSError, subprocess.CalledProcessError):
        return False


def run_git(root: Path, *args: str, when: datetime | None = None) -> str:
    env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@example.invalid",
               GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@example.invalid")
    if when is not None:
        env["GIT_AUTHOR_DATE"] = env["GIT_COMMITTER_DATE"] = when.isoformat()
    proc = subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True, env=env, check=True)
    return proc.stdout.strip()


def commit(root: Path, name: str, minute: float) -> str:
    (root / name).write_text(name, encoding="utf-8")
    run_git(root, "add", name)
    run_git(root, "commit", "-q", "-m", f"chore: {name}", when=at(minute))
    return run_git(root, "rev-parse", "HEAD")


def init_repo(root: Path) -> None:
    root.mkdir(parents=True, exist_ok=True)
    run_git(root, "init", "-q", "-b", "main")
    run_git(root, "config", "commit.gpgsign", "false")
