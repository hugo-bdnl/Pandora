"""Campagne de performance officielle du lot Q3, une seule commande, depuis la racine du dépôt :

    set PANDORA_MACHINE=<description de la machine>          (obligatoire : refus sinon)
    python tools/q3/run_q3.py                                 mesures OFFICIELLES -> measurements/q3/official/
    python tools/q3/run_q3.py --rehearsal                     répétition courte, NON OFFICIELLE -> measurements/q3/rehearsal/<horodatage>/

Procédure, seuils, durées et gestes manuels : measurements/q3/PROTOCOLE.md. Code de sortie : 0 aucun FAIL ni critère non
mesuré ; 1 au moins un FAIL ou un critère non mesuré ; 2 refus (variable absente, arbre modifié, processus gênants,
machine chargée, dossier portable absent ou périmé) ou usage invalide.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time
import traceback
from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

if __package__ in (None, ""):  # exécution directe : `python tools/q3/run_q3.py`
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    __package__ = "q3"

from harness import campaign  # noqa: E402
from harness.errors import HarnessError  # noqa: E402
from harness.results import FAIL, PASS, Check  # noqa: E402

from q3 import envinfo, power, procs, steps, summary  # noqa: E402
from q3.config import COMPILE_STEPS, STEP_ORDER, Config, official_config, rehearsal_config  # noqa: E402

DEFAULT_PORTABLE = Path(r"D:\Projects\Pandora-portable\Pandora-0.0.0-q3")   # reconstruit par l'étape portable
PORTABLE_USERS = ("probe", "ca81-startup", "ca80-scene", "ca82-memory", "ca83-load")   # étapes qui lancent le dossier portable
PERF_STEPS = tuple(s for s in STEP_ORDER if s not in COMPILE_STEPS)


HARD_REFUSALS = ("dossier portable absent", "commit introuvable", "étapes déjà", "commit des étapes",
                 "campagne marquée")   # refus même hors mode officiel
INVALID_MARKER = "NON-OFFICIELLE.txt"   # écrit dans le dossier de sortie quand une veille y a été détectée ; jamais effacé par le programme


def estimate_s(cfg: Config) -> dict[str, float]:
    """Durée murale estimée par étape (s) : sert à annoncer le temps total ; la compilation n'est qu'un ordre de grandeur."""
    scene_s = steps.gestures.expected_duration_s(cfg.timing) + 15.0
    per = {
        "build": 600.0,
        "portable": 480.0,
        "probe": 30.0,
        "ca81-startup": cfg.startup_reps * 4.0 + (cfg.startup_reps - 1) * cfg.rest_s,
        "ca80-scene": cfg.scene_passes * scene_s + (cfg.scene_passes - 1) * cfg.rest_s,
        "ca82-memory": cfg.memory_passes * (scene_s + 10.0) + (cfg.memory_passes - 1) * cfg.rest_s,
        "ca80-tracy": scene_s + 30.0,
        "ca85-lab-path": cfg.lab_passes * (cfg.path_duration_s + cfg.lab_warmup_s + 15.0) + (cfg.lab_passes - 1) * cfg.rest_s,
        "ca83-load": cfg.scene_passes * (steps.gestures.expected_duration_s(cfg.timing, jump=False) + 15.0 + cfg.rest_s)
        + cfg.bench_reps * (cfg.bench_years * 3.0 + cfg.rest_s) + cfg.bench_years * 18.0 + cfg.lab_duration_s + cfg.lab_warmup_s + 30.0,
        "u4-game": 120.0,
        "u4-fuzz": cfg.fuzz_seconds + 120.0,
    }
    if any(cfg.selected(s) for s in PERF_STEPS):
        per["repos initial"] = cfg.idle_rest_s + 15.0
    return {k: v for k, v in per.items() if k == "repos initial" or cfg.selected(k)}


def preflight(cfg: Config, git: dict, processes: list[str], idle_pct: float | None, tracy_tool: str | None,
              existing_steps: list[str], step_commits: frozenset[str] = frozenset(), invalid_marker: str = "",
              portable_users: tuple[str, ...] = PORTABLE_USERS, tracy_step: str = "ca80-tracy") -> tuple[list[str], list[str]]:
    """(refus, notes). En mode officiel, tout écart est un refus ; en répétition ou avec un contournement, une note.
    `portable_users` et `tracy_step` : noms des étapes d'une autre campagne (lot 4c d'E1.2) ; défauts = ceux de Q3 ; `tracy_step` vide : campagne sans Tracy."""
    problems: list[str] = []
    if not cfg.portable_exe.is_file() and not cfg.selected("portable") and any(cfg.selected(s) for s in portable_users):
        problems.append(f"dossier portable absent : {cfg.portable_exe} (étape portable sautée : le construire avec make_portable.py)")
    if not git.get("commit"):
        problems.append("commit introuvable (git indisponible ?)")
    if git.get("dirtyTracked"):
        problems.append("arbre modifié (fichiers suivis : " + ", ".join(git["dirtyFiles"][:5]) + ") : committer avant la campagne ; "
                        "les binaires embarqueraient « -dirty » (contrôle D5)")
    blocking, warning = envinfo.classify_processes(processes)
    if blocking:
        problems.append("processus à fermer : " + ", ".join(blocking))
    if idle_pct is None:
        problems.append("charge CPU illisible")
    elif idle_pct > cfg.idle_cpu_max_pct:
        problems.append(f"machine non au repos : CPU moyen {idle_pct:.1f} % > {cfg.idle_cpu_max_pct:g} % sur {envinfo.IDLE_SAMPLES} s")
    if tracy_step and cfg.selected(tracy_step) and tracy_tool is None:
        problems.append(f"tracy-capture introuvable dans le PATH (étape {tracy_step}) ; --skip {tracy_step} pour la sauter")
    if existing_steps:
        problems.append("étapes déjà présentes, jamais écrasées : " + ", ".join(existing_steps) + " (déplacer le dossier ou choisir --only)")
    if step_commits and step_commits != {git.get("commit")}:
        problems.append(f"commit des étapes déjà présentes ({', '.join(sorted(c[:12] for c in step_commits))}) différent de HEAD "
                        f"({str(git.get('commit'))[:12]}) : une campagne = un commit (déplacer le dossier)")
    if invalid_marker:
        problems.append(f"campagne marquée NON OFFICIELLE ({INVALID_MARKER} : {invalid_marker}) : déplacer le dossier vers "
                        "official-invalide-<date> (PROTOCOLE.md § 1, reprise d'une étape invalidée)")
    notes = [f"processus consignés (non bloquants) : {', '.join(warning)}"] if warning else []
    if cfg.official:
        return problems, notes
    return [p for p in problems if p.startswith(HARD_REFUSALS)], \
        [f"écart toléré hors mode officiel : {p}" for p in problems if not p.startswith(HARD_REFUSALS)] + notes


def step_commits(out: Path) -> frozenset[str]:
    """Commits enregistrés par les étapes déjà présentes (`campaign.json` : perf.commit)."""
    found = set()
    for f in (out / "steps").glob("*/campaign.json"):
        try:
            c = json.loads(f.read_text(encoding="utf-8")).get("perf", {}).get("commit")
        except (OSError, ValueError):
            c = None
        found.add(c or "inconnu")
    return frozenset(found)


def invalid_marker_text(out: Path) -> str:
    """Contenu du marqueur NON OFFICIELLE du dossier de sortie, chaîne vide s'il n'existe pas."""
    f = out / INVALID_MARKER
    return " ".join(f.read_text(encoding="utf-8").split())[:300] if f.is_file() else ""


def existing_steps(cfg: Config, order: tuple[str, ...] = STEP_ORDER) -> list[str]:
    root = cfg.out / "steps"
    return [s for s in order if cfg.selected(s) and (root / s).exists()]


def build_config(ns: argparse.Namespace, machine: str, stamp: str, campaign_dir: tuple[str, ...] = ("measurements", "q3")) -> Config:
    """Mode répétition (durées courtes), officiel, ou officiel contourné (durées officielles, sorties NON OFFICIELLES) : tout
    contournement, dont `--skip`, rend la campagne non officielle (jamais de PASS sur données partielles)."""
    root = Path(ns.root).resolve()
    official = not (ns.rehearsal or ns.allow_dirty or ns.ignore_processes or ns.skip)
    out = Path(ns.out).resolve() if ns.out else root.joinpath(*campaign_dir) / ("official" if official else f"rehearsal/{stamp}")
    over: dict = {"skip": frozenset(ns.skip or []), "only": frozenset(ns.only or [])}
    if ns.rehearsal:
        return rehearsal_config(root, Path(ns.portable), out, machine, **over)
    return official_config(root, Path(ns.portable), out, machine, official=official, **over)


def parser(order: tuple[str, ...] = STEP_ORDER, prog: str = "run_q3", default_portable: Path = DEFAULT_PORTABLE,
           doc: str | None = None) -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog=prog, description=(doc or __doc__).split("\n")[0])
    p.add_argument("--rehearsal", action="store_true", help="répétition courte : sorties hors official/, marquées non officielles")
    p.add_argument("--out", help="dossier de sortie (défaut : measurements/q3/official, ou rehearsal/<horodatage>)")
    p.add_argument("--root", default=".", help="racine du dépôt")
    p.add_argument("--portable", default=str(default_portable), help="dossier portable (D37)")
    p.add_argument("--only", nargs="+", choices=order, help="ne jouer que ces étapes (reprise : une étape existante n'est jamais écrasée)")
    p.add_argument("--skip", nargs="+", choices=order, help="sauter ces étapes (leurs critères resteront NON MESURÉ)")
    p.add_argument("--allow-dirty", action="store_true", help="NON OFFICIEL : tolère un arbre modifié")
    p.add_argument("--ignore-processes", action="store_true", help="NON OFFICIEL : tolère les processus gênants et la charge CPU")
    p.add_argument("--list", action="store_true", help="affiche les étapes et la durée estimée, ne mesure rien")
    return p


def header_of(cfg: Config, git: dict, machine_info: dict, idle_pct: float | None, ctx: steps.Context, stamp: str,
              order: tuple[str, ...] = STEP_ORDER) -> dict:
    probe = (ctx.probe_run or {})
    gpus = machine_info.get("gpus") or []
    gpu = "; ".join(f"{g.get('name')} (pilote Windows {g.get('driverVersion')})" for g in gpus) if isinstance(gpus, list) else str(gpus)
    return {
        "Date (UTC)": stamp,
        "Mode": "OFFICIEL" if cfg.official else ("répétition" if cfg.rehearsal else "NON OFFICIEL (contournement)"),
        "PANDORA_MACHINE": cfg.machine,
        "Commit": f"{git.get('commit')} ({git.get('branch')})",
        "Arbre": "modifié (fichiers suivis)" if git.get("dirtyTracked") else f"propre ({git.get('untrackedCount', 0)} fichiers non suivis)",
        "Dossier portable": str(cfg.portable),
        "Commit embarqué du portable": probe.get("gitCommit", "sonde non jouée"),
        "OS": f"{machine_info.get('os')} (build {machine_info.get('build', '?')})",
        "CPU": f"{machine_info.get('cpu')} ({machine_info.get('cores')} c / {machine_info.get('threads')} t)",
        "RAM": f"{machine_info.get('ramGiB')} Gio (libre au départ : {machine_info.get('freeRamGiB')} Gio)",
        "GPU et pilote": gpu or "indisponible",
        "Pilote (run.json du produit)": str(probe.get("driver", "sonde non jouée")),
        "Écran": f"{probe.get('displayRefreshHz', '?')} Hz, résolution {probe.get('resolution', '?')}",
        "Alimentation": json.dumps(machine_info.get("power"), ensure_ascii=False),
        "Disque du portable": machine_info.get("portableDisk"),
        "Charge CPU avant mesure": "non relevée" if idle_pct is None else f"{idle_pct:.1f} %",
        "Python": machine_info.get("python"),
        "CARGO_BUILD_JOBS": machine_info.get("cargoBuildJobs"),
        "Étapes jouées": ", ".join(s for s in order if cfg.selected(s)),
        "Étapes sautées": ", ".join(sorted(cfg.skip)) or "aucune",
    }


STEP_FUNCS = {
    "build": lambda cfg, ctx, head: steps.step_build(cfg, ctx),
    "portable": lambda cfg, ctx, head: steps.step_portable(cfg, ctx),
    "probe": lambda cfg, ctx, head: steps.step_probe(cfg, ctx, head),
    "ca81-startup": lambda cfg, ctx, head: steps.step_startup(cfg, ctx),
    "ca80-scene": lambda cfg, ctx, head: steps.step_scene(cfg, ctx),
    "ca82-memory": lambda cfg, ctx, head: steps.step_memory(cfg, ctx),
    "ca80-tracy": lambda cfg, ctx, head: steps.step_tracy(cfg, ctx, head),
    "ca85-lab-path": lambda cfg, ctx, head: steps.step_lab_path(cfg, ctx, head),
    "ca83-load": lambda cfg, ctx, head: steps.step_load(cfg, ctx, head),
    "u4-game": lambda cfg, ctx, head: steps.step_u4_game(cfg, ctx),
    "u4-fuzz": lambda cfg, ctx, head: steps.step_u4_fuzz(cfg, ctx),
}


@dataclass(frozen=True)
class Spec:
    """Ce qui distingue une campagne (Q3, 4c d'E1.2...) : étapes, mesures, synthèse. Le défaut est Q3."""

    label: str = "Q3"
    prog: str = "run_q3"
    order: tuple[str, ...] = STEP_ORDER
    funcs: dict | None = None                   # None : STEP_FUNCS (lu à l'appel, pour que les tests puissent le remplacer)
    portable_users: tuple[str, ...] = PORTABLE_USERS
    tracy_step: str = "ca80-tracy"
    compile_steps: tuple[str, ...] = COMPILE_STEPS
    estimate: Callable[[Config], dict[str, float]] | None = None   # None : estimate_s
    summ: object = summary                      # module (verdicts, render_summary, exit_code, SCOPE)
    campaign_dir: tuple[str, ...] = ("measurements", "q3")
    default_portable: Path = DEFAULT_PORTABLE
    doc: str | None = None
    extra_refusals: Callable[[Config], list[str]] | None = None    # refus propres à une campagne (mode officiel) ; None : aucun


def execute(step: str, cfg: Config, ctx: steps.Context, head: str, funcs: dict | None = None) -> steps.StepOutput:
    """Joue une étape ; toute exception devient un contrôle FAIL (la campagne continue, le traceback est conservé)."""
    try:
        return (STEP_FUNCS if funcs is None else funcs)[step](cfg, ctx, head)
    except Exception as exc:  # noqa: BLE001 - une étape en échec ne doit pas faire perdre les suivantes
        cfg.raw(step).mkdir(parents=True, exist_ok=True)
        (cfg.raw(step) / "exception.txt").write_text(traceback.format_exc(), encoding="utf-8")
        return steps.StepOutput([Check("Q3-" + step, "étape interrompue par une exception", FAIL, type(exc).__name__, "aucune", detail=str(exc)[:300])])


def main(argv: list[str] | None = None, spec: Spec | None = None) -> int:
    spec = spec or Spec()
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    ns = parser(spec.order, spec.prog, spec.default_portable, spec.doc).parse_args(argv)
    machine = os.environ.get("PANDORA_MACHINE", "").strip()
    if not machine:
        print("refus : la variable d'environnement PANDORA_MACHINE n'est pas posée (description de la machine de référence, "
              "ex. valeur de measurements/q3/PROTOCOLE.md). Aucune mesure n'est lancée.", file=sys.stderr)
        return 2
    started = datetime.now(timezone.utc)
    stamp = started.strftime("%Y%m%dT%H%M%SZ")
    cfg = build_config(ns, machine, stamp, spec.campaign_dir)
    if ns.list:
        est = (spec.estimate or estimate_s)(cfg)
        for k, v in est.items():
            print(f"{k:16s} ~{v / 60:5.1f} min")
        print(f"{'total':16s} ~{sum(est.values()) / 60:5.1f} min")
        return 0
    if not cfg.official and "official" in cfg.out.parts:
        print("refus : une exécution non officielle (répétition, --skip, contournement) n'écrit jamais sous un dossier `official`.",
              file=sys.stderr)
        return 2
    try:
        return power.run_awake(lambda: run_campaign(cfg, stamp, started, spec))
    except power.PowerError as exc:
        print(f"REFUS, aucune mesure lancée : {exc}", file=sys.stderr)
        return 2


def run_campaign(cfg: Config, stamp: str, started: datetime, spec: Spec | None = None) -> int:
    """Pré-vérifications, étapes, synthèse ; appelée avec la veille empêchée (`power.run_awake`) du début à la fin."""
    spec = spec or Spec()
    perf_steps = tuple(s for s in spec.order if s not in spec.compile_steps)
    git = envinfo.git_state(cfg.root)
    print(f"Campagne {spec.label} ({'OFFICIELLE' if cfg.official else 'NON OFFICIELLE'}) : commit {git['commit'][:12]}, sortie {cfg.out}", flush=True)
    print("Relevé de la machine et pré-vérifications (~20 s)...", flush=True)
    idle = envinfo.idle_cpu_pct() if any(cfg.selected(s) for s in perf_steps) else 0.0
    refusals, notes = preflight(cfg, git, envinfo.list_process_names(), idle, envinfo.find_tool("tracy-capture"),
                                 existing_steps(cfg, spec.order), step_commits(cfg.out), invalid_marker_text(cfg.out),
                                 spec.portable_users, spec.tracy_step)
    extra = spec.extra_refusals(cfg) if spec.extra_refusals else []
    refusals = refusals + extra if cfg.official else refusals
    notes = notes if cfg.official else notes + [f"écart toléré hors mode officiel : {p}" for p in extra]
    if refusals:
        print("REFUS, aucune mesure lancée :", file=sys.stderr)
        for r in refusals:
            print(f"  - {r}", file=sys.stderr)
        return 2
    cfg.out.mkdir(parents=True, exist_ok=True)
    machine_info = envinfo.machine_info(cfg.portable_exe)
    (cfg.out / f"environment-{stamp}.json").write_text(json.dumps({"git": git, "machine": machine_info, "idleCpuPct": idle, "notes": notes,
                                                                    "config": {k: str(v) for k, v in vars(cfg).items()}},
                                                                   indent=2, ensure_ascii=False), encoding="utf-8")
    est = (spec.estimate or estimate_s)(cfg)
    print(f"Durée estimée : ~{sum(est.values()) / 60:.0f} min (compilation à froid en plus). Ne touchez plus au PC "
          f"(souris, clavier) avant la fin.", flush=True)
    ctx = steps.Context()
    t0 = time.perf_counter()
    rested = False
    for step in spec.order:
        if not cfg.selected(step):
            continue
        if step not in spec.compile_steps and not rested:
            procs.rest(cfg.idle_rest_s, "(repos avant la première mesure)")
            rested = True
            idle = envinfo.idle_cpu_pct()
            print(f"          charge CPU après repos : {'illisible' if idle is None else f'{idle:.1f} %'}", flush=True)
            if cfg.official and (idle is None or idle > cfg.idle_cpu_max_pct):
                print(f"REFUS : machine non au repos après le repos initial (CPU {idle}). Laisser la machine au repos puis relancer la même commande après avoir déplacé le dossier official/ (un --skip rendrait la campagne non officielle).", file=sys.stderr)
                return 2
        print(f"[{(time.perf_counter() - t0) / 60:5.1f} min] étape {step}", flush=True)
        out = execute(step, cfg, ctx, git["commit"], spec.funcs)
        campaign.write_step(cfg.out, step, out.checks, {**out.perf, "commit": git["commit"], "official": cfg.official})
        bad = sum(1 for c in out.checks if c.status == FAIL)
        print(f"          {len(out.checks)} contrôles, {bad} FAIL", flush=True)
        if out.abort:
            # Geste raté : les passes suivantes (et les étapes pilotées qui suivent) échoueraient pareil. On s'arrête, on marque la campagne
            # non officielle (le dossier est à déplacer avant de rejouer : PROTOCOLE.md § 1) et la synthèse dit INVALIDE.
            print(f"ARRÊT : {out.abort}. Étapes suivantes non jouées (NON MESURÉ).", file=sys.stderr, flush=True)
            if cfg.official:
                (cfg.out / INVALID_MARKER).write_text(f"{stamp} : arrêt anticipé, {out.abort}\n", encoding="utf-8")
            break
    sleep = power.check_sleeps(started, datetime.now(timezone.utc))
    print(f"Veille système : {sleep.describe()}", flush=True)
    return finish(cfg, git, machine_info, idle, ctx, stamp, notes, time.perf_counter() - t0, sleep, spec)


def sleep_check_of(sleep: power.SleepCheck) -> Check:
    """Contrôle hors périmètre des CA : une veille, ou un journal illisible, fait échouer la campagne (non prouvée)."""
    return Check("Q3-campagne", "aucune mise en veille pendant la campagne (Kernel-Power 42/506)", PASS if sleep.clean else FAIL,
                 f"{len(sleep.sleeps)} veille(s)" if sleep.proven else "journal illisible", "0", detail=sleep.describe())


def downgrade_steps(out: Path, reason: str) -> None:
    """Marque non officielles les mesures d'étape déjà écrites (`measure.json`, `campaign.json`) : `perf.official` passe à faux et
    la raison est consignée. Idempotent ; ne touche à rien d'autre."""
    for name in ("measure.json", "campaign.json"):
        for f in sorted((out / "steps").glob(f"*/{name}")):
            data = json.loads(f.read_text(encoding="utf-8"))
            perf = data.get("perf")
            if not isinstance(perf, dict):
                perf = data["perf"] = {}
            data["official"] = perf["official"] = False
            data["officialInvalidReason"] = reason
            f.write_text(json.dumps(data, indent=2, ensure_ascii=False), encoding="utf-8")


def finish(cfg: Config, git: dict, machine_info: dict, idle: float | None, ctx: steps.Context, stamp: str, notes: list[str],
           wall_s: float, sleep: power.SleepCheck | None = None, spec: Spec | None = None) -> int:
    spec = spec or Spec()
    summ = spec.summ
    try:
        loaded = campaign.load_campaign(cfg.out)
    except HarnessError as exc:
        print(f"erreur : {exc}", file=sys.stderr)
        return 2
    checks = list(loaded["checks"])
    reason = ""
    if sleep is not None:
        checks.append(sleep_check_of(sleep))
        if cfg.official and not sleep.clean:
            (cfg.out / INVALID_MARKER).write_text(f"{stamp} : {sleep.describe()}\n", encoding="utf-8")
    marker = invalid_marker_text(cfg.out)
    if marker:
        reason = f"campagne marquée NON OFFICIELLE : {marker}"
        downgrade_steps(cfg.out, reason.strip())
    official = cfg.official and not marker
    vs = summ.verdicts(checks, loaded["steps"])
    if ctx.probe_run is None:   # reprise `--only` : relire la sonde déjà écrite
        probe = cfg.raw("probe") / "run.json"
        if probe.is_file():
            ctx.probe_run = json.loads(probe.read_text(encoding="utf-8"))
    header = header_of(cfg, git, machine_info, idle, ctx, stamp, spec.order)
    if not official and cfg.official:
        header["Mode"] = "NON OFFICIELLE (veille détectée)"
    header["Durée de cette exécution"] = f"{wall_s / 60:.1f} min"
    header["Veille système"] = sleep.describe() if sleep is not None else "non contrôlée"
    text = summ.render_summary(vs, header, checks, official, notes, reason, spec.label)
    (cfg.out / "summary.md").write_text(text, encoding="utf-8")
    (cfg.out / "summary.json").write_text(json.dumps({"official": official, "header": header,
                                                       "verdicts": [v.__dict__ for v in vs]}, indent=2, ensure_ascii=False), encoding="utf-8")
    print()
    for v in vs:
        print(f"{v.ca:6s} {v.verdict:11s} {v.label}")
    print(f"\nSynthèse : {cfg.out / 'summary.md'}")
    out_of_scope_fail = any(c.status == FAIL for c in checks if c.ca not in {s[0] for s in summ.SCOPE})
    return 1 if (summ.exit_code(vs) or out_of_scope_fail) else 0


if __name__ == "__main__":
    sys.exit(main())
