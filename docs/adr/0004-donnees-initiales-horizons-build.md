# ADR-0004 : Données initiales — vecteurs d'état pré-calculés au build depuis JPL Horizons

- Statut : Accepté (2026-10-11) ; remplacé en partie par ADR-0019 (états des masses-tests)
- Décideurs : owner (Hugo), orchestrateur, solution-architect, astrophysicien (consulté)

## Contexte
Le système doit démarrer sur les positions réelles à une date donnée. Toute donnée initiale cite sa source
(règle projet). L'application est statique et doit fonctionner hors ligne. Lié : ADR-0003 (TDB, ICRF, SI).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| Script au build interrogeant Horizons, JSON versionné | Simple ; données traçables (requête, date, version d'éphéméride) ; hors ligne | Dates de départ limitées à celles pré-calculées | https://ssd.jpl.nasa.gov/horizons/manual.html |
| Appel direct à l'API Horizons depuis le navigateur | Dates arbitraires | Impossible : pas d'en-tête CORS (testé curl le 2026-10-11) ; dépendance réseau | https://ssd.jpl.nasa.gov/api/horizons.api |
| Kernel DE440s embarqué et évalué côté client | Dates arbitraires sur la plage du kernel, hors ligne | Fichier volumineux à charger ; lecteur SPK à écrire | Park et al. 2021, AJ 161:105, doi:10.3847/1538-3881/abd414 ; https://ssd.jpl.nasa.gov/planets/eph_export.html |

## Décision
Les vecteurs d'état (position, vitesse) et paramètres physiques des corps sont pré-calculés au build par un
script interrogeant JPL Horizons, puis stockés dans un JSON versionné dans le dépôt ; aucune requête réseau
à l'exécution.

- Chaque fichier contient : source (URL, requête), date d'extraction, éphéméride utilisée, époque TDB,
  repère ICRF barycentrique, unités SI.
- Le JSON est validé par schéma au chargement (frontière système).
- Le kernel DE440s est réévalué par un nouvel ADR si le besoin de dates arbitraires apparaît.

## Conséquences
- Plus facile : reproductibilité, tests de référence vs Horizons (T0 + 1/10/100 ans).
- Plus difficile : ajouter une date ou un corps demande de relancer le script.
- Risque : plage de validité des éphémérides limitée ; à documenter dans `docs/physics/`.
