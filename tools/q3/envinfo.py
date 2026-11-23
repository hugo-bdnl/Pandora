"""Relevé de la machine et pré-vérifications de la campagne Q3 : commit, arbre, OS, pilote, plan d'alimentation, processus
gênants, charge CPU au repos. Les fonctions de classement sont pures (testées) ; les relevés système sont tolérants (une
valeur indisponible est consignée comme telle, jamais inventée)."""
from __future__ import annotations

import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

# Processus à fermer avant la campagne (spec 002 § 7.1 : navigateurs, Discord, lanceurs de jeux, surcouches Adrenalin et
# Game Bar ; l'orchestrateur ne lance aucune autre compilation). Noms d'image sans « .exe », comparés sans casse.
BLOCKING = ("discord", "steam", "steamwebhelper", "epicgameslauncher", "galaxyclient", "battle.net", "chrome", "msedge",
            "firefox", "brave", "opera", "radeonsoftware", "amdrsserv", "gamebar", "gamebarftserver", "cargo", "rustc",
            "rust-analyzer", "rust-analyzer-proc-macro-srv", "pandora", "pandora-lab", "tracy-profiler")
# Tolérés mais consignés (déjà actifs lors de Q2 ; leur charge doit rester au repos).
WARNING = ("onedrive", "steelseriesgg", "steelseriesengine", "steelseriesggclient", "code", "claude", "node")

IDLE_CPU_MAX_PCT = 10.0     # charge CPU moyenne tolérée avant mesure (10 échantillons de 1 s)
IDLE_SAMPLES = 10
BEST_PERFORMANCE_OVERLAY = "ded574b5-45a0-4f42-8737-46345c09c238"   # GUID Windows du mode « Meilleures performances »


def classify_processes(names: list[str]) -> tuple[list[str], list[str]]:
    """(à fermer, à consigner) parmi les noms d'image en cours d'exécution (sans « .exe », sans casse)."""
    lowered = sorted({n.lower().removesuffix(".exe") for n in names})
    return [n for n in lowered if n in BLOCKING], [n for n in lowered if n in WARNING]


def run_text(cmd: list[str], timeout_s: float = 30.0) -> str:
    """Sortie standard d'une commande ; chaîne vide si elle échoue (le relevé dira « indisponible »)."""
    try:
        cp = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=timeout_s)
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return cp.stdout.strip() if cp.returncode == 0 else ""


def powershell(script: str, timeout_s: float = 60.0) -> str:
    return run_text(["powershell", "-NoProfile", "-NonInteractive", "-Command", script], timeout_s)


def list_process_names() -> list[str]:
    out = run_text(["tasklist", "/FO", "CSV", "/NH"])
    names = []
    for line in out.splitlines():
        m = re.match(r'"([^"]+)"', line)
        if m:
            names.append(m.group(1))
    return names


def cpu_busy_pct(before: tuple[int, int, int], after: tuple[int, int, int]) -> float | None:
    """Charge (%) entre deux relevés (repos, noyau, utilisateur) de GetSystemTimes ; le temps noyau inclut le repos."""
    idle = after[0] - before[0]
    total = (after[1] - before[1]) + (after[2] - before[2])
    if total <= 0 or idle < 0:
        return None
    return max(0.0, min(100.0, 100.0 * (1.0 - idle / total)))


def _system_times() -> tuple[int, int, int] | None:
    """(repos, noyau, utilisateur) en unités de 100 ns, cumulés sur tous les cœurs ; None hors Windows."""
    try:
        import ctypes
        from ctypes import wintypes
        i, k, u = wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME()
        if not ctypes.windll.kernel32.GetSystemTimes(ctypes.byref(i), ctypes.byref(k), ctypes.byref(u)):
            return None
    except (AttributeError, OSError):
        return None
    as_int = lambda f: (f.dwHighDateTime << 32) | f.dwLowDateTime
    return as_int(i), as_int(k), as_int(u)


def idle_cpu_pct(samples: int = IDLE_SAMPLES) -> float | None:
    """Charge CPU moyenne (%) sur `samples` secondes ; None si le compteur n'est pas lisible.

    Lue par GetSystemTimes en deux relevés, sans processus ni requête WMI pendant la fenêtre : l'ancienne sonde
    (PowerShell + Get-CimInstance chaque seconde) ajoutait elle-même 3 à 5 points de charge (2026-11-19)."""
    before = _system_times()
    if before is None:
        return None
    time.sleep(samples)
    after = _system_times()
    return None if after is None else cpu_busy_pct(before, after)


def git(root: Path, *args: str) -> str:
    return run_text(["git", "-C", str(root), *args])


def git_state(root: Path) -> dict:
    """Commit, branche, propreté. `dirtyTracked` est le critère de `build.rs` (suffixe -dirty, fichiers suivis seulement)."""
    tracked = git(root, "status", "--porcelain", "--untracked-files=no")
    untracked = git(root, "ls-files", "--others", "--exclude-standard")
    return {"commit": git(root, "rev-parse", "HEAD"), "branch": git(root, "rev-parse", "--abbrev-ref", "HEAD"),
            "dirtyTracked": bool(tracked), "dirtyFiles": tracked.splitlines()[:20],
            "untrackedCount": len(untracked.splitlines()) if untracked else 0}


def code_changed_between(root: Path, commit_a: str, commit_b: str) -> list[str] | None:
    """Fichiers de code ou de données différant entre deux commits (le dossier portable est construit depuis `crates/`,
    `Cargo.*`, `data/`, `assets/`, et par `tools/package/`) ; None si git ne sait pas répondre (commit inconnu)."""
    out = subprocess.run(["git", "-C", str(root), "diff", "--name-only", commit_a, commit_b, "--", "crates", "Cargo.toml",
                          "Cargo.lock", "data", "assets", "rust-toolchain.toml", ".cargo", "tools/package"],
                         capture_output=True, text=True, encoding="utf-8", errors="replace")
    return out.stdout.split() if out.returncode == 0 else None


def power_info() -> dict:
    scheme = run_text(["powercfg", "/getactivescheme"])
    overlay = run_text(["reg", "query", r"HKLM\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes", "/v",
                        "ActiveOverlayAcPowerScheme"])
    m = re.search(r"([0-9a-fA-F]{8}-[0-9a-fA-F-]{27})\s*$", overlay)
    overlay_guid = m.group(1).lower() if m else None
    return {"activeScheme": scheme or "indisponible", "acOverlayGuid": overlay_guid or "indisponible",
            "bestPerformanceOverlay": (overlay_guid == BEST_PERFORMANCE_OVERLAY) if overlay_guid else None}


def machine_info(portable_exe: Path | None = None) -> dict:
    """OS, CPU, RAM, GPU et pilote (CIM), disque du dossier portable, version de Python. Valeurs « indisponible » si illisibles."""
    ps = powershell("$o=Get-CimInstance Win32_OperatingSystem; $c=Get-CimInstance Win32_Processor | Select-Object -First 1; "
                    "$g=@(Get-CimInstance Win32_VideoController | ForEach-Object { @{name=$_.Name;driverVersion=$_.DriverVersion;"
                    "driverDate=\"$($_.DriverDate)\"} }); @{os=\"$($o.Caption) $($o.Version)\";build=$o.BuildNumber;"
                    "cpu=$c.Name;cores=$c.NumberOfCores;threads=$c.NumberOfLogicalProcessors;"
                    "ramGiB=[math]::Round($o.TotalVisibleMemorySize/1MB,1);freeRamGiB=[math]::Round($o.FreePhysicalMemory/1MB,1);"
                    "gpus=$g} | ConvertTo-Json -Depth 4 -Compress")
    try:
        info = json.loads(ps) if ps else {}
    except ValueError:
        info = {}
    info.setdefault("os", platform.platform())
    info["hostname"] = platform.node()
    info["python"] = sys.version.split()[0]
    info["power"] = power_info()
    info["portableDisk"] = disk_info(portable_exe) if portable_exe else "non demandé"
    info["cargoBuildJobs"] = os.environ.get("CARGO_BUILD_JOBS", "non posé")
    return info


def disk_info(path: Path) -> str:
    drive = path.drive.rstrip(":")
    if not drive:
        return "indisponible"
    out = powershell(f"Get-Partition -DriveLetter {drive} | Get-Disk | Get-PhysicalDisk | "
                     "ForEach-Object { \"$($_.FriendlyName) / $($_.MediaType) / $($_.BusType)\" }")
    return out or "indisponible"


def find_tool(name: str) -> str | None:
    return shutil.which(name)
