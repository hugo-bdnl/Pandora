"""Relevé agents automatique (CA-98), depuis la racine du dépôt :

    python tools/agent_metrics/cli.py update                                  tous les lots feat/e1.2-* -> measurements/agent-metrics-e1.2.csv
    python tools/agent_metrics/cli.py update --lot e1.2-cadrage --branch feat/e1.2-cadrage --from 1754160 --to eee6a06
                                                                               un lot nommé (plage de commits explicite)
    options : --root . --projects-dir DIR --out measurements/agent-metrics-e1.2.csv --base main
              --pattern 'feat/e1.2-*' --dry-run

Le relevé ne contient que des compteurs. Rien n'est envoyé hors de la machine ; le fichier de sortie doit être dans le
dépôt. Code de sortie : 0 écrit ; 2 usage invalide ou erreur (git, en-tête CSV, aucun transcript).
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

if __package__ in (None, ""):  # exécution directe
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    __package__ = "agent_metrics"

from agent_metrics import csvio, gitlots, metrics, transcripts  # noqa: E402

DEFAULT_OUT = "measurements/agent-metrics-e1.2.csv"


def default_projects_dir(root: Path) -> Path:
    """`~/.claude/projects/<chemin du dépôt, non alphanumériques remplacés par « - »>`."""
    return Path.home() / ".claude" / "projects" / re.sub(r"[^A-Za-z0-9]", "-", str(root.resolve()))


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="agent_metrics", description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    u = sub.add_parser("update", help="produit ou met à jour le relevé")
    u.add_argument("--root", default=".")
    u.add_argument("--projects-dir", default=None, help="dossier des transcripts (défaut : déduit de --root)")
    u.add_argument("--out", default=DEFAULT_OUT)
    u.add_argument("--base", default="main", help="branche de base pour la découverte automatique")
    u.add_argument("--pattern", default="feat/e1.2-*", help="branches locales prises pour des lots")
    u.add_argument("--lot")
    u.add_argument("--branch")
    u.add_argument("--from", dest="first")
    u.add_argument("--to", dest="last")
    u.add_argument("--dry-run", action="store_true", help="affiche le CSV sans écrire")
    return p


def _check_out_inside(root: Path, out: Path) -> Path:
    resolved = (out if out.is_absolute() else root / out).resolve()
    if root.resolve() not in resolved.parents:
        raise ValueError(f"--out doit être dans le dépôt ({root.resolve()}), reçu {resolved}")
    return resolved


def _lots(args, root: Path) -> list[gitlots.LotSpec]:
    explicit = [args.lot, args.branch, args.first, args.last]
    if any(explicit):
        if not all(explicit):
            raise ValueError("--lot, --branch, --from et --to vont ensemble")
        return [gitlots.explicit_lot(root, args.lot, args.branch, args.first, args.last)]
    lots, empty = gitlots.auto_lots(root, args.base, args.pattern)
    for br in empty:
        print(f"ignoré : {br} n'a aucun commit propre (ligne existante conservée)", file=sys.stderr)
    return lots


def run_update(args) -> int:
    root = Path(args.root).resolve()
    out = _check_out_inside(root, Path(args.out))
    specs = _lots(args, root)
    if not specs:
        print("aucun lot à relever", file=sys.stderr)
        return 2
    windows = []
    for s in specs:
        start, end = gitlots.window_of(root, s)
        windows.append(metrics.LotWindow(s.name, s.branch, start, end, gitlots.short_sha(root, s.last)))
    projects = Path(args.projects_dir) if args.projects_dir else default_projects_dir(root)
    if not projects.is_dir():
        print(f"dossier de transcripts introuvable : {projects}", file=sys.stderr)
        return 2
    mains, agents = transcripts.discover(projects, since=min(w.start for w in windows))
    corpus = metrics.Corpus(
        [transcripts.parse_file(p) for p in mains],
        [(af, transcripts.parse_file(af.path)) for af in agents],
    )
    rows = [metrics.compute_row(w, corpus) for w in windows]
    text = csvio.render(csvio.merge(csvio.read_rows(out), rows)) if args.dry_run else csvio.update(out, rows)
    if args.dry_run:
        sys.stdout.write(text)
    else:
        print(f"{out} : {len(rows)} lot(s) relevé(s), {len(corpus.mains)} session(s), {len(corpus.agents)} sous-agent(s) lus")
    return 0


def main(argv=None) -> int:
    args = build_parser().parse_args(argv)
    try:
        return run_update(args)
    except (gitlots.GitError, csvio.CsvError, ValueError) as exc:
        print(f"erreur : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
