"""Erreurs du harnais."""
from __future__ import annotations


class HarnessError(Exception):
    """Erreur d'usage ou d'environnement du harnais (pas un verdict de conformité)."""


class ContractViolation(HarnessError):
    """Une sortie de variante ne respecte pas le contrat du § 4 de la spec."""
