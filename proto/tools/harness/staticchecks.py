"""Contrôles statiques de déterminisme D1 à D3 (§ 2.4) et de sûreté `unsafe` (CA-03), CA-05.

rs  : .cargo/config.toml, Cargo.toml (profils), clippy.toml, sources de crates/sim et crates/procgen.
cpp : compile_commands.json (drapeaux), recherche de transcendantes dans sim/ et procgen/ (hors sim/det_math/).
Un commentaire `qa-allow-d3` sur la ligne exempte un appel (usage documenté dans le rapport).
"""
from __future__ import annotations

import json
import re
import tomllib
from pathlib import Path

from . import loc
from .results import FAIL, PASS, Check, verdict

ALLOW_MARK = "qa-allow-d3"
RS_D1_RE = re.compile(r"target-cpu|target-feature|fast-math|ffast-math|fp-contract|\+fma|llvm-args", re.I)
RS_D2_RE = re.compile(r"target-cpu\s*=\s*native|avx", re.I)
CLIPPY_REQUIRED = ("powf", "powi", "exp", "ln", "sin", "cos", "cbrt", "mul_add")
CLIPPY_EXTRA = ("tan", "exp2", "log10", "log2", "atan2", "hypot", "asin", "acos", "atan", "sinh", "cosh", "tanh", "exp_m1", "ln_1p")
RS_CALL_RE = re.compile(r"\.\s*(powf|powi|exp|exp2|ln|log10|log2|sin|cos|tan|asin|acos|atan|atan2|sinh|cosh|tanh|cbrt|hypot|mul_add)\s*\(")
CPP_FUNCS = ("pow", "exp", "exp2", "expm1", "log", "log2", "log10", "log1p", "sin", "cos", "tan", "asin", "acos", "atan",
             "atan2", "sinh", "cosh", "tanh", "cbrt", "hypot", "fma", "erf", "tgamma", "lgamma")
CPP_CALL_RE = re.compile(r"(?<![\w:.>])(?:(?:std|glm)::)?(" + "|".join(CPP_FUNCS) + r")\s*\(")
CPP_FMA_INTRINSIC_RE = re.compile(r"_mm\w*_f?n?m(?:add|sub)\w*")
CPP_FLAG_FAIL_RE = re.compile(r"/fp:fast|/fp:contract|-ffast-math|/clang:-ffast-math|-march=native|/arch:AVX|-mfma|/clang:-mfma|-mavx|/arch:AVX512",
                              re.I)


def _walk_strings(obj):
    if isinstance(obj, str):
        yield obj
    elif isinstance(obj, dict):
        for k, v in obj.items():
            yield str(k)
            yield from _walk_strings(v)
    elif isinstance(obj, list):
        for v in obj:
            yield from _walk_strings(v)


def _load_toml(path: Path) -> dict | None:
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except OSError:
        return None
    except tomllib.TOMLDecodeError as exc:
        return {"__error__": str(exc)}


def check_rs_flags(rs_root: str | Path) -> list[Check]:
    """D1 + D2 (rs): ni target-cpu ni target-feature (ni fast-math) dans .cargo/config.toml et profils de Cargo.toml."""
    root = Path(rs_root)
    docs = {rel: _load_toml(root / rel) for rel in (".cargo/config.toml", "Cargo.toml", "rust-toolchain.toml")}
    bad_d1, bad_d2, errors = [], [], []
    for rel, doc in docs.items():
        if doc is None:
            continue
        if "__error__" in doc:
            errors.append(f"{rel}: TOML invalide ({doc['__error__']})")
            continue
        for s in _walk_strings(doc):
            if RS_D1_RE.search(s):
                bad_d1.append(f"{rel}: {s}")
            if RS_D2_RE.search(s):
                bad_d2.append(f"{rel}: {s}")
    missing = [rel for rel in (".cargo/config.toml",) if docs[rel] is None]
    detail1 = "; ".join(errors + bad_d1) or ("; ".join(f"{m} absent (aucun drapeau)" for m in missing))
    return [Check("CA-05", "D1 (rs): pas de target-cpu / target-feature / fast-math", verdict(not bad_d1 and not errors),
                  f"{len(bad_d1)} occurrence(s)", "0", "D1", detail1),
            Check("CA-05", "D2 (rs): cible x86-64 de base, ni native ni AVX", verdict(not bad_d2 and not errors),
                  f"{len(bad_d2)} occurrence(s)", "0", "D2", "; ".join(bad_d2))]


def _clippy_disallowed(root: Path) -> set[str] | None:
    doc = _load_toml(root / "clippy.toml")
    if doc is None or "__error__" in doc:
        return None
    names = set()
    for e in doc.get("disallowed-methods", []):
        path = e if isinstance(e, str) else e.get("path", "")
        names.add(path.split("::")[-1] if "f64" in path or "f32" in path else "")
    return names - {""}


def _scan(files, rx, strip, allow: str | None = ALLOW_MARK):
    hits = []
    for p, rel in files:
        raw = p.read_text(encoding="utf-8", errors="replace")
        code = strip(raw)
        raw_lines = raw.splitlines()
        for i, ln in enumerate(code.splitlines()):
            for m in rx.finditer(ln):
                if allow and i < len(raw_lines) and allow in raw_lines[i]:
                    continue
                hits.append(f"{rel.as_posix()}:{i + 1}: {m.group(0).strip()}")
    return hits

FMA_GUARD_PREFIX = "fma_guard"


def check_rs_d3(rs_root: str | Path) -> list[Check]:
    root = Path(rs_root)
    names = _clippy_disallowed(root)
    if names is None:
        c1 = Check("CA-05", "D3 (rs): clippy.toml disallowed-methods", FAIL, "clippy.toml absent ou invalide", "", "D3")
    else:
        miss = [n for n in CLIPPY_REQUIRED if n not in names]
        extra = [n for n in CLIPPY_EXTRA if n not in names]
        c1 = Check("CA-05", "D3 (rs): clippy.toml interdit f64::{powf, powi, exp, ln, sin, cos, cbrt, mul_add}", verdict(not miss),
                   "complet" if not miss else f"manquants {miss}", "8 méthodes", "D3",
                   f"non interdites (recommandé): {extra}" if extra else "")
    files = []
    for crate in ("sim", "procgen"):
        d = root / "crates" / crate
        if d.is_dir():
            files += [(p, p.relative_to(root)) for p, _ in loc._iter_files(d, set()) if p.suffix == ".rs"]
    files = [f for f in files if not f[0].name.startswith(FMA_GUARD_PREFIX)]  # le test « garde FMA » (D1) appelle mul_add exprès
    hits = _scan(files, RS_CALL_RE, loc.strip_rust_noise)
    c2 = Check("CA-05", "D3 (rs): aucun appel transcendant / FMA en forme de méthode dans sim et procgen",
               verdict(not hits and bool(files)), f"{len(hits)} appel(s)" if files else "aucun fichier crates/sim|procgen", "0",
               "D3", "; ".join(hits[:8]))
    return [c1, c2]


def check_rs_unsafe(rs_root: str | Path) -> list[Check]:
    """CA-03 (rs): forbid(unsafe_code) dans tous les crates sauf render ; `unsafe` seulement dans hal_trap.rs."""
    root = Path(rs_root)
    missing = []
    crates = sorted(p for p in (root / "crates").glob("*") if p.is_dir()) if (root / "crates").is_dir() else []
    for c in crates:
        if c.name == "render":
            continue
        for rel in ("src/lib.rs", "src/main.rs"):
            f = c / rel
            if f.exists() and not re.search(r"#!\[forbid\(unsafe_code\)\]", f.read_text(encoding="utf-8", errors="replace")):
                missing.append(f"{c.name}/{rel}")
        for f in sorted((c / "src" / "bin").glob("*.rs")) if (c / "src" / "bin").is_dir() else []:
            if not re.search(r"#!\[forbid\(unsafe_code\)\]", f.read_text(encoding="utf-8", errors="replace")):
                missing.append(f"{c.name}/src/bin/{f.name}")
    uns = loc.count_unsafe_rs(root)
    outside = [f for f in uns["perFile"] if not f.endswith("hal_trap.rs")]
    return [Check("CA-03", "rs: #![forbid(unsafe_code)] dans tous les crates sauf render", verdict(bool(crates) and not missing),
                  f"{len(missing)} manquant(s)" if crates else "aucun crate", "0 manquant", detail="; ".join(missing)),
            Check("CA-03", "rs: `unsafe` seulement dans hal_trap.rs", verdict(not outside),
                  f"{uns['total']} ligne(s), {len(outside)} fichier(s) hors hal_trap.rs", "0 hors hal_trap.rs",
                  detail="; ".join(outside[:6]))]


def check_cpp_flags(compile_commands: str | Path, sources_filter: tuple[str, ...] = ("vcpkg_installed", "_deps")) -> list[Check]:
    """D1 + D2 (cpp), lus dans compile_commands.json: /fp:precise présent (dernier /fp: gagnant), ni /fp:fast, /fp:contract, /arch:AVX*."""
    try:
        entries = json.loads(Path(compile_commands).read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return [Check("CA-05", "D1/D2 (cpp): compile_commands.json", FAIL, "", "", "D1", f"illisible: {exc}")]
    n = 0
    no_precise, bad = [], []
    for e in entries:
        f = e.get("file", "").replace("\\", "/")
        if any(s in f for s in sources_filter) or not re.search(r"\.(cpp|cc|cxx|c)$", f, re.I):
            continue
        cmd = e.get("command") or " ".join(e.get("arguments", []))
        n += 1
        fp = re.findall(r"[/-]fp:(\w+)", cmd)
        if not fp or fp[-1] != "precise":
            no_precise.append(f"{Path(f).name}: /fp:{fp[-1] if fp else '(absent)'}")
        for m in CPP_FLAG_FAIL_RE.finditer(cmd):
            bad.append(f"{Path(f).name}: {m.group(0)}")
    if n == 0:
        return [Check("CA-05", "D1/D2 (cpp): compile_commands.json", FAIL, "aucune unité de compilation", "", "D1")]
    return [Check("CA-05", "D1 (cpp): /fp:precise partout, ni /fp:fast ni /fp:contract", verdict(not no_precise and not [b for b in bad if "fp" in b.lower() or "fast" in b.lower()]),
                  f"{n} unités, {len(no_precise)} sans /fp:precise", "0", "D1", "; ".join((no_precise + bad)[:8])),
            Check("CA-05", "D2 (cpp): pas d'/arch:AVX*, de -march=native ni de -mfma", verdict(not [b for b in bad if "avx" in b.lower() or "native" in b.lower() or "fma" in b.lower()]),
                  f"{n} unités", "0", "D2", "; ".join(b for b in bad if "avx" in b.lower() or "native" in b.lower() or "fma" in b.lower())[:300])]


def strip_cpp_noise(text: str) -> str:
    text = re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S)
    text = re.sub(r"//[^\n]*", "", text)
    return _STR.sub('""', text)


_STR = re.compile(r'"(?:\\.|[^"\\\n])*"')


def check_cpp_d3(cpp_root: str | Path) -> Check:
    root = Path(cpp_root)
    files = []
    for mod in ("sim", "procgen"):
        d = root / mod
        if d.is_dir():
            files += [(p, p.relative_to(root)) for p, rel in loc._iter_files(d, set())
                      if p.suffix.lower() in (".cpp", ".cc", ".cxx", ".h", ".hpp", ".hxx", ".inl")
                      and "det_math" not in p.relative_to(root).parts]
    files = [f for f in files if not f[0].name.startswith(FMA_GUARD_PREFIX)]  # idem rs
    hits = _scan(files, CPP_CALL_RE, strip_cpp_noise) + _scan(files, CPP_FMA_INTRINSIC_RE, strip_cpp_noise)
    return Check("CA-05", "D3 (cpp): aucune transcendante ni fma hors sim/det_math/ (sim/, procgen/)",
                 verdict(not hits and bool(files)), f"{len(hits)} appel(s)" if files else "aucun fichier sim|procgen", "0", "D3",
                 "; ".join(hits[:8]))
