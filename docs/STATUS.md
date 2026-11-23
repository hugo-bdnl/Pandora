# Statut du projet

_Mis à jour : 2026-11-23 (E1.1 close, D98)_

## Phase

**E1.1 close** le 2026-11-23 (D98) : commit unique `aea07f0` sur `main`, release GitHub `e1.1`. Spec :
`docs/specs/003-e1.1-systeme-solaire-natif.md` ; rapport : `docs/specs/003-e1.1-systeme-solaire-natif.validation.md`
(56 CA, 0 non tenu). Prochaine étape de la feuille de route : **E1.2** (EF-04 lunes majeures et J2, EF-04b ombres et
éclipses), non cadrée. Décisions owner : `docs/00-cadrage/decisions-owner.md` (D98 dernière).

## Cap

Simulateur d'univers natif type SpaceEngine avec événements et conséquences (brief v2, D22 à D25). Ordre : (1) système
solaire + événements, (2) création planètes / étoiles, (3) galaxie procédurale, (4) surfaces, (5) vie. 60 fps par défaut,
≥ 30 fps « ultra » (D26). 0 €, assets libres, qualité avant délai. Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

## Fait (commité)

- **E1.1** : A0, A1, Q0, L0, R0 ; P1 à P8 ; T-E1 à T-E4b ; R1 à R3 ; Q4 ; CA-26 ; U1 à U4 ; W1 ; Q2 ; D93 à D95
  (ADR-0028) ; Q3 (campagne n° 3, `measurements/q3/official-n3-6110994/`) ; D1 (`measurements/d1/`) ; validation et
  barrière finale 1921/1921 (`measurements/cloture/`).

## En cours

Rien.

## Prochains lots

- Cadrage d'E1.2 (`/cadrage` : entretien owner, puis spec 004 par `product-owner`, physique par `astrophysicist`).
- À l'ouverture d'E1.2 : relevé agents automatique (D89, CA-07).

## En attente owner

Lancer le cadrage d'E1.2, ou fixer une autre priorité.

## Suivis

`docs/SUIVIS.md`, une ligne par point. Notables : CA-83 non mesurable (crochet produit, D97), 5 ans/s plafonné à
1,8 an/s par la physique, message de fin de plage faux (`main.ftl:88`), test `u4_demo_plays_without_intervention`
intermittent (vu une fois).

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md` et `data/sources.json` : l'orchestrateur.
- Revue : une passe `reviewer` Opus par lot ; `astrophysicist` seulement si physique, constante ou tolérance change.
- Tests : agents par crate ; barrière complète par l'orchestrateur avant commit (`--no-fail-fast`, sortie gardée).
  Tests chronométrés en temps réel : exécutés seuls (`.config/nextest.toml`).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=6`.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : une branche par lot ; l'orchestrateur pousse la branche ; fusion sur feu vert owner.
