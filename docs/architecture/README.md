# Architecture — Pandora

_Mise à jour : 2026-12-08 (vision v3). Les documents web ci-dessous datent du 2026-10-11 et sont conservés pour
l'histoire._

Vues d'architecture du simulateur. **[ADR-0010](../adr/0010-plateforme-native-rust-wgpu.md) et les ADR suivants
([index](../adr/README.md)) font foi** ; les ADR 0001 à 0007 sont historiques (plateforme web, abandonnée par D22 et
D36). Les formules et modèles physiques sont dans [`docs/physics/`](../physics/) (astrophysicist) ; ces vues ne font
qu'y renvoyer.

| Document | Contenu | Pour qui |
|---|---|---|
| [c4-contexte-conteneurs.md](c4-contexte-conteneurs.md) | C4 niveaux 1 et 2 : acteurs, systèmes externes, conteneurs (app statique, Worker(s) physiques, script d'éphémérides au build, hébergement) | Tous |
| [c4-composants.md](c4-composants.md) | C4 niveau 3 : modules, interfaces publiques, dépendances autorisées, arborescence `src/` et propriétaire par dossier, traçabilité exigences R1 → composants | Agents de dev, orchestrateur |
| [sequences.md](sequences.md) | Démarrage à T0, boucle de frame, événement utilisateur + annulation, détection d'impact, recherche + vol animé | Agents de dev, qa-engineer |
| [budget-performance.md](budget-performance.md) | Budget de frame (ms), mémoire / VRAM, chargement ; méthodes de mesure ; protocole go/no-go du prototype (ADR-0001) | physics-dev, render-dev, qa-engineer, owner |
| [workspace-e1.1.md](workspace-e1.1.md) | **Natif (E1.1, ADR-0010)** : arborescence du workspace Rust, propriétaire par crate, dépendances autorisées, dossier portable (D37) | Agents de dev, orchestrateur |
| [contrat-api-e1.1.md](contrat-api-e1.1.md) | **Natif (E1.1)** : types et signatures publics de chaque crate (stubs de L0) | Agents de dev |
| [catalogue-reutilisation.md](catalogue-reutilisation.md) | Briques réutilisables du moteur natif (bibliothèques, données, licences ; D30) | solution-architect, owner |
| [etude-plateforme-native.md](etude-plateforme-native.md) | Étude Rust ou C++ à l'origine d'ADR-0010 | solution-architect, owner |
| `plan-*.md` ([p5d](plan-p5d.md), [p6](plan-p6.md), [p8](plan-p8.md), [r3](plan-r3.md), [u1](plan-u1.md), [u2](plan-u2.md), [u3](plan-u3.md), [u4](plan-u4.md)) | Plans de lot (historique de livraison) | Agents de dev |

Les vues C4, séquences (§ 1 à 5) et budget ci-dessus datent de la conception web (ADR-0001, remplacé par ADR-0010) ;
les principes 2, 3, 4 et 7 restent valables, les détails web (Worker, `ArrayBuffer`, log depth, Cloudflare) non.

## Principes structurants (résumé)

1. **Noyau de simulation pur** (`sim-core`) : TypeScript sans DOM ni WebGL, float64, SI, TDB, ICRF
   barycentrique ; testable en Node. Le Worker n'est qu'un adaptateur (ADR-0002, ADR-0003).
   _Caduc pour la stack (TypeScript, Node, Worker) ; remplacé par le crate Rust `pandora-sim` (ADR-0010). Float64, SI, TDB et ICRF restent valables._
2. **Deux horloges** : la simulation avance par pas d'intégration adaptatifs, le rendu échantillonne à 60 Hz.
   Les instants de sortie ne coupent **jamais** un pas (seuls les événements le font, EF-14) : le résultat
   ne dépend pas du nombre de fps (ENF-08).
3. **Le rendu lit, ne modifie jamais** l'état simulé. Toute modification passe par un événement
   (ADR-0005) envoyé au Worker.
4. **Masses-tests séparées des corps massifs** : propagées après les corps massifs, sur des données qui ne
   les influencent pas ; partitionnables sur plusieurs Workers. Garantit EF-03 par construction et isole le
   poste le plus coûteux (voir [budget-performance.md](budget-performance.md)). Option attendue d'ADR-0008,
   tranchée par la mesure du prototype (point physique P4).
5. **Rendu relatif caméra** : la caméra est un ancrage (corps) + un décalage float64 ; soustraction float64 sur
   CPU puis float32 vers le GPU, log depth buffer (ADR-0003).
   _Caduc pour le log depth buffer (reverse-Z, cellule i64 + f64 : ADR-0010) ; le principe du rendu relatif caméra reste valable._
6. **Transport d'état par `ArrayBuffer` transférables**, pas de `SharedArrayBuffer` : aucun en-tête COOP/COEP
   requis. Hébergement proposé : Cloudflare Pages (dépôt privé gratuit, en-têtes possibles), ADR-0007.
   _Caduc (D22, D36, ADR-0010) : ni navigateur ni hébergement ; vue de publication native : ADR-0028._
7. **Snapshots = cache borné** au-dessus de « ancre + journal » ; chacun contient l'état interne complet de
   l'intégrateur (contrainte de déterminisme de `docs/physics/`).

## Décisions à faire valider (historique : tableau de l'ère web, 2026-10-11)

Ces points ont été tranchés ou rendus caducs ; l'état en vigueur est dans l'[index des ADR](../adr/README.md).

| # | Sujet | Recommandation | ADR proposé |
|---|---|---|---|
| A1 | Transport d'état Worker → rendu ; hébergeur | `ArrayBuffer` transférables en anneau ; `SharedArrayBuffer` seulement si M1 échoue (p99 > 2 ms) ou WASM multithread ; **Cloudflare Pages** (dépôt privé : GitHub Pages exigerait un plan payant) | [ADR-0007](../adr/0007-transport-etat-arraybuffer-transferables.md) (Proposé) |
| A2 | Stratégie des masses-tests (P4) | B ou C (A = référence de test seulement), tranchée par D1–D5 ; pas des masses-tests découplé du pas massif (blocs dyadiques, anneau de polynômes) | [ADR-0008](../adr/0008-propagation-masses-tests.md), [ADR-0009](../adr/0009-masses-tests-pas-decouples-blocs.md) (Acceptés) |
| A3 | Politique de snapshots (EF-08, EF-15) | Ancre + 10 « événement » + 40 « récent » (1 par seconde de calcul) + 30 « historique » (1 par 10 s, éclairci), ≈ 1,2 Mo chacun, ≤ 100 Mo ; retour arrière ≤ 1 s sur les 40 dernières secondes de calcul | Non (budget-performance.md § 4.1) |
| A4 | Éphémérides par année (P5, tranché) | Année de T0 au démarrage (≈ 0,3 Mo compressé, ≈ 0,12 s), T0 ± 1 préchargées, autres à la demande | Non (détail d'ADR-0004) |
| A6 | Machine de mesure et go partiel | **Tranché par l'owner (2026-10-11)** : PC de l'owner (Ryzen 5 5500, RX 6700), marge GPU F = 1,65 ; go partiel = TypeScript en R1, WASM obligatoire avant R1.1 | Non (budget-performance.md § 1, § 6.4) |
| A5 | Framework UI | À décider avant la première tâche UI (pas nécessaire au prototype) | ADR-0009 (plus tard) |
