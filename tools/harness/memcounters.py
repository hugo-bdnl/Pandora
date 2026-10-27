"""Compteurs mémoire (CA-30) : VRAM `\\GPU Process Memory(pid_<PID>*)\\Dedicated Usage`, RAM `\\Process(<nom>)\\Private Bytes`.

Échantillonnage 1 s via `typeperf` (Windows). Repli RAM : GetProcessMemoryInfo(PrivateUsage) par ctypes.
`parse_typeperf_csv` est pur (testé sur des sorties factices).
"""
from __future__ import annotations

import csv
import io
import re
import subprocess
import sys
from collections.abc import Callable
from dataclasses import dataclass

from .errors import HarnessError


def vram_counter(pid: int) -> str:
    return rf"\GPU Process Memory(pid_{pid}*)\Dedicated Usage"


def ram_counter(process_name: str) -> str:
    return rf"\Process({process_name})\Private Bytes"


def parse_typeperf_csv(text: str) -> list[dict[str, float]]:
    """Lignes de `typeperf -f CSV`: première ligne = noms de compteurs entre guillemets. Une colonne par instance.

    Renvoie, par instant, {"vram": somme des colonnes « GPU Process Memory », "ram": somme des « Private Bytes »}.
    Valeurs vides ou non numériques ignorées (typeperf écrit " " quand une instance n'existe pas encore).
    """
    rows = [r for r in csv.reader(io.StringIO(text.strip())) if r]
    # Lignes de bruit de typeperf (« Exiting, please wait... », « The command completed successfully. »)
    header_idx = next((i for i, r in enumerate(rows) if len(r) > 1 and r[0].lower().startswith("(pdh-csv")), None)
    if header_idx is None:
        raise HarnessError("typeperf: en-tête CSV absent")
    header = rows[header_idx]
    kinds = []
    for name in header[1:]:
        low = name.lower()
        kinds.append("vram" if "gpu process memory" in low else "ram" if "private bytes" in low else None)
    out = []
    for r in rows[header_idx + 1:]:
        if len(r) != len(header) or not re.match(r"\d", r[0]):
            continue
        agg = {"vram": 0.0, "ram": 0.0}
        for kind, cell in zip(kinds, r[1:]):
            try:
                v = float(cell)
            except ValueError:
                v = float("nan")   # cellule vide ou illisible : le pic ignorera l'échantillon (peaks)
            if kind:
                agg[kind] += v
        out.append(agg)
    return out


def private_bytes_ctypes(pid: int) -> float:
    """Private Bytes (PrivateUsage) d'un processus Windows via psapi."""
    if sys.platform != "win32":
        raise HarnessError("private_bytes_ctypes: Windows seulement")
    import ctypes
    from ctypes import wintypes

    class PMC(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD),
                    ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
                    ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
                    ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t), ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                    ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t),
                    ("PrivateUsage", ctypes.c_size_t)]

    k32, psapi = ctypes.WinDLL("kernel32", use_last_error=True), ctypes.WinDLL("psapi", use_last_error=True)
    k32.OpenProcess.restype = wintypes.HANDLE
    h = k32.OpenProcess(0x1000 | 0x0010, False, pid)  # QUERY_LIMITED_INFORMATION | VM_READ
    if not h:
        raise HarnessError(f"OpenProcess({pid}) a échoué")
    try:
        pmc = PMC()
        pmc.cb = ctypes.sizeof(PMC)
        if not psapi.GetProcessMemoryInfo(h, ctypes.byref(pmc), pmc.cb):
            raise HarnessError("GetProcessMemoryInfo a échoué")
        return float(pmc.PrivateUsage)
    finally:
        k32.CloseHandle(h)


def typeperf_once(counters: list[str], timeout_s: float = 10.0) -> dict[str, float]:
    """Un échantillon via `typeperf -sc 1` (surcoût ~1 s) ; renvoie {"vram", "ram"}."""
    cp = subprocess.run(["typeperf", *counters, "-sc", "1"], capture_output=True, text=True, timeout=timeout_s)
    if cp.returncode != 0:
        raise HarnessError(f"typeperf: code {cp.returncode}: {cp.stdout.strip()[:200]}")
    rows = parse_typeperf_csv(cp.stdout)
    if not rows:
        raise HarnessError("typeperf: aucun échantillon")
    return rows[-1]


@dataclass(frozen=True)
class MemoryPeaks:
    vram_bytes: float
    ram_bytes: float
    samples: int


def peaks(samples: list[dict[str, float]]) -> MemoryPeaks:
    if not samples:
        raise HarnessError("aucun échantillon mémoire")
    vr = [s["vram"] for s in samples if s["vram"] == s["vram"]]  # NaN = échantillon sans compteur GPU : ignoré (max() y est sensible à l'ordre)
    return MemoryPeaks(max(vr) if vr else float("nan"), max(s["ram"] for s in samples), len(samples))


Sampler = Callable[[int, str], dict[str, float]]


def default_sampler(pid: int, process_name: str) -> dict[str, float]:
    r"""Échantillon {vram, ram}. VRAM: typeperf (compteur GPU, nom anglais invariant ; NaN si absent). RAM: PrivateUsage par
    ctypes = la valeur du compteur Private Bytes (le nom de ce compteur est localisé sous Windows non anglophone:
    « \Processus(..)\Octets privés », donc typeperf avec le chemin anglais échoue)."""
    ram = private_bytes_ctypes(pid)
    try:
        vram = typeperf_once([vram_counter(pid)])["vram"]
    except (HarnessError, OSError, subprocess.TimeoutExpired):
        vram = float("nan")
    return {"vram": vram, "ram": ram}
