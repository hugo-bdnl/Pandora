"""Lecture des transcripts JSONL de Claude Code (sessions et sous-agents), en compteurs seulement.

Un transcript est une donnée non fiable : on n'extrait que des champs structurés. Le texte des résultats d'outils sert
à reconnaître un échec (regex), il n'est pas conservé ; seul le texte des rapports `reviewer` est gardé en mémoire
pour compter les constats (voir reviews.py), jamais écrit.
"""
from __future__ import annotations

import json
import re
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path

AGENT_TOOLS = ("Agent", "Task")
# Outils de plomberie entre agents ou de l'interface : ce ne sont pas des « appels d'outils » de travail.
NON_WORK_TOOLS = frozenset({"Agent", "Task", "SendMessage", "SubagentHandback"})
NON_WORK_PREFIXES = ("mcp__ccd_",)
SHELL_TOOLS = ("Bash", "PowerShell")

# Un segment de commande (séparé par && || ; | saut de ligne, parenthèse) qui COMMENCE par `cargo [+toolchain] build|check|clippy|
# nextest|test|doc|bench`, après d'éventuelles affectations `VAR=x` et `time`/`nice`/`env`. `run`, `fmt`, `deny`, `tree` exclus.
SEGMENT_SPLIT_RE = re.compile(r"&&|\|\||[;|\n(]")
BUILD_RE = re.compile(
    r"^\s*(?:[A-Za-z_]\w*=[^\s]*\s+)*(?:(?:time|nice|env)\s+)*(?:[^\s]*[/\\])?cargo(?:\.exe)?\s+"
    r"(?:\+\S+\s+)?(?:build|check|clippy|nextest|test|doc|bench)\b"
)
COMPILE_FAIL_RE = re.compile(r"could not compile|error: aborting due to|error\[E\d+\]")
# nextest : « Summary [ 3.2s] 521 tests run: 520 passed, 1 failed » ; libtest : « test result: FAILED. 1 passed; 2 failed »
TESTS_FAIL_RE = re.compile(r"(?:Summary[^\n]*?\b[1-9]\d* (?:failed|timed out))|test result: FAILED")


# La base d'une plage `A..B` ou `A...B` est écartée : elle appartient au lot précédent, pas au commit relu.
HEX_RE = re.compile(r"(?<![0-9A-Za-z])[0-9a-f]{7,40}(?![0-9A-Za-z]|\.\.)")


def parse_ts(value) -> datetime | None:
    if not isinstance(value, str):
        return None
    try:
        dt = datetime.fromisoformat(value)
    except ValueError:
        return None
    return dt if dt.tzinfo else None  # un horodatage sans fuseau est ambigu : écarté


def is_build_command(command: str) -> bool:
    return any(BUILD_RE.match(seg) for seg in SEGMENT_SPLIT_RE.split(command))


def is_work_tool(name: str) -> bool:
    return name not in NON_WORK_TOOLS and not name.startswith(NON_WORK_PREFIXES)


def _result_text(content) -> str:
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        return "\n".join(b.get("text", "") for b in content if isinstance(b, dict) and isinstance(b.get("text"), str))
    return ""


@dataclass(frozen=True)
class ToolCall:
    id: str
    name: str
    ts: datetime
    branch: str | None
    is_build: bool = False
    agent_type: str | None = None  # pour Agent / Task
    cwd: str | None = None
    shas: tuple[str, ...] = ()  # jetons hexadÃ©cimaux (7 Ã  40) citÃ©s, dans l'ordre, par le prompt d'un lancement d'agent


@dataclass(frozen=True)
class ToolResult:
    is_error: bool
    compile_failed: bool
    tests_failed: bool


@dataclass
class Usage:
    ts: datetime
    branch: str | None
    cwd: str | None = None
    input: int = 0
    cache_creation: int = 0
    cache_read: int = 0
    output: int = 0

    def absorb(self, usage: dict) -> None:
        for attr, key in (("input", "input_tokens"), ("cache_creation", "cache_creation_input_tokens"),
                          ("cache_read", "cache_read_input_tokens"), ("output", "output_tokens")):
            v = usage.get(key)
            if isinstance(v, int) and not isinstance(v, bool):
                setattr(self, attr, max(getattr(self, attr), v))  # lignes répétées d'un même message : max, pas somme

    @property
    def fresh(self) -> int:
        """Jetons facturés hors relecture du cache : entrée + création de cache + sortie."""
        return self.input + self.cache_creation + self.output


@dataclass
class FileData:
    path: Path
    calls: list[ToolCall] = field(default_factory=list)
    results: dict[str, ToolResult] = field(default_factory=dict)
    usages: list[Usage] = field(default_factory=list)
    reports: list[tuple[datetime, str]] = field(default_factory=list)  # (ts, texte) : handbacks, sinon texte final
    first_branch: str | None = None
    skipped_lines: int = 0


def parse_file(path: Path) -> FileData:
    data = FileData(path=path)
    by_msg: dict[str, Usage] = {}
    call_ids: set[str] = set()
    last_text: tuple[datetime, str] | None = None
    handbacks: list[tuple[datetime, str]] = []
    with path.open(encoding="utf-8", errors="replace") as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                rec = json.loads(line)
            except json.JSONDecodeError:
                data.skipped_lines += 1
                continue
            if not isinstance(rec, dict):
                data.skipped_lines += 1
                continue
            ts = parse_ts(rec.get("timestamp"))
            branch = rec.get("gitBranch") if isinstance(rec.get("gitBranch"), str) else None
            cwd = rec.get("cwd") if isinstance(rec.get("cwd"), str) else None
            if branch and data.first_branch is None:
                data.first_branch = branch
            msg = rec.get("message")
            if ts is None or not isinstance(msg, dict):
                continue
            content = msg.get("content")
            blocks = [b for b in content if isinstance(b, dict)] if isinstance(content, list) else []
            if rec.get("type") == "assistant":
                _absorb_assistant(data, msg, blocks, ts, branch, cwd, by_msg, call_ids, handbacks)
                for b in blocks:
                    if b.get("type") == "text" and isinstance(b.get("text"), str):
                        last_text = (ts, b["text"])
            elif rec.get("type") == "user":
                for b in blocks:
                    tid = b.get("tool_use_id")
                    if b.get("type") == "tool_result" and tid in call_ids:
                        text = _result_text(b.get("content"))
                        data.results[tid] = ToolResult(
                            is_error=b.get("is_error") is True,
                            compile_failed=bool(COMPILE_FAIL_RE.search(text)),
                            tests_failed=bool(TESTS_FAIL_RE.search(text)),
                        )
    data.reports = handbacks if handbacks else ([last_text] if last_text else [])
    return data


def _absorb_assistant(data, msg, blocks, ts, branch, cwd, by_msg, call_ids, handbacks) -> None:
    usage = msg.get("usage")
    if isinstance(usage, dict):
        key = msg.get("id") if isinstance(msg.get("id"), str) else f"line-{len(data.usages)}"
        entry = by_msg.get(key)
        if entry is None:
            entry = Usage(ts=ts, branch=branch, cwd=cwd)
            by_msg[key] = entry
            data.usages.append(entry)
        entry.absorb(usage)
    for b in blocks:
        if b.get("type") != "tool_use" or not isinstance(b.get("name"), str) or not isinstance(b.get("id"), str):
            continue
        name = b["name"]
        inp = b.get("input") if isinstance(b.get("input"), dict) else {}
        call_ids.add(b["id"])
        if name == "SubagentHandback" and isinstance(inp.get("message"), str):
            handbacks.append((ts, inp["message"]))
        command = inp.get("command") if name in SHELL_TOOLS else None
        atype = None
        if name in AGENT_TOOLS:
            st = inp.get("subagent_type")
            atype = st if isinstance(st, str) and st else "inconnu"
            prompt = inp.get("prompt")
            shas = tuple(HEX_RE.findall(prompt)) if isinstance(prompt, str) else ()
        else:
            shas = ()
        data.calls.append(ToolCall(
            id=b["id"], name=name, ts=ts, branch=branch, cwd=cwd, shas=shas,
            is_build=isinstance(command, str) and is_build_command(command), agent_type=atype,
        ))


@dataclass(frozen=True)
class AgentFile:
    path: Path
    agent_type: str
    tool_use_id: str | None

    @property
    def agent_id(self) -> str:
        return self.path.stem.removeprefix("agent-")


def discover(projects_dir: Path, since: datetime | None = None) -> tuple[list[Path], list[AgentFile]]:
    """Sessions principales et fichiers de sous-agents. `since` : écarte les fichiers non modifiés depuis cet instant."""
    mains: list[Path] = []
    agents: list[AgentFile] = []
    if not projects_dir.is_dir():
        return mains, agents

    def fresh_enough(p: Path) -> bool:
        return since is None or p.stat().st_mtime >= since.timestamp()

    for p in sorted(projects_dir.glob("*.jsonl")):
        if fresh_enough(p):
            mains.append(p)
    for p in sorted(projects_dir.glob("*/subagents/agent-*.jsonl")):
        if not fresh_enough(p):
            continue
        meta = _read_meta(p.with_suffix(".meta.json"))
        atype = meta.get("agentType")
        tid = meta.get("toolUseId")
        agents.append(AgentFile(p, atype if isinstance(atype, str) and atype else "inconnu",
                                tid if isinstance(tid, str) else None))
    return mains, agents


def _read_meta(path: Path) -> dict:
    try:
        meta = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return meta if isinstance(meta, dict) else {}
