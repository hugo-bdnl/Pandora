"""Synthèse de la campagne : un verdict par CA, calculé depuis les contrôles des étapes (`steps/*/measure.json`).

Règles (pures, testées) : INVALIDE si un contrôle de validité de passe échoue (cran 1 an/s non actif), avant tout autre verdict ;
FAIL si au moins un contrôle FAIL ; sinon À TRANCHER s'il y a un ALERT ; sinon PASS ;
CONSIGNÉ pour les CA informatifs (CA-83) sans FAIL ; NON MESURÉ si aucun contrôle n'existe pour le CA (étape sautée ou
interrompue avant ses contrôles). Un CA n'est jamais PASS faute de contrôle.
"""
from __future__ import annotations

from dataclasses import dataclass

from harness.results import ALERT, FAIL, INFO, PASS, SKIP, Check

# CA dans le périmètre de Q3 : (identifiant, libellé, informatif). CA-76 et CA-72 : mesures officielles d'U4 reportées en Q3.
SCOPE: tuple[tuple[str, str, bool], ...] = (
    ("CA-80", "ENF-01 + ENF-05 + ENF-20, scène de référence, 1 an/s, 60 s", False),
    ("CA-81", "ENF-03 démarrage <= 5 s (médiane de 5), dossier portable", False),
    ("CA-82", "ENF-04 pics RAM et VRAM <= 4 Go sur 60 s", False),
    ("CA-83", "ENF-26 scène de charge : consigné, non bloquant", True),
    ("CA-84", "CPU actif du fil de rendu <= 2,0 ms ; path <= 1,2 x B", False),
    ("CA-85", "path : passe planètes <= 0,05 ms par décade >= 10^8 m", False),
    ("CA-76", "EF-31b (3) partie <= 32 Mo, chargement <= 2 s (U4, officiel)", False),
    ("CA-72", "ENF-19 hôte : fuzz 10 min, entrée hostile refusée en temps borné (U4, officiel)", False),
    ("CA-03", "volet Q3 : aucune panique ni plantage sur les exécutions", False),
)

# Étapes dont les contrôles sont TOUS nécessaires à un verdict : jamais de PASS sur données partielles (CA-85 sans `lab path`,
# CA-84 sans `path` ni B, CA-80 sans Tracy...). CA-03 : volet transverse, sans étape propre.
REQUIRED_STEPS: dict[str, tuple[str, ...]] = {
    "CA-80": ("probe", "ca80-scene", "ca80-tracy"), "CA-81": ("probe", "ca81-startup"), "CA-82": ("probe", "ca82-memory"),
    "CA-83": ("ca83-load",), "CA-84": ("ca80-scene", "ca85-lab-path"), "CA-85": ("ca85-lab-path",),   # CA-85 : le `path` seul (spec 003 § 8.8)
    "CA-76": ("u4-game",), "CA-72": ("u4-fuzz",),
}

PASS_V, FAIL_V, ALERT_V, NOTED_V, MISSING_V = "PASS", "FAIL", "À TRANCHER", "CONSIGNÉ", "NON MESURÉ"
INVALID_V = "INVALIDE"   # une passe pilotée a raté son geste (cran 1 an/s non actif) : rien de ce qu'elle a mesuré n'est recevable


@dataclass(frozen=True)
class CaVerdict:
    ca: str
    label: str
    verdict: str
    counts: str


def verdict_for(checks: list[Check], informative: bool = False) -> tuple[str, str]:
    """(verdict, décompte) des contrôles d'un CA."""
    n = {s: sum(1 for c in checks if c.status == s) for s in (PASS, FAIL, ALERT, INFO, SKIP)}
    counts = ", ".join(f"{k} {v}" for k, v in n.items() if v)
    if not checks:
        return MISSING_V, "aucun contrôle"
    if any(c.status == FAIL and c.data.get("invalidates") for c in checks):
        return INVALID_V, counts + " (passe invalide : geste raté ; les autres contrôles ne valent rien)"
    if n[FAIL]:
        return FAIL_V, counts
    if n[ALERT]:
        return ALERT_V, counts
    if informative:
        return NOTED_V, counts
    if n[PASS] == 0:
        return MISSING_V, counts + " (aucun contrôle PASS)"
    if n[SKIP]:
        return ALERT_V, counts + " (contrôle non exécutable)"
    return PASS_V, counts


def verdicts(all_checks: list[Check], steps_present: list[str] | None = None) -> list[CaVerdict]:
    """`steps_present` (noms des étapes jouées) : un CA dont une étape requise manque est NON MESURÉ, sauf s'il a déjà un FAIL."""
    return verdicts_of(SCOPE, REQUIRED_STEPS, all_checks, steps_present)


def verdicts_of(scope: tuple[tuple[str, str, bool], ...], required: dict[str, tuple[str, ...]], all_checks: list[Check],
                steps_present: list[str] | None = None) -> list[CaVerdict]:
    """Même règle pour une autre campagne (périmètre et étapes requises passés en paramètres : lot 4c d'E1.2)."""
    out = []
    for ca, label, informative in scope:
        v, counts = verdict_for([c for c in all_checks if c.ca == ca], informative)
        missing = [s for s in required.get(ca, ()) if steps_present is not None and s not in steps_present]
        if missing and v not in (FAIL_V, INVALID_V):
            v, counts = MISSING_V, f"étape(s) absente(s) : {', '.join(missing)} ({counts})"
        out.append(CaVerdict(ca, label, v, counts))
    return out


def render_summary(vs: list[CaVerdict], header: dict, checks: list[Check], official: bool, notes: list[str], reason: str = "",
                   title: str = "Q3") -> str:
    """summary.md : bandeau officiel ou non, relevé de configuration, verdicts, contrôles non PASS."""
    lines = []
    if official:
        lines.append(f"# Campagne de performance {title} : mesures OFFICIELLES")
    else:
        lines.append(f"# Campagne de performance {title} : " + ("NON OFFICIELLE" if reason else "RÉPÉTITION, NON OFFICIELLE"))
        lines.append("")
        why = reason or "mode répétition ou contrôles de propreté contournés ; durées raccourcies, machine non au repos"
        lines.append(f"> **Ces résultats n'ont aucune valeur de preuve** : {why}. Ne rien en citer dans un rapport de validation.")
    lines += ["", "## Configuration", ""]
    for k, v in header.items():
        lines.append(f"- **{k}** : {v}")
    lines += ["", "## Verdict par critère", "", "| CA | Critère | Verdict | Contrôles |", "|---|---|---|---|"]
    for v in vs:
        lines.append(f"| {v.ca} | {v.label} | **{v.verdict}** | {v.counts} |")
    lines += ["", "FAIL = au moins un contrôle en échec. À TRANCHER = écart non éliminatoire ou attribution manuelle (ALERT). "
              "CONSIGNÉ = critère informatif (CA-83). NON MESURÉ = étape sautée ou interrompue. "
              "INVALIDE = une passe pilotée a raté son geste (cran 1 an/s non actif) : à rejouer, aucune valeur de preuve.", ""]
    notable = [c for c in checks if c.status in (FAIL, ALERT, SKIP)]
    lines += ["## Contrôles FAIL, ALERT et SKIP", ""]
    if notable:
        lines += ["| CA | Contrôle | Mesure | Seuil | Verdict | Détail |", "|---|---|---|---|---|---|"]
        for c in notable:
            cells = [c.ca, c.name, c.measured, c.threshold, c.status, c.detail]
            lines.append("| " + " | ".join(str(x).replace("|", "\\|").replace("\n", " ") for x in cells) + " |")
    else:
        lines.append("Aucun.")
    if notes:
        lines += ["", "## Notes", ""] + [f"- {n}" for n in notes]
    lines += ["", "Détail de chaque étape : `steps/<étape>/measure.md` ; sorties brutes : `raw/<étape>/`.", ""]
    return "\n".join(lines)


def exit_code(vs: list[CaVerdict]) -> int:
    """0 : aucun FAIL ni NON MESURÉ ; 1 : au moins un FAIL, un critère invalide ou non mesuré (À TRANCHER ne fait pas échouer)."""
    return 1 if any(v.verdict in (FAIL_V, MISSING_V, INVALID_V) for v in vs) else 0
