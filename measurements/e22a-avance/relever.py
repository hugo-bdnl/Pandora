"""Lance un binaire de test et relève le pic de mémoire vive et la charge du PC due aux AUTRES processus (Windows).

    python measurements/e22a-avance/relever.py <nom du relevé> <binaire> <arguments du test...>

Les variables d'environnement PANDORA_E22* passent au test. Ajoute à releves/<nom>.txt la sortie du test et une ligne
« RELEVE ». Charge des autres = temps processeur du PC moins celui du processus lancé, en % des fils matériels : avant
(10 s au repos du test) puis pendant (moyenne, et pire fenêtre de 5 s). Au-delà de 6 Go de mémoire, le test est arrêté.
"""

import ctypes
import os
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
STOP_BYTES = 6_000_000_000
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi", use_last_error=True)


class Memory(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
        (n, ctypes.c_size_t) for n in ("peak_ws", "ws", "qpp", "qp", "qpnp", "qnp", "pagefile", "peak_pagefile")]


def seconds(filetime):
    return ((filetime.dwHighDateTime << 32) | filetime.dwLowDateTime) / 1e7


def system_busy_s():
    idle, kernel, user = (wintypes.FILETIME() for _ in range(3))
    kernel32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
    return seconds(kernel) + seconds(user) - seconds(idle)  # le temps « noyau » contient le temps inactif


def process_sample(handle):
    created, ended, kernel, user = (wintypes.FILETIME() for _ in range(4))
    kernel32.GetProcessTimes(handle, *map(ctypes.byref, (created, ended, kernel, user)))
    memory = Memory()
    memory.cb = ctypes.sizeof(memory)
    psapi.GetProcessMemoryInfo(handle, ctypes.byref(memory), memory.cb)
    return seconds(kernel) + seconds(user), memory.peak_ws


def main():
    name, binary, args = sys.argv[1], sys.argv[2], sys.argv[3:]
    cpus = os.cpu_count()
    start, busy = time.monotonic(), system_busy_s()
    time.sleep(10)
    before = 100 * (system_busy_s() - busy) / (time.monotonic() - start) / cpus

    out = HERE / "releves" / f"{name}.txt"
    out.parent.mkdir(exist_ok=True)
    lines = []
    child = subprocess.Popen([str(Path(binary).resolve()), *args], cwd=ROOT / "crates/world",
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                             errors="replace")
    reader = threading.Thread(target=lambda: lines.extend(child.stdout), daemon=True)
    reader.start()
    handle = int(child._handle)
    begun = time.monotonic()
    marks = [(begun, system_busy_s(), 0.0)]
    peak = 0
    while child.poll() is None:
        time.sleep(0.25)
        own, ws = process_sample(handle)
        peak = max(peak, ws)
        marks.append((time.monotonic(), system_busy_s(), own))
        if ws > STOP_BYTES:
            child.kill()
            lines.append("ARRET : plus de 6 Go\n")
    own, ws = process_sample(handle)
    peak = max(peak, ws)
    marks.append((time.monotonic(), system_busy_s(), own))
    reader.join(30)

    def others(a, b):
        return max(0.0, 100 * ((b[1] - a[1]) - (b[2] - a[2])) / (b[0] - a[0]) / cpus)

    worst, i = 0.0, 0
    for j, mark in enumerate(marks):
        while mark[0] - marks[i][0] > 5:
            worst = max(worst, others(marks[i], mark))
            i += 1
    summary = (f"RELEVE {name} : code {child.returncode}, durée totale {marks[-1][0] - begun:.1f} s, pic de mémoire vive "
               f"{peak / 1e9:.3f} Go, charge des autres avant {before:.1f} %, pendant {others(marks[0], marks[-1]):.1f} % "
               f"(pire fenêtre de 5 s : {worst:.1f} %), {cpus} fils matériels, {time.strftime('%Y-%m-%d %H:%M')}\n")
    home = os.path.expanduser("~")
    text = "".join(lines).replace(home, "~").replace(home.replace("\\", "/"), "~")
    with open(out, "a", encoding="utf-8", newline="\n") as f:
        f.write(text + summary)
    print(text + summary, end="")
    return child.returncode


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
