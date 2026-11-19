# Statut du projet

_Mis à jour : 2026-11-19 (Q3 n° 2 jouée ; D94 : correctif structurel de CA-84 en cadrage)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, fusionnée dans `main` le 2026-11-15 (commit écrasé `e8b2db6`, historique
sur `origin/feat/e1.1-systeme-solaire`), puis U4 le 2026-11-18 (commit écrasé, historique sur `origin/feat/e1.1-suite`). Branche de travail : `feat/e1.1-suite`. Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`. Décisions owner : `docs/00-cadrage/decisions-owner.md`
(D94 dernière). Preuves par lot : messages de commit et `measurements/`.

## Cap

Simulateur d'univers natif type SpaceEngine avec événements et conséquences (brief v2, D22 à D25). Ordre : (1) système
solaire + événements, (2) création planètes / étoiles, (3) galaxie procédurale, (4) surfaces, (5) vie. 60 fps par défaut,
≥ 30 fps « ultra » (D26). 0 €, assets libres, qualité avant délai. Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

## Fait (commité)

A0, A1, Q0, L0, R0 ; P1 à P8 (N-corps, éphémérides 1976-2076, masses-tests, temps, événements, impacts, scénarios) ;
T-E1 à T-E4b ; R1, R2 (CA-60) ; Q4 ; CA-26 ; U1 (caméra), U2 (interface).
- **U3** (événements depuis l'interface : formulaires, journal, rapport d'impact, badges « Modifié »), 2026-11-15.
  D75, D76. Deux passes `reviewer` (bloquants corrigés : état daté puis « maintenant » en marche refusés).
  Preuves : `measurements/u3/README.md`.
- **R3** (vrai ciel : 482 408 étoiles Gaia DR3 + Hipparcos, parallaxe 3D sur GPU), 2026-11-15. D77 à D81,
  ADR-0025, ADR-0026. Revue `reviewer` et `astrophysicist` sans bloquant. CA-63 0,021 px ; 1080p : 166 i/s, p99 11 ms ;
  VRAM 1,25 Go. Références CA-60 4 à 6 remplacées (D80). Preuves : `measurements/r3/README.md`.
- **U4** (sauvegarde : partie instantanée et scénario rejouable, démo météore sur la Lune), 2026-11-18. D82 à D87,
  ADR-0027. Revue `reviewer` fusionnable (4 passes, budget de rejeu d'une partie hostile) ; contrôle à l'écran 8/8 ;
  CA-46 validé (vidéo hors git, SHA-256 versionné) ; guide utilisateur. Preuves : `measurements/u4/README.md`.
- **W1** (registre `assets/LICENSES.md` réécrit, aussi écran de crédits : tous les assets et données livrés ;
  contrôle automatique ENF-14 / CA-04 `crates/lab/tests/enf14_licences.rs`), 2026-11-18. Revue `reviewer` : 1 majeur
  (clone neuf sans jeu complet de masses-tests) corrigé.
- **Q2** (recette hors performance sur clone propre, `measurements/q2/README.md`), 2026-11-18 : 56 CA, 46 PASS, CA-07
  écart accepté (D89), CA-06 accepté (D90), 6 en Q3, CA-71 en D1. Corrigés : course du test de démo e5, tests des
  anneaux sans KTX2. Couverture (D88) : sim 91,6 %, events 87,9 %, coords 97,0 %, procgen 100 %. CA-24 relu.
- **D93** (CA-84 : lecture du monde par lot parallèle, tampon privé de l'hôte, colonne `sim_stale`), 2026-11-19. Deux
  passes `reviewer`. Bancs : `latest_into` 4,5 → 0,73 ms, p99 → 4,7 ms, périmées 16 %. Preuves : `measurements/d93/`.
- Barrière 1884/1884, clippy ×2, fmt.

## En cours

- **Q3** : campagne officielle n° 2 (`3e8441b`, commit `f4a984d`) : PASS CA-80 (165 i/s, 1,000 an/s, `sim_stale`
  10,5 %), CA-81, CA-82, CA-85, CA-72, CA-03 ; CA-83 consigné. FAIL CA-84 (2,275 ms > 2,0 ms ; `lab path` 0,422 ms,
  ALERT D30b) ; FAIL CA-76 = course du test j12, corrigée (`1b91574`), à rejouer.
- **D94** (solution-architect) : ADR-0028, lecture des positions hors du verrou du monde ; puis physics-dev, revue,
  rejeu officiel de CA-80, CA-84, CA-72, CA-76 (owner, machine au repos). Bloquant : ADR à rédiger.
- **CA-61** : banc B4 tenu (D92), contrôle à l'œil en D1. CA-86 volet T fait ; démo depuis le portable en D1.

## Prochains lots

- Après D94 : B du `lab path` à remettre à jour (D30b), puis D1 (ergonomie : lignes SUIVIS « caméra » et « U4 démo ») ; R3s (D68).
- Fusion dans `main` : feu vert owner à chaque fois, commit écrasé.

## En attente owner

Aucune décision en attente.

## Suivis

Dette et reports par lot : `docs/SUIVIS.md` (une ligne par point, à lire avant d'ouvrir le lot concerné). Notables :
vérification NVIDIA d'ADR-0026, bandeau de notices parfois recouvert, glyphe `⁻` absent des polices egui.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md` et `data/sources.json` : l'orchestrateur. Tout changement de `sources.json`
  impose de mettre à jour `data_digests` du scénario démo.
- Revue (owner, 2026-11-10) : une passe `reviewer` Opus par lot ; `astrophysicist` seulement si `docs/physics/`, une
  constante ou une tolérance change ; seconde passe uniquement sur le correctif d'un bloquant.
- Tests : agents avec `cargo nextest run -p <crate> --locked` ; barrière complète une fois par l'orchestrateur avant commit.
- Fin de session avec travail non vérifié : commit `wip:` sur la branche, squash à la clôture du lot.
- 2 agents en parallèle max ; un seul agent compile l'application à la fois ; `CARGO_BUILD_JOBS=6`.
- Mesures de performance : machine au repos, `PANDORA_MACHINE` et `PANDORA_MEASURE_SIZE` posées (1080p).
- Git : l'orchestrateur pousse la branche de travail ; la fusion reste soumise au feu vert de l'owner.

## Historique

Prototype web `feat/perf-prototype` ; départage rs / cpp `feat/proto-departage` (`proto-departage-final`).
