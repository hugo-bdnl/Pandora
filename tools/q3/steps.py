"""Étapes de la campagne Q3. Chaque étape rend un `StepOutput` (contrôles + valeurs) et n'écrit que sous `cfg.raw(étape)`.

Les contrôles portent le CA qu'ils servent (`harness.results.Check.ca`) ; la synthèse (`summary.py`) en tire un verdict par CA.
Une étape qui échoue (exception, programme absent) rend un contrôle FAIL au lieu d'interrompre la campagne.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time
from dataclasses import dataclass, field, replace
from pathlib import Path

from harness import analysis, apprun, contracts
from harness.errors import HarnessError
from harness.results import ALERT, FAIL, INFO, PASS, Check, verdict
from harness.stats import median

from . import envinfo, gestures, procs, product
from .config import BENCH_SCENE, BENCH_THREADS, Config

NEXTEST_BASE = ["cargo", "nextest", "run", "-p", "pandora-world", "--release", "--locked"]
J12_FILTER = "test(j12_)"
FUZZ_FILTER = "test(u4_host_load_fuzz_ten_minutes)"
FUZZ_SEED = "3"                       # graine de la campagne U4g (measurements/u4/README.md)
SIZE_LIMIT_BYTES = 32_000_000         # EF-31b (3), `SIZE_LIMIT_BYTES` de u4_game_resume_more.rs
LOAD_LIMIT_S = 2.0                    # EF-31b (3)
PRESENTER_LIMIT_MS = 1000.0           # ENF-19, plan U4 § 6.2
LOAD_FUZZ_LIMIT_MS = 10_000.0         # plan U4 § 6.2 : aucun chargement > 10 s


@dataclass
class StepOutput:
    checks: list[Check] = field(default_factory=list)
    perf: dict = field(default_factory=dict)
    abort: str = ""     # non vide : la campagne s'arrête après cette étape (passe invalide : geste raté), la raison est affichée et consignée


@dataclass
class Context:
    """État partagé entre étapes : le run.json de la sonde et le verdict de la sonde."""

    probe_run: dict | None = None
    probe_ok: bool = False
    build_ok: dict[str, bool] = field(default_factory=dict)


def fail(ca: str, name: str, detail: str, measured: str = "", threshold: str = "") -> Check:
    return Check(ca, name, FAIL, measured, threshold, detail=detail)


# --------------------------------------------------------------------------------------------------------------------
# build
# --------------------------------------------------------------------------------------------------------------------
def build_commands(cfg: Config) -> list[tuple[str, list[str]]]:
    """(nom, commande) : binaires `lab` et `sim`, binaires de test d'U4 (sans les lancer), produit avec profilage (Tracy)."""
    cmds = [("lab-sim", ["cargo", "build", "--release", "--locked", "-p", "pandora-lab", "-p", "pandora-sim-cli"]),
            ("u4-tests", [*NEXTEST_BASE, "--no-run"])]
    if cfg.selected("ca80-tracy"):
        cmds.append(("profiling", ["cargo", "build", "--release", "--locked", "-p", "pandora-app", "--bin", "pandora",
                                   "--features", "profiling", "--target-dir", str(cfg.root / "target" / "q3-profiling")]))
    return cmds


def step_build(cfg: Config, ctx: Context) -> StepOutput:
    out = StepOutput()
    for name, cmd in build_commands(cfg):
        res = procs.run_logged(cmd, cfg.raw("build") / f"{name}.log", cfg.root, timeout_s=3600)
        ctx.build_ok[name] = res.returncode == 0
        out.checks.append(Check("Q3-build", f"cargo {name}", verdict(res.returncode == 0), f"code {res.returncode}, {res.elapsed_s:.0f} s",
                                "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:]))
        out.perf[f"build_{name}_s"] = round(res.elapsed_s, 1)
    return out


# --------------------------------------------------------------------------------------------------------------------
# sonde du dossier portable
# --------------------------------------------------------------------------------------------------------------------
def portable_command(cfg: Config) -> list[str]:
    """Reconstruit le dossier portable (D37) depuis l'arbre courant : `--out` est le dossier PARENT, le dossier produit s'appelle
    Pandora-<version>."""
    return [sys.executable, str(cfg.root / "tools" / "package" / "make_portable.py"), "--root", str(cfg.root), "--version",
            cfg.portable.name.removeprefix("Pandora-"), "--out", str(cfg.portable.parent), "--no-zip"]


def step_portable(cfg: Config, ctx: Context) -> StepOutput:
    """Construit le dossier portable du commit mesuré (release sans profilage, données et assets), pour que CA-81 et la
    scène de référence mesurent la forme distribuée À CE COMMIT (le dossier existant peut dater d'un autre commit ou d'un arbre modifié)."""
    ca = "Q3-portable"
    if not cfg.portable.name.startswith("Pandora-"):
        return StepOutput([fail(ca, "nom du dossier portable", f"{cfg.portable.name} : doit s'appeler Pandora-<version> (make_portable.py)")])
    res = procs.run_logged(portable_command(cfg), cfg.raw("portable") / "make_portable.log", cfg.root, timeout_s=3600)
    ok = res.returncode == 0 and cfg.portable_exe.is_file()
    return StepOutput([Check(ca, "make_portable.py", verdict(ok), f"code {res.returncode}, {res.elapsed_s:.0f} s", "code 0 et pandora.exe présent",
                             detail="" if ok else res.text.strip()[-300:])], {"portable_s": round(res.elapsed_s, 1)})


def probe_script() -> str:
    return "wait:2500"


def commit_equivalence(root: Path, exe_commit: str, head: str, strict: bool = True) -> Check:
    """Le dossier portable doit venir du code du commit mesuré : même commit, ou aucun fichier de code ou de données différent.
    `strict` faux (mesures non officielles) : un écart est un ALERT, la mesure continue."""
    ca = "Q3-portable"
    fail = lambda ca, name, detail, measured="", threshold="": Check(  # noqa: E731
        ca, name, FAIL if strict else ALERT, measured, threshold, detail=detail + ("" if strict else " (toléré : mesure non officielle)"))
    if exe_commit.endswith("-dirty"):
        return fail(ca, "commit embarqué du dossier portable", "construit sur un arbre modifié : reconstruire (étape portable)",
                    exe_commit, f"{head} propre")
    if exe_commit == head:
        return Check(ca, "commit embarqué du dossier portable", PASS, exe_commit[:12], f"= {head[:12]}")
    diff = envinfo.code_changed_between(root, exe_commit, head)
    if diff is None:
        return fail(ca, "commit embarqué du dossier portable", "commit introuvable dans ce dépôt : reconstruire", exe_commit[:12], head[:12])
    if diff:
        return fail(ca, "commit embarqué du dossier portable", f"code ou données modifiés depuis ce commit ({len(diff)} fichiers, "
                    f"dont {diff[0]}) : reconstruire le dossier portable", exe_commit[:12], head[:12])
    return Check(ca, "commit embarqué du dossier portable", PASS, f"{exe_commit[:12]} (HEAD {head[:12]})",
                 "code et données identiques à HEAD", detail="seuls des fichiers hors crates/, data/, assets/, Cargo.* diffèrent")


def step_probe(cfg: Config, ctx: Context, head: str) -> StepOutput:
    out = StepOutput()
    exe = cfg.portable_exe
    if not exe.is_file():
        out.checks.append(fail("Q3-portable", "pandora.exe du dossier portable", f"absent : {exe}"))
        return out
    needed = [cfg.portable / "data" / "testmasses" / "full" / "index.json", cfg.portable / "assets"]
    missing = [str(p) for p in needed if not p.exists()]
    if missing:
        out.checks.append(fail("Q3-portable", "contenu du dossier portable", f"absent : {', '.join(missing)}"))
        return out
    rd = cfg.raw("probe")
    run = procs.run_product_pass(exe, [], rd, probe_script(), timeout_s=120)
    out.checks += product.process_checks("Q3-portable", "sonde", run)
    try:
        ctx.probe_run = contracts.validate_run_json(json.loads((rd / "run.json").read_text(encoding="utf-8")))
    except (OSError, ValueError, contracts.ContractViolation) as exc:
        out.checks.append(fail("Q3-portable", "run.json de la sonde", str(exc)))
        return out
    r = ctx.probe_run
    out.checks.append(commit_equivalence(cfg.root, r["gitCommit"], head, strict=cfg.official))
    out.checks.append(Check("Q3-portable", "pandora.exe (SHA-256)", INFO, procs.sha256_file(exe)[:16] + "...", "consigné"))
    out.checks.append(Check("Q3-portable", "GPU, pilote, écran", INFO,
                            f"{_label(r['adapter'], 'name')} ; {_label(r['driver'], 'info')} ; "
                            f"{r.get('displayRefreshHz', '?')} Hz ; {r['resolution'][0]}x{r['resolution'][1]}", "consigné"))
    out.perf["probe"] = {k: r.get(k) for k in ("gitCommit", "adapter", "driver", "displayRefreshHz", "resolution", "testMassSet")}
    ctx.probe_ok = all(c.status != FAIL for c in out.checks)
    return out


def _label(value: object, key: str) -> str:
    return str(value.get(key, value)) if isinstance(value, dict) else str(value)


def need_probe(ctx: Context, ca: str) -> Check | None:
    return None if ctx.probe_ok else fail(ca, "sonde du dossier portable", "sonde absente ou en échec : étape non jouée")


# --------------------------------------------------------------------------------------------------------------------
# CA-81 démarrage
# --------------------------------------------------------------------------------------------------------------------
def step_startup(cfg: Config, ctx: Context) -> StepOutput:
    out = StepOutput()
    if (c := need_probe(ctx, "CA-81")) is not None:
        return StepOutput([c])
    durs: list[float] = []
    for i in range(cfg.startup_reps):
        r = apprun.launch([str(cfg.portable_exe)], [], timeout_s=120, stop_after_first_frame=True)
        if r.startup_s is None:
            out.checks.append(fail("CA-81", f"essai {i + 1}", "PANDORA_FIRST_FRAME jamais reçu : " + r.stderr.strip()[-200:]))
            return out
        durs.append(r.startup_s)
        if i + 1 < cfg.startup_reps:
            procs.rest(cfg.rest_s)
    out.checks.append(apprun.check_startup(durs))
    out.checks.append(analysis.check_test_mass_set(ctx.probe_run, "CA-81", "ENF-03"))
    out.checks.append(Check("CA-81", "essais (consignés, un seul à froid au mieux)", INFO, ", ".join(f"{d:.2f}" for d in durs) + " s",
                            "consigné", detail="mesure à chaud (cache disque) ; démarrage à froid : voir PROTOCOLE.md (facultatif)"))
    out.perf["startupS"] = durs
    return out


# --------------------------------------------------------------------------------------------------------------------
# passes pilotées du produit : CA-80, 84, 85 (fluidité), CA-82 (mémoire), Tracy
# --------------------------------------------------------------------------------------------------------------------
def pass_timeout_s(cfg: Config) -> float:
    return gestures.expected_duration_s(cfg.timing) + 150.0   # sans saut (scène de charge) le script est plus court : marge conservée


def run_passes(cfg: Config, step: str, exe: Path, n: int, extra: list[str], sample_memory: bool, shot: bool,
               out_checks: list[Check], ca_for_proc: str, jump: bool = True, abort: list[str] | None = None) -> list[Path]:
    """Joue `n` passes (repos entre chacune) ; rend les dossiers de sortie des passes menées au bout.
    `abort` (liste de sortie) : si la passe qui vient de finir n'a pas le cran 1 an/s actif (geste raté), les passes suivantes ne sont PAS
    jouées (elles échoueraient pareil : 1 h 20 pour rien) et la raison est ajoutée à `abort`."""
    dirs = []
    for k in range(1, n + 1):
        d = cfg.raw(step) / f"pass-{k}"
        script = gestures.reference_scene_script(cfg.timing, str(d / "warmup.png") if shot else None, jump)
        d.mkdir(parents=True, exist_ok=True)
        print(f"  {step} passe {k}/{n}", flush=True)
        try:
            run = procs.run_product_pass(exe, extra, d, script, timeout_s=pass_timeout_s(cfg), sample_memory=sample_memory)
        except HarnessError as exc:
            out_checks.append(fail(ca_for_proc, f"[passe {k}] exécution", str(exc)))
            continue
        out_checks += product.process_checks(ca_for_proc, f"passe {k}", run)
        if sample_memory:
            out_checks += [replace(c, name=f"[passe {k}] {c.name}") for c in apprun.check_memory(
                run.memory, wall_s=run.wall_s, min_samples=60 if cfg.official else 3, min_wall_s=60.0 if cfg.official else 5.0)]
        dirs.append(d)
        if abort is not None and (reason := pass_not_valid(cfg, d, f"passe {k}")):
            abort.append(f"{step} passe {k}/{n} : {reason}")
            print(f"  {step} : {reason} ; passes suivantes non jouées, campagne arrêtée", flush=True)
            break
        if k < n:
            procs.rest(cfg.rest_s)
    return dirs


def pass_not_valid(cfg: Config, d: Path, label: str) -> str:
    """Raison pour laquelle la passe pilotée `d` est invalide (cran 1 an/s non actif), chaîne vide si elle est valide ou illisible
    (une sortie illisible est un FAIL de l'analyse, pas un arrêt)."""
    try:
        p = product.analyze_pass(d, label, cfg.warmup_s, cfg.cran_warmup_s)
    except (contracts.ContractViolation, HarnessError):
        return ""
    if product.cran_active(p):
        return ""
    return ("cran 1 an/s non actif (horloge à " + f"{p.years_per_s * product.JULIAN_YEAR_S:.3g} s/s" + ", aucun changement de vitesse vu)"
            if p.cran_wall_s is None else "cran 1 an/s non actif (horloge à " + f"{p.years_per_s * product.JULIAN_YEAR_S:.3g} s/s dans la fenêtre)")


def analyze_dirs(dirs: list[Path], cfg: Config, out: StepOutput, ca: str, scene: bool = False) -> list[product.PassResult]:
    """`scene` : passes pilotées (clic sur le cran 1 an/s) : la fenêtre commence aussi `cfg.cran_warmup_s` après le changement de vitesse."""
    results = []
    for i, d in enumerate(dirs, start=1):
        try:
            results.append(product.analyze_pass(d, f"passe {i}", cfg.warmup_s, cfg.cran_warmup_s if scene else None))
        except (contracts.ContractViolation, HarnessError) as exc:
            out.checks.append(fail(ca, f"[passe {i}] frames.csv / run.json", str(exc)))
    return results


def step_scene(cfg: Config, ctx: Context, step: str = "ca80-scene") -> StepOutput:
    """CA-80, CA-84 (produit), et CA-85 produit (décades 8 à 16, INFO seulement) sur le dossier portable : mêmes passes, sans échantillonnage."""
    if (c := need_probe(ctx, "CA-80")) is not None:
        return StepOutput([c])
    out = StepOutput()
    stop: list[str] = []
    dirs = run_passes(cfg, step, cfg.portable_exe, cfg.scene_passes, [], False, True, out.checks, "CA-80", abort=stop)
    out.abort = "; ".join(stop)
    passes = analyze_dirs(dirs, cfg, out, "CA-80", scene=True)
    if not passes:
        out.checks.append(fail("CA-80", "passes analysables", "aucune passe exploitable"))
        return out
    out.checks += product.cran_checks(["CA-80", "CA-84"], passes)      # CA-84 (CPU actif du produit) est mesuré sur les mêmes passes
    out.checks += product.stability_checks("CA-80", passes, expect_profiling=False)
    out.checks += product.ca80_checks(passes, min_passes=cfg.scene_passes, min_window_s=cfg.min_window_s)
    out.checks += product.ca84_product_checks(passes)
    out.checks += product.ca85_product_info(passes, product.PRODUCT_DECADE_LOW, product.PRODUCT_DECADE_HIGH)   # INFO : CA-85 = `path` seul
    out.perf["passes"] = [{"label": p.label, **p.stats, "yearsPerS": p.years_per_s, "longFrames": p.long_frames} for p in passes]
    return out


def step_memory(cfg: Config, ctx: Context, step: str = "ca82-memory") -> StepOutput:
    """CA-82 : passes séparées de celles de fluidité (l'échantillonneur lance `typeperf` chaque seconde)."""
    if (c := need_probe(ctx, "CA-82")) is not None:
        return StepOutput([c])
    out = StepOutput()
    stop: list[str] = []
    dirs = run_passes(cfg, step, cfg.portable_exe, cfg.memory_passes, [], True, False, out.checks, "CA-82", abort=stop)
    out.abort = "; ".join(stop)
    # Les images de ces passes servent ici à une seule chose : prouver que la scène a tourné à 1 an/s (une mémoire mesurée à 1 s/s est sans valeur).
    passes = analyze_dirs(dirs, cfg, out, "CA-82", scene=True)
    if passes:
        out.checks += product.cran_checks(["CA-82"], passes)
    return out


def tracy_capture_cmd(trace: Path, seconds: int) -> list[str] | None:
    tool = envinfo.find_tool("tracy-capture")
    return None if tool is None else [tool, "-o", str(trace), "-f", "-s", str(seconds)]


def step_tracy(cfg: Config, ctx: Context, head: str, step: str = "ca80-tracy", scene_step: str = "ca80-scene") -> StepOutput:
    """CA-80 (ADR-0017 point 6) : même scène sur le build `profiling`, trace Tracy conservée, fps avec profilage consigné."""
    out = StepOutput()
    if not cfg.profiling_exe.is_file():
        return StepOutput([fail("CA-80", "build profiling pour Tracy", f"absent : {cfg.profiling_exe} (étape build sautée ou en échec)")])
    d = cfg.raw(step)
    stop: list[str] = []
    trace = d / "scene.tracy"
    cmd = tracy_capture_cmd(trace, int(pass_timeout_s(cfg)))
    if cmd is None:
        return StepOutput([fail("CA-80", "tracy-capture", "introuvable dans le PATH")])
    d.mkdir(parents=True, exist_ok=True)
    with open(d / "tracy-capture.log", "w", encoding="utf-8") as log:
        capture = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT)
        try:
            time.sleep(2.0)
            dirs = run_passes(cfg, step, cfg.profiling_exe, 1, ["--root", str(cfg.root)], False, False, out.checks, "CA-80", abort=stop)
        finally:
            try:
                capture.wait(timeout=60)
            except subprocess.TimeoutExpired:
                capture.terminate()
                capture.wait(timeout=30)
    size = trace.stat().st_size if trace.is_file() else 0
    out.checks.append(Check("CA-80", "trace Tracy conservée", verdict(size > 0), f"{size / 1e6:.1f} Mo", "> 0",
                            detail=str(trace.relative_to(cfg.out)) if size else "tracy-capture n'a rien écrit"))
    out.abort = "; ".join(stop)
    passes = analyze_dirs(dirs, cfg, out, "CA-80", scene=True)
    if passes:
        out.checks += [replace(c, name="[tracy] " + c.name) for c in product.cran_checks(["CA-80"], passes)]
    for p in passes:
        out.checks += [replace(c, name="[tracy] " + c.name) for c in product.stability_checks("CA-80", [p], expect_profiling=True)
                       if "jeu de masses-tests" in c.name or "profiling" in c.name or "dirty" in c.name]
        got = p.run["gitCommit"].removesuffix("-dirty")
        out.checks.append(Check("CA-80", "[tracy] commit du binaire profiling", verdict(got == head), got[:12], f"= HEAD {head[:12]}",
                                detail="binaire obsolète : relancer sans --skip build" if got != head else ""))
        out.checks.append(replace(product.long_frames_check("CA-80", [p]), name="[tracy] frames > 25 ms"))
        out.checks.append(Check("CA-80", "[tracy] fps médian avec profilage (consigné)", INFO,
                                f"{p.stats['fpsMedian']:.1f} (sans profilage : {fps_without_profiling(cfg, scene_step)})", "consigné", "ADR-0017 pt 6"))
    return out


def fps_without_profiling(cfg: Config, scene_step: str = "ca80-scene") -> str:
    try:
        vals = [product.analyze_pass(d, d.name, cfg.warmup_s).stats["fpsMedian"] for d in sorted(cfg.raw(scene_step).glob("pass-*"))]
    except (contracts.ContractViolation, HarnessError, OSError):
        return "indisponible"
    return f"{median(vals):.1f}" if vals else "indisponible"


# --------------------------------------------------------------------------------------------------------------------
# lab : CA-85 (décades 17 à 25), CA-84 (path contre B), CA-83 (drawcalls)
# --------------------------------------------------------------------------------------------------------------------
def lab_stability(ca: str, passes: list[product.PassResult], head: str) -> list[Check]:
    out: list[Check] = []
    for p in passes:
        tag = f"[lab {p.label}] "
        out += [replace(c, ca=ca, name=tag + c.name) for c in analysis.check_run_clean(p.run, False)]
        out += [replace(c, name=tag + c.name) for c in analysis.check_run_kind(p.run, ca, "release", ("path", "drawcalls"))]
        got = p.run["gitCommit"].removesuffix("-dirty")
        out.append(Check(ca, tag + "commit du binaire lab", verdict(got == head), got[:12], f"= HEAD {head[:12]}",
                         detail="binaire obsolète : relancer sans --skip-build" if got != head else ""))
    return out


def run_lab(cfg: Config, step: str, scenario: str, n: int, ca: str, out: StepOutput, duration_s: float) -> list[Path]:
    dirs = []
    for k in range(1, n + 1):
        d = cfg.raw(step) / f"pass-{k}"
        d.mkdir(parents=True, exist_ok=True)
        print(f"  {step} passe {k}/{n}", flush=True)
        args = ["--scenario", scenario, "--out", str(d), "--duration-s", f"{duration_s:g}", "--warmup-s", f"{cfg.lab_warmup_s:g}"]
        run = apprun.launch([str(cfg.lab_exe)], args, timeout_s=duration_s + cfg.lab_warmup_s + 180)
        (d / "stdout.txt").write_text("\n".join(run.stdout), encoding="utf-8")
        (d / "stderr.txt").write_text(run.stderr, encoding="utf-8")
        out.checks += product.process_checks(ca, f"lab {scenario} passe {k}", run)
        dirs.append(d)
        if k < n:
            procs.rest(cfg.rest_s)
    return dirs


def step_lab_path(cfg: Config, ctx: Context, head: str, step: str = "ca85-lab-path") -> StepOutput:
    out = StepOutput()
    if not cfg.lab_exe.is_file():
        return StepOutput([fail("CA-85", "pandora-lab.exe", f"absent : {cfg.lab_exe} (étape build sautée ou en échec)")])
    dirs = run_lab(cfg, step, "path", cfg.lab_passes, "CA-85", out, cfg.path_duration_s)
    passes = analyze_dirs(dirs, replace(cfg, warmup_s=cfg.lab_warmup_s), out, "CA-85")
    if not passes:
        out.checks.append(fail("CA-85", "passes lab analysables", "aucune passe exploitable"))
        return out
    out.checks += lab_stability("CA-85", passes, head)
    out.checks += product.ca85_checks(passes, product.PRODUCT_DECADE_LOW, product.LAB_DECADE_HIGH, "[lab path]")
    out.checks.append(product.ca84_path_check(passes))
    return out


def bench_command(cfg: Config, threads: int, out_json: Path) -> list[str]:
    return [str(cfg.sim_exe), "bench", "--scene", str(cfg.root / BENCH_SCENE), "--years", f"{cfg.bench_years:g}",
            "--threads", str(threads), "--out", str(out_json)]


def years_per_s_from_wall(years: float, wall_s: float) -> float:
    return years / wall_s if wall_s > 0 else 0.0


def step_load(cfg: Config, ctx: Context, head: str, step: str = "ca83-load") -> StepOutput:
    """CA-83 / CA-158 (ENF-26), consignés : la scène de charge complète (300 massifs + 10^4 masses-tests) par le crochet du produit
    `--load-scene`, rendu et physique simultanés ; puis, pour comparaison, les parties mesurées séparément (banc 300 massifs, `lab drawcalls`)."""
    out = StepOutput()
    ca = "CA-83"
    if not cfg.sim_exe.is_file() or not cfg.lab_exe.is_file():
        return StepOutput([fail(ca, "binaires pandora-sim / pandora-lab", "absents (étape build sautée ou en échec)")])
    if (c := need_probe(ctx, ca)) is not None:
        out.checks.append(c)
    else:
        stop: list[str] = []
        dirs = run_passes(cfg, step + "-scene", cfg.portable_exe, cfg.scene_passes, [product.LOAD_SCENE_ARG], False, True, out.checks, ca,
                          jump=False, abort=stop)
        out.abort = "; ".join(stop)
        scene_passes = analyze_dirs(dirs, cfg, out, ca, scene=True)
        if scene_passes:
            out.checks += product.cran_checks([ca], scene_passes)
            out.checks += product.stability_checks(ca, scene_passes, expect_profiling=False, check_set=False)
        out.checks += product.load_scene_checks(ca, scene_passes, cfg.scene_passes, cfg.min_window_s)
        out.perf["loadScene"] = [{"label": p.label, **p.stats, "yearsPerS": p.years_per_s, "longFrames": p.long_frames} for p in scene_passes]
        procs.rest(cfg.rest_s)
    rates = []
    for k in range(cfg.bench_reps):
        res = procs.run_logged(bench_command(cfg, BENCH_THREADS, cfg.raw(step) / f"bench-{k + 1}.json"),
                               cfg.raw(step) / f"bench-{k + 1}.log", cfg.root, timeout_s=1800)
        if res.returncode != 0:
            out.checks.append(fail(ca, f"bench 300 corps, essai {k + 1}", res.text.strip()[-200:], f"code {res.returncode}"))
            continue
        rates.append(years_per_s_from_wall(cfg.bench_years, res.elapsed_s))
        if k + 1 < cfg.bench_reps:
            procs.rest(cfg.rest_s)
    if rates:
        r = median(rates)
        out.checks.append(Check(ca, f"débit physique, 300 massifs, {BENCH_THREADS} fils (médiane de {len(rates)})",
                                INFO if r >= 1.0 else ALERT, f"{r:.2f} an/s", ">= 1 an/s (objectif ENF-26, non bloquant)", "ENF-26",
                                "massifs seuls (le banc n'a pas de masses-tests) ; durée du processus entier, chargement de la scène compris"))
    one = procs.run_logged(bench_command(cfg, 1, cfg.raw(step) / "bench-1thread.json"), cfg.raw(step) / "bench-1thread.log",
                           cfg.root, timeout_s=3600)
    if one.returncode == 0:
        out.checks.append(Check(ca, "débit physique, 300 massifs, 1 fil (consigné)", INFO,
                                f"{years_per_s_from_wall(cfg.bench_years, one.elapsed_s):.2f} an/s", "consigné"))
    procs.rest(cfg.rest_s)
    dirs = run_lab(cfg, step, "drawcalls", 1, ca, out, cfg.lab_duration_s)
    passes = analyze_dirs(dirs, replace(cfg, warmup_s=cfg.lab_warmup_s), out, ca)
    for p in passes:
        fps = p.stats["fpsMedian"]
        out.checks.append(Check(ca, "fps médian, 10^4 corps instanciés (lab drawcalls, immediate)", INFO if fps >= 60 else ALERT, f"{fps:.1f}",
                                ">= 60 (objectif ENF-26, non bloquant)", "ENF-26", "rendu seul, sans physique"))
    return out


# --------------------------------------------------------------------------------------------------------------------
# U4 : mesures officielles reportées en Q3
# --------------------------------------------------------------------------------------------------------------------
J12_SUMMARY = re.compile(r"j12 : taille maximale (\d+) o .*chargement maximal \(médiane\) ([\d.]+) s")


def parse_j12(text: str) -> tuple[int, float] | None:
    m = J12_SUMMARY.search(text)
    return (int(m.group(1)), float(m.group(2))) if m else None


def nextest_cmd(filter_expr: str) -> list[str]:
    return [*NEXTEST_BASE, "--run-ignored", "ignored-only", "-E", filter_expr, "--no-capture"]


def step_u4_game(cfg: Config, ctx: Context) -> StepOutput:
    ca = "CA-76"
    res = procs.run_logged(nextest_cmd(J12_FILTER), cfg.raw("u4-game") / "j12.log", cfg.root, timeout_s=3600)
    out = StepOutput([Check(ca, "j12 (taille et chargement du jeu complet, release)", verdict(res.returncode == 0), f"code {res.returncode}",
                            "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:])])
    parsed = parse_j12(res.text)
    if parsed is None:
        out.checks.append(fail(ca, "sortie de j12", "ligne de synthèse introuvable (voir j12.log)"))
        return out
    size, load = parsed
    out.checks.append(Check(ca, "taille maximale d'une partie", verdict(size <= SIZE_LIMIT_BYTES), f"{size / 1e6:.2f} Mo",
                            f"<= {SIZE_LIMIT_BYTES / 1e6:g} Mo", "EF-31b (3)"))
    out.checks.append(Check(ca, "chargement maximal, médiane de 5", verdict(load <= LOAD_LIMIT_S), f"{load:.3f} s", f"<= {LOAD_LIMIT_S:g} s",
                            "EF-31b (3)"))
    return out


def parse_fuzz_summary(md: str) -> dict:
    """Valeurs du résumé `.md` du fuzz : attente max du présentateur (ms), durée max d'un chargement (ms) par format, violation."""
    pres = re.search(r"attente maximale du présentateur : ([\d.]+) ms", md)
    loads = [float(x) for x in re.findall(r"durée maximale d'un chargement : ([\d.]+) ms", md)]
    viol = re.search(r"violation .*?: (.+)", md)
    secs = re.search(r"mesurée : ([\d.]+) s", md)
    return {"presenterMaxMs": float(pres.group(1)) if pres else None, "loadMaxMs": max(loads) if loads else None,
            "violation": viol.group(1).strip() if viol else None, "measuredS": float(secs.group(1)) if secs else None}


def fuzz_summary_checks(ca: str, v: dict, seconds: int) -> list[Check]:
    """Contrôles tirés du résumé du fuzz : une ligne absente est un FAIL (non prouvé), la durée mesurée doit atteindre `seconds`."""
    out = []
    p, load, meas = v["presenterMaxMs"], v["loadMaxMs"], v["measuredS"]
    out.append(fail(ca, "attente maximale du présentateur", "ligne absente du résumé : non prouvé", "absente", f"<= {PRESENTER_LIMIT_MS:g} ms")
               if p is None else Check(ca, "attente maximale du présentateur", verdict(p <= PRESENTER_LIMIT_MS), f"{p:.3f} ms",
                                       f"<= {PRESENTER_LIMIT_MS:g} ms", "ENF-19"))
    out.append(fail(ca, "durée maximale d'un chargement hostile", "ligne absente du résumé : non prouvé", "absente", f"<= {LOAD_FUZZ_LIMIT_MS:g} ms")
               if load is None else Check(ca, "durée maximale d'un chargement hostile", verdict(load <= LOAD_FUZZ_LIMIT_MS), f"{load:.1f} ms",
                                          f"<= {LOAD_FUZZ_LIMIT_MS:g} ms", "ENF-19"))
    out.append(fail(ca, "durée mesurée du fuzz", "ligne absente du résumé : non prouvé", "absente", f">= {seconds} s")
               if meas is None else Check(ca, "durée mesurée du fuzz", verdict(meas >= seconds), f"{meas:.1f} s", f">= {seconds} s", "ENF-19"))
    out.append(Check(ca, "violation (plantage, chargement > 10 s, blocage, état modifié)", verdict(v["violation"] == "aucune"),
                     str(v["violation"]), "aucune", "ENF-19"))
    return out


def step_u4_fuzz(cfg: Config, ctx: Context) -> StepOutput:
    ca = "CA-72"
    d = cfg.raw("u4-fuzz")
    d.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "PANDORA_FUZZ_OUT_DIR": str(d), "PANDORA_FUZZ_SEED": FUZZ_SEED,
           "PANDORA_FUZZ_SECONDS": str(cfg.fuzz_seconds), "PANDORA_FUZZ_MACHINE": cfg.machine}
    res = procs.run_logged(nextest_cmd(FUZZ_FILTER), d / "fuzz.log", cfg.root, timeout_s=cfg.fuzz_seconds + 3600, env=env)
    out = StepOutput([Check(ca, f"fuzz de l'hôte, {cfg.fuzz_seconds} s, graine {FUZZ_SEED} (release)", verdict(res.returncode == 0),
                            f"code {res.returncode}", "code 0", detail="" if res.returncode == 0 else res.text.strip()[-300:])])
    mds = sorted(d.glob("*.md"))
    if not mds:
        out.checks.append(fail(ca, "résumé du fuzz", "aucun .md écrit (voir fuzz.log)"))
        return out
    v = parse_fuzz_summary(mds[-1].read_text(encoding="utf-8"))
    out.perf["fuzz"] = v
    out.checks += fuzz_summary_checks(ca, v, cfg.fuzz_seconds)
    return out
