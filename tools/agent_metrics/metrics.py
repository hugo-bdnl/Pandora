"""Calcul de la ligne d'un lot à partir des transcripts déjà lus (transcripts.py) : compteurs uniquement."""
from __future__ import annotations

from collections import Counter
from dataclasses import dataclass
from datetime import datetime, timezone

from . import reviews
from .transcripts import AgentFile, FileData, ToolCall, is_work_tool

COLUMNS = [
    "lot", "agent_principal", "appels_agents", "appels_continuation", "appels_outils", "builds", "builds_echec",
    "runs_tests_echec", "revues", "revues_classees", "defauts_bloquants", "defauts_majeurs", "defauts_mineurs",
    "jetons_agents", "jetons_cache_lecture_agents", "jetons_session", "commit", "debut_utc", "fin_utc",
    "lignes_ignorees", "note",
]
MAX_LAUNCH_DEPTH = 5


@dataclass(frozen=True)
class Corpus:
    mains: list[FileData]
    agents: list[tuple[AgentFile, FileData]]


@dataclass(frozen=True)
class LotWindow:
    name: str
    branch: str | None  # None : pas de filtre de branche
    start: datetime     # exclu
    end: datetime       # inclus
    commit: str


def _iso(dt: datetime) -> str:
    return dt.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _launches(corpus: Corpus) -> dict[str, tuple[ToolCall, FileData]]:
    out: dict[str, tuple[ToolCall, FileData]] = {}
    for fd in [*corpus.mains, *(f for _, f in corpus.agents)]:
        for c in fd.calls:
            if c.agent_type is not None:
                out[c.id] = (c, fd)
    return out


def _agent_branch(af: AgentFile, fd: FileData, launches, by_path, depth=0) -> str | None:
    """Branche de l'appelant à l'instant du lancement ; à défaut, la première branche vue dans le fichier."""
    launch = launches.get(af.tool_use_id) if af.tool_use_id else None
    if launch is None or depth >= MAX_LAUNCH_DEPTH:
        return fd.first_branch
    call, owner = launch
    parent = by_path.get(owner.path)
    if parent is not None:  # l'appelant est lui-même un sous-agent
        return _agent_branch(parent[0], parent[1], launches, by_path, depth + 1)
    return call.branch


def compute_row(lot: LotWindow, corpus: Corpus) -> dict:
    launches = _launches(corpus)
    by_path = {fd.path: (af, fd) for af, fd in corpus.agents}
    in_win = lambda ts: lot.start < ts <= lot.end  # noqa: E731
    branch_ok = lambda b: lot.branch is None or b == lot.branch  # noqa: E731

    agents_called: Counter[str] = Counter()
    n = Counter()
    tokens_agent: Counter[str] = Counter()  # par type d'agent, jetons « frais »
    fresh_agents = cache_agents = fresh_session = 0
    skipped = 0

    def count_calls(fd: FileData, branch_of) -> None:
        for c in fd.calls:
            if not (in_win(c.ts) and branch_ok(branch_of(c))):
                continue
            res = fd.results.get(c.id)
            if c.agent_type is not None:
                if res is None or not res.is_error:
                    n["agents"] += 1
                    agents_called[c.agent_type] += 1
            elif c.name == "SendMessage":
                n["continuation"] += 1
            elif is_work_tool(c.name):
                n["outils"] += 1
                if c.is_build:
                    n["builds"] += 1
                    if res is not None and (res.compile_failed or (res.is_error and not res.tests_failed)):
                        n["builds_echec"] += 1
                    if res is not None and res.tests_failed:
                        n["tests_echec"] += 1

    for fd in corpus.mains:
        skipped += fd.skipped_lines
        count_calls(fd, lambda c: c.branch)
        for u in fd.usages:
            if in_win(u.ts) and branch_ok(u.branch):
                fresh_session += u.fresh

    reviewer_reports: list[str] = []
    for af, fd in corpus.agents:
        skipped += fd.skipped_lines
        branch = _agent_branch(af, fd, launches, by_path)
        count_calls(fd, lambda c, b=branch: b)
        for u in fd.usages:
            if in_win(u.ts) and branch_ok(branch):
                fresh_agents += u.fresh
                cache_agents += u.cache_read
                tokens_agent[af.agent_type] += u.fresh
        if af.agent_type == "reviewer":
            launch = launches.get(af.tool_use_id) if af.tool_use_id else None
            if launch is not None:
                launched_in_lot = in_win(launch[0].ts) and branch_ok(_agent_branch_of_call(launch, by_path, launches))
                reviewer_reports += [t for ts, t in fd.reports if launched_in_lot and ts > lot.start]
            else:  # lancement introuvable : rapports rendus dans la fenêtre, sur la branche du fichier
                reviewer_reports += [t for ts, t in fd.reports if in_win(ts) and branch_ok(branch)]

    classified = [c for c in (reviews.classify(t) for t in reviewer_reports) if c is not None]
    total = None
    for c in classified:
        total = c if total is None else total + c

    working = {t: v for t, v in tokens_agent.items() if t != "reviewer" and v > 0}
    pool = working or {t: v for t, v in tokens_agent.items() if v > 0}
    principal = max(sorted(pool), key=lambda t: pool[t]) if pool else "orchestrateur"
    note = "agents : " + (", ".join(f"{t} x{k}" for t, k in sorted(agents_called.items())) or "aucun")

    return {
        "lot": lot.name, "agent_principal": principal,
        "appels_agents": n["agents"], "appels_continuation": n["continuation"], "appels_outils": n["outils"],
        "builds": n["builds"], "builds_echec": n["builds_echec"], "runs_tests_echec": n["tests_echec"],
        "revues": len(reviewer_reports), "revues_classees": len(classified),
        "defauts_bloquants": total.blocker if total else None,
        "defauts_majeurs": total.major if total else None,
        "defauts_mineurs": total.minor if total else None,
        "jetons_agents": fresh_agents, "jetons_cache_lecture_agents": cache_agents, "jetons_session": fresh_session,
        "commit": lot.commit, "debut_utc": _iso(lot.start), "fin_utc": _iso(lot.end),
        "lignes_ignorees": skipped, "note": note,
    }


def _agent_branch_of_call(launch, by_path, launches) -> str | None:
    call, owner = launch
    parent = by_path.get(owner.path)
    if parent is not None:
        return _agent_branch(parent[0], parent[1], launches, by_path)
    return call.branch
