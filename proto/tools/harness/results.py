"""Résultat d'un contrôle (une ligne du tableau de validation) et rendu Markdown / JSON."""
from __future__ import annotations

from dataclasses import asdict, dataclass, field
from typing import Any

PASS, FAIL, INFO, ALERT, SKIP = "PASS", "FAIL", "INFO", "ALERT", "SKIP"
STATUSES = (PASS, FAIL, INFO, ALERT, SKIP)


@dataclass(frozen=True)
class Check:
    """Un contrôle : critère, mesure, seuil, verdict.

    status : PASS / FAIL (verdict), INFO (valeur consignée, critère informatif), ALERT (hors cible non éliminatoire),
    SKIP (non exécutable, raison dans detail).
    """

    ca: str
    name: str
    status: str
    measured: str = ""
    threshold: str = ""
    tol: str = ""
    detail: str = ""
    data: dict[str, Any] = field(default_factory=dict)

    def __post_init__(self) -> None:
        if self.status not in STATUSES:
            raise ValueError(f"statut inconnu: {self.status}")

    @property
    def ok(self) -> bool:
        return self.status != FAIL


def verdict(passed: bool) -> str:
    return PASS if passed else FAIL


def any_fail(checks: list[Check]) -> bool:
    return any(c.status == FAIL for c in checks)


def to_markdown(checks: list[Check]) -> str:
    rows = ["| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |", "|---|---|---|---|---|---|---|"]
    for c in checks:
        cells = [c.ca, c.name, c.measured, c.threshold, c.tol, c.status, c.detail]
        rows.append("| " + " | ".join(str(x).replace("|", "\\|").replace("\n", " ") for x in cells) + " |")
    return "\n".join(rows) + "\n"


def to_jsonable(checks: list[Check]) -> list[dict[str, Any]]:
    return [asdict(c) for c in checks]
