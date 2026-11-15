"""Part du temps CPU actif attribuée aux zones Tracy nommées, FRAME PAR FRAME (CA-11, spec 003 § 5.2).

Usage (Python 3.12, bibliothèque standard) :
    python -X utf8 measurements/t-e1/tracy_share.py TRACE.tracy RUN_DIR [--csvexport CHEMIN] [--warmup-s S]

Méthode (ne tend pas vers 100 % par construction) :
- `tracy-csvexport -u` donne chaque événement de zone (début, durée) du fil de rendu ; le temps PROPRE d'une zone est sa
  durée moins celle de ses zones filles directes (« wgpu » est imbriquée dans « notre code » : rien n'est compté deux fois) ;
- la zone « pilote » (`queue.present`) est une attente de présentation, exclue de `cpu_active_ms` (§ 5.2) : elle sert de
  MARQUE DE FRAME. La frame k va de la fin de la k-ième zone « pilote » précédente à la fin de la k-ième : elle contient
  donc le travail de l'application avant `Renderer::render` (état de simulation, pont), l'enregistrement et la soumission ;
- l'attente des timestamps (`FrameGraph::begin_frame`) et l'acquisition de l'image sont HORS de toute zone : elles ne
  comptent pas dans l'attribué, et `cpu_active_ms` les exclut ;
- pour chaque frame de la fenêtre mesurée : attribué_k = temps propre « notre code » + « wgpu » dans la frame ;
  part_k = attribué_k / `cpu_active_ms` de la ligne k de `frames.csv` (les deux séries doivent avoir le même nombre de
  frames : aucune frame sautée). Tout travail actif hors zone (trou de couverture) fait baisser la part : elle peut
  tomber sous 90 %. Les zones elles-mêmes coûtent un peu (ouverture Tracy), ce qui la relève légèrement.
"""

import argparse
import csv
import statistics
import subprocess
import sys
from pathlib import Path

DEFAULT_CSVEXPORT = (
    Path.home()
    / "AppData/Local/Microsoft/WinGet/Packages/wolfpld.tracy_Microsoft.Winget.Source_8wekyb3d8bbwe"
    / "tracy-csvexport.exe"
)
ATTRIBUTED = ("notre code", "wgpu")
FRAME_MARK = "pilote"


def zone_events(csvexport: Path, trace: Path) -> list[tuple[int, int, str]]:
    out = subprocess.run(
        [str(csvexport), "-u", str(trace)], capture_output=True, text=True, encoding="utf-8", check=True
    ).stdout
    events = []
    for row in csv.DictReader(out.splitlines()):
        events.append((int(row["ns_since_start"]), int(row["exec_time_ns"]), row["name"]))
    # Parent avant fils : début croissant, durée décroissante.
    events.sort(key=lambda e: (e[0], -e[1]))
    return events


def self_times(events: list[tuple[int, int, str]]) -> list[int]:
    """Temps propre de chaque événement (même ordre que `events`), par pile d'imbrication."""
    own = [e[1] for e in events]
    stack: list[int] = []
    for i, (start, duration, _name) in enumerate(events):
        while stack and events[stack[-1]][0] + events[stack[-1]][1] <= start:
            stack.pop()
        if stack:
            own[stack[-1]] -= duration
        stack.append(i)
    return own


def per_frame_attributed_ms(events, own) -> list[float]:
    """Temps propre attribué (notre code + wgpu), en ms, pour chaque frame délimitée par les zones « pilote »."""
    frames: list[float] = []
    current = 0
    for (start, duration, name), self_ns in zip(events, own, strict=True):
        if name == FRAME_MARK:
            frames.append(current / 1.0e6)
            current = 0
        elif name in ATTRIBUTED:
            current += self_ns
    return frames


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("trace", type=Path)
    parser.add_argument("run_dir", type=Path)
    parser.add_argument("--csvexport", type=Path, default=DEFAULT_CSVEXPORT)
    parser.add_argument("--warmup-s", type=float, default=0.0, help="chauffe retirée de frames.csv")
    args = parser.parse_args()

    events = zone_events(args.csvexport, args.trace)
    attributed = per_frame_attributed_ms(events, self_times(events))
    rows = list(csv.DictReader((args.run_dir / "frames.csv").open(encoding="utf-8")))
    if len(rows) != len(attributed):
        sys.exit(
            f"{len(rows)} frames dans frames.csv mais {len(attributed)} marques « {FRAME_MARK} » dans la capture : "
            "frames sautées ou capture tronquée, comparaison frame par frame impossible"
        )
    pairs = [
        (attributed[k], float(r["cpu_active_ms"]))
        for k, r in enumerate(rows)
        if float(r["t_wall_s"]) >= args.warmup_s and float(r["cpu_active_ms"]) > 0.0
    ]
    # Une frame sautée (pas de `present`, pas de ligne dans frames.csv) reporte ses zones sur la frame suivante :
    # sa part dépasse 100 %. On plafonne l'attribué de chaque frame à son temps actif (biais vers le bas seulement)
    # et on compte ces frames pour qu'un excès systématique se voie.
    over = sum(1 for a, active in pairs if a > active)
    pairs = [(min(a, active), active) for a, active in pairs]
    shares = [100.0 * a / active for a, active in pairs]
    total = 100.0 * sum(a for a, _ in pairs) / sum(active for _, active in pairs)
    below = sum(1 for s in shares if s < 90.0)
    print(f"frames dont l'attribué dépassait l'actif (plafonnées à 100 %) : {over}")
    ordered = sorted(shares)
    print(f"frames comparées : {len(pairs)} (chauffe de {args.warmup_s} s retirée)")
    print(f"cpu_active_ms : moyenne {statistics.fmean(a for _, a in pairs):.4f}, médiane {statistics.median(a for _, a in pairs):.4f}")
    print(f"attribué (notre code + wgpu, temps propre) : moyenne {statistics.fmean(a for a, _ in pairs):.4f} ms par frame")
    print(f"part globale (somme attribué / somme actif) : {total:.1f} %  (seuil CA-11 : 90 %)")
    print(
        f"part par frame : médiane {statistics.median(shares):.1f} %, p10 {ordered[len(ordered) // 10]:.1f} %, "
        f"min {ordered[0]:.1f} % ; {below} frames sur {len(shares)} sous 90 %"
    )


if __name__ == "__main__":
    main()
