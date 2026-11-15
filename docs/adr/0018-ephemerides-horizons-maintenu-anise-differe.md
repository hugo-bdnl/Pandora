# ADR-0018 : Éphémérides en E1.1 — ADR-0004 maintenu (Horizons au build), ANISE + noyaux DE440 différés

- Statut : Accepté (2026-10-21, décision owner D41 ; répond au point P-1 de la spec 003 ; ne remplace pas ADR-0004)
- Décideurs : owner (Hugo), solution-architect ; à relire : astrophysicist

## Contexte
Le catalogue de réutilisation classe « ANISE + noyaux DE440 » au rang 1 (dates arbitraires, source primaire).
ADR-0004 (accepté) impose des vecteurs Horizons pré-calculés au build. EF-01 : T0 de 1976-01-01 à 2076-12-31 TDB,
grille journalière, fichiers par année chargés à la demande, source déclarée par Horizons (DE441 pour Soleil,
planètes, Lune ; solutions `JPL#` pour Cérès, Pallas, Vesta). EF-07 : saut de date dans la même plage. Changer
la plage de T0 est une décision owner (spec 003 § 12). D30b : aucune perte de fidélité ; D37 : dossier portable.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. ADR-0004 inchangé : script `tools/data/` interroge Horizons au build, fichiers `data/ephemeris/<année>.json`** | Plage EF-01 tenue sans changement ; fidélité égale (Horizons évalue lui-même DE441 et les solutions `JPL#`) ; aucune dépendance d'exécution ; quelques dizaines de Mo de données **NON VÉRIFIÉ** (estimation 14 corps × 365 j × 6 f64 en JSON ≈ 0,7 Mo / an) | T0 limité à la grille ; un saut à une date entre deux nœuds part du nœud précédent puis intègre (≤ 1 jour, déterministe) | ADR-0004 ; EF-01 |
| B. ANISE à l'exécution + `de440s.bsp` (1849-12-26 → 2150-01-22, 31 Mo) ou `de440.bsp` (1549-12-31 → 2650-01-25, 114 Mo) | T0 et saut à toute date, sans grille | Cérès, Pallas, Vesta absents de ces noyaux (corps listés : barycentres, Soleil, Mercure, Vénus, Terre, Lune) : il faut `sb441-n16.bsp` (615,8 Mo ; contenu exact **NON VÉRIFIÉ**) ; plage et source déclarée changent (EF-01, EF-07) ; ANISE en transition 0.10.6 → 1.0.0-beta (publiée le 2026-10-19) : rupture d'API probable pendant E1.1 (comme K7) ; usage interne de transcendantes `std` **NON VÉRIFIÉ** (D3) | https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/planets/aa_summaries.txt ; https://ssd.jpl.nasa.gov/ftp/eph/small_bodies/asteroids_de441/ ; https://crates.io/crates/anise (MPL-2.0) — consultés 2026-10-20 |
| C. ANISE au build à la place d'Horizons (même format de sortie) | Pas de réseau au build | Mêmes noyaux à télécharger (dont 616 Mo pour 3 astéroïdes) ; aucun gain d'exécution ; remplace un outil qui suffit | idem |

## Décision
**Option A pour E1.1.** ADR-0004 reste la règle ; aucun changement de la plage de T0. ANISE n'entre pas dans la
pile d'E1.1.

- Réexamen par un nouvel ADR quand une étape a besoin de dates hors 1976–2076 ou d'éphémérides d'autres corps
  (lunes d'E1.2 : les noyaux satellites NAIF peuvent alors faire pencher vers B), ou si l'owner le demande.
- Le banc B9 du catalogue (ANISE contre CSPICE) n'est pas nécessaire en E1.1 : la référence de CA-21 reste Horizons
  (validation.md).

## Conséquences
- Plus facile : P2 sans nouvelle bibliothèque ; démarrage (ENF-03) : une année chargée.
- Plus difficile : rien de neuf (contrainte de grille déjà acceptée dans ADR-0004).
- **Décision owner possible (non requise)** : étendre la plage de T0 (option B, de440s : 1850–2150 environ) changerait
  EF-01 et EF-07 et ajouterait ≈ 650 Mo au dossier portable. Recommandation : ne pas l'étendre en E1.1.
