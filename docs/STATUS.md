# Statut du projet

_Mis à jour : 2026-11-18 (U4 : contrôle à l'écran fait, 2 défauts corrigés ; reste point 2 et vidéo CA-46)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, fusionnée dans `main` le 2026-11-15 (commit écrasé `e8b2db6`, feu vert owner ;
historique détaillé sur `origin/feat/e1.1-systeme-solaire`). Branche de travail : `feat/e1.1-suite`. Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`. Décisions owner : `docs/00-cadrage/decisions-owner.md`
(D85 dernière). Preuves par lot : messages de commit et `measurements/`.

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
- Barrière 1865/1865, clippy ×2, fmt.

## En cours

**U4** (sauvegarde, `plan-u4.md` rév. 2, ADR-0027 ; D82 à D85). Code et U4g commités (`d764da2`) : campagne CA-72
verte, partie 7,9 Mo, chargement 0,08 s, démo e5 ×3 et e6 verts, tests de reprise j8 à j12.
- Revue `reviewer` close, verdict fusionnable (4 passes) : 1 bloquant (rejeu sans fin ou de plusieurs heures d'une
  partie piégée), 1 majeur (enregistrement après `Fatal`), mineurs ; correctifs `3b8ebc3` à `d73bf14` (budget de
  rejeu unique par fichier, bornes de décodage, plan U4 § 10). Barrière 1861/1861.
- Contrôle à l'écran (owner, 2026-11-18) : 7 points OK sur 8. Corrigé en `4707a57` (revue fusionnable) : atmosphère
  de la Terre à rayon fixe qui masquait la texture après une baisse de masse ; marqueur EF-11 des masses-tests
  créées (promis par le plan U4, absent). Guide utilisateur écrit (`docs/guide-utilisateur.md`).
- Reste (owner, PC fixe, build release à jour) : revoir le point 2, tourner la vidéo CA-46, valider dans
  `decisions-owner.md`. Puis fusion dans `main` (feu vert owner).
- Mesures officielles au repos avec `PANDORA_MACHINE` : à la release (refus d'une partie hostile en 0,5 à 5 s ici).

## Prochains lots

- R3s (sélection des étoiles, D68), W1, Q2, Q3, D1.
- Fusion dans `main` : feu vert owner à chaque fois, commit écrasé.

## En attente owner

Effets visuels d'un impact (éclair, éjectas) absents en E1.1 : lot à décider (présenté le 2026-11-18).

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
