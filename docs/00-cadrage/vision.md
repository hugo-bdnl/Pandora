# Vision : Pandora

_Version : **2026-12-08 (vision v3)** : mode « dieu », vivant autonome, civilisations décidées par une IA, ex-E5 éclatée en étapes E5 à E10 (D123 à D134 ; proposition d'origine : [vision-v3-proposition.md](vision-v3-proposition.md)) ; 2026-12-23 : S2.1 chiffré (D147 à D159) ; 2026-12-24 : S2.2 à S2.4 (D177 à D182). Versions précédentes : 2026-10-15 (pivot univers, D22 à D25), 2026-11-23 (stack D36, critère S1.5). Sources : [brief-v2-univers.md](brief-v2-univers.md) (objectifs U-01 à U-11, contraintes C-01 à C-05), [brief.md](brief.md), [decisions-owner.md](decisions-owner.md). Les critères marqués `[proposition PO]` ne sont pas des décisions owner._

## En une phrase

Un simulateur d'univers **natif** et photoréaliste, parti du **vrai** ciel, où l'utilisateur joue les dieux (il crée des astres et la vie, déclenche des événements) et regarde un univers dont **la physique calcule tout** et dont les civilisations, **décidées par une IA**, écrivent leur propre histoire.

## En un paragraphe

Pandora part de l'univers réel (éphémérides JPL, catalogues) et génère le reste de façon procédurale et déterministe. L'utilisateur y a des pouvoirs de dieu (D131) : modifier la physique d'un corps, provoquer des impacts, créer étoiles et planètes, explorer de la surface à l'univers, semer une biosphère primitive ou poser des êtres (des humains meurent si leur corps n'est pas adapté, sauf si l'utilisateur change la règle, marquée « non physique »). Il ne décide **jamais** à la place des civilisations (D123) : une IA choisit leurs actions (technologie, colonisation, commerce, guerre), d'abord au niveau des civilisations puis des États et des factions (D130). Le moteur vérifie chaque action (énergie, distance, delta-v, temps de lumière) et l'inscrit au journal d'événements ; l'évolution du vivant, la démographie, le climat et l'économie restent des modèles explicites et reproductibles (D127). Un fil d'actualité raconte l'univers sans qu'on ait à le chercher (D125). Tout est étiqueté : réel, calculé, décidé par l'IA, spéculatif, fiction.

## Problème

| Outil | Ce qu'il fait bien | Ce qui manque à l'owner |
|---|---|---|
| NASA Eyes on the Solar System | Données réelles, rendu de grande qualité | Aucune action sur la physique ; système solaire seulement |
| SpaceEngine | Univers entier réel + procédural, photoréaliste, surfaces visitables | Planètes sur orbites képlériennes analytiques ([spaceengine.org, mise à jour « Ships »](https://spaceengine.org/?p=4922)) : pas de N-corps, pas d'événements à conséquences physiques, pas de simulation de la vie |
| Universe Sandbox | Gravité N-corps, collisions, climat simple, matériaux ([page Steam](https://store.steampowered.com/app/230290/Universe_Sandbox/)) | Pas d'univers procédural explorable ; surfaces non visitables (non mentionnées par l'éditeur) |

Aucun outil ne réunit les quatre : l'univers explorable de SpaceEngine, la physique agissante d'Universe Sandbox, la rigueur sourcée de NASA Eyes et des sociétés autonomes qui réagissent à ce que fait l'utilisateur.

## Différenciation

| Axe | NASA Eyes | SpaceEngine | Universe Sandbox | **Pandora** |
|---|---|---|---|---|
| État initial | Éphémérides réelles | Catalogues réels + procédural | Scénarios prédéfinis | Éphémérides JPL Horizons, catalogues réels, procédural déterministe ailleurs |
| Dynamique | Lue dans les éphémérides | Orbites analytiques (Kepler) | N-corps | N-corps validé (IAS15, Newton + 1PN) là où l'on regarde, niveaux de fidélité affichés ailleurs |
| Événements | Non | Non | Oui | Oui, système ouvert, conséquences chiffrées et sourcées |
| Création | Non | Éditeur d'objets | Oui | Planètes, étoiles, systèmes, emplacement d'apparition choisi (D25) ; biosphère semée, êtres posés (D131) |
| Échelle | Système solaire | Surface → univers | Système → galaxie | Surface → univers (progressif, étapes 1 à 4) |
| Vie, civilisations | Non | Non simulées | Non | Étapes 5 à 10 : vivant par modèles publiés, civilisations décidées par une IA, actions vérifiées par le moteur (D127) |
| Honnêteté | Données NASA | Réel / procédural distingués | Variable | Chaque valeur porte sa provenance : réel (source), dérivé, généré (graine), créé, modifié, estimé, spéculatif ; décidé, raconté ou fiction (IA) |

Les colonnes concurrentes décrivent l'état connu au 2026-10-15, d'après les sources citées ; ce n'est pas une analyse exhaustive.

## Utilisateur cible

Le grand public n'est plus une cible (C-01, D22). Un seul utilisateur : l'owner, sur sa machine (D18). Les « personas » sont ses quatre modes d'usage.

| Mode | Ce qu'il fait | Ce qui le satisfait | Ce qui le fait partir | Étapes |
|---|---|---|---|---|
| **Expérimentateur** | Modifie, supprime, fait apparaître, provoque des impacts | Conséquences visibles et chiffrées, physique réelle | Approximation non signalée, effet exagéré | 1 → 10 |
| **Créateur** | Crée planètes, étoiles, systèmes, choisit où ils apparaissent | Liberté (« créer ce qu'on veut ») sans perdre la cohérence physique | Paramètre bridé sans explication | 2 → 4 |
| **Explorateur** | Voyage de la surface à l'univers, découvre des lieux jamais vus | Continuité visuelle à toute échelle, lieux procéduraux crédibles et stables | Écran de chargement, tremblements, lieu différent à chaque visite | 3 → 4 |
| **Dieu observateur** (ex-« Observateur du vivant ») | Sème la vie, pose des êtres, provoque des événements, lit le fil d'actualité ; ne gouverne jamais une civilisation (D123, D131) | Un vivant et des sociétés qui évoluent seuls, réagissent à ses actes et dont chaque conséquence est chiffrée | Résultat arbitraire présenté comme science ; IA qui invente un chiffre ; histoire qu'on ne peut pas rejouer | 5 → 10 |

## Principes produit

1. **Vrai d'abord** (U-11) : le point de départ est l'univers réel là où il est connu ; toute valeur physique cite sa source. **L'IA ne produit aucune grandeur physique** : elle choisit parmi des actions que le moteur a jugées faisables, chiffrées et sourcées ; physique, biologie, démographie, climat et économie restent des modèles publiés (D127).
2. **Honnête** : réel, dérivé, généré, créé, modifié, estimé et spéculatif sont distingués à l'écran ; le niveau de fidélité d'une région est affiché. Chaque décision porte « décidé (IA) » + modèle, version, fournisseur ; chaque récit « raconté (IA) » ; les modèles du vivant « modèle spéculatif » ; la physique spéculative « spéculatif » + référence ; les théories inventées « fiction (IA) » (ENF-24).
3. **Conséquences visibles** : un événement produit un résultat observable et chiffré, même infime (le dire plutôt que l'exagérer). Toute action de civilisation produit une entrée du fil d'actualité liée à l'événement du journal et à ses chiffres (D125).
4. **Reproductible** : deux régimes (D134). (1) Tout ce qui ne dépend pas de l'IA (physique, biosphère, évolution sans êtres intelligents, décideur de référence) reste une fonction pure de (graine, journal, version) : ENF-08 et ENF-23. (2) Les décisions de l'IA deviennent reproductibles **parce qu'elles sont inscrites au journal** : le rejeu (ADR-0021 : état = ancre + journal) relit les décisions et n'appelle jamais l'IA. Changer le passé avant une décision jette les décisions postérieures, les redemande à l'IA et marque l'histoire nouvelle comme une branche (D134).
5. **Pensé pour l'univers dès l'étape 1** (D24) : coordonnées multi-échelles, simulation multi-niveaux, procédural déterministe, provenance, événements et objets extensibles. Aucune étape ne doit imposer une refonte du noyau.
6. **Une étape = un produit utilisable** (D24, D124) : chaque étape et chaque livrable se terminent sur un jalon mesuré, avec preuves ; ordre strict, rien d'anticipé.
7. **Qualité avant délai** : pas de deadline, performance mesurée sur la machine de l'owner.

Place de l'IA, interdits et garde-fous : [perimetre.md § Place de l'IA](perimetre.md#place-de-lia-e5-à-e10).

## Critères de succès par étape

Détail des jalons et des livrables : [perimetre.md § Feuille de route](perimetre.md#feuille-de-route). Les tolérances à créer seront des `TOL-xx` de `docs/physics/tolerances.md`.

| # | Étape | Critère | Mesure |
|---|---|---|---|
| S1.1 | 1 | Précision physique conservée après portage natif | ENF-06 et ENF-07 tenus (`TOL-01` à `TOL-15`) |
| S1.2 | 1 | Démo de bout en bout | Scénario « météore sur la Lune » joué sans intervention (EF-30) |
| S1.3 | 1 | Fluidité sur la machine de l'owner | ENF-01 et ENF-05 : 60 fps médian à 1080p et ≥ 1 an simulé/s simultanément |
| S1.4 | 1 | Architecture prête pour l'univers | ENF-21 à ENF-25 prouvés par tests synthétiques (objet à 10²⁶ m, système fictif hors du système solaire, générateur procédural de test) |
| S1.5 | 1 (E1.2) | Éclipse réelle reproduite | Les 5 captures à date réelle de D106 (dont l'éclipse de Soleil du 2026-08-12 et l'éclipse de Lune du 2026-03-03) validées par l'owner, tests de différence d'image verts (EF-04b) ; instants des éclipses Terre–Lune à ±1 min et des transits galiléens à ±2 min, 10 ans après T0 (D103, EF-04) ; preuves : spec 004 CA-123 et CA-104 |
| S2.1 | 2 (E2.1) | Création d'une étoile et d'une planète, apparition au lieu choisi | Étoile de 1 M☉ et planète à 1 au créées par le formulaire (EF-47, EF-48) : luminosité, rayon et température de l'étoile égaux au modèle (`TOL-28`) ; orbite posée égale à la saisie et température d'équilibre égale à la formule sourcée (EF-53), à `TOL-83` et `TOL-82` ; système sauvegardé puis rechargé bit-identique (ENF-28) ; ≥ 60 fps médian et ≥ 1 an/s sur la scène de référence E2.1 (ENF-27) |
| S2.2 | 2 (E2.2a) | Événements extrêmes et millénaires | Avance de 10 000 ans menée à son terme, écart à DE441 ≤ `TOL-xx` et précision affichée (EF-63, EF-64) ; étoile forcée à exploser et planète rompue par marée : masses et orbites au modèle publié (EF-56, EF-65) ; partie rechargée bit-identique (ENF-29) |
| S2.3 | 2 (E2.2b) | Vie d'une étoile | Éclat d'une étoile suivi sur sa vie, écart au modèle publié ≤ `TOL-xx` (EF-35) ; Soleil mené au-delà de sa phase de géante : Terre avalée (EF-37) ; même graine, même futur au bit près (EF-68) |
| S2.4 | 2 (E2.3) | Événements vus de l'espace | Planète détruite, supernova et impact : captures validées par l'owner, état physique bit-identique avec et sans animation (EF-57, EF-58, EF-61) |
| S3.1 | 3 | Exploration continue | Vol de l'orbite terrestre jusqu'à une autre galaxie sans écran de chargement ni tremblement |
| S3.2 | 3 | Univers stable | Un lieu procédural revisité est identique bit à bit |
| S4.1 | 4 | Surfaces visitables | Descente continue de l'orbite à 2 m du sol, sur un corps réel et sur une planète créée |
| S5.1 | 5 | Biosphère reproductible et honnête | Vie sans intelligence : sur une planète déclarée habitable par un critère publié, biosphère simulée sur 10⁹ ans, bit-identique à graine et journal égaux ; modifiée de façon traçable par un événement ; 100 % des valeurs du vivant étiquetées « modèle spéculatif » |
| S5.2 | 5 | Survie physiologique | Humains posés sur une planète hors des limites physiologiques publiées : morts, cause chiffrée affichée ; règle de survie modifiée (interrupteur ou limite réglée, D134) : survie, étiquette « non physique » présente `[proposition PO]` |
| S5.3 | 5 | Fil d'actualité traçable | 100 % des entrées du fil liées à un événement du journal `[proposition PO]` |
| S6.1 | 6 | Évolution réactive | Un impact donné produit une extinction mesurée et un rapport d'écart avec la même partie sans impact ; bit-identique à graine égale `[proposition PO]` |
| S7.1 | 7 | Civilisations rejouables | Partie rejouée depuis le journal : bit-identique, **0 appel au fournisseur d'IA** pendant le rejeu (mesuré) ; deux parties neuves à même graine peuvent diverger dès la première décision, et l'écran l'indique (D134) |
| S7.2 | 7 | Décideur de référence déterministe | Avec le décideur de référence sans IA, une civilisation est bit-identique à graine égale (test de non-régression du moteur) |
| S7.3 | 7 | IA contrainte | ≥ 95 % des décisions IA valides au schéma du premier coup ; 100 % des actions invalides refusées et journalisées `[proposition PO]` |
| S8.1 | 8 | Géopolitique bornée par la physique | Une civilisation scindée en ≥ 2 États ; aucune guerre entre États hors de portée (temps de transit calculé > durée de la décision : refus testé) `[proposition PO]` |
| S9.1 | 9 | Expansion bornée par la physique | 100 % des lancements refusés si delta-v requis > delta-v disponible ; aucune information plus rapide que la lumière : délai de réaction ≥ distance / c (test) `[proposition PO]` |
| S10.1 | 10 (optionnelle) | Physique spéculative étiquetée | Mode désactivé : 0 technologie spéculative ; activé : 100 % des technologies débloquées étiquetées « spéculatif » + référence (E10.1), ou « fiction (IA) » (E10.2) `[proposition PO]` |

## Contraintes

| Contrainte | Règle | Source |
|---|---|---|
| Coût | 0 € pour le développement : outils, dépendances et données gratuits. En mode IA par API, coût payant à l'usage, plafond réglé par l'utilisateur et consommation affichée | D10, D126, D134, ENF-16 |
| Réseau | Aucun appel réseau, sauf vers le fournisseur d'IA choisi, sur activation explicite ; tout le reste fonctionne hors ligne | D134, ENF-13 |
| Code | Dépôt public, licence `MIT OR Apache-2.0` ; **C-05 « code privé » levée**. Distribution publique d'un binaire toujours exclue | D128, D132, D134 |
| Assets et données | Libres, licence vérifiée (`assets/LICENSES.md`) | C-05, ENF-14 |
| Délai | Pas de deadline ; la durée du projet n'est pas un frein | C-05, D10, D123 |
| Plateforme | Application native (D22) en Rust + wgpu (D36, ADR-0010) ; machine de référence Ryzen 5 5500, Radeon RX 6700, 16 Go, 1080p (D18) | D18, D22, D36 |
| Performance | Exigences élevées acceptées (C-02) ; 60 fps en qualité par défaut, ≥ 30 fps en « ultra » à toutes les étapes | C-02, D26 |
