"""Construction du dossier portable (D37, workspace-e1.1.md § 5) : CA-81, CA-86.

    python tools/package/make_portable.py --version 0.0.0 --out dist-portable [--root .] [--allow-missing-data] [--no-zip]

Étapes (arrêt à la première erreur, code 1) :
  1. `cargo tree -e features -p pandora-app --locked` (fonctionnalités par défaut) : `tracy-client` doit être absent
     (ADR-0017 points 5 et 6). Contrôle positif : avec `--features profiling` il doit apparaître, sinon la détection est sans valeur.
  2. `cargo build -p pandora-app --bin pandora --release --locked` (jamais `--features profiling`).
  2b. (avant le build) `data/` complet : sources.json, bodies/, ephemeris/ présents, et `data/testmasses/full/` conforme au
     manifeste versionné `tools/data/manifests/testmasses-full.json` (objets, années, SHA-256 de l'index et de chaque `.bin`,
     via `data.tmdataset.verify_against_manifest`) ; absent ou différent : ÉCHEC, jamais de repli sur l'échantillon (ADR-0019 point 5).
  2c. (avant le build, après le contrôle tracy) partie de démo : `cargo run --release --locked -p pandora-sim-cli -- game demo
     --set full --out data/saves/demo-meteor-moon.pandora-save` (U4k, W-13). La commande relit et recharge la partie et compare
     les hachages D7 (code 1 sinon). Le résumé JSON `pandora-game-demo/1` est contrôlé contre le fichier (taille, SHA-256,
     jeu `full`, hachage D7) ; absence ou écart : ÉCHEC. Le fichier copié dans le paquet est recontrôlé (SHA-256).
  3. Copie de pandora.exe, data/, assets/ dans <out>/Pandora-<version>/ ; `user/` n'est PAS créé (premier lancement).
     Sous data/testmasses/ seul `full/` est copié (ni l'échantillon, ni full.tmp/, ni full.old/) ; le `full/` copié est
     revérifié contre le manifeste.
  4. Chaque fichier copié sous assets/ (hors LICENSES.md) a une entrée dans assets/LICENSES.md (CA-04).
  5. Contenu final : exactement pandora.exe, data/, assets/ ; aucun pandora-lab ni pandora-sim.
  6. Zip <out>/Pandora-<version>.zip (sauf --no-zip) ; empreinte SHA-256 de l'exécutable affichée.
"""
from __future__ import annotations

import fnmatch
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

if __package__ in (None, ""):  # exécution directe : tools/ dans le chemin pour `data.tmdataset`
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from data import tmdataset  # noqa: E402

EXE = "pandora.exe" if os.name == "nt" else "pandora"
ALLOWED_TOP = {EXE, "data", "assets"}
FORBIDDEN_NAMES = ("pandora-lab", "pandora-sim", "sim-cli")
TREE_CMD = ["cargo", "tree", "-e", "features", "-p", "pandora-app", "--locked"]
REQUIRED_DATA = ("sources.json", "bodies", "ephemeris")   # ADR-0004 : données initiales des 14 corps, éphémérides
TESTMASSES = ("data", "testmasses")
FULL_NAME = "full"
DEMO_SAVE = ("data", "saves", "demo-meteor-moon.pandora-save")   # = DEMO_GAME_PATH de app
DEMO_SCHEMA = "pandora-game-demo/1"
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+(-[0-9A-Za-z][0-9A-Za-z.-]*)?$")


def build_cmd(target_dir: Path) -> list[str]:
    return ["cargo", "build", "-p", "pandora-app", "--bin", "pandora", "--release", "--locked", "--target-dir", str(target_dir)]


class PackageError(Exception):
    pass


def _run(cmd: list[str], cwd: Path) -> str:
    cp = subprocess.run(cmd, cwd=str(cwd), capture_output=True, text=True, encoding="utf-8", errors="replace")
    if cp.returncode != 0:
        raise PackageError(f"{' '.join(cmd)}: code {cp.returncode}: {(cp.stdout + cp.stderr)[-400:]}")
    return cp.stdout


def check_no_tracy(root: Path, run: Callable[[list[str], Path], str] = _run) -> None:
    """tracy-client absent du build livré ; la détection est validée par un contrôle positif (--features profiling)."""
    if "tracy-client" in run(TREE_CMD, root):
        raise PackageError("tracy-client présent dans l'arbre de dépendances du build livré (ADR-0017 point 5)")
    if "tracy-client" not in run([*TREE_CMD, "--features", "profiling"], root):
        raise PackageError("contrôle positif en échec : tracy-client absent même avec --features profiling (détection invalide)")


def licensed_paths(lic_text: str) -> set[str]:
    """Lignes de tableau `| `chemin` | ... | licence |` dont la dernière colonne (licence) est non vide.

    Chemins depuis la racine du dépôt (`assets/textures/x.ktx2`), `*` permis dans un segment : convention de W1,
    la même que le contrôle ENF-14 `crates/lab/tests/enf14_licences.rs`."""
    out = set()
    for line in lic_text.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")] if line.lstrip().startswith("|") else []
        if len(cells) >= 2 and cells[0].startswith("`") and cells[0].endswith("`") and cells[-1]:
            out.add(cells[0].strip("`"))
    return out


def _matches(pattern: str, path: str) -> bool:
    """`*` ne franchit pas `/` (même règle que le contrôle ENF-14)."""
    pat, segs = pattern.split("/"), path.split("/")
    return len(pat) == len(segs) and all(fnmatch.fnmatchcase(s, p) for p, s in zip(pat, segs))


def missing_licenses(assets_dir: Path) -> list[str]:
    """Fichiers de assets/ sans ligne de tableau (chemin `assets/...` en `code`, séparateur /) avec licence non vide."""
    ok = licensed_paths((assets_dir / "LICENSES.md").read_text(encoding="utf-8"))
    rels = [p.relative_to(assets_dir).as_posix() for p in sorted(assets_dir.rglob("*")) if p.is_file()]
    return [r for r in rels if r != "LICENSES.md" and not any(_matches(o, "assets/" + r) for o in ok)]


def check_no_links(folder: Path) -> None:
    """Aucun lien symbolique ni jonction dans la source copiée (une copie pourrait sortir du dépôt)."""
    bad = [p.as_posix() for p in [folder, *folder.rglob("*")] if p.is_symlink() or p.is_junction()]
    if bad:
        raise PackageError(f"liens symboliques refusés: {bad[:5]}")


def check_exe_has_no_tracy(exe: Path) -> None:
    """Contrôle sur le binaire livré lui-même (en plus de cargo tree)."""
    if b"tracy" in exe.read_bytes().lower():
        raise PackageError("la chaîne « tracy » figure dans l'exécutable livré (ADR-0017 point 5)")


def verify_layout(folder: Path) -> None:
    extra = {p.name for p in folder.iterdir()} - ALLOWED_TOP
    if extra:
        raise PackageError(f"éléments hors dossier portable: {sorted(extra)}")
    if not (folder / EXE).is_file():
        raise PackageError(f"{EXE} absent")
    bad = [p.name for p in folder.rglob("*") if any(n in p.name for n in FORBIDDEN_NAMES)]
    if bad:
        raise PackageError(f"binaires de mesure dans le dossier portable: {bad}")


def verify_full_set(full: Path, manifest: Path) -> None:
    """`full/` présent et identique au manifeste versionné (empreintes) ; tout écart est une PackageError."""
    if not (full / "index.json").is_file():
        raise PackageError(f"jeu complet de masses-tests absent : {full / 'index.json'} (générer avec tools/data/, ADR-0019 ; "
                           "l'échantillon ne se livre pas)")
    try:
        tmdataset.verify_against_manifest(full, manifest)
    except tmdataset.DatasetError as exc:
        raise PackageError(f"jeu complet de masses-tests non conforme au manifeste {manifest.name} : {exc}") from exc


def check_data_content(data: Path) -> None:
    missing = [n for n in REQUIRED_DATA if not (data / n).exists()]
    if missing:
        raise PackageError(f"data/ incomplet, éléments absents : {missing}")


def _ignore_sample(root_data: Path) -> Callable[[str, list[str]], list[str]]:
    """Sous data/testmasses : tout sauf `full/` (échantillon, full.tmp, full.old, ...) reste dans le dépôt."""
    tm = (root_data / TESTMASSES[1]).resolve()

    def ignore(directory: str, names: list[str]) -> list[str]:
        return [n for n in names if n != FULL_NAME] if Path(directory).resolve() == tm else []
    return ignore


def demo_cmd(target_dir: Path, out: Path) -> list[str]:
    return ["cargo", "run", "--release", "--locked", "-p", "pandora-sim-cli", "--target-dir", str(target_dir), "--",
            "game", "demo", "--set", "full", "--out", str(out)]


def check_demo_game(save: Path, summary_text: str) -> str:
    """Résumé JSON de la CLI contre le fichier produit ; renvoie son SHA-256. Tout écart est une PackageError."""
    try:
        summary = json.loads(summary_text)
    except ValueError as exc:
        raise PackageError(f"partie de démo : résumé JSON illisible ({exc})") from exc
    if not isinstance(summary, dict) or summary.get("schema") != DEMO_SCHEMA:
        raise PackageError(f"partie de démo : schéma de résumé inattendu (attendu {DEMO_SCHEMA})")
    if not save.is_file():
        raise PackageError(f"partie de démo absente après génération : {save} (l'entrée « Démo » serait désactivée)")
    data = save.read_bytes()
    sha = hashlib.sha256(data).hexdigest()
    if summary.get("file_sha256") != sha or summary.get("bytes") != len(data):
        raise PackageError("partie de démo : taille ou SHA-256 du fichier différents du résumé de la CLI")
    if summary.get("test_mass_set") != FULL_NAME:
        raise PackageError(f"partie de démo : jeu de masses-tests {summary.get('test_mass_set')!r}, attendu 'full'")
    if not HEX64_RE.fullmatch(str(summary.get("state_hash", ""))):
        raise PackageError("partie de démo : hachage D7 absent ou mal formé dans le résumé")
    return sha


def generate_demo_game(root: Path, run: Callable[[list[str], Path], str]) -> None:
    """Étape 2c : génère la partie de démo dans data/saves/ de la source, la relit (code de sortie de la CLI, D7)."""
    save = root.joinpath(*DEMO_SAVE)
    save.unlink(missing_ok=True)   # jamais un fichier périmé : l'absence après génération doit rester détectable
    out = run(demo_cmd(root / "target", save), root)
    check_demo_game(save, out)


def make_portable(root: Path, out: Path, version: str, *, allow_missing_data: bool = False, zip_it: bool = True,
                  run: Callable[[list[str], Path], str] | None = None,
                  verify_full: Callable[[Path, Path], None] | None = None) -> Path:
    run = run or _run
    verify_full = verify_full or verify_full_set
    manifest = root / tmdataset.MANIFEST_PATH
    if not SEMVER_RE.fullmatch(version):
        raise PackageError(f"version invalide {version!r} (attendu X.Y.Z ou X.Y.Z-suffixe)")
    data, assets = root / "data", root / "assets"
    for protected in (assets, data):
        if out.resolve().is_relative_to(protected.resolve()):
            raise PackageError(f"--out sous {protected} refusé (la copie se copierait elle-même)")
    if not data.is_dir() and not allow_missing_data:
        raise PackageError(f"{data} absent (utiliser --allow-missing-data pour un dossier vide, squelette seulement)")
    if not (assets / "LICENSES.md").is_file():
        raise PackageError("assets/LICENSES.md absent")
    for d in (assets, data):
        if d.is_dir():
            check_no_links(d)
    if data.is_dir():   # sans --allow-missing-data absent, ceci est toujours vrai ; avec, le squelette n'est pas distribuable
        check_data_content(data)
        verify_full(data / TESTMASSES[1] / FULL_NAME, manifest)
    miss = missing_licenses(assets)
    if miss:
        raise PackageError(f"assets sans ligne de licence dans LICENSES.md (CA-04): {miss}")
    check_no_tracy(root, run)
    if data.is_dir():
        generate_demo_game(root, run)
    target = root / "target"
    run(build_cmd(target), root)
    built = target / "release" / EXE
    if not built.is_file():
        raise PackageError(f"exécutable introuvable après build: {built}")
    check_exe_has_no_tracy(built)
    skeleton = not data.is_dir()
    folder = out / (f"Pandora-{version}" + ("-squelette" if skeleton else ""))
    if folder.resolve().parent != out.resolve():
        raise PackageError(f"dossier de sortie hors de --out: {folder}")
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    shutil.copy2(built, folder / EXE)
    if data.is_dir():
        shutil.copytree(data, folder / "data", ignore=_ignore_sample(data))
        verify_full(folder / "data" / TESTMASSES[1] / FULL_NAME, manifest)   # ce qui est livré, pas seulement la source
        shipped = folder.joinpath(*DEMO_SAVE)
        if not shipped.is_file() or hashlib.sha256(shipped.read_bytes()).hexdigest() !=                 hashlib.sha256(root.joinpath(*DEMO_SAVE).read_bytes()).hexdigest():
            raise PackageError(f"partie de démo absente ou altérée dans le paquet : {shipped}")
    else:
        (folder / "data").mkdir()
    shutil.copytree(assets, folder / "assets")
    verify_layout(folder)
    if zip_it and not skeleton:   # un squelette (sans data/) n'est jamais distribuable
        shutil.make_archive(str(out / folder.name), "zip", root_dir=out, base_dir=folder.name)
    return folder


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--root", type=Path, default=Path("."))
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--version", required=True)
    p.add_argument("--allow-missing-data", action="store_true")
    p.add_argument("--no-zip", action="store_true")
    ns = p.parse_args(argv)
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    try:
        folder = make_portable(ns.root.resolve(), ns.out.resolve(), ns.version, allow_missing_data=ns.allow_missing_data,
                               zip_it=not ns.no_zip)
    except (PackageError, OSError) as exc:
        print(f"erreur: {exc}", file=sys.stderr)
        return 1
    files = sorted(q.relative_to(folder).as_posix() for q in folder.rglob("*") if q.is_file())
    if ns.allow_missing_data and folder.name.endswith("-squelette"):
        print("AVERTISSEMENT : data/ absent, dossier SQUELETTE (suffixe -squelette, pas de zip) : ne pas distribuer.", file=sys.stderr)
    print(f"dossier portable: {folder} ({len(files)} fichiers)")
    print(f"{EXE} sha256 {hashlib.sha256((folder / EXE).read_bytes()).hexdigest()}")
    print("tracy-client absent (cargo tree -e features), contrôle positif OK ; partie de démo générée et rechargée OK ; licences assets OK ; contenu conforme")
    return 0


if __name__ == "__main__":
    sys.exit(main())
