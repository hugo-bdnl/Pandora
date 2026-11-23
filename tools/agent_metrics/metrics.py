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
    commits: frozenset[str] = frozenset()        # SHA complets des commits du lot
    known_commits: frozenset[str] = frozenset()  # SHA complets de tous les lots relevÃ©s dans cette exÃ©cution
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


def _norm(cwd: str | None) -> str | None:
    return cwd.replace("\\", "/").rstrip("/").lower() if cwd else None


def _pick(own_branch, own_cwd, launcher_branch, launcher_cwd, pattern) -> str | None:
    """Lot d'un enregistrement de sous-agent : celui de son lanceur, sauf si l'agent travaille dans un autre répertoire
    (worktree distinct) ET que sa branche est une branche de lot. Dans le même répertoire, un changement de checkout
    pendant que l'agent tourne ne change pas son lot."""
    if own_branch and fnmatchcase(own_branch, pattern) and _norm(own_cwd) and _norm(launcher_cwd) \
            and _norm(own_cwd) != _norm(launcher_cwd):
        return own_branch
    return launcher_branch


def _launcher_ctx(af: AgentFile, fd: FileData, launches, by_path, pattern, depth=0):
    """(branche, répertoire) du lanceur à l'instant du lancement ; sans lancement connu, (première branche du fichier, None)."""
    launch = launches.get(af.tool_use_id) if af.tool_use_id else None
    if launch is None or depth >= MAX_LAUNCH_DEPTH:
        return fd.first_branch, None
    return _launch_call_ctx(launch, by_path, launches, pattern, depth)


def _launch_call_ctx(launch, by_path, launches, pattern, depth=0):
    call, owner = launch
    parent = by_path.get(owner.path)
    if parent is None:  # lancé par la session principale
        return call.branch, call.cwd
    up_branch, up_cwd = _launcher_ctx(parent[0], parent[1], launches, by_path, pattern, depth + 1)
    return _pick(call.branch, call.cwd, up_branch, up_cwd, pattern), call.cwd


def _review_lot(shas: tuple[str, ...], lot: LotWindow) -> bool | None:
    """Le prompt d'une revue cite le commit relu : premier SHA qui dÃ©signe un commit d'un lot relevÃ©. True si c'est
    un commit de CE lot, False si d'un autre, None si aucun SHA connu (repli sur la branche du lanceur)."""
    for sha in shas:
        if any(k.startswith(sha) for k in lot.known_commits):
            return any(k.startswith(sha) for k in lot.commits)
    return None


def _match(af: AgentFile, exclude: tuple[str, ...]) -> str | None:
    for x in exclude:
        if af.agent_type == x or (len(x) >= 8 and af.agent_id.startswith(x)):
            return x
    return None


def _tally(lot: LotWindow, fd: FileData, branch_of, hi, in_lo, branch_ok, seen, dropped_launch_ids, dropped_types, removed, out: Counter,
           agents_called: Counter) -> None:
    for c in fd.calls:
        if not (in_lo < c.ts <= (lot.review_end or lot.end if c.agent_type == "reviewer" else hi)):
            continue
        br = branch_of(c.branch, c.cwd)
        seen[br or "?"] += 1
        decided = _review_lot(c.shas, lot) if c.agent_type == "reviewer" else None
        if not (branch_ok(br) if decided is None else decided):  # une revue suit le commit relu, pas le checkout
            continue
        res = fd.results.get(c.id)
        if c.agent_type is not None:
            if res is not None and res.is_error:
                continue
            x = dropped_launch_ids.get(c.id) or (c.agent_type if c.agent_type in dropped_types else None)
            if x:
                removed[x][1] += 1
                continue
            out["agents"] += 1
            agents_called[safe_label(c.agent_type)] += 1
        elif c.name == "SendMessage":
            out["continuation"] += 1
        elif is_work_tool(c.name):
            out["outils"] += 1
            if c.is_build:
                out["builds"] += 1
                if res is not None and (res.compile_failed or (res.is_error and not res.tests_failed)):
                    out["builds_echec"] += 1
                if res is not None and res.tests_failed:
                    out["tests_echec"] += 1


def compute_row(lot: LotWindow, corpus: Corpus) -> dict:
    launches = _launches(corpus)
    by_path = {fd.path: (af, fd) for af, fd in corpus.agents}
    pat = lot.pattern
    review_end = lot.review_end or lot.end

    def branch_ok(b) -> bool:
        return lot.branches is None or b in lot.branches

    dropped = {af.tool_use_id: _match(af, lot.exclude) for af, _ in corpus.agents
               if af.tool_use_id and _match(af, lot.exclude)}
    id_like = {x for x in lot.exclude if len(x) >= 8 and any(af.agent_id.startswith(x) for af, _ in corpus.agents)}
    dropped_types = {x for x in lot.exclude if x not in id_like}
    removed: dict[str, list[int]] = {x: [0, 0] for x in lot.exclude}  # x -> [jetons, appels]

    agents_called: Counter[str] = Counter()
    n: Counter[str] = Counter()
    tokens_agent: Counter[str] = Counter()
    fresh_agents = cache_agents = fresh_session = 0
    skipped = 0
    seen: Counter[str] = Counter()  # branches effectives des enregistrements de la fenêtre (diagnostic)

    for fd in corpus.mains:
        skipped += fd.skipped_lines
        _tally(lot, fd, lambda b, _c: b, lot.end, lot.start, branch_ok, seen, dropped, dropped_types, removed, n, agents_called)
        for u in fd.usages:
            if lot.start < u.ts <= lot.end:
                seen[u.branch or "?"] += 1
                if branch_ok(u.branch):
                    fresh_session += u.fresh

    reviewer_reports: list[str] = []
    for af, fd in corpus.agents:
        skipped += fd.skipped_lines
        lb, lcwd = _launcher_ctx(af, fd, launches, by_path, pat)
        x = _match(af, lot.exclude)
        is_review = af.agent_type == "reviewer"
        hi = review_end if is_review else lot.end

        launch = launches.get(af.tool_use_id) if af.tool_use_id else None
        by_sha = _review_lot(launch[0].shas, lot) if (is_review and launch is not None) else None

        def of(b, c, lb=lb, lcwd=lcwd, by_sha=by_sha):
            if by_sha is not None:  # revue rattachÃ©e par le commit qu'elle relit, pas par le checkout
                return lot.branches[0] if by_sha and lot.branches else (None if by_sha else "<autre lot>")
            return _pick(b, c, lb, lcwd, pat)

        _tally(lot, fd, of, hi, lot.start, branch_ok, seen, dropped, dropped_types, removed, Counter() if x else n,
               Counter() if x else agents_called)
        label = safe_label(af.agent_type)
        for u in fd.usages:
            if lot.start < u.ts <= hi:
                br = of(u.branch, u.cwd)
                seen[br or "?"] += 1
                if not branch_ok(br):
                    continue
                if x:
                    removed[x][0] += u.fresh
                else:
                    fresh_agents += u.fresh
                    cache_agents += u.cache_read
                    tokens_agent[label] += u.fresh
        if is_review and not x:
            if launch is not None:
                launch_branch, _ = _launch_call_ctx(launch, by_path, launches, pat)
                ok = branch_ok(launch_branch) if by_sha is None else by_sha
                launched_in_lot = lot.start < launch[0].ts <= review_end and ok
                reviewer_reports += [t for ts, t in fd.reports if launched_in_lot and ts > lot.start]
            else:  # lancement introuvable : rapports rendus avant la fin de rattachement, sur la branche du fichier
                reviewer_reports += [t for ts, t in fd.reports if lot.start < ts <= review_end and branch_ok(lb)]

    classified = [c for c in (reviews.classify(t) for t in reviewer_reports) if c is not None]
    total = None
    for c in classified:
        total = c if total is None else total + c

    working = {t: v for t, v in tokens_agent.items() if t != "reviewer" and v > 0}
    pool = working or {t: v for t, v in tokens_agent.items() if v > 0}
    principal = max(sorted(pool), key=lambda t: pool[t]) if pool else "orchestrateur"
    note = "agents : " + (", ".join(f"{t} x{k}" for t, k in sorted(agents_called.items())) or "aucun")
    effective = {x: v for x, v in removed.items() if v[0] or v[1]}
    if effective:
        note += " ; exclus : " + ", ".join(
            f"{safe_label(x)} ({t} jetons, {c} appel{'s' if c > 1 else ''})" for x, (t, c) in effective.items())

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
        "_exclusions": {x: tuple(v) for x, v in removed.items()},  # diagnostic : (jetons, appels) retirés par exclusion
    }


def branch_warning(lot: LotWindow, row: dict) -> str | None:
    """Avertissement si la fenêtre contient des enregistrements mais aucun sur les branches du lot (branche renommée ?)."""
    seen = row.get("_branches_vues", {})
    if lot.branches is None or not seen or any(b in lot.branches for b in seen):
        return None
    return (f"lot {lot.name} : {sum(seen.values())} enregistrement(s) dans la fenêtre, aucun sur {', '.join(lot.branches)} ; "
            f"branches vues : {', '.join(sorted(seen))} (branche renommée ? ajouter un alias avec --branch)")
