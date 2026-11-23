"""Mise en veille de Windows pendant la campagne : empêchement (SetThreadExecutionState) et contrôle après coup (journal système).

Origine : le fuzz officiel de la première campagne a été invalidé par une veille (Kernel-Power 42 à 06:27:41). Le programme
empêche la veille du début à la fin de la campagne, rétablit l'état en sortie (y compris sur exception), puis interroge le
journal `System` (fournisseur Microsoft-Windows-Kernel-Power) sur l'intervalle de la campagne : une veille consignée rend la
campagne NON OFFICIELLE. Un journal illisible est traité de même (rien n'est prouvé).

Événements retenus (Microsoft-Windows-Kernel-Power) :
  - 42  : « le système entre en veille » (S3, veille classique) ;
  - 506 : « le système entre en veille moderne / Connected Standby » (S0ix, machines Modern Standby), où le 42 n'est pas émis.
Événements écartés exprès :
  - 107 : reprise de la veille classique ; 507 : sortie de la veille moderne. Ce sont des SORTIES : compter 507 doublerait chaque
    veille (506 + 507) et ferait compter une reprise survenue juste après le début de la campagne comme une veille ;
  - extinction d'écran seule : aucun événement 42/506 tant que le système reste éveillé ; la campagne garde de plus l'écran allumé
    (ES_DISPLAY_REQUIRED). Une extinction d'écran ne rend donc jamais la campagne non officielle.
Limite : ce poste est en S3 (pas de veille moderne, voir `powercfg /a`) ; la sémantique de 506/507 vient de la documentation
Microsoft, elle n'a pas pu être observée dans le journal de ce poste (cas couvert par des tests sur sortie simulée).
"""
from __future__ import annotations

import subprocess
import sys
from dataclasses import dataclass
from datetime import datetime, timezone
from typing import Callable

ES_CONTINUOUS = 0x80000000
ES_SYSTEM_REQUIRED = 0x00000001
ES_DISPLAY_REQUIRED = 0x00000002
KEEP_AWAKE = ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
SLEEP_EVENT_IDS = (42, 506)              # Kernel-Power : entrée en veille classique (S3) / en veille moderne (S0ix) ; JAMAIS 107 ni 507 (sorties)
SLEEP_EVENT_LABEL = "Kernel-Power 42/506"
QUERY_OK = "QUERY-OK"                    # dernière ligne de la sortie PowerShell : la requête a bien été exécutée

SetState = Callable[[int], int]


class PowerError(RuntimeError):
    """Impossible d'empêcher la veille (SetThreadExecutionState a échoué ou n'existe pas sur cette plateforme)."""


def windows_set_state(flags: int) -> int:
    """`SetThreadExecutionState` ; rend l'état précédent, 0 en cas d'échec."""
    import ctypes
    kernel32 = ctypes.windll.kernel32                         # type: ignore[attr-defined]
    kernel32.SetThreadExecutionState.restype = ctypes.c_uint32
    kernel32.SetThreadExecutionState.argtypes = [ctypes.c_uint32]
    return int(kernel32.SetThreadExecutionState(flags))


def default_set_state() -> SetState:
    if sys.platform != "win32":
        raise PowerError("SetThreadExecutionState n'existe que sous Windows : veille non empêchée")
    return windows_set_state


def run_awake(body: Callable[[], int], set_state: SetState | None = None) -> int:
    """Joue `body` avec la veille et l'extinction de l'écran empêchées ; rétablit l'état dans tous les cas (exception comprise).
    Lève `PowerError` AVANT `body` si l'empêchement échoue : une campagne qui pourrait s'endormir ne démarre pas."""
    setter = set_state if set_state is not None else default_set_state()
    if setter(KEEP_AWAKE) == 0:
        raise PowerError("SetThreadExecutionState a échoué (retour 0) : la veille ne peut pas être empêchée")
    try:
        return body()
    finally:
        setter(ES_CONTINUOUS)


# --------------------------------------------------------------------------------------------------------------------
# contrôle après coup
# --------------------------------------------------------------------------------------------------------------------
@dataclass(frozen=True)
class SleepCheck:
    """`sleeps` : instants UTC des veilles ; `error` : raison si le journal n'a pas pu être interrogé (alors `proven` est faux)."""

    start: datetime
    end: datetime
    sleeps: tuple[datetime, ...] = ()
    error: str = ""

    @property
    def proven(self) -> bool:
        return not self.error

    @property
    def clean(self) -> bool:
        """Vrai seulement si le journal a été lu ET ne contient aucune veille."""
        return self.proven and not self.sleeps

    def describe(self) -> str:
        span = f"{self.start:%Y-%m-%d %H:%M:%S} à {self.end:%Y-%m-%d %H:%M:%S} UTC"
        if self.error:
            return f"journal système illisible ({self.error}) sur {span} : absence de veille non prouvée"
        if self.sleeps:
            return f"{len(self.sleeps)} veille(s) ({SLEEP_EVENT_LABEL}) sur {span} : " + ", ".join(f"{s:%H:%M:%S}Z" for s in self.sleeps)
        return f"aucune veille ({SLEEP_EVENT_LABEL}) sur {span}"


def powershell_query(start: datetime, end: datetime) -> list[str]:
    """Commande PowerShell : une ligne ISO UTC par événement 42 ou 506, puis `QUERY-OK` ; aucun événement n'est un succès."""
    local = lambda d: d.astimezone().strftime("%Y-%m-%dT%H:%M:%S")      # noqa: E731 - StartTime / EndTime sont en heure locale
    script = (
        "$ErrorActionPreference = 'Stop'; "
        "try { "
        f"Get-WinEvent -FilterHashtable @{{LogName='System'; ProviderName='Microsoft-Windows-Kernel-Power'; Id={','.join(map(str, SLEEP_EVENT_IDS))}; "
        f"StartTime=[datetime]'{local(start)}'; EndTime=[datetime]'{local(end)}'}} | "
        "ForEach-Object { $_.TimeCreated.ToUniversalTime().ToString('o') } "
        "} catch { if ($_.FullyQualifiedErrorId -notlike 'NoMatchingEventsFound*') { Write-Error $_; exit 3 } }; "
        f"Write-Output '{QUERY_OK}'"
    )
    return ["powershell", "-NoProfile", "-NonInteractive", "-Command", script]


def parse_query_output(text: str) -> tuple[list[datetime], str]:
    """(instants UTC, erreur). Sans la ligne `QUERY-OK`, la requête est réputée avoir échoué."""
    lines = [ln.strip() for ln in text.splitlines() if ln.strip()]
    if not lines or lines[-1] != QUERY_OK:
        return [], "requête non aboutie : " + (" ".join(lines)[-200:] or "sortie vide")
    out: list[datetime] = []
    for ln in lines[:-1]:
        try:
            out.append(_parse_iso_utc(ln))
        except ValueError:
            return [], f"horodatage illisible : {ln!r}"
    return sorted(out), ""


def _parse_iso_utc(text: str) -> datetime:
    """`2026-11-19T05:27:41.7088072Z` (7 décimales côté .NET) vers un datetime UTC."""
    body = text.rstrip("Z")
    if "." in body:
        head, frac = body.split(".", 1)
        body = f"{head}.{frac[:6]}"
    return datetime.fromisoformat(body).replace(tzinfo=timezone.utc)


def run_query(start: datetime, end: datetime) -> str:
    cp = subprocess.run(powershell_query(start, end), capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120)
    return (cp.stdout or "") + (cp.stderr or "" if cp.returncode else "")


def check_sleeps(start: datetime, end: datetime, query: Callable[[datetime, datetime], str] = run_query) -> SleepCheck:
    """Veilles (Kernel-Power 42 et 506) du journal système entre `start` et `end` (datetimes aware). Une panne de la requête
    n'est jamais une absence de veille : `error` est renseigné."""
    try:
        text = query(start, end)
    except (OSError, subprocess.SubprocessError) as exc:
        return SleepCheck(start, end, error=f"{type(exc).__name__}: {exc}"[:200])
    sleeps, error = parse_query_output(text)
    return SleepCheck(start, end, tuple(sleeps), error)
