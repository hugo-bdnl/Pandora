"""Statistiques de frames.csv (ENF-01) : `python stats.py <dossier> [secondes_finales]`. Sans second argument, toute la
course ; sinon seulement les N dernieres secondes (regime etabli, apres les gestes de mise en place)."""
import csv, statistics, sys

def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(round((len(v) - 1) * p)))]

rows = list(csv.DictReader(open(sys.argv[1] + "/frames.csv")))
t_all = [float(r["t_wall_s"]) for r in rows]
if len(sys.argv) > 2:
    cut = t_all[-1] - float(sys.argv[2])
    rows = [r for r, t in zip(rows, t_all) if t >= cut]
t = [float(r["t_wall_s"]) for r in rows]
dt = [(t[i + 1] - t[i]) * 1000 for i in range(len(t) - 1)]
print(sys.argv[1], "images", len(rows), "duree %.1f s" % (t[-1] - t[0]))
print("  intervalle : mediane %.3f ms (%.1f i/s), p99 %.3f ms, max %.3f ms" % (statistics.median(dt), 1000 / statistics.median(dt), pct(dt, .99), max(dt)))
print("  i/s moyen %.1f" % ((len(t) - 1) / (t[-1] - t[0])))
for c in ("cpu_frame_ms", "cpu_active_ms", "gpu_total_ms"):
    if c in rows[0]:
        v = [float(r[c]) for r in rows]
        print("  %s : mediane %.4f p99 %.4f max %.4f" % (c, statistics.median(v), pct(v, .99), max(v)))
print("  images avec horloge bridee :", sum(int(r["sim_clamped"]) for r in rows))
