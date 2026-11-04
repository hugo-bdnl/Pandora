"""Lance une commande et relÃ¨ve la RAM du processus et de ses descendants (Windows, ctypes, sans dÃ©pendance).

Usage : python measure_process_memory.py LOG.txt -- commande args...
Sortie (stdout et LOG) : pic de PrivateUsage (octets de mÃ©moire privÃ©e engagÃ©e) et de PeakWorkingSetSize relevÃ©s toutes les
50 ms sur le processus lancé (lancer le binaire de test directement, pas `cargo`).
"""
import ctypes, subprocess, sys, time
from ctypes import wintypes

class PMC(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD),
                ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
                ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t), ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t),
                ("PrivateUsage", ctypes.c_size_t)]

k32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi", use_last_error=True)
k32.OpenProcess.restype = wintypes.HANDLE
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_VM_READ = 0x0010

def usage(pid):
    h = k32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
    if not h:
        return None
    try:
        c = PMC(); c.cb = ctypes.sizeof(c)
        if psapi.GetProcessMemoryInfo(h, ctypes.byref(c), c.cb):
            return c.PrivateUsage, c.PeakWorkingSetSize
    finally:
        k32.CloseHandle(h)
    return None

log, cmd = sys.argv[1], sys.argv[3:]
proc = subprocess.Popen(cmd)
peak_private = peak_ws = 0
per_pid_peak = {}
t0 = time.time(); n = 0
while proc.poll() is None:
    pids = [proc.pid]
    total_priv = 0
    total_ws = 0
    for pid in pids:
        u = usage(pid)
        if u:
            total_priv += u[0]; total_ws += u[1]
            per_pid_peak[pid] = max(per_pid_peak.get(pid, 0), u[0])
    peak_private = max(peak_private, total_priv); peak_ws = max(peak_ws, total_ws)
    n += 1
    time.sleep(0.05)
msg = ("commande: %s\ncode de sortie: %s\nduree_s: %.1f\nechantillons: %d (50 ms)\n"
       "pic_memoire_privee_arbre_octets: %d (%.2f Go)\npic_working_set_arbre_octets: %d (%.2f Go)\n"
       "pic_memoire_privee_par_processus: %s\n") % (
    " ".join(cmd), proc.returncode, time.time() - t0, n, peak_private, peak_private / 2**30,
    peak_ws, peak_ws / 2**30, per_pid_peak)
print(msg)
open(log, "w", encoding="utf-8").write(msg)
sys.exit(proc.returncode)
