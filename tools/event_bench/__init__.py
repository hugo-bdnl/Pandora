"""Banc des événements D103 (lot 4b d'E1.2, CA-104) : détection d'éclipses et de transits d'ombre sur deux trajectoires.

Python 3.12, bibliothèque standard seulement. Un seul module de détection (`detect`), appliqué à la trajectoire Horizons
(`fetch`, requêtes sauvegardées) et à la trajectoire Pandora (vidée par `crates/world/tests/e12_4b_bench.rs`), comme le
demande `docs/physics/validation.md` (« Événements de contrôle D103 »).
"""
