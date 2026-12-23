"""Paramètres de la campagne : version officielle (spec 002 § 7.1, spec 003 § 8) et version répétition (durées courtes)."""
from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path

from . import gestures

# Mesures officielles d'U4 reportées en Q3 (measurements/u4/README.md) et valeurs de la répétition
FUZZ_SECONDS_OFFICIAL = 600     # CA-72, ENF-19 : fuzz de 10 min
BENCH_SCENE = "crates/sim/tests/fixtures/scenes/bench-massive.json"   # 300 corps massifs (ENF-26, partie massive)
BENCH_YEARS = 10.0
BENCH_THREADS = 6               # 6 coeurs physiques du Ryzen 5 5500
PORTABLE_VERSION = "0.0.0-q3"    # make_portable.py --version : dossier Pandora-0.0.0-q3 (le dossier Pandora-0.0.0 existant n'est pas touché)
STEP_ORDER = ("build", "portable", "probe", "ca81-startup", "ca80-scene", "ca82-memory", "ca80-tracy", "ca85-lab-path", "ca83-load",
              "u4-game", "u4-fuzz")
COMPILE_STEPS = ("build", "portable")   # étapes de compilation : le repos de 5 min vient après elles, avant la première mesure


@dataclass(frozen=True)
class Config:
    root: Path
    portable: Path                      # dossier portable (D37) : pandora.exe + data/ + assets/
    out: Path
    official: bool
    rehearsal: bool
    machine: str                        # PANDORA_MACHINE
    timing: gestures.SceneTiming
    warmup_s: float                     # chauffe retirée des statistiques du produit (depuis la première image)
    cran_warmup_s: float                # chauffe retirée APRÈS le changement de vitesse du cran 1 an/s (observé dans frames.csv, product.speed_step_index)
    min_window_s: float
    scene_passes: int                   # passes CA-80 / 84 / 85 (spec 003 § 8 : 3)
    memory_passes: int                  # passes CA-82 avec échantillonnage (séparées des passes de fluidité)
    startup_reps: int                   # CA-81 : médiane de 5
    rest_s: float                       # repos entre deux exécutions (30 s)
    idle_rest_s: float                  # repos avant la première mesure (5 min)
    lab_duration_s: float               # durée de `lab drawcalls` (CA-83)
    path_duration_s: float              # durée de `lab path` : une période complète (60 s) pour parcourir toutes les décades
    lab_warmup_s: float
    lab_passes: int
    bench_reps: int
    bench_years: float
    fuzz_seconds: int
    skip: frozenset[str] = field(default_factory=frozenset)
    only: frozenset[str] = field(default_factory=frozenset)
    idle_cpu_max_pct: float = 10.0

    def selected(self, step: str) -> bool:
        return (not self.only or step in self.only) and step not in self.skip

    @property
    def portable_exe(self) -> Path:
        return self.portable / "pandora.exe"

    @property
    def lab_exe(self) -> Path:
        return self.root / "target" / "release" / "pandora-lab.exe"

    @property
    def sim_exe(self) -> Path:
        return self.root / "target" / "release" / "pandora-sim.exe"

    @property
    def profiling_exe(self) -> Path:
        return self.root / "target" / "q3-profiling" / "release" / "pandora.exe"

    def raw(self, step: str) -> Path:
        return self.out / "raw" / step


def official_config(root: Path, portable: Path, out: Path, machine: str, **over) -> Config:
    base = dict(root=root, portable=portable, out=out, official=True, rehearsal=False, machine=machine,
                timing=gestures.OFFICIAL, warmup_s=10.0, cran_warmup_s=10.0, min_window_s=60.0, scene_passes=3, memory_passes=2, startup_reps=5,
                rest_s=30.0, idle_rest_s=300.0, lab_duration_s=60.0, path_duration_s=60.0, lab_warmup_s=10.0, lab_passes=3, bench_reps=3, bench_years=BENCH_YEARS,
                fuzz_seconds=FUZZ_SECONDS_OFFICIAL)
    base.update(over)
    return Config(**base)


# Répétition : chauffe de 8 s (et non 3 s) : saut de date vers 4,6 s et clic sur le cran 1 an/s vers 6,0 s après la première image
# (répétition q3-jump) ; avec 3 s la fenêtre contenait le saut et 1,4 s à l'arrêt avant le cran (débit -1,593 an/s).
def rehearsal_config(root: Path, portable: Path, out: Path, machine: str, **over) -> Config:
    base = dict(root=root, portable=portable, out=out, official=False, rehearsal=True, machine=machine,
                timing=gestures.REHEARSAL, warmup_s=8.0, cran_warmup_s=2.0, min_window_s=8.0, scene_passes=1, memory_passes=1, startup_reps=2,
                rest_s=2.0, idle_rest_s=3.0, lab_duration_s=8.0, path_duration_s=60.0, lab_warmup_s=2.0, lab_passes=1, bench_reps=1, bench_years=1.0,
                fuzz_seconds=60)
    base.update(over)
    return Config(**base)
