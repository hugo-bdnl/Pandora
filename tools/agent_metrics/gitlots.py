"""Identification des lots par git : branches `feat/e1.2-*` et plages de commits (Conventional Commits non requis).

Un lot = une branche ; ses commits = ceux de `base..branche` qu'aucune branche au sommet plus ancien (ou de même
sommet et de nom plus petit) n'a déjà revendiqués. La fenêtre de temps va de l'heure du parent du premier commit
(exclu) à l'heure du dernier commit du lot (inclus).
"""
from __future__ import annotations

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


def explicit_lot(root: Path, name: str, branch: str, first: str, last: str) -> LotSpec:
    return LotSpec(name, branch, full_sha(root, first), full_sha(root, last))


def auto_lots(root: Path, base: str, pattern: str) -> tuple[list[LotSpec], list[str]]:
    """Lots des branches locales `pattern` ; deuxième valeur : branches sans commit propre (ignorées)."""
    refs = git(root, "for-each-ref", "--format=%(refname:short)", f"refs/heads/{pattern}").split()
    tips = []
    for br in refs:
        tips.append((commit_time(root, br), br))
    tips.sort(key=lambda t: (t[0], t[1]))
    claimed: set[str] = set()
    lots: list[LotSpec] = []
    empty: list[str] = []
    for _, br in tips:
        shas = git(root, "rev-list", "--reverse", "--first-parent", f"{base}..{br}").split()
        own = [s for s in shas if s not in claimed]
        claimed.update(shas)
        if not own:
            empty.append(br)
            continue
        name = br.removeprefix("feat/")
        lots.append(LotSpec(name, br, own[0], own[-1]))
    return lots, empty
