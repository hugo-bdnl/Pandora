"""Chemins et utilitaires communs aux tests du harnais."""
import json
import shutil
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIX = HERE / "fixtures"
FAKE_APP = [sys.executable, str(HERE / "fake_app.py")]


def out_dir(frames_edit=None, run_edit=None) -> Path:
    """Copie des fixtures dans un dossier temporaire ; `frames_edit(lines)` et `run_edit(dict)` les altèrent."""
    d = Path(tempfile.mkdtemp(prefix="harness-test-"))
    lines = (FIX / "frames_ok.csv").read_text(encoding="utf-8").splitlines()
    if frames_edit:
        lines = frames_edit(lines)
    (d / "frames.csv").write_text("\n".join(lines) + "\n", encoding="utf-8")
    run = json.loads((FIX / "run_ok.json").read_text(encoding="utf-8"))
    if run_edit:
        run_edit(run)
    (d / "run.json").write_text(json.dumps(run), encoding="utf-8")
    return d


def rm(d: Path) -> None:
    shutil.rmtree(d, ignore_errors=True)


def set_col(lines, col, fn):
    """Remplace la colonne `col` de chaque ligne de données par fn(index_ligne, valeur_texte)."""
    head = lines[0].split(",")
    k = head.index(col)
    out = [lines[0]]
    for i, ln in enumerate(lines[1:]):
        c = ln.split(",")
        c[k] = str(fn(i, c[k]))
        out.append(",".join(c))
    return out
