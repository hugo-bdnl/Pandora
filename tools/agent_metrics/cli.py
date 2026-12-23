"""Relevé agents automatique (CA-98), depuis la racine du dépôt :

    python tools/agent_metrics/cli.py update                                  tous les lots feat/e1.2-* -> measurements/agent-metrics-e1.2.csv
    python tools/agent_metrics/cli.py update --lot e1.2-cadrage --branch feat/e1.2-cadrage --from 1754160 --to eee6a06
                                                                               un lot nommé (plage de commits explicite)
    python tools/agent_metrics/cli.py update --lots measurements/agent-metrics-e1.2-lots.json
                                                                               plusieurs lots nommés, relevés ensemble (les
                                                                               revues d'un lot s'arrêtent au début du suivant)
    --exclude-agent TYPE|ID / --include-agent TYPE|ID (répétables, mode explicite seulement) : voir tools/README.md.
    --branch est répétable : la première est la branche du lot, les suivantes sont des alias (branche renommée).
    options : --root . --projects-dir DIR --out measurements/agent-metrics-e1.2.csv --base main
              --pattern 'feat/e1.2-*' --dry-run

Le relevé ne contient que des compteurs. Rien n'est envoyé hors de la machine ; le fichier de sortie doit être dans le
dépôt (suffixe .csv, hors .git). Code de sortie : 0 écrit ; 1 fenêtre sans enregistrement sur les branches du
lot (branche renommée ?) : la ligne de ce lot n'est pas écrite ; 2 usage invalide ou erreur (git, en-tête CSV, E/S, aucun transcript).
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from datetime import datetime, timezone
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
    u.add_argument("--lots", metavar="FICHIER",
                   help="JSON : liste de {lot, branches, from, to}, relevés ensemble ; exclut --lot, --branch, --from et --to")
    u.add_argument("--branch", action="append", help="branche du lot, puis alias (répétable)")
    u.add_argument("--exclude-agent", action="append", default=[], metavar="TYPE|ID",
                   help="mode explicite seulement : écarte de CE lot un type d'agent ou un identifiant d'agent (>= 8 car.) ;\n"
                        "refusé s'il ne retire rien ; quantité retirée consignée dans la note")
    u.add_argument("--include-agent", action="append", default=[], metavar="TYPE|ID",
                   help="mode explicite seulement : lève une exclusion consignée dans la note du lot")
    u.add_argument("--from", dest="first")
    u.add_argument("--to", dest="last")
    u.add_argument("--dry-run", action="store_true", help="affiche le CSV sans écrire")
    return p


def _check_out_inside(root: Path, out: Path) -> Path:
    resolved = (out if out.is_absolute() else root / out).resolve()
    if root.resolve() not in resolved.parents:
        raise ValueError(f"--out doit être dans le dépôt ({root.resolve()}), reçu {resolved}")
    if ".git" in resolved.relative_to(root.resolve()).parts:
        raise ValueError(f"--out ne peut pas être dans .git : {resolved}")
    if resolved.suffix.lower() != ".csv":
        raise ValueError(f"--out doit se terminer par .csv : {resolved}")
    return resolved


def _lots_from_file(root: Path, path: Path) -> list[tuple[gitlots.LotSpec, tuple[str, ...]]]:
    """Lots nommés d'un fichier JSON. Relevés en un seul appel : la fenêtre des revues de chacun s'arrête au lot suivant."""
    data = json.loads((path if path.is_absolute() else root / path).read_text(encoding="utf-8"))
    if not isinstance(data, list) or not data:
        raise ValueError(f"{path} : liste non vide attendue")
    lots = []
    for i, e in enumerate(data):
        if not isinstance(e, dict) or set(e) != {"lot", "branches", "from", "to"}:
            raise ValueError(f"{path}, entrée {i} : clés lot, branches, from et to attendues")
        branches = e["branches"]
        if not isinstance(branches, list) or not branches or not all(
                isinstance(v, str) and v for v in (e["lot"], e["from"], e["to"], *branches)):
            raise ValueError(f"{path}, entrée {i} : chaînes non vides attendues, branches en liste")
        spec = gitlots.explicit_lot(root, e["lot"], branches[0], e["from"], e["to"])
        lots.append((spec, tuple(dict.fromkeys(branches))))
    if len({spec.name for spec, _ in lots}) != len(lots):
        raise ValueError(f"{path} : lot en double")
    return lots


def _lots(args, root: Path) -> list[tuple[gitlots.LotSpec, tuple[str, ...]]]:
    explicit = [args.lot, args.branch, args.first, args.last]
    if args.lots:
        if any(explicit):
            raise ValueError("--lots exclut --lot, --branch, --from et --to")
        return _lots_from_file(root, Path(args.lots))
    if any(explicit):
        if not all(explicit):
            raise ValueError("--lot, --branch, --from et --to vont ensemble")
        spec = gitlots.explicit_lot(root, args.lot, args.branch[0], args.first, args.last)
        return [(spec, tuple(dict.fromkeys(args.branch)))]
    lots, empty = gitlots.auto_lots(root, args.base, args.pattern)
    for br in empty:
        print(f"ignoré : {br} n'a aucun commit propre (ligne existante conservée)", file=sys.stderr)
    aliases = gitlots.rename_aliases(root, [s.branch for s in lots])
    return [(s, (s.branch, *aliases.get(s.branch, ()))) for s in lots]


STORED_RE = re.compile(r"([A-Za-z0-9_-]{1,40}) \(\d+ jetons, \d+ appels?\)")


def _stored_exclusions(out: Path, lot: str) -> tuple[str, ...]:
    """Exclusions déjà consignées dans la note de la ligne existante du lot (`; exclus : a (T jetons, N appel), ...`)."""
    for row in csvio.read_rows(out):
        if row["lot"] == lot and " ; exclus : " in row["note"]:
            return tuple(STORED_RE.findall(row["note"].split(" ; exclus : ", 1)[1]))
    return ()


def _check_agent_options(args) -> None:
    for opt, values in (("--exclude-agent", args.exclude_agent), ("--include-agent", args.include_agent)):
        if values and not args.lot:
            raise ValueError(f"{opt} n'est accepté qu'en mode explicite (--lot donné)")
        for v in values:
            if not metrics.SAFE_LABEL_RE.match(v):
                raise ValueError(f"{opt} {v!r} : valeur hors [A-Za-z0-9_-]{{1,40}}")


def _windows(root: Path, lots, pattern: str, exclude, include, out: Path, base: str = "main",
             by_time: bool = False) -> list[metrics.LotWindow]:
    raw = []
    for spec, branches in lots:
        start, end = gitlots.window_of(root, spec)
        raw.append((spec, branches, start, end))
    now = datetime.now(timezone.utc)
    own = {spec.name: gitlots.lot_commits(root, spec) for spec, *_ in raw}
    known = frozenset().union(*own.values()) if own else frozenset()
    try:  # commits de tous les lots du dépôt : une revue d'un autre lot n'est pas rabattue sur celui-ci
        known = known.union(*(gitlots.lot_commits(root, sp) for sp in gitlots.auto_lots(root, base, pattern)[0]))
    except gitlots.GitError:
        pass
    if by_time:  # --lots : fenêtres disjointes, une revue va au lot en cours à son lancement (son prompt cite souvent aussi la base)
        own, known = dict.fromkeys(own, frozenset()), frozenset()
    result = []
    for spec, branches, start, end in raw:
        # revue lancée après le dernier commit : rattachée jusqu'au début du lot suivant de la même branche, sinon jusqu'à maintenant
        later = [s2 for sp2, br2, s2, _ in raw if sp2 is not spec and set(br2) & set(branches) and s2 >= end]
        result.append(metrics.LotWindow(spec.name, branches, start, end, gitlots.short_sha(root, spec.last),
                                     pattern, min(later) if later else now, own[spec.name], known,
                                     tuple(x for x in dict.fromkeys([*exclude, *_stored_exclusions(out, spec.name)])
                                           if x not in include)))
    return result


def run_update(args) -> int:
    root = gitlots.toplevel(Path(args.root).resolve())
    out = _check_out_inside(root, Path(args.out))
    _check_agent_options(args)
    windows = _windows(root, _lots(args, root), args.pattern, tuple(args.exclude_agent),
                       tuple(args.include_agent), out, args.base, by_time=bool(args.lots))
    if not windows:
        print("aucun lot à relever", file=sys.stderr)
        return 2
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
    for r in rows:
        for x in args.exclude_agent:
            if not any(r["_exclusions"].get(x, (0, 0))):
                raise ValueError(f"--exclude-agent {x} ne retire rien du lot {r['lot']} : exclusion refusée")
    code = 0
    kept = []
    for w, r in zip(windows, rows):
        warn = metrics.branch_warning(w, r)
        if warn:
            print(f"avertissement : {warn} ; ligne non écrite", file=sys.stderr)
            code = 1
            continue
        kept.append(r)
        for x, (tok, calls) in r["_exclusions"].items():
            if tok or calls:
                print(f"exclus du lot {w.name} : {x} ({tok} jetons, {calls} appel{'s' if calls > 1 else ''})", file=sys.stderr)
            else:
                print(f"avertissement : lot {w.name} : l'exclusion consignée {x} ne retire plus rien (abandonnée)", file=sys.stderr)
        if r["revues_classees"] < r["revues"]:
            print(f"avertissement : lot {w.name} : {r['revues_classees']} revue(s) chiffrée(s) sur {r['revues']} ; "
                  "les colonnes de défauts ne couvrent pas toutes les revues", file=sys.stderr)
    rows = kept
    if args.dry_run:
        sys.stdout.write(csvio.render(csvio.merge(csvio.read_rows(out), rows)))
    elif rows:
        csvio.update(out, rows)
        print(f"{out} : {len(rows)} lot(s) relevé(s), {len(corpus.mains)} session(s), {len(corpus.agents)} sous-agent(s) lus")
    return code


def main(argv=None) -> int:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    args = build_parser().parse_args(argv)
    try:
        return run_update(args)
    except (gitlots.GitError, csvio.CsvError, ValueError, OSError) as exc:
        print(f"erreur : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
