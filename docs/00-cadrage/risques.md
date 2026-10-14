# Registre des risques : Pandora

_Version : 2026-10-15 (pivot univers, D22 à D25). Échelles : Probabilité et Impact = Faible / Moyen / Élevé. Étapes : [perimetre.md](perimetre.md#feuille-de-route). Un ID de risque n'est jamais réutilisé._

## Risques ouverts

Triés par criticité décroissante.

| # | Risque | Prob. | Impact | Mitigation | Propriétaire |
|---|---|---|---|---|---|
| R17 | **Ampleur du projet** : 5 étapes dont chacune est un produit à part entière ; SpaceEngine représente des années de travail d'un spécialiste. Risque de ne jamais atteindre un état utilisable ou d'attaquer plusieurs étapes à la fois | Élevé | Élevé | Une étape = un produit utilisable, close par un jalon mesuré ; aucune fonctionnalité de l'étape N+1 avant le jalon N, sauf exigences transverses (ENF-21 à ENF-25) ; listes fermées par étape ; estimation honnête de chaque étape avant de la démarrer | product-owner |
| R05 | **Dérive de périmètre** (« créer ce qu'on veut », « ultra complet ») : périmètre infini, aggravé par le pivot | Élevé | Élevé | Listes fermées par étape (EF-16 en E1, spec E2 ensuite) ; toute demande va au backlog de l'étape où elle a sa place ; événements et objets extensibles (ENF-09, ENF-25) pour absorber les ajouts sans refonte | product-owner |
| R18 | **Rendu procédural photoréaliste** (U-01) : atmosphères, nuages, terrains, galaxies, nébuleuses de niveau SpaceEngine ; plus gros poste technique, dérive de qualité et de fps | Élevé | Élevé | Techniques publiées et éprouvées plutôt qu'inventées ; un effet = une capture de référence validée par l'owner + une mesure ENF-01 / ENF-04 avant intégration ; progression par étape (E1 système solaire, E3 ciel profond, E4 surfaces) ; cible fps des étapes lourdes à trancher (Q-B) | render-dev |
| R20 | **Dette de portage** : la physique validée en TypeScript (porte 90/90, ADR-0009) doit être réécrite ; risque de régression silencieuse (fonctions mathématiques, ordre des opérations flottantes, FMA) cassant `TOL-xx` ou le déterminisme | Élevé | Élevé | Porter d'abord les jeux de tests et valeurs de référence du prototype ; repasser la porte physique (ENF-06, ENF-07, `TOL-16` à `TOL-19`, `TOL-35` à `TOL-37`) avant toute fonctionnalité ; `docs/physics/` reste la référence ; oracle REBOUND (ENF-15) | physics-dev |
| R10 | **Échelles de 10⁻³ à 10²⁷ m** (était 10¹³ m) : tremblements, Z-fighting, objets invisibles, erreurs de précision lors des changements de repère | Élevé si non traité | Élevé | Coordonnées multi-échelles exigées dès E1 et prouvées par tests synthétiques (ENF-21) ; prototype du solution-architect centré sur ce point (D23) | solution-architect |
| R21 | **Choix et maîtrise du langage / moteur maison** (Rust + wgpu ou C++ / Vulkan) : courbe d'apprentissage, maturité de l'outillage, efficacité des agents sur la base de code | Moyen | Élevé | Étude comparative + prototype avant ADR (D23) ; critères incluant la productivité des agents et l'outillage de test | solution-architect |
| R19 | **Simulation de la vie et des civilisations** (U-09) : pas de science validée, conflit avec « vrai d'abord », périmètre sans fond, coût de calcul sur des milliards d'années | Élevé | Moyen | Repoussée en E5 ; seuls des crochets d'architecture en E1 (ENF-22, ENF-25) ; critères d'habitabilité publiés ; tout résultat étiqueté « modèle spéculatif » (ENF-24) ; niveau de simulation tranché avant E5 (Q-D) | product-owner |
| R22 | **Déterminisme procédural** : un univers différent selon l'ordre de visite, la machine ou la version du générateur casse l'exploration et les sauvegardes | Moyen | Élevé | Fonction pure de (graine, identifiant, version) (ENF-23) ; version enregistrée dans les sauvegardes ; tests d'ordre de visite ; jamais de substitution silencieuse | solution-architect |
| R23 | **Liberté de création contre physique réelle** (U-10 contre U-11) : créations hors domaine des lois publiées, résultats non physiques présentés comme vrais | Élevé | Moyen | Provenance « estimé » / « hors domaine » affichée (EF-19, EF-44) ; règle à trancher par l'owner avant la spec E2 (Q-A) | product-owner |
| R25 | **Cohérence entre niveaux de fidélité** : sauts de position ou d'état quand une région passe d'orbites analytiques à N-corps, événements appliqués dans une région peu fidèle, échelles de temps de la seconde au milliard d'années | Moyen | Élevé | Niveau = donnée explicite et affichée (ENF-22, EF-44) ; discontinuité bornée et testée ; règles de bascule spécifiées par étape | physics-dev |
| R24 | **Volume et licences des données réelles** (catalogues d'étoiles, exoplanètes, galaxies, reliefs) : taille disque, prétraitement, licences à partage à l'identique (CC BY-SA) | Moyen | Moyen | Budget disque à trancher (Q-C) ; catalogues filtrés ; licence consignée avant ajout (ENF-14), crédits générés (EF-34) | astrophysicist |
| R02 | **Effort de rendu du système solaire en E1** (atmosphère, anneaux, éclipses, HDR, bloom) | Moyen | Moyen | Liste d'effets E1 fermée (D15) ; chaque effet mesuré contre ENF-01 / ENF-04. Le rendu des étapes suivantes relève de R18 | render-dev |
| R03 | **Tests visuels instables** selon pilote GPU ; pas de GPU en CI | Élevé | Moyen | Tests visuels sur la machine de référence uniquement, seuils de différence tolérants, captures validées par l'owner ; tests physiques indépendants du rendu | qa-engineer |
| R26 | **Machine de référence unique** (GPU AMD) : bugs propres à un pilote, pas de second matériel de test, pas de GPU en CI | Moyen | Moyen | Physique et procédural testés sans GPU en CI ; rendu testé sur la machine de référence ; message clair si GPU incompatible (EF-34b) | qa-engineer |
| R04 | **Collision manquée à grande vitesse de temps** | Élevé si non traité | Élevé | Détection continue (EF-24), 100 tirs à 1 an/s ; arrêt du pas au contact | physics-dev |
| R08 | **Précision physique non atteinte après portage** | Faible | Élevé | Tolérances mesurées sur le prototype (`TOL-01` à `TOL-06`) ; banc Horizons rejoué en natif (ENF-06) ; REBOUND hors ligne | astrophysicist |
| R09 | **Déterminisme de la simulation cassé** par le retour arrière avec événements ou par des différences de compilation | Moyen | Moyen | Snapshots complets (état + file d'événements) ; portée : même machine, même binaire (ENF-08) ; test de rejeu bit-identique | solution-architect |
| R11 | **Conséquences invisibles** : un météore réaliste décale une planète de < 1 m | Élevé | Moyen | Conséquences locales chiffrées (cratère, énergie, régime, débris estimés) ; démo EF-30 ; en E4, cratère visible au sol | product-owner |
| R06 | **Complexité du modèle stellaire** (désormais au cœur d'E2 : création d'étoiles) | Moyen | Moyen | E1 : relations instantanées publiées + hors domaine ; E2 : évolution, vent, température d'équilibre (EF-35 à EF-37) ; sources relues avant spec | astrophysicist |
| R12 | **Coût de calcul des lunes** (échelles de temps différentes), désormais en E1.2 | Moyen | Moyen | Mesure ENF-05 avant d'intégrer EF-04 ; choix d'intégrateur via l'interface commune (ENF-10) | physics-dev |
| R07 | **Plage de validité des éphémérides** | Moyen | Faible | Plage T0 explicite (Q1), dates hors plage refusées (EF-07) | astrophysicist |
| R13 | **Licences des assets** : crédit oublié, asset non libre | Faible | Élevé | `assets/LICENSES.md` contrôlé en CI (ENF-14) ; écran crédits généré (EF-34) | tech-writer |
| R14 | **Sources physiques non relues** | Faible | Moyen | Relecture et citation dans `docs/physics/` avant toute spec ; s'applique aux nouvelles sources des étapes 2 à 5 | astrophysicist |
| R15 | **Conversion UTC → TDB erronée** | Faible | Moyen | Test contre Horizons sur 10 dates (ENF-11) | physics-dev |
| R16 | **Budgets mémoire et disque dépassés** (textures, catalogues, reliefs) | Moyen | Moyen | Budgets ENF-04 en E1, budgets par étape ensuite (Q-C) ; chargement par région et niveaux de résolution par distance ; mesure à chaque ajout | render-dev |

## Risques clos

| # | Risque | Clôture |
|---|---|---|
| R01 | Performance web insuffisante (« en C++ ce serait pas mieux ? ») | Clos le 2026-10-15 : web abandonné (D22). La performance native relève de R18, R21 et ENF-01 / ENF-26 |
