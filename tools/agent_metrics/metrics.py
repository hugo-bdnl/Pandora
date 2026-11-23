"""Calcul de la ligne d'un lot à partir des transcripts déjà lus (transcripts.py) : compteurs uniquement."""
from __future__ import annotations

import re
from collections import Counter
from dataclasses import dataclass
from datetime import datetime, timezone
from fnmatch import fnmatchcase

from . import reviews
from .transcripts import AgentFile, FileData, is_work_tool

COLUMNS = [
    "lot", "agent_principal", "appels_agents", "appels_continuation", "appels_outils", "builds", "builds_echec",
    "runs_tests_echec", "revues", "revues_classees", "defauts_bloquants", "defauts_majeurs", "defauts_mineurs",
    "jetons_agents", "jetons_cache_lecture_agents", "jetons_session", "commit", "debut_utc", "fin_utc",
    "lignes_ignorees", "note",
]
MAX_LAUNCH_DEPTH = 5
DEFAULT_PATTERN = "feat/e1.2-*"
SAFE_LABEL_RE = re.compile(r"^[A-Za-z0-9_-]{1,40}$")


@dataclass(frozen=True)
class Corpus:
    mains: list[FileData]
    agents: list[tuple[AgentFile, FileData]]


@dataclass(frozen=True)
class LotWindow:
    name: str
    branches: tuple[str, ...] | None  # branche du lot et alias ; None : pas de filtre de branche
    start: datetime                   # exclu
    end: datetime                     # inclus
    commit: str
    pattern: str = DEFAULT_PATTERN    # motif des branches de lot : un sous-agent qui y est reste sur sa propre branche
    review_end: datetime | None = None  # fin de rattachement des revues lancées après le dernier commit (défaut : end)
    exclude: tuple[str, ...] = ()     # types d'agents, ou débuts d'identifiant d'agent (>= 8 car.), écartés du lot


def safe_label(value) -> str:
    """Type d'agent admis dans le relevé : `[A-Za-z0-9_-]{1,40}`, sinon `inconnu` (injection de formule de tableur)."""
    return value if isinstance(value, str) and SAFE_LABEL_RE.match(value) else "inconnu"


def _iso(dt: datetime) -> str:
    return dt.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _launches(corpus: Corpus):
    out = {}
    for fd in [*corpus.mains, *(f for _, f in corpus.agents)]:
        for c in fd.calls:
            if c.agent_type is not None:
                out[c.id] = (c, fd)
    return out


def _own_or(own: str | None, pattern: str, fallback: str | None) -> str | None:
    """Branche propre d'un enregistrement si c'est une branche de lot ; sinon (worktree, hors motif) celle du lanceur."""
    return own if own and fnmatchcase(own, pattern) else fallback


def _launcher_branch(af: AgentFile, fd: FileData, launches, by_path, pattern, depth=0) -> str | None:
    """Branche du lanceur à l'instant du lancement ; à défaut, la première branche vue dans le fichier."""
    launch = launches.get(af.tool_use_id) if af.tool_use_id else None
    if launch is None or depth >= MAX_LAUNCH_DEPTH:
        return fd.first_branch
    return _launch_call_branch(launch, by_path, launches, pattern, depth)


def _launch_call_branch(launch, by_path, launches, pattern, depth=0) -> str | None:
    call, owner = launch
    parent = by_path.get(owner.path)
    if parent is not None:  # le lanceur est lui-même un sous-agent
        up = _launcher_branch(parent[0], parent[1], launches, by_path, pattern, depth + 1)
        return _own_or(call.branch, pattern, up)
    return call.branch


def _excluded(af: AgentFile, exclude: tuple[str, ...]) -> bool:
    return any(af.agent_type == x or (len(x) >= 8 and af.agent_id.startswith(x)) for x in exclude)


def compute_row(lot: LotWindow, corpus: Corpus) -> dict:
    launches = _launches(corpus)
    dropped = [af for af, _ in corpus.agents if _excluded(af, lot.exclude)]
    dropped_launch_ids = {af.tool_use_id for af in dropped if af.tool_use_id}
    dropped_types = {x for x in lot.exclude if not (len(x) >= 8 and any(af.agent_id.startswith(x) for af in dropped))}
    by_path = {fd.path: (af, fd) for af, fd in corpus.agents}
    pat = lot.pattern
    review_end = lot.review_end or lot.end

    def in_win(ts) -> bool:
        return lot.start < ts <= lot.end

    def branch_ok(b) -> bool:
        return lot.branches is None or b in lot.branches

    agents_called: Counter[str] = Counter()
    n: Counter[str] = Counter()
    tokens_agent: Counter[str] = Counter()
    fresh_agents = cache_agents = fresh_session = 0
    skipped = 0
    seen: Counter[str] = Counter()  # branches effectives des enregistrements de la fenêtre (diagnostic)

    def count_calls(fd: FileData, branch_of) -> None:
        for c in fd.calls:
            if not in_win(c.ts):
                continue
            br = branch_of(c.branch)
            seen[br or "?"] += 1
            if not branch_ok(br):
                continue
            res = fd.results.get(c.id)
            if c.agent_type is not None:
                if c.id in dropped_launch_ids or c.agent_type in dropped_types:
                    continue
                if res is None or not res.is_error:
                    n["agents"] += 1
                    agents_called[safe_label(c.agent_type)] += 1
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
        count_calls(fd, lambda b: b)
        for u in fd.usages:
            if in_win(u.ts):
                seen[u.branch or "?"] += 1
                if branch_ok(u.branch):
                    fresh_session += u.fresh

    reviewer_reports: list[str] = []
    for af, fd in corpus.agents:
        skipped += fd.skipped_lines
        if _excluded(af, lot.exclude):
            continue
        fallback = _launcher_branch(af, fd, launches, by_path, pat)

        def of(b, fb=fallback):
            return _own_or(b, pat, fb)

        count_calls(fd, of)
        label = safe_label(af.agent_type)
        for u in fd.usages:
            if in_win(u.ts):
                br = of(u.branch)
                seen[br or "?"] += 1
                if branch_ok(br):
                    fresh_agents += u.fresh
                    cache_agents += u.cache_read
                    tokens_agent[label] += u.fresh
        if af.agent_type == "reviewer":
            launch = launches.get(af.tool_use_id) if af.tool_use_id else None
            if launch is not None:
                lb = _launch_call_branch(launch, by_path, launches, pat)
                launched_in_lot = lot.start < launch[0].ts <= review_end and branch_ok(lb)
                reviewer_reports += [t for ts, t in fd.reports if launched_in_lot and ts > lot.start]
            else:  # lancement introuvable : rapports rendus avant la fin de rattachement, sur la branche du fichier
                reviewer_reports += [t for ts, t in fd.reports if lot.start < ts <= review_end and branch_ok(fallback)]

    classified = [c for c in (reviews.classify(t) for t in reviewer_reports) if c is not None]
    total = None
    for c in classified:
        total = c if total is None else total + c

    working = {t: v for t, v in tokens_agent.items() if t != "reviewer" and v > 0}
    pool = working or {t: v for t, v in tokens_agent.items() if v > 0}
    principal = max(sorted(pool), key=lambda t: pool[t]) if pool else "orchestrateur"
    note = "agents : " + (", ".join(f"{t} x{k}" for t, k in sorted(agents_called.items())) or "aucun")
    if lot.exclude:
        note += " ; exclus : " + ", ".join(safe_label(x) for x in lot.exclude)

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
        "_branches_vues": dict(seen),  # diagnostic, jamais écrit dans le CSV
    }


def branch_warning(lot: LotWindow, row: dict) -> str | None:
    """Avertissement si la fenêtre contient des enregistrements mais aucun sur les branches du lot (branche renommée ?)."""
    seen = row.get("_branches_vues", {})
    if lot.branches is None or not seen or any(b in lot.branches for b in seen):
        return None
    return (f"lot {lot.name} : {sum(seen.values())} enregistrement(s) dans la fenêtre, aucun sur {', '.join(lot.branches)} ; "
            f"branches vues : {', '.join(sorted(seen))} (branche renommée ? ajouter un alias avec --branch)")
