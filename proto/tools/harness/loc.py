"""Comptage de lignes (identique pour les deux langages), dépendances, lignes `unsafe` (spec § 6.1, CA-32)."""
from __future__ import annotations

import re
from pathlib import Path

LANG_BY_EXT = {
    ".rs": "rust",
    ".cpp": "cpp", ".cc": "cpp", ".cxx": "cpp", ".c": "cpp", ".h": "cpp", ".hpp": "cpp", ".hxx": "cpp", ".inl": "cpp",
    ".ixx": "cpp",
    ".wgsl": "shader", ".glsl": "shader", ".vert": "shader", ".frag": "shader", ".comp": "shader", ".geom": "shader",
    ".tesc": "shader", ".tese": "shader",
    ".cmake": "build", ".toml": "build", ".json": "build",
}
SPECIAL_NAMES = {"CMakeLists.txt": "build", "x.cmd": "build"}
EXCLUDED_DIRS = {"target", "build", "vcpkg_installed", ".git", "node_modules", ".vs", "out", "__pycache__"}
THIRD_PARTY_HINTS = ("third_party", "thirdparty", "vendor", "musl")
HELPER_PORT_RE = re.compile(r"^vcpkg-")


def _iter_files(root: Path, extra_excluded: set[str]):
    for p in sorted(root.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(root)
        if any(part in EXCLUDED_DIRS or part in extra_excluded for part in rel.parts[:-1]):
            continue
        yield p, rel


def _is_test(rel: Path) -> bool:
    n = rel.name.lower()
    return any(part.lower() in ("tests", "test") for part in rel.parts[:-1]) or n.startswith("test_") or \
        n.endswith("_test.rs") or n.endswith("_test.cpp") or n.endswith(".test.cpp")


def _is_third_party(rel: Path) -> bool:
    return any(h in part.lower() for part in rel.parts[:-1] for h in THIRD_PARTY_HINTS)


def count_loc(root: str | Path, extra_excluded: set[str] | None = None) -> dict:
    """Lignes non vides (commentaires compris) par langage ; ventilation produit / tests / code tiers.

    Même script, mêmes règles pour rs et cpp. Les fichiers sous build/target/vcpkg_installed sont exclus.
    Lock-files, README, .md non comptés. `build` = CMake/TOML/JSON de configuration (informatif, hors total de code).
    """
    root = Path(root)
    out: dict = {"byLanguage": {}, "byClass": {"product": 0, "tests": 0, "thirdParty": 0}, "files": 0}
    for p, rel in _iter_files(root, extra_excluded or set()):
        lang = SPECIAL_NAMES.get(p.name) or LANG_BY_EXT.get(p.suffix.lower())
        if lang is None or p.name in ("Cargo.lock", "compile_commands.json") or p.name.startswith("vcpkg-lock"):
            continue
        try:
            n = sum(1 for ln in p.read_text(encoding="utf-8", errors="replace").splitlines() if ln.strip())
        except OSError:
            continue
        out["files"] += 1
        out["byLanguage"][lang] = out["byLanguage"].get(lang, 0) + n
        if lang == "build":
            continue
        cls = "thirdParty" if _is_third_party(rel) else "tests" if _is_test(rel) else "product"
        out["byClass"][cls] += n
    out["codeTotal"] = sum(v for k, v in out["byLanguage"].items() if k != "build")
    return out


_UNSAFE_RE = re.compile(r"\bunsafe\b")
_STR_RE = re.compile(r'"(?:\\.|[^"\\])*"')


def strip_rust_noise(text: str) -> str:
    """Retire commentaires (ligne, bloc imbriqué) et littéraux de chaîne, en conservant les retours à la ligne."""
    out, i, n, depth = [], 0, len(text), 0
    while i < n:
        two = text[i:i + 2]
        if depth:
            if two == "/*":
                depth += 1
                i += 2
            elif two == "*/":
                depth -= 1
                i += 2
            else:
                out.append("\n" if text[i] == "\n" else "")
                i += 1
        elif two == "//":
            while i < n and text[i] != "\n":
                i += 1
        elif two == "/*":
            depth = 1
            i += 2
        elif text[i] == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append("\n" * text[i:j + 1].count("\n"))
            i = j + 1
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def count_unsafe_rs(root: str | Path) -> dict:
    """Lignes contenant le mot-clé `unsafe` (hors commentaires et chaînes), par fichier."""
    per_file: dict[str, int] = {}
    for p, rel in _iter_files(Path(root), set()):
        if p.suffix != ".rs":
            continue
        code = strip_rust_noise(p.read_text(encoding="utf-8", errors="replace"))
        n = sum(1 for ln in code.splitlines() if _UNSAFE_RE.search(ln))
        if n:
            per_file[rel.as_posix()] = n
    return {"total": sum(per_file.values()), "perFile": per_file}


def count_deps_rs(cargo_tree_text: str) -> dict:
    """`cargo tree --workspace -e normal --prefix none` dédoublonné. Les crates du workspace (chemin local) sont comptées à part."""
    seen: dict[str, bool] = {}
    for ln in cargo_tree_text.splitlines():
        ln = ln.strip().replace("(*)", "").replace("(proc-macro)", "").strip()
        m = re.match(r"^(\S+) v(\S+)(?: \((.*)\))?$", ln)
        if not m:
            continue
        key = f"{m.group(1)} {m.group(2)}"
        where = m.group(3) or ""
        local = bool(where) and "://" not in where  # chemin local ; les sources registre / git portent une URL
        seen[key] = seen.get(key, False) or local
    external = [k for k, v in seen.items() if not v]
    return {"external": len(external), "workspaceCrates": len(seen) - len(external), "names": sorted(external)}


def count_ports_vcpkg(vcpkg_installed: str | Path) -> dict:
    """Ports installés: fichiers `<port>_<version>_<triplet>.list` de vcpkg_installed/vcpkg/info."""
    info = Path(vcpkg_installed) / "vcpkg" / "info"
    names = sorted({f.name.split("_")[0] for f in info.glob("*.list")}) if info.is_dir() else []
    helpers = [n for n in names if HELPER_PORT_RE.match(n)]
    return {"ports": len(names), "withoutHelperPorts": len(names) - len(helpers), "names": names, "helperPorts": helpers}


def binary_sizes(directory: str | Path, patterns: tuple[str, ...] = ("*.exe", "*.dll"), recursive: bool = False) -> dict:
    """Taille des exécutables et DLL ; `recursive` (cpp: un dossier par cible) ignore CMakeFiles et les exécutables de tests."""
    sizes = {}
    for pat in patterns:
        for p in (Path(directory).rglob(pat) if recursive else Path(directory).glob(pat)):
            if recursive and ("CMakeFiles" in p.parts or "test" in p.name.lower()):
                continue
            sizes[p.name] = p.stat().st_size
    return {"files": sizes, "totalBytes": sum(sizes.values())}
