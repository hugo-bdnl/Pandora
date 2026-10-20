# ADR-0008 : Stratégie de propagation des masses-tests, tranchée par la mesure du prototype

- Statut : Accepté (2026-10-11) ; § « Règles d'architecture valables pour B et C » remplacé par ADR-0009 (2026-10-12) ;
  Worker et shards relus en fils natifs par ADR-0010 (2026-10-20), fond inchangé
- Décideurs : owner (Hugo), solution-architect, astrophysicist, orchestrateur

## Contexte
EF-03 : 10⁴ masses-tests en R1, et trajectoires des corps massifs **bit-identiques** avec ou sans une
masse-test (hors impact). ENF-05 / P2 : ≥ 1 an simulé / s. Point physique P4 (tranché par l'orchestrateur le
2026-10-11) : « tranché par le prototype de performance ». Données de [modele-dynamique.md](../physics/modele-dynamique.md)
et [validation.md](../physics/validation.md#mesures-de-coût-pour-enf-05) : ~286 pas IAS15 / an (pas imposé
par la Lune), 8 évaluations de force par itération, ~2 itérations par pas.

Ordres de grandeur (interactions de paires par an simulé, **NON VÉRIFIÉ** avant micro-banc ; JS scalaire
≈ 1–3 × 10⁸ / s / cœur, hypothèse) :

| Charge | Option A (pas global) | Option B (à part, ~1 évaluation / jour / particule, hypothèse de schéma) |
|---|---|---|
| R1 : 10⁴ × 14 corps | ≈ 6 × 10⁸ (validation.md), hors rencontres proches | ≈ 5 × 10⁷ |
| Banc : 10⁴ × 300 corps | ≈ 1,4 × 10¹⁰ : hors de portée | ≈ 1 × 10⁹ : k Workers |

Constat d'architecture : dans l'option A, le critère de pas PRS23 (min sur **toutes** les particules) et le
limiteur de rencontre (paires masse-test–massif) font dépendre `dt` des masses-tests : ajouter ou retirer
une masse-test change la suite des pas des corps massifs, donc **EF-03 bit-identique échoue** sauf à
exclure les masses-tests du contrôle de pas et du test de convergence (leur précision n'est alors plus
contrôlée). Signalé à l'astrophysicist (modele-dynamique.md affirme EF-03 garanti hors impact).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| A. Masses-tests dans l'IAS15 global (k = 0) | Un seul intégrateur ; précision IAS15 pour tous ; collisions déjà couvertes par EF-24 | Coût × 10 sur R1 ; une rencontre proche réduit le pas de tout le système ; EF-03 rompu (voir ci-dessus) ; snapshot ≈ 4,5 à 7,8 Mo (état IAS15 complet par particule, sans ou avec `br`, `er`) | Rein & Spiegel 2015, arXiv:1409.4779 ; Pham et al. 2024, arXiv:2401.02849 |
| B. Propagation à part sur la trajectoire des corps massifs (sortie dense IAS15 de chaque pas accepté), schéma et pas propres à chaque masse-test, synchronisés aux fins de pas massifs | EF-03 par construction ; pas individuels (une rencontre ne ralentit qu'une particule) ; snapshot ≈ 1,2 Mo | Second schéma à valider ; impact masse-test → corps massif impose de rejeter le pas massif déjà calculé ; trajectoire massive vue avec l'erreur du polynôme | Rein & Spiegel 2015 éq. 6 (sortie dense) ; schéma à fixer par l'astrophysicist |
| C. B réparti sur k Workers (`ParticleShard`) | Débit × k ; résultat indépendant de k (chaque particule est propagée seule) | Protocole de validation de pas entre Workers ; mémoire × k (≤ 50 Mo chacun) | https://developer.mozilla.org/en-US/docs/Web/API/Web_Workers_API |

## Décision
Proposition : **la plus simple des options qui passe la mesure ci-dessous**, dans l'ordre A, B, C ;
attendu d'après les ordres de grandeur et EF-03 : **B, puis C si un Worker ne suffit pas**.

Mesure décisive (prototype, protocole [budget-performance.md § 6](../architecture/budget-performance.md), machine de référence de l'owner) :

| # | Mesure | Seuil pour retenir l'option |
|---|---|---|
| D1 | Débit sur la scène R1 (14 corps + 10⁴ masses-tests), 1 an / s, 60 s | P2 tenu avec occupation ≤ 80 % par Worker |
| D2 | Débit sur la scène banc (300 corps) | P2 tenu ; sinon go partiel (décision owner du 2026-10-11 : TypeScript en R1, WASM obligatoire avant R1.1) |
| D3 | Test EF-03 : 14 corps sur 10 ans avec et sans 1 masse-test en rencontre proche (sans impact) | Bit-identique (A n'est retenue que si elle le passe) |
| D4 | Écart de position B (ou C) contre A sur 100 masses-tests dont 10 en rencontre proche, 100 ans | Écart ≤ TOL-35 / TOL-35b (`docs/physics/tolerances.md`) |
| D5 | Résultat C identique bit à bit pour k = 1, 2 et max | Bit-identique (ENF-08) |

Règles d'architecture valables pour B et C : sous-pas des masses-tests alignés sur les fins de pas massifs
(état commun pour les snapshots) ; un pas massif n'est **validé** qu'après le rapport de toutes les
masses-tests sur cet intervalle ; contact le plus précoce, départagé par `(t_c, bodyId)`, puis rejet du pas
massif et `stepTo(t_c)` (même règle qu'EF-24) ; les frames ne partent vers le rendu qu'après validation.

## Conséquences
- Précision des trajectoires interpolées (astrophysicist) : la masse-test voit les corps massifs au travers
  du polynôme de chaque pas (erreur de l'ordre de ε = 10⁻⁹ par pas, à quantifier par D4) ; le terme 1PN
  du Soleil doit être appliqué de la même façon dans les deux schémas.
- Collisions avec les corps massifs (astrophysicist) : détection sur les positions du polynôme ; un impact
  modifie le corps percuté (EF-25) et invalide la suite déjà calculée : coût d'un pas massif refait et de
  la re-propagation des masses-tests de l'intervalle. Une masse-test qui frôle un corps sans le toucher
  ne change rien aux corps massifs (EF-03). Rencontre proche : le limiteur de pas s'applique au sous-pas de
  la particule, plus au pas global.
- Snapshots : ≈ 1,2 Mo (B/C, état position-vitesse avec résidus compensés) contre ≈ 4,5 à 7,8 Mo (A) sur R1 ; si le schéma B garde un état interne entre pas (ex. coefficients `b`), cet état entre dans le snapshot et la taille rejoint A ; la politique de snapshots
  ([budget-performance.md § 4](../architecture/budget-performance.md)) suppose B/C.
- Plus difficile : un second schéma d'intégration (choix et tolérance par l'astrophysicist), un protocole
  de validation des pas entre Workers (C), latence d'un intervalle de pas massif avant affichage (couverte
  par l'avance `lead`).
- Suivi : D1–D5 consignés dans le rapport de validation du prototype (`docs/specs/`) ; l'ADR passe à
  Accepté avec l'option retenue et les chiffres mesurés.
