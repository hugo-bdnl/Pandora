# Scripts d'oracle REBOUND (D71)

Ce dossier contient les scripts qui **importent** REBOUND (bibliothèque sous GPL-3.0) pour produire des résultats de
référence indépendants du simulateur (ENF-15, `docs/physics/validation.md` § Oracle REBOUND). Règle D71 (owner,
2026-11-13, `docs/00-cadrage/decisions-owner.md`) : un script qui importe REBOUND sans en contenir le code est admis, mais
uniquement ici, avec l'en-tête `SPDX-License-Identifier: GPL-3.0-or-later`, hors des crates, hors du bundle, et jamais
lancé par la CI ni par la commande de test.

Ces scripts ne font partie ni du produit ni de la commande de test : `python -m unittest discover -s tools -t tools` ne les
charge pas (pas de `__init__.py`, pas de `test_*.py`) et passe sans REBOUND.

## Installer REBOUND (local, hors dépôt)

```
python -m venv <dossier hors dépôt>/venv-rebound
<dossier hors dépôt>/venv-rebound/Scripts/python -m pip install --only-binary=:all: rebound
```

Version utilisée : **5.2.2** (roue précompilée, aucune compilation). Relever `rebound.__version__` dans la sortie.

## Scripts

| Script | Rôle | Commande (depuis la racine, avec le Python du venv) |
|---|---|---|
| `q4_rebound.py` | Lot Q4, CA-24 : écarts Pandora - REBOUND à + 1 et + 100 ans (Newton, 1PN, Kepler) ; a produit `measurements/q4/rebound-results.txt` | `python -I tools/oracle/q4_rebound.py measurements/q4/pandora-side-raw.txt newton,kepler` puis `... 1pn` (callback Python, ~13 min) |
| `make_p5b_fixture.py` | Lot P5b, test T9 : sorties figées de `crates/world/tests/fixtures/rebound/p5b_events.txt` | `python -I tools/oracle/make_p5b_fixture.py <entree> <sortie>` (entrée écrite par le test ignoré `t9_dump_inputs`) |

Les fixtures figées restent à leur place ; ne jamais en régénérer le contenu avec le simulateur.
