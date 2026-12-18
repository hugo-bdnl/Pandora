"""Comparaison de CA-104 : événements sur la trajectoire Pandora contre la trajectoire Horizons (même module `detect`), et
contrôle de l'algorithme contre NASA (`TOL-75`). Écrit les tableaux Markdown et un CSV des écarts.

Usage, depuis `tools/` :
    python -m event_bench.compare --horizons ../measurements/q4-e1.2/horizons --pandora ../measurements/q4-e1.2/pandora \
        --md ../measurements/q4-e1.2/ca104-evenements.md --csv ../measurements/q4-e1.2/ca104-ecarts.csv
"""
from __future__ import annotations

import argparse
import csv
import json
import sys
from dataclasses import dataclass
from pathlib import Path

from . import bench, detect, track, windows
from .bench import Analysis, GALILEANS

TOL_64_S = 60.0
TOL_65_S = 120.0
TOL_75_S = 30.0
TOL_75_RADIUS_DEG = 0.005
DAY_S = 86400.0

# Références NASA (GSFC, Fred Espenak), consultées le 2026-12-17 (UTC) ; instants en TD (= TT ; TT - TDB < 2 ms).
# - LE2026Mar03T.pdf (https://eclipse.gsfc.nasa.gov/LEplot/LEplot2001/LE2026Mar03T.pdf) : grand maximum 11:34:52,1 TD ; rayons
#   U. Radius 0,6983 degré, P. Radius 1,2361 degré ; contacts en UT avec DeltaT = 75 s : U1 09:50:00, U2 11:04:26, U3 12:02:45,
#   U4 13:17:10 ; règle de Danjon (CdT), éphémérides VSOP87 / ELP2000-85.
# - Tableaux « Lunar Eclipses: 2021-2030 » (LEdecade2021.html) et « 2031-2040 » (LEdecade2031.html), colonne « TD of Greatest
#   Eclipse » : 2026 Mar 03 11:34:52 ; 2036 Feb 11 22:13:06.
# - Tableaux « Solar Eclipses: 2021-2030 » (SEdecade2021.html) et « 2031-2040 » (SEdecade2031.html), « TD of Greatest Eclipse :
#   instant où l'axe de l'ombre de la Lune passe au plus près du centre de la Terre » : 2026 Aug 12 17:47:05 ; 2035 Sep 02 01:56:46.
NASA_MAX_TD_S = {
    "lunar-2026-03-03": windows.tdb_s("2026-03-03 11:34") + 52.1,
    "solar-2026-08-12": windows.tdb_s("2026-08-12 17:47") + 5.0,
    "solar-2035-09-02": windows.tdb_s("2035-09-02 01:56") + 46.0,
    "lunar-2036-02-11": windows.tdb_s("2036-02-11 22:13") + 6.0,
}
NASA_2026_UMBRA_DEG, NASA_2026_PENUMBRA_DEG = 0.6983, 1.2361
DELTA_T_2026_S = 75.0
NASA_2026_CONTACTS_UT = {"U1": "2026-03-03 09:50", "U2": "2026-03-03 11:04", "U3": "2026-03-03 12:02", "U4": "2026-03-03 13:17"}
NASA_2026_CONTACT_SECONDS = {"U1": 0.0, "U2": 26.0, "U3": 45.0, "U4": 10.0}


def nasa_contact_td(name: str) -> float:
    return windows.tdb_s(NASA_2026_CONTACTS_UT[name]) + NASA_2026_CONTACT_SECONDS[name] + DELTA_T_2026_S


@dataclass(frozen=True)
class Row:
    group: str
    label: str
    horizons_s: float
    pandora_s: float
    tolerance_s: float
    tol: str

    @property
    def delta_s(self) -> float:
        return self.pandora_s - self.horizons_s

    @property
    def verdict(self) -> str:
        return "PASS" if abs(self.delta_s) <= self.tolerance_s else "FAIL"

    @property
    def margin(self) -> float:
        d = abs(self.delta_s)
        return float("inf") if d == 0.0 else self.tolerance_s / d


def earth_rows(h: Analysis, p: Analysis) -> list[Row]:
    rows: list[Row] = []
    for name in ("lunar-2036-02-11",):
        a, b = h.lunar[name], p.lunar[name]
        rows.append(Row("lunar", f"{name} maximum", a.maximum_s, b.maximum_s, TOL_64_S, "TOL-64"))
        for c in ("U1", "U2", "U3", "U4"):
            rows.append(Row("lunar", f"{name} {c}", a.contacts_s[c], b.contacts_s[c], TOL_64_S, "TOL-64"))
    rows.append(Row("solar", "solar-2035-09-02 maximum", h.solar["solar-2035-09-02"].maximum_s,
                    p.solar["solar-2035-09-02"].maximum_s, TOL_64_S, "TOL-64"))
    return rows


def transit_rows(h: Analysis, p: Analysis) -> tuple[list[Row], list[str]]:
    """Les deux premiers transits (après 2036-01-01 00:00 TDB pour Io, Europe, Ganymède ; deux premiers de paramètre
    d'impact <= 0,95 après 2037-05-15 00:00 TDB pour Callisto), sur le balayage, entrée et sortie ; Pandora et Horizons
    doivent donner le même ensemble d'événements."""
    rows: list[Row] = []
    notes: list[str] = []
    after = {"scan-2036-01": windows.tdb_s("2036-01-01 00:00"), "scan-2037-05": windows.tdb_s("2037-05-15 00:00")}
    for moon in GALILEANS:
        scan = "scan-2037-05" if moon == "Callisto" else "scan-2036-01"
        limit = 0.95 if moon == "Callisto" else 1.0
        a = bench.first_transits(h, scan, moon, after[scan], 2, limit)
        b = bench.first_transits(p, scan, moon, after[scan], 2, limit)
        if len(a) != 2 or len(b) != 2:
            notes.append(f"{moon} : {len(a)} transits Horizons et {len(b)} Pandora trouvés (2 attendus)")
        for k, (ta, tb) in enumerate(zip(a, b), start=1):
            rows.append(Row("transit", f"{moon} #{k} entrée (b = {ta.impact:.3f})", ta.entry_s, tb.entry_s, TOL_65_S, "TOL-65"))
            rows.append(Row("transit", f"{moon} #{k} sortie", ta.exit_s, tb.exit_s, TOL_65_S, "TOL-65"))
            rows.append(Row("transit-info", f"{moon} #{k} milieu", ta.middle_s, tb.middle_s, TOL_65_S, "TOL-65 (info)"))
    return rows, notes


def completeness(h: Analysis, p: Analysis) -> list[str]:
    """Le balayage voit le même nombre de transits sur les deux trajectoires, lune par lune (aucun événement oublié ou ajouté)."""
    out = []
    for scan in ("scan-2036-01", "scan-2037-05"):
        for moon in GALILEANS:
            a, b = h.transits[(scan, moon)], p.transits[(scan, moon)]
            if a or b:
                worst = max((abs(x.entry_s - y.entry_s) for x, y in zip(a, b)), default=0.0)
                same = "même ensemble" if len(a) == len(b) else "ENSEMBLES DIFFÉRENTS"
                out.append(f"{scan} {moon} : Horizons {len(a)}, Pandora {len(b)} ({same}) ; plus grand écart d'entrée {worst:.2f} s")
    return out


def nasa_rows(h: Analysis, p: Analysis) -> list[tuple[str, str, float, float, float, str]]:
    """(libellé, source, valeur Horizons, valeur Pandora, NASA, verdict) du maximum de chaque éclipse, écart en s à NASA."""
    out = []
    for name, nasa in NASA_MAX_TD_S.items():
        a = (h.lunar.get(name) or h.solar[name]).maximum_s
        b = (p.lunar.get(name) or p.solar[name]).maximum_s
        out.append((name, "TOL-75" if "2026" in name else "info (2035-36 : TOL-64 est entre trajectoires)", a - nasa, b - nasa, nasa, ""))
    return out


def fmt_t(t: float) -> str:
    return windows.calendar_of(t)


def render(h: Analysis, p: Analysis, h_dir: Path, p_dir: Path) -> tuple[str, list[Row]]:
    lines: list[str] = []
    e_rows = earth_rows(h, p)
    t_rows, notes = transit_rows(h, p)
    all_rows = e_rows + t_rows
    lines += ["## CA-104 (a) : instants sur la trajectoire Pandora contre la trajectoire Horizons, même algorithme", "",
              "| Événement | Horizons (TDB) | Pandora (TDB) | Écart Pandora - Horizons (s) | Seuil (s) | Marge | Verdict |", "|---|---|---|---|---|---|---|"]
    for r in all_rows:
        lines.append(f"| {r.label} | {fmt_t(r.horizons_s)} | {fmt_t(r.pandora_s)} | {r.delta_s:+.3f} | {r.tolerance_s:g} ({r.tol}) | "
                     f"{'inf' if r.margin == float('inf') else f'{r.margin:.1f}'} | {r.verdict if r.group != 'transit-info' else 'info'} |")
    lines += [""]
    lines += notes + [""] if notes else []
    lines += ["Balayage (aucun événement oublié) :", ""] + [f"- {c}" for c in completeness(h, p)] + [""]
    # NASA
    lines += ["## CA-104 (b) : l'algorithme contre NASA, instants du maximum (TD)", "",
              "| Éclipse | NASA (TD) | Horizons - NASA (s) | Pandora - NASA (s) | Seuil (s) | Verdict |", "|---|---|---|---|---|---|"]
    for name, nasa in NASA_MAX_TD_S.items():
        a = (h.lunar.get(name) or h.solar[name]).maximum_s - nasa
        b = (p.lunar.get(name) or p.solar[name]).maximum_s - nasa
        binding = "2026" in name
        verdict = ("PASS" if abs(b) <= TOL_75_S else "FAIL") if binding else "info"
        lines.append(f"| {name} | {fmt_t(nasa)} | {a:+.2f} | {b:+.2f} | {TOL_75_S:g} (TOL-75) | {verdict} |")
    lines += [""]
    lh, lp = h.lunar["lunar-2026-03-03"], p.lunar["lunar-2026-03-03"]
    uh, ph = bench.umbra_penumbra_deg(lh)
    up, pp = bench.umbra_penumbra_deg(lp)
    lines += ["Rayons angulaires de l'ombre et de la pénombre au maximum du 2026-03-03 (degrés, TOL-75 : 0,005) :", "",
              "| Grandeur | NASA | Horizons | Pandora | Pandora - NASA | Verdict |", "|---|---|---|---|---|---|"]
    for lab, nasa, vh, vp in (("ombre (U. Radius)", NASA_2026_UMBRA_DEG, uh, up), ("pénombre (P. Radius)", NASA_2026_PENUMBRA_DEG, ph, pp)):
        lines.append(f"| {lab} | {nasa} | {vh:.4f} | {vp:.4f} | {vp - nasa:+.4f} | {'PASS' if abs(vp - nasa) <= TOL_75_RADIUS_DEG else 'FAIL'} |")
    lines += ["", "Contacts de l'ombre du 2026-03-03 contre NASA (information : TOL-75 ne porte que sur le maximum et les rayons ; NASA donne les contacts en UT, convertis avec DeltaT = 75 s) :", "",
              "| Contact | NASA (TD) | Horizons - NASA (s) | Pandora - NASA (s) |", "|---|---|---|---|"]
    for c in ("U1", "U2", "U3", "U4"):
        n = nasa_contact_td(c)
        lines.append(f"| {c} | {fmt_t(n)} | {lh.contacts_s[c] - n:+.1f} | {lp.contacts_s[c] - n:+.1f} |")
    lines.append("")
    return "\n".join(lines), all_rows


def interpolation_report(h_dir: Path, p_dir: Path) -> list[str]:
    """Erreur de l'interpolation de Hermite : décimation par 2 (pas de 4 min) puis écart aux états omis, par fenêtre et par
    dossier ; l'erreur au pas de 2 min est environ 16 fois plus petite (ordre h^4)."""
    out = ["| Fenêtre | Dossier | Écart maximal à 4 min (m) |", "|---|---|---|"]
    for w in windows.WINDOWS:
        if w.step_s != 120:
            continue
        for label, d in (("Horizons", h_dir), ("Pandora", p_dir)):
            tracks = bench.load_window(d, w)
            worst = max(track.hermite_error_check(t, 2) for t in tracks.values())
            out.append(f"| {w.name} | {label} | {worst:.3g} |")
    return out


def scan_vs_window(a: Analysis, label: str) -> list[str]:
    """Instants d'entrée et de sortie trouvés sur les fenêtres de 2 min contre ceux du balayage de 30 min (même trajectoire) :
    l'écart mesure l'erreur de l'interpolation de Hermite à 30 min sur un événement."""
    out = []
    for (win, moon), transits in sorted(a.transits.items()):
        if win.startswith("scan") or not transits:
            continue
        scan = "scan-2037-05" if win.startswith("jup-2037") else "scan-2036-01"
        for t in transits:
            near = [u for u in a.transits[(scan, moon)] if abs(u.entry_s - t.entry_s) < 900.0]
            if not near:
                out.append(f"- {label} {win} {moon} : transit absent du balayage (entrée {fmt_t(t.entry_s)})")
                continue
            u = near[0]
            out.append(f"- {label} {win} {moon} : entrée {t.entry_s - u.entry_s:+.3f} s, sortie {t.exit_s - u.exit_s:+.3f} s "
                       f"(fenêtre de 2 min moins balayage de 30 min)")
    return out


def data_consistency(h_dir: Path, root: Path) -> list[str]:
    """Les échantillons Horizons demandés (Soleil, Terre, Lune, barycentre 5) aux nœuds 00:00 TDB contre `data/ephemeris/` (même
    source DE441, extraction du 2026-10-27) : valide les paramètres de requête de `fetch`."""
    names = {"Sun": "Sun", "Earth": "Earth", "Moon": "Moon"}
    out = ["| Fenêtre | Corps | Nœud (TDB) | Écart à data/ephemeris (m) |", "|---|---|---|---|"]
    for w in windows.WINDOWS:
        tr = bench.load_window(h_dir, w)
        year_cache: dict[int, dict] = {}
        for k in range(0, int((w.stop_tdb_s - w.start_tdb_s) // 86400) + 2):
            pass
        for body in (("Sun", "Earth", "Moon") if w.group == "earth" else ("Sun",)):
            for t in tr[body].t:
                if (t - 1136030400.0) % 86400.0 != 0.0:
                    continue
                year = int(windows.calendar_of(t)[:4])
                f = year_cache.setdefault(year, json.loads((root / "data" / "ephemeris" / f"{year}.json").read_text(encoding="utf-8")))
                i = int(round((t - f["first_epoch_tdb_s"]) / f["step_s"]))
                bd = next(b for b in f["bodies"] if b["name"] == names[body])
                ref = bd["states"][i][:3]
                p = tr[body].position(t)
                d = sum((p[c] - ref[c]) ** 2 for c in range(3)) ** 0.5
                out.append(f"| {w.name} | {body} | {fmt_t(t)} | {d:.4g} |")
    return out


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--horizons", type=Path, required=True)
    parser.add_argument("--pandora", type=Path, required=True)
    parser.add_argument("--md", type=Path, required=True)
    parser.add_argument("--csv", type=Path, required=True)
    parser.add_argument("--root", type=Path, default=Path(".."))
    args = parser.parse_args(argv)
    h, p = bench.analyse(args.horizons), bench.analyse(args.pandora)
    text, rows = render(h, p, args.horizons, args.pandora)
    text += "\n## Contrôles du banc\n\n### Interpolation de Hermite\n\n" + "\n".join(interpolation_report(args.horizons, args.pandora))
    text += "\n\n### Fenêtres de 2 min contre balayage de 30 min (interpolation de Hermite sur un événement)\n\n"
    text += "\n".join(scan_vs_window(h, "Horizons") + scan_vs_window(p, "Pandora"))
    text += "\n\n### Requêtes Horizons contre `data/ephemeris/`\n\n" + "\n".join(data_consistency(args.horizons, args.root)) + "\n"
    args.md.write_text(text, encoding="utf-8")
    with open(args.csv, "w", newline="", encoding="utf-8") as handle:
        w = csv.writer(handle)
        w.writerow(["groupe", "evenement", "horizons_tdb_s", "pandora_tdb_s", "ecart_s", "seuil_s", "tol", "verdict"])
        for r in rows:
            w.writerow([r.group, r.label, f"{r.horizons_s:.3f}", f"{r.pandora_s:.3f}", f"{r.delta_s:+.3f}", r.tolerance_s, r.tol,
                        r.verdict if r.group != "transit-info" else "info"])
    return 1 if any(r.verdict == "FAIL" for r in rows if r.group != "transit-info") else 0


if __name__ == "__main__":
    if __package__ in (None, ""):
        sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    raise SystemExit(main())
