# Périmètre et feuille de route : Pandora

_Version : 2026-10-15 (pivot univers, D22 à D25) ; 2026-11-23 : E1.1 close (D98), cadrage d'E1.2 (D99 à D114, points mineurs m1 à m13). IDs d'exigences : [exigences.md](exigences.md). Décisions : [decisions-owner.md](decisions-owner.md). Objectifs U-xx : [brief-v2-univers.md](brief-v2-univers.md)._

Les anciennes **releases web** R1 / R1.1 / R2 / R3+ sont remplacées par **5 étapes** (D24). Une étape peut avoir des jalons internes (E1.1, E1.2). Une étape n'est close qu'avec preuves (tests, mesures, captures). Nommage : dans les documents de cadrage, « R1 », « R1.1 », « R2 », « R3+ » ne désignent que ces anciennes releases web (écrites « release web R1 » ou « ex-R1.1 ») ; les lots de rendu R1 à R3 de la spec 003 et les risques R01 à R33 de [risques.md](risques.md) sont des identifiants distincts.

## Feuille de route

| Étape | Objectif | Objectifs U | Contenu | Jalon de sortie (mesurable) |
|---|---|---|---|---|
| **E1 : système solaire natif + événements** | Retrouver nativement tout le produit R1, sur une architecture prévue pour l'univers | U-04, U-11 ; U-01 (système solaire) ; socle de U-02, U-03, U-07 | **E1.1** : corps réels (EF-02, EF-03), temps, caméra et vol vers un objet, rendu D15, fond de ciel réel (EF-43), les 4 événements dans l'ordre D08, rapport d'impact, sauvegarde, FR/EN, crédits, exigences transverses ENF-21 à ENF-25 (close, D98). **E1.2** : 12 lunes en N-corps réel (D99, D112), planètes au corps et aplaties (EF-02, EF-04), ombres et éclipses (EF-04b), notifications des lunes (EF-45), refus des fichiers E1.1 (EF-46) ; détail : [§ E1.2](#e12--lunes-aplatissement-ombres-et-éclipses) | **E1.1** : S1.1 à S1.4 de [vision.md](vision.md) ; toutes les exigences E1.1 vérifiées avec preuve. **E1.2** : S1.5 ; [critères de clôture d'E1.2](#critères-de-clôture-m11) |
| **E2 : création de planètes et d'étoiles** | Créer ce qu'on veut, où on veut, avec des conséquences physiques | U-05, U-06, U-07, U-10 ; U-04 étendu | Créateur de planète et d'étoile (liste fermée de paramètres définie dans la spec E2), apparition sur une orbite ou une position choisie dans un système existant ou dans l'espace libre proche, modèle stellaire évolutif (EF-35), vent stellaire (EF-36), effets sur les planètes (EF-37), objets interstellaires réels et inventés (EF-38, EF-39), aspect vu de l'orbite généré depuis les paramètres | S2.1 ; une étoile de 1 M☉ créée avec une planète à 1 au : température d'équilibre égale à la formule sourcée (tolérance `TOL-xx` à créer) ; système créé sauvegardé puis rechargé, état bit-identique (EF-31) ; toutes les EF de l'étape vérifiées |
| **E3 : galaxie procédurale + exploration** | Explorer l'univers : réel là où il est catalogué, procédural ailleurs | U-02, U-03 ; U-07 (tout système) ; U-01 (étoiles, nébuleuses, galaxies) | Étoiles proches et exoplanètes réelles (EF-40, EF-41) depuis catalogues à licence vérifiée ; Voie lactée procédurale peuplée par graine ; autres galaxies (catalogue + procédural) ; vol continu à toutes les échelles ; recherche et vol vers n'importe quel objet ; temps accéléré par niveaux de fidélité (ENF-22) | S3.1 : vol continu de l'orbite terrestre à 1 Mpc, aucune pause de rendu > 100 ms `[proposition PO]`, tremblement ≤ 0,5 px ; S3.2 : un système procédural revisité après génération de 10⁴ autres est bit-identique ; 100 % des objets affichent leur provenance (EF-44) ; ENF-01 tenue (cible selon question owner Q-B) |
| **E4 : surfaces et environnements** | Visiter et observer l'environnement de toute planète, réelle ou créée | U-08 ; U-03 (surface) ; U-01 (complet) ; U-04 étendu (conséquences au sol) | Relief réel (modèles numériques de terrain à licence vérifiée) et procédural, atmosphère vue du sol, nuages, océans, climat (modèle publié à choisir), cratère d'impact visible au sol | S4.1 : descente continue de l'orbite à 2 m du sol sur Terre, Lune, Mars et sur une planète créée, tremblement ≤ 0,5 px, ENF-01 tenue ; un impact produit au sol un cratère aux dimensions EF-27 ; température de surface d'une planète créée égale au modèle de référence (tolérance à créer) |
| **E5 : vie et civilisations** | Peupler des planètes, faire émerger et évoluer vie et civilisations | U-09 ; U-04 étendu (événements → biosphères) ; U-10 | Critères d'habitabilité publiés, biosphère, évolution, civilisations ; niveau de modélisation à trancher avant l'étape (Q-D) | S5.1 : sur une planète déclarée habitable par un critère publié, biosphère peuplée et simulée sur 10⁹ ans, résultat bit-identique à graine égale ; un impact ou un changement de luminosité stellaire modifie le résultat, l'écart est expliqué dans un rapport ; 100 % des valeurs de vie et de civilisation étiquetées « modèle spéculatif » |

Règle d'ordre : aucune fonctionnalité d'une étape N+1 n'est développée avant le jalon de l'étape N, **sauf** les exigences transverses ci-dessous, qui sont dues dès E1.

### Rattachement des objectifs U-01 à U-11

| Objectif | Étape principale | Contributions |
|---|---|---|
| U-01 Réalisme visuel type SpaceEngine | E4 (complet) | E1 système solaire (D15), E2 aspect des objets créés, E3 étoiles et galaxies |
| U-02 Univers réel + procédural | E3 | E1 socle : ENF-21, ENF-23, ENF-24 |
| U-03 Exploration à toute échelle | E3 | E1 socle ENF-21 ; E4 surface |
| U-04 Événements et conséquences | E1 | Étendu à chaque étape (objets créés, procéduraux, surfaces, biosphères) |
| U-05 Créer des planètes | E2 | E4 environnement de la planète créée |
| U-06 Créer des étoiles | E2 | E3 placement dans la galaxie |
| U-07 Emplacement d'apparition (D25) | E2 (orbite, position, système existant) | E1 apparition par position / vitesse et tir visé (EF-21 à EF-23) ; E3 n'importe quel système |
| U-08 Environnement d'une planète créée | E4 | E2 paramètres physiques qui le déterminent |
| U-09 Vie et civilisations | E5 | E1 socle ENF-22, ENF-25 |
| U-10 Liberté totale de création | E2 | E3 à E5 ; limite physique : question owner Q-A |
| U-11 Physique réelle | E1 | Transverse, toutes étapes |

## E1.2 : lunes, aplatissement, ombres et éclipses

Cadrage du 2026-11-23 (entretien owner, D99 à D111 ; puis D112 à D114). Spec : [004-e1.2-lunes-ombres-eclipses.md](../specs/004-e1.2-lunes-ombres-eclipses.md) (CA-90 à CA-166, par dizaines), critères rattachés à EF-04 et EF-04b ; EF-45 existe (D107) ; prochain ENF libre : ENF-27 (m12, orchestrateur, 2026-11-23). Schéma d'intégration : ADR-0029, acceptée sous condition du banc d'entrée B0 (D109).

### Dans le périmètre

| Élément | Décision | Exigences |
|---|---|---|
| 12 lunes en N-corps réel : Io, Europe, Ganymède, Callisto, Titan, Triton, Charon, Miranda, Ariel, Umbriel, Titania, Obéron ; Miranda dans le sous-système d'Uranus, sous réserve du banc B0 (sinon D102) | D99, D112 | EF-04, ENF-06 |
| Planètes au centre du corps (Mars, géantes, Pluton) ; Mars au corps 499 sans lunes (m1) ; masse affichée = masse de la planète, nouvelle provenance | D99, D100 | EF-02 |
| Sous-systèmes planétocentriques forcés par l'intégration globale ; retour en intégration d'un seul bloc quand un événement casse la hiérarchie | D100 | EF-04 (5) |
| J2 partout (J4 pour Jupiter et Saturne) : dynamique, rendu aplati, ombres, collisions ; J2 terrestre appliqué aux masses-tests, tolérances de masses-tests d'E1.1 rejouées avec J2 actif, écarts sur les géocroiseurs présentés à l'owner | D104, D113 | EF-04 (3), (4) ; EF-04b (1) |
| Ombres et éclipses « M2 + Lune cuivrée » entre tous les corps, anneaux ↔ Saturne, temps de lumière, ombre de la Lune dans l'atmosphère | D101 | EF-04b |
| Précision des lunes en temps : éclipses Terre–Lune ±1 min, transits galiléens ±2 min à 10 ans | D103 | EF-04 (2), ENF-06 (2) |
| Cartes partielles des lunes : zones neutres étiquetées « non cartographié » ; texture de Pluton mise en conformité | D105 | EF-04 (7), EF-44, ENF-24 |
| Banc d'entrée B0 (ADR-0029) ; ENF-01, ENF-05 tenues sans dégradation ; masses-tests ≤ ×1,2 d'E1.1 ; `dt_max` (D61) appliqué à l'état global seul | D102, D109, D110, D111 | EF-04 (8) |
| Seuils de performance inchangés (m4, orchestrateur, 2026-11-23) : ENF-01 ≥ 60 fps médian et p99 ≤ 25 ms ; ENF-05 1 an/s ; ENF-20 ; CA-84 fil de rendu ≤ 2,0 ms ; CA-85 ≤ 0,05 ms par décade ≥ 10⁸ m, ombres comprises ; ENF-03 ≤ 5 s ; ENF-04 ≤ 4 Go ; sous-budget GPU « ombres » proposé par render-dev et consigné comme `stars` (D79, D81) ; masses-tests ≤ ×1,2 (D111, B0) | D102, D111 | EF-04 (8), EF-04b (8) |
| Vitesse maximale de l'interface : D73 (1 an/s) non rouverte ; débit à 5 ans/s avec lunes mesuré et consigné pour information (m5, orchestrateur, 2026-11-23) | D73 | — |
| Scène de référence E1.2 = scène E1.1 + lunes de D99 + ombres activées, qualité par défaut ; scène de charge inchangée (m3, orchestrateur, 2026-11-23) | — | [exigences.md](exigences.md) l. 17 |
| Notifications : lune non liée, lune percutée (regroupées comme D75) | D107 | EF-45 |
| Refus des parties et scénarios E1.1, sans migration ; démo EF-30 et `data/scenarios/demo-meteor-moon.pandora.json` régénérés avec leurs `data_digests` (m2, orchestrateur, 2026-11-23 ; couvert par D108) | D108 | EF-46 |
| Tir visé sur une lune choisie parmi les 12 de D99 et D112 (Titan, spec 004), jugé par la vérification en marche avant (m7) | D99 | EF-04 (6), EF-23 |
| Lunes cherchables et rejoignables en vol, noms FR et EN (extension de D68) ; altitude minimale 0,1 rayon (D39) ; marqueurs libellés, regroupés quand ils se chevauchent près d'une planète (m6, orchestrateur, 2026-11-23) | D39, D68 | EF-04 (1), EF-09b, EF-10b, EF-11 |
| Après changement de masse ou de rayon : J2, J4 (sans dimension) et R_ref conservés, marqués « non recalculé » (EF-44) ; pôle cinématique, insensible aux événements (m8, orchestrateur, 2026-11-23) | D104 | EF-04 (3) |
| Textures des lunes : règle de CA-61 conservée (≥ 4 096 px, exceptions listées si aucune source libre) ; licences consignées par l'orchestrateur avant tout ajout (m13, orchestrateur, 2026-11-23) | D105 | EF-04 (7), ENF-14 |
| Preuves : 5 captures à date réelle + vidéo jouée par l'owner | D106 | EF-04b (4), EF-04 (9) |
| Suivis E1.1 absorbés (m9, ci-dessous) | — | — |

### Hors périmètre d'E1.2 et différé

| Élément | Statut |
|---|---|
| Lunes moyennes de Saturne | Différé (D99) : écarts inexpliqués contre Horizons ; réexamen quand l'astrophysicist les explique. Non planifié. (Miranda, différée par D99, est entrée en E1.2 par D112 : l'écart venait d'un J2 d'Uranus erroné) |
| Phobos et Deimos | Différé (D99) : écart inexpliqué contre Horizons. Mars reste sans lunes. Non planifié |
| Effets secondaires d'éclairage (lumière renvoyée par les géantes sur leurs lunes) | Différé (D101). Non planifié |
| Vues d'éclipse prédéfinies dans l'interface | Exclu d'E1.2 (D106) |
| Rapport de système complet après un événement | E2 (D107) |
| Comblement procédural des zones non cartographiées | E4 (D105) |
| Migration des fichiers E1.1 | Exclue (D108) |
| Lunes lues sur éphémérides (hors N-corps) | Écarté (D100) |
| Dégradation des lunes, baisse d'ENF-05 ou réduction de la liste en cas d'échec de performance | Exclu (D102) : retour à l'owner avec les mesures |

### Ordre des lots (m10, orchestrateur, 2026-11-23)

Adapté à l'ADR-0029 acceptée sous condition (D109). **Deux agents en parallèle au maximum.** D114 : le rendu des ombres Terre–Lune et Saturne–anneaux (lot 2) démarre pendant B0 ; tout le code des lunes (physique, sous-systèmes) attend le verdict de B0. Découpage détaillé : spec 004 § 5 à § 7.

| # | Lot | Contenu | Parallélisme |
|---|---|---|---|
| 0 | Entrée | Relevé agents automatique CA-07 (D89) ; banc d'entrée B0 de l'ADR-0029 (D109, D110, D111 ; seuil raté → D102) | En parallèle des données des lunes (astrophysicist) |
| 1 | Chaîne physique | Données, passage au corps (EF-02), J2 / J4 (D104), sous-systèmes (ADR-0029), précision D103 | En parallèle du lot 2 |
| 2 | Chaîne de rendu | Ombres et éclipses sur Terre–Lune et Saturne–anneaux (dès B0, D114), puis textures des lunes et aplatissement (après B0) | En parallèle de B0 puis du lot 1 |
| 3 | Interface | Masse de la planète (EF-02), notifications (EF-45), recherche, vol et marqueurs des lunes (m6) | Après 1 et 2 |
| 4 | Recette | Q3, Q4, démos (captures D106, vidéo, démo EF-30 régénérée) | Après 3 |

### Critères de clôture (m11)

Orchestrateur, 2026-11-23.

| # | Critère | Preuve |
|---|---|---|
| C0 | Banc B0 de l'ADR-0029 passé (condition de D109 ; Miranda comprise, D112), `TOL-53` rejoué avec D61 appliquée à l'état global seul (D110), coût des masses-tests ≤ ×1,2 d'E1.1 (D111) | Rapport B0 |
| C1 | EF-02, EF-04, EF-04b, EF-45, EF-46 vérifiées, chaque critère numéroté ; tolérances de masses-tests rejouées avec J2 terrestre et écarts des géocroiseurs présentés à l'owner (D113) | Tests, mesures, revue |
| C2 | ENF-06 étendue : barycentres à `TOL-01` à `TOL-06`, décalages planétocentriques (`TOL-62`), lunes (`TOL-63`) et Lune géocentrique (`TOL-74`), seuils d'alerte figés au banc | Rapport du banc Horizons |
| C3 | Seuils m4 tenus sur la scène de référence E1.2, en 1080p : ENF-01, ENF-05 et ENF-20 mesurées simultanément, CA-84, CA-85 (ombres comprises), ENF-03, ENF-04, sous-budget GPU « ombres » consigné ; débit à 5 ans/s consigné pour information (m5) | `measurements/` |
| C4 | S1.5 : 5 captures D106 validées par l'owner et tests de différence d'image verts | Captures + test |
| C5 | Vidéo jouée par l'owner (vol vers trois lunes, un événement et ses conséquences), jointe à une release GitHub, SHA-256 versionnée (comme D84) | Release |
| C6 | Aucune régression E1.1 : barrière complète verte (`cargo nextest run --workspace --locked`), critères d'acceptation E1.1 automatisés rejoués | Sortie de tests |
| C7 | **Écarts acceptés prévus explicitement** : un critère non tenu est présenté à l'owner avec ses mesures et une recommandation ; il n'est clos que par une décision owner « accepté, consigné » (modèle D89, D97), inscrite dans le rapport de validation et dans `docs/SUIVIS.md`. Pour la performance, D102 s'applique d'abord (optimisation sans perte de qualité). Aucun écart accepté en silence | `decisions-owner.md`, rapport de validation |

### Suivis E1.1 absorbés par E1.2 (m9, orchestrateur, 2026-11-23)

Lignes de [SUIVIS.md](../SUIVIS.md) marquées « absorbé par E1.2 (m9) » ; elles en sortent à la clôture d'E1.2.

| # | Suivi | Traité par |
|---|---|---|
| 1 | Relevé agents automatique CA-07 (D89) | Lot 0 |
| 2 | Budget de rejeu U4 calibré à 14 corps | Lot 1, R29 |
| 3 | « Masse du système » choisie par `horizons_id` 1 à 9 (U2c) | EF-02 (3), lot 3 |
| 4 | Aplatissement de Saturne (R3) | D104, EF-04 (4), lot 2 |
| 5 | Libellés des marqueurs EF-11 | m6, lot 3 |
| 6 | Message de fin de plage faux (`main.ftl:88`) | Lot 3 |
| 7 | Crochet produit de la scène de charge (CA-83) | Lot 4 (recette) |
| 8 | Marqueur occulté cliquable et priorité du disque dans `pick.rs` | m6, lot 3 |
| 9 | Corps rapide qui balaie la caméra (U1) | Lot 3 |

## Exigences architecturales transverses (dues dès E1)

Elles ne livrent pas de fonctionnalité visible en E1 mais évitent une refonte aux étapes 2 à 5. Prouvées en E1 par des tests synthétiques.

| Exigence | Pourquoi dès E1 | ID |
|---|---|---|
| Coordonnées multi-échelles (surface ↔ univers, ~10⁻³ à 10²⁷ m) | Le système solaire d'E1 doit déjà vivre dans le repère où vivront galaxies et surfaces | ENF-21 |
| Simulation multi-niveaux de fidélité (N-corps, orbites analytiques, figé ; plus tard évolution lente, biosphère) | Impossible de simuler l'univers en N-corps ; le niveau doit être une propriété de chaque région, affichée | ENF-22, EF-44 |
| Procédural déterministe par graine, indépendant de l'ordre de visite, versionné | Un univers qui change à chaque visite ou après une mise à jour casse l'exploration et les sauvegardes | ENF-23 |
| Distinction réel / dérivé / généré / créé / modifié / estimé / spéculatif sur chaque objet et chaque valeur | Principe « honnête » ; impossible à rajouter après coup dans le modèle de données | ENF-24, EF-44 |
| Système d'événements extensible, applicable à tout objet et toute échelle | Demande owner (D04) ; les étapes 2 à 5 ajoutent des événements sans toucher au noyau | ENF-09 (adaptée) |
| Modèle d'objets extensible (nouvelle catégorie d'objet sans toucher au noyau) | Étoiles créées, galaxies, terrains, biosphères arrivent aux étapes 2 à 5 | ENF-25 |

## Liste fermée des paramètres modifiables en E1

Masse, rayon, position, vitesse, pour tout corps, Soleil compris (EF-16, inchangé). Toute autre demande va au backlog de l'étape où elle a sa place. La liste fermée de l'étape 2 (paramètres de création) est fixée par la spec E2.

## Hors périmètre

| Élément | Statut |
|---|---|
| Version web, navigateur, hébergement, vitrine publique | Abandonné (D22) |
| Accès grand public, machines modestes (iGPU, GTX 1660) | Abandonné (C-01, D22) |
| Distribution publique (Steam, site), monétisation | Exclu |
| Autres OS que Windows 11 x64 | Non ciblé (voir point tranché Q11) |
| Multijoueur, réalité virtuelle, mobile, console | Exclu |
| Pilotage de vaisseaux, missions spatiales réelles (type NASA Eyes) | Exclu ; la caméra libre suffit à l'exploration |
| Cosmologie dynamique (expansion, formation des structures), dynamique N-corps des galaxies | Exclu ; galaxies statiques ou à niveau de fidélité bas (ENF-22) |
| Trous noirs avec lentille gravitationnelle, effets relativistes visuels | Plus tard, à évaluer après E3 |
| Forces de marée, pression de radiation, forces non gravitationnelles (comètes) | Hors E1 ; à réévaluer en E2 (création) |
| Modèle de rupture par marée (limite de Roche) | E2 ; en E1, avertissement intégré au rapport d'impact (Q7, EF-29b) |
| Entrée atmosphérique des impacteurs | Hors E1 ; candidat E4 (atmosphères) ; mention « atmosphère non modélisée » en E1 (EF-27) |
| Fragmentation physique simulée des débris | Hors E1 |
| Mods, scripts utilisateur | Plus tard, non planifié |
| Embarquer REBOUND (GPL) | Exclu : oracle de validation hors ligne uniquement (ENF-15) |
| Lien partageable de scénario | Caduc (EF-42) : le fichier de scénario suffit |
| Choix du langage, ADR de plateforme | Tranché : Rust + wgpu (D36, [ADR-0010](../adr/0010-plateforme-native-rust-wgpu.md)) ; hors de ce document |

## Transition depuis le cadrage web

| Élément | Devenir |
|---|---|
| Prototype de performance go/no-go web (R0, spec 001, ADR-0001/0002/0006/0007) | Caduc (D22). Remplacé par l'étude et le prototype natifs du solution-architect (D23), conclus par D36 (Rust + wgpu) |
| Branche `feat/perf-prototype` (TypeScript) | Référence d'algorithmes et de jeux de tests physiques à porter ; code jetable (C-04) |
| `docs/physics/` (constantes, IAS15, 1PN, impacts, tolérances, validation) | Conservé ; reste la référence des exigences E1 |
| Conception des événements (ADR-0005 sur le fond) | Conservée ; ENF-09 adaptée |

## Points tranchés après l'entretien (orchestrateur, 2026-10-11)

Statut au 2026-10-15 ajouté. Q1 à Q7 sont référencés par [decisions-owner.md](decisions-owner.md).

| # | Question | Décision | Statut v2 |
|---|---|---|---|
| Q1 | Plage de dates T0 | 1976-01-01 à 2076-12-31 TDB, un fichier par année chargé à la demande (EF-01) | Conservé |
| Q2 | iGPU de référence (ENF-02) | Intel Iris Xe par défaut | Caduc (C-01) |
| Q3 | Effets visuels obligatoires en release web R1 | D15 : textures, atmosphère Terre, anneaux, HDR + bloom ; ombres / éclipses ensuite | Conservé : E1.1 et E1.2 |
| Q4 | Rayon par défaut après changement de masse | Densité constante ; relation stellaire pour une étoile (EF-17, EF-18) | Conservé |
| Q5 | Réseau de mesure du chargement | 4G / 20 Mbit/s | Caduc (natif, ENF-03 adaptée) |
| Q6 | Navigateurs et portée du déterminisme | Chrome + Edge ; même machine, même navigateur | Adapté : déterminisme sur même machine et même binaire (ENF-08) |
| Q7 | Rupture par marée lors d'impacts | Avertissement en E1, modèle en E2 | Conservé |

## Points tranchés par le PO lors du recadrage (2026-10-15)

Points mineurs ; à confirmer par l'orchestrateur.

| # | Point | Décision PO |
|---|---|---|
| Q8 | Nommage | « Étape » E1 à E5 remplace « release » ; jalons internes E1.1, E1.2 |
| Q9 | Contenu de la release web R1.1 (lunes, J2, éclipses) | Intégré à E1 comme jalon E1.2 (même système solaire, coût mesurable) |
| Q10 | Contenu des releases web R2 / R3+ | Modèle stellaire, vent, interstellaires → E2 ; étoiles proches, exoplanètes → E3 |
| Q11 | OS cible | Windows 11 x64 seul (machine de référence) ; rien n'interdit d'autres OS, rien ne les exige |
| Q12 | Fond de ciel en E1 | Étoiles réelles d'un catalogue à licence vérifiée (EF-43, `[proposition PO]`) : réalisme et premier test des coordonnées multi-échelles |
| Q13 | REBOUND et dépendances GPL | Exclusion maintenue malgré l'usage privé, pour garder ouverte une diffusion future |
| Q14 | Statut des exigences existantes | IDs conservés pour les exigences conservées ou adaptées (même besoin, critère réécrit) ; caduques gardées pour traçabilité ; aucun ID réutilisé ; nouvelles IDs à partir de EF-43 et ENF-21 |

## Questions ouvertes pour l'owner

Choix majeurs ; à escalader par l'orchestrateur. Aucune ne bloque le démarrage d'E1.

| # | Question | Options | Recommandation PO | Bloque |
|---|---|---|---|---|
| Q-A | « Créer ce qu'on veut » (U-10) contre « physique réelle » (U-11) : que faire d'une création hors des lois connues (planète de densité 0,01 g/cm³, étoile de 1 000 M☉, changer G) ? | **A** refuser tout ce qui sort des domaines publiés ; **B** autoriser, simuler par extrapolation, afficher « hors domaine » (modèle d'EF-19) ; **C** B + un « mode libre » explicite qui permet de changer les constantes, marqué « non physique » partout | **B** pour E2, C réévalué après E2 : cohérent avec D05 / EF-19, garde « vrai d'abord » sans brider la création | Spec E2 |
| Q-B | Cible de fluidité des étapes lourdes (E3 galaxie, E4 surfaces) sur la machine de référence | **A** 60 fps médian partout, la qualité s'adapte ; **B** 60 fps en E1–E2, ≥ 30 fps accepté en E3–E5 ; **C** 60 fps en qualité « par défaut », ≥ 30 fps en qualité « ultra » | **C** : garde la fluidité qui inquiétait l'owner, sans plafonner le réalisme visé (U-01) | Spec E3 ; oriente l'étude technique dès maintenant |
| Q-C | Budget disque des données réelles (catalogues d'étoiles, relief réel de la Terre, de la Lune, de Mars) | **A** ≤ 10 Go installé ; **B** ≤ 50 Go ; **C** ≤ 200 Go | **B** : couvre des catalogues d'étoiles filtrés et des reliefs de résolution moyenne ; réévalué en E4 | Spec E3 |
| Q-D | Niveau de simulation de la vie et des civilisations (E5) | **A** agrégé et statistique (biomasse, diversité, niveau technologique par planète) ; **B** A + espèces et civilisations individualisées ; **C** agents individuels visibles à la surface | **A** puis B : seul niveau tenable sur des milliards d'années et étiquetable honnêtement ; C seulement localement, plus tard | Avant E5 ; à trancher plus tard |
