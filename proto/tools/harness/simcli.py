"""Appel de `pandora-sim` (§ 4.2) : lancement, validation de la sortie, vérification des codes de sortie."""
from __future__ import annotations

import json
import subprocess
import tempfile
from dataclasses import dataclass
from pathlib import Path

from . import contracts
from .errors import ContractViolation, HarnessError

DEFAULT_TIMEOUT_S = 1800.0


@dataclass(frozen=True)
class SimCli:
    """`exe` = préfixe de commande (ex. [chemin/pandora-sim.exe] ou [python, fake_sim.py])."""

    exe: tuple[str, ...]
    variant: str | None = None
    timeout_s: float = DEFAULT_TIMEOUT_S

    def raw(self, args: list[str]) -> subprocess.CompletedProcess:
        try:
            return subprocess.run([*self.exe, *args], capture_output=True, text=True, timeout=self.timeout_s,
                                  encoding="utf-8", errors="replace")
        except subprocess.TimeoutExpired as exc:
            raise HarnessError(f"pandora-sim: délai dépassé ({self.timeout_s} s): {args}") from exc
        except OSError as exc:
            raise HarnessError(f"pandora-sim: lancement impossible ({exc})") from exc

    def run(self, scene: str | Path, years: float, *, eps: str = "1e-9", pn: str = "on", kernel: str = "pairwise",
            threads: int = 1, sample_years: float | None = None, slices: int | None = None,
            snapshot_at_years: float | None = None, out: str | Path | None = None) -> dict:
        """Lance `run` avec tous les arguments explicites (aucune valeur par défaut silencieuse) ; renvoie la sortie validée."""
        with tempfile.TemporaryDirectory(prefix="pandora-qa-") as tmp:
            out_path = Path(out) if out else Path(tmp) / "run.json"
            args = ["run", "--scene", str(scene), "--years", repr(float(years)), "--eps", eps, "--pn", pn,
                    "--kernel", kernel, "--threads", str(threads)]
            if sample_years is not None:
                args += ["--sample-years", repr(float(sample_years))]
            if slices is not None:
                args += ["--slices", str(slices)]
            if snapshot_at_years is not None:
                args += ["--snapshot-at-years", repr(float(snapshot_at_years))]
            args += ["--out", str(out_path)]
            cp = self.raw(args)
            if cp.returncode != 0:
                raise ContractViolation(f"pandora-sim run: code {cp.returncode}; {cp.stderr.strip()[:300]}")
            try:
                data = json.loads(out_path.read_text(encoding="utf-8"))
            except (OSError, ValueError) as exc:
                raise ContractViolation(f"pandora-sim run: --out illisible ({exc})") from exc
            return contracts.validate_sim_output(data, self.variant)

    def procgen(self, *, seed: int, regions: int, per_region: int, version: int, order: str) -> dict:
        with tempfile.TemporaryDirectory(prefix="pandora-qa-") as tmp:
            out_path = Path(tmp) / "procgen.json"
            cp = self.raw(["procgen", "--seed", str(seed), "--regions", str(regions), "--per-region", str(per_region),
                           "--version", str(version), "--order", order, "--out", str(out_path)])
            if cp.returncode != 0:
                raise ContractViolation(f"pandora-sim procgen: code {cp.returncode}; {cp.stderr.strip()[:300]}")
            try:
                data = json.loads(out_path.read_text(encoding="utf-8"))
            except (OSError, ValueError) as exc:
                raise ContractViolation(f"pandora-sim procgen: --out illisible ({exc})") from exc
            return contracts.validate_procgen_output(data, seed, regions, per_region, version)
