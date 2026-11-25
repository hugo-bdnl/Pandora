"""Identification des lots par git : branches `feat/e1.2-*` et plages de commits (Conventional Commits non requis).

Un lot = une branche ; ses commits = ceux de `base..branche` qu'aucune branche de lot située en dessous (ancêtre) ne
contient déjà. La fenêtre de temps va de l'heure du parent du premier commit
(exclu) à l'heure du dernier commit du lot (inclus).
"""
from __future__ import annotations

import re
import subprocess
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)


class GitError(RuntimeError):
    pass


def git(root: Path, *args: str) -> str:
    try:
        proc = subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True,
                              encoding="utf-8", check=False)
    except OSError as exc:
        raise GitError(f"git introuvable : {exc}") from exc
    if proc.returncode != 0:
        raise GitError(f"git {' '.join(args)} : {proc.stderr.strip()}")
    return proc.stdout


@dataclass(frozen=True)
class LotSpec:
    name: str
    branch: str
    first: str  # SHA complet du premier commit du lot
    last: str   # SHA complet du dernier commit du lot


def toplevel(path: Path) -> Path:
    return Path(git(path, "rev-parse", "--show-toplevel").strip())


RENAME_RE = re.compile(r"^Branch: renamed refs/heads/(\S+) to refs/heads/(\S+)$")


def rename_aliases(root: Path, branches=()) -> dict[str, tuple[str, ...]]:
    """Anciens noms de branches renommées, d'après les reflogs locaux de HEAD et de chaque branche donnée :
    {nom actuel: (anciens noms...)} (transitif)."""
    edges: dict[str, str] = {}  # nouveau -> ancien
    for ref in ("HEAD", *branches):
        try:
            lines = git(root, "reflog", "show", ref, "--format=%gs").splitlines()
        except GitError:
            continue
        for line in lines:
            m = RENAME_RE.match(line.strip())
            if m:
                edges[m.group(2)] = m.group(1)
    out: dict[str, tuple[str, ...]] = {}
    for new in edges:
        chain, cur = [], new
        while cur in edges and edges[cur] not in chain and edges[cur] != new:
            cur = edges[cur]
            chain.append(cur)
        out[new] = tuple(chain)
    return out


def lot_commits(root: Path, spec: LotSpec) -> frozenset[str]:
    """SHA complets des commits `first..last` du lot (premier parent)."""
    try:
        out = git(root, "rev-list", "--first-parent", f"{spec.first}^..{spec.last}")
    except GitError:  # premier commit = commit racine
        out = git(root, "rev-list", "--first-parent", spec.last)
    return frozenset(out.split())


def commit_time(root: Path, rev: str) -> datetime:
    return datetime.fromisoformat(git(root, "show", "-s", "--format=%cI", rev).strip())


def short_sha(root: Path, rev: str) -> str:
    return git(root, "rev-parse", "--short=7", rev).strip()


def full_sha(root: Path, rev: str) -> str:
    return git(root, "rev-parse", "--verify", f"{rev}^{{commit}}").strip()


def window_of(root: Path, spec: LotSpec) -> tuple[datetime, datetime]:
    """(début exclu, fin incluse) : heure du parent du premier commit, heure du dernier commit."""
    try:
        start = commit_time(root, f"{spec.first}^")
    except GitError:  # commit racine
        start = EPOCH
    return start, commit_time(root, spec.last)


def is_ancestor(root: Path, a: str, b: str) -> bool:
    try:
        proc = subprocess.run(["git", "-C", str(root), "merge-base", "--is-ancestor", a, b], capture_output=True)
    except OSError as exc:
        raise GitError(f"git introuvable : {exc}") from exc
    if proc.returncode not in (0, 1):
        raise GitError(f"git merge-base --is-ancestor {a} {b} : {proc.stderr.decode('utf-8', 'replace').strip()}")
    return proc.returncode == 0


def explicit_lot(root: Path, name: str, branch: str, first: str, last: str) -> LotSpec:
    spec = LotSpec(name, branch, full_sha(root, first), full_sha(root, last))
    if not is_ancestor(root, spec.first, spec.last):
        raise GitError(f"--from {first} doit précéder --to {last} (ou lui être égal pour un lot d'un seul commit)")
    return spec


def auto_lots(root: Path, base: str, pattern: str) -> tuple[list[LotSpec], list[str]]:
    """Lots des branches locales `pattern` ; deuxième valeur : branches sans commit propre (ignorées).

    Les commits propres d'une branche B sont ceux de `base..B` (premier parent) qu'aucune branche de lot située sous B
    (ancêtre de B ; à sommet égal, la première par ordre alphabétique) ne contient déjà. L'ordre de l'ascendance prime
    sur les dates : une branche du dessous qui reçoit un commit plus récent ne perd pas son travail.
    """
    refs = sorted(git(root, "for-each-ref", "--format=%(refname:short)", f"refs/heads/{pattern}").split())
    tips = {br: full_sha(root, br) for br in refs}
    chains = {br: git(root, "rev-list", "--reverse", "--first-parent", f"{base}..{br}").split() for br in refs}
    lots: list[LotSpec] = []
    empty: list[str] = []
    for br in refs:
        below = [o for o in refs if o != br and is_ancestor(root, tips[o], tips[br]) and (tips[o] != tips[br] or o < br)]
        taken = {sha for o in below for sha in chains[o]}
        own = [sha for sha in chains[br] if sha not in taken]
        if not own:
            empty.append(br)
            continue
        lots.append(LotSpec(br.removeprefix("feat/"), br, own[0], own[-1]))
    lots.sort(key=lambda sp: (commit_time(root, sp.last), sp.branch))
    return lots, empty
