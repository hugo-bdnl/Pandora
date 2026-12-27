# Périmètre et feuille de route : Pandora

_Version : 2026-10-15 (pivot univers, D22 à D25) ; 2026-11-23 : E1.1 close (D98), cadrage d'E1.2 (D99 à D114, points mineurs m1 à m13) ; 2026-12-08 : vision v3 (D123 à D134), feuille de route en livrables autonomes, étapes E5 à E10, place de l'IA, Q-D tranchée ; 2026-12-23 : E1.2 close (D146), cadrage d'E2.1 (D147 à D159), supernova en E2.2, livrable E2.3 ; 2026-12-24 : E2.1 close (D176), cadrage d'E2.2 (D177 à D182), scindé en E2.2a et E2.2b ; 2026-12-27 : choix de l'owner pour E2.3, E2.4 et les vues en longueurs d'onde (D187 à D195). IDs d'exigences : [exigences.md](exigences.md). Décisions : [decisions-owner.md](decisions-owner.md). Objectifs U-xx : [brief-v2-univers.md](brief-v2-univers.md)._

Les anciennes **releases web** R1 / R1.1 / R2 / R3+ sont remplacées par **5 étapes** (D24), portées à **10** par D134 (ex-E5 « vie et civilisations » éclatée en E5 à E10). Une étape peut avoir des jalons internes ou livrables (E1.1, E1.2 ; E2.1 à E4.3, E10.1, E10.2). Une étape ou un livrable n'est clos qu'avec preuves (tests, mesures, captures). Nommage : dans les documents de cadrage, « R1 », « R1.1 », « R2 », « R3+ » ne désignent que ces anciennes releases web (écrites « release web R1 » ou « ex-R1.1 ») ; les lots de rendu R1 à R3 de la spec 003 et les risques R01 à R57 de [risques.md](risques.md) sont des identifiants distincts.

## Feuille de route

| Étape | Objectif | Objectifs U | Contenu | Jalon de sortie (mesurable) |
|---|---|---|---|---|
| **E1 : système solaire natif + événements** | Retrouver nativement tout le produit R1, sur une architecture prévue pour l'univers | U-04, U-11 ; U-01 (système solaire) ; socle de U-02, U-03, U-07 | **E1.1** : corps réels (EF-02, EF-03), temps, caméra et vol vers un objet, rendu D15, fond de ciel réel (EF-43), les 4 événements dans l'ordre D08, rapport d'impact, sauvegarde, FR/EN, crédits, exigences transverses ENF-21 à ENF-25 (close, D98). **E1.2** : 12 lunes en N-corps réel (D99, D112), planètes au corps et aplaties (EF-02, EF-04), ombres et éclipses (EF-04b), notifications des lunes (EF-45), refus des fichiers E1.1 (EF-46) (close, D146) ; détail : [§ E1.2](#e12--lunes-aplatissement-ombres-et-éclipses) | **E1.1** : S1.1 à S1.4 de [vision.md](vision.md) ; toutes les exigences E1.1 vérifiées avec preuve. **E1.2** : S1.5 ; [critères de clôture d'E1.2](#critères-de-clôture-m11) |
| **E2 : création de planètes et d'étoiles** | Créer ce qu'on veut, où on veut, avec des conséquences physiques | U-05, U-06, U-07, U-10 ; U-04 étendu | **E2.1** : créateur de planète et d'étoile, détail : [§ E2.1](#e21--créateur). **E2.2a** : avance jusqu'à environ 10 000 ans, rapport de système, rupture par marée, supernova forcée, visiteurs interstellaires, détail : [§ E2.2a](#e22a--événements-visiteurs-et-avance-longue). **E2.2b** : vie des étoiles et bonds de milliards d'années, détail : [§ E2.2b](#e22b--vie-des-étoiles-et-bonds). **E2.3** : événements vus de l'espace (EF-57, EF-58, EF-61). **V1** : vues en longueurs d'onde (EF-71, D195). **E2.4** : événements extrêmes, en quatre parties (D159, D191). Événements : [catalogue-evenements.md](catalogue-evenements.md) | **E2.1** : S2.1 de [vision.md](vision.md) et [critères de clôture d'E2.1](#critères-de-clôture-de21). **E2.2a** : S2.2 et [clôture KA1 à KA6](#critères-de-clôture-de22a). **E2.2b** : S2.3 et [clôture KB1 à KB6](#critères-de-clôture-de22b). **E2.3** : S2.4. Toutes les EF de l'étape vérifiées |
| **E3 : galaxie procédurale + exploration** | Explorer l'univers : réel là où il est catalogué, procédural ailleurs | U-02, U-03 ; U-07 (tout système) ; U-01 (étoiles, nébuleuses, galaxies) | Livrables E3.1 à E3.3. Étoiles proches et exoplanètes réelles (EF-40, EF-41) depuis catalogues à licence vérifiée ; Voie lactée procédurale peuplée par graine ; autres galaxies (catalogue + procédural) ; vol continu à toutes les échelles ; recherche et vol vers n'importe quel objet ; accélération du temps propre à la galaxie et aux systèmes lointains, par niveaux de fidélité (ENF-22) ; l'avance longue et les bonds sont livrés avant, en E2.2a et E2.2b (D178) | S3.1 : vol continu de l'orbite terrestre à 1 Mpc, aucune pause de rendu > 100 ms `[proposition PO]`, tremblement ≤ 0,5 px ; S3.2 : un système procédural revisité après génération de 10⁴ autres est bit-identique ; 100 % des objets affichent leur provenance (EF-44) ; ENF-01 tenue (cible D26 : 60 fps en qualité par défaut, ≥ 30 fps en « ultra ») |
| **E4 : surfaces et environnements** | Visiter et observer l'environnement de toute planète, réelle ou créée | U-08 ; U-03 (surface) ; U-01 (complet) ; U-04 étendu (conséquences au sol) | Livrables E4.1 à E4.3. Relief réel (modèles numériques de terrain à licence vérifiée) et procédural, atmosphère vue du sol, nuages, océans, climat (modèle publié à choisir), éclair, éjectas et cratère d'impact visibles (D86), atmosphère, anneaux et champ magnétique d'une planète créée (D154) | S4.1 : descente continue de l'orbite à 2 m du sol sur Terre, Lune, Mars et sur une planète créée, tremblement ≤ 0,5 px, ENF-01 tenue ; un impact produit au sol un cratère aux dimensions EF-27 ; température de surface d'une planète créée égale au modèle de référence (tolérance à créer) |
| **E5 : habitabilité et biosphère primitive** | Savoir où la vie est possible, la semer, poser des êtres (D131) | U-09 ; U-04 étendu (événements → biosphères) ; U-10 | Critères d'habitabilité publiés ; biosphère agrégée (D134) ; verdict de survie ; règle de survie modifiable (D134) ; fil d'actualité par gabarits ; socle IA, explicateur, scénario en langage naturel (D134) | S5.1, S5.2, S5.3 de [vision.md](vision.md) |
| **E6 : évolution du vivant** | Regarder une biosphère évoluer et réagir | U-09 ; U-04 étendu | Évolution agrégée sur 10⁹ ans par modèles publiés (D127) | S6.1 ; S5.1 reste vert |
| **E7 : civilisations et IA décideuse** | Voir des civilisations naître et décider seules (D123) | U-09 ; U-04 étendu | Démographie, économie, technologie bornée par la physique connue (D129) ; IA au niveau civilisation (D130) ; décideur de référence | S7.1, S7.2, S7.3 |
| **E8 : géopolitique** | Suivre un monde multipolaire | U-09 | États et factions individualisés (D130, D134) | S8.1 |
| **E9 : expansion spatiale** | Voir des civilisations quitter leur planète | U-09 ; U-03 (échelle des civilisations) | Lancements, colonies, commerce, contact | S9.1 |
| **E10 : physique spéculative** (optionnelle) | Univers où la physique connue peut progresser (D129) | U-10 ; U-11 (écart étiqueté) | E10.1 catalogue d'hypothèses publiées (D133 A) ; E10.2 théories inventées par l'IA, plus tard (D133 B) | S10.1 |

Règle d'ordre (D24, D124) : aucune fonctionnalité d'une étape N+1 n'est développée avant le jalon de l'étape N, **sauf** les exigences transverses ci-dessous, qui sont dues dès E1. Dans une étape, un livrable ne démarre qu'après le jalon des livrables dont il dépend. E10 est optionnelle : elle ne bloque pas la clôture d'E9 (D134).

### Livrables autonomes et dépendances

Chaque livrable est un produit utilisable seul, clos par un jalon mesuré avec preuves (D124). Le découpage d'E2 à E4 en livrables et les jalons des livrables sont des `[proposition PO]` ; l'existence des étapes E5 à E10 est décidée (D134). Les tolérances à créer seront des `TOL-xx` de `docs/physics/tolerances.md`.

| Livrable | Contenu | Ce qu'on peut faire | Jalon | Dépend de |
|---|---|---|---|---|
| **E1.1** (clos, D98) | Système solaire natif, 4 événements, rapport d'impact | Modifier, supprimer, créer, percuter | S1.1 à S1.4 | — |
| **E1.2** (clos, D146) | 12 lunes en N-corps, aplatissement, ombres, éclipses | Voir de vraies éclipses, frapper une lune | S1.5, [clôture C0 à C7](#critères-de-clôture-m11) | E1.1 |
| **E2.1** Créateur (clos, D176) | Étoile et planète créées (liste fermée, D154), placées par orbite ou position ([§ E2.1](#e21--créateur)) | Construire un système, voir sa dynamique et sa température d'équilibre | S2.1, [clôture K1 à K7](#critères-de-clôture-de21) | E1.2 |
| **E2.2a** Événements, visiteurs et avance longue (D180) | Avance jusqu'à environ 10 000 ans et précision affichée (EF-63, EF-64), rapport de système (EF-66, D107), rupture par marée (EF-65), supernova forcée (EF-56), visiteurs interstellaires (EF-38, EF-39) ([§ E2.2a](#e22a--événements-visiteurs-et-avance-longue)) | Aller des millénaires en avant, faire exploser une étoile, déchirer une planète, suivre ʻOumuamua | S2.2, [clôture KA1 à KA6](#critères-de-clôture-de22a) | E2.1 |
| **E2.2b** Vie des étoiles et bonds (D180) | Évolution (EF-35), âge à la création (EF-69), vent (EF-36), températures, engloutissement et aspect des planètes (EF-37), supernova naturelle (EF-56), bonds de milliards d'années (EF-67), futur par graine (EF-68), défilé du bond (EF-70) ([§ E2.2b](#e22b--vie-des-étoiles-et-bonds)) | Vieillir toute la partie, voir le Soleil géant avaler la Terre, voir une étoile mourir | S2.3, [clôture KB1 à KB6](#critères-de-clôture-de22b) | E2.2a |
| **E2.3** Événements vus de l'espace (D152 ; préparation : [preparation-e2.3.md](preparation-e2.3.md)) | Animation d'une planète détruite (EF-57, D187) et d'une supernova (EF-58), caméra qui recule seule (D189) ; éclair et matière éjectée d'un impact (EF-61, D190) ; ralenti automatique pour les impacts et la supernova (D173, D188) | Voir ces événements au lieu de les lire dans un rapport | S2.4 ; EF-57, EF-58 et EF-61 : captures validées par l'owner, état physique inchangé par l'animation | E2.2b |
| **V1** Vues en longueurs d'onde (D195 ; étude : [idee-vues-longueurs-onde.md](idee-vues-longueurs-onde.md)) | Voir en proche infrarouge, chaleur et ultraviolet : étoiles, planètes, impacts, supernova (EF-71). Suites : rayons X (V2, E2.4 partie 4, EF-72), radio, micro-ondes et gamma (V3, E3, EF-73) | Voir ce que l'œil ne voit pas, face nuit comprise | À fixer à son cadrage ; image en visible identique à avant | E2.3 |
| **E2.4** Événements extrêmes (D159), en **quatre parties livrées l'une après l'autre** (D191 ; préparation : [preparation-e2.4.md](preparation-e2.4.md)) | **1** collisions réelles (A1, D192) ; **2** comètes et petits corps (A3, A4) ; **3** marées et étoiles serrées (A2, A7, A8, D193) ; **4** astres compacts (A9, A10, A11), création directe d'étoiles à neutrons et de trous noirs (D181 ; placement `[proposition PO]`), rayons X (V2), puis lumière déviée en dernier lot (D194). Détail : fragmentation réelle d'une collision, marées à long terme, pression de radiation et forces non gravitationnelles, activité des comètes, fusion d'étoiles, échange de masse et novae, fusion d'objets compacts, trou noir actif, sursaut gamma (A1 à A4, A7 à A11 de [catalogue-evenements.md](catalogue-evenements.md#événements-placés-par-d159)) ; chacun peut être forcé par l'utilisateur (EF-59, D168) et a son effet visuel (D173) ; découpage et exigences à faire à son cadrage | Provoquer et observer les événements les plus violents | Une version jouable et une recette par partie ; jalons à fixer au cadrage de chaque partie | V1 ; partie 3 : bonds d'E2.2b |
| **E3.1** Voisinage réel | Étoiles proches et exoplanètes cataloguées (EF-40, EF-41) ; système isolé (EF-55) s'il a été détaché d'E2.1 (D147) | Voler jusqu'aux systèmes réels proches | 100 % des objets avec provenance (EF-44), vol sans pause > 100 ms | E2.4 (dernier livrable d'E2, règle d'ordre D124) |
| **E3.2** Voie lactée | Galaxie procédurale par graine | Explorer des systèmes jamais vus, stables | S3.2 | E3.1 |
| **E3.3** Univers | Autres galaxies, vol à toute échelle | Aller jusqu'à 1 Mpc | S3.1 | E3.2 |
| **E4.1** Sols nus | Relief réel puis procédural, corps sans atmosphère ; cratère d'un impact et conséquences au sol (D86, D173) | Se poser sur la Lune, voir le cratère d'un impact | S4.1 sur la Lune ; cratère aux dimensions EF-27 | E3.3 |
| **E4.2** Atmosphères | Atmosphère au sol, nuages, océans, climat (modèle publié), entrée atmosphérique | Se poser sur Terre et Mars | S4.1 sur Terre et Mars | E4.1 |
| **E4.3** Mondes créés | Surfaces et climat des planètes créées et procédurales ; atmosphère, anneaux et champ magnétique d'une planète créée (étape 4 : D154) ; « modeleur » de planète : paramètres supplémentaires et modelage libre (voulu par l'owner, D149 ; placement en E4.3 `[proposition PO]`) | Visiter sa propre planète, la façonner | S4.1 sur une planète créée ; température de surface au modèle ≤ `TOL-xx` | E4.2 |
| **E5** Habitabilité et biosphère primitive | Critères d'habitabilité publiés ; biosphère microbienne agrégée qui évolue seule ; êtres posés et verdict de survie par limites physiologiques publiées ; règle de survie : interrupteur « corps toujours adaptés » et limites réglables une à une, marqués « non physique » (D134) ; fil d'actualité par gabarits, sans IA ; socle IA, explicateur du créateur, scénario en langage naturel (D134) | Savoir où la vie est possible et pourquoi ; semer la vie ; poser des humains | S5.1, S5.2, S5.3 | E4.3 |
| **E6** Évolution du vivant | Évolution agrégée sur 10⁹ ans (diversification, extinctions, oxygénation…) par modèles publiés ; réaction aux impacts et à la luminosité stellaire ; émergence possible de l'intelligence | Regarder une planète passer des microbes à une biosphère complexe ; provoquer une extinction | S6.1 ; S5.1 reste vert | E5 |
| **E7** Civilisations et IA décideuse | Démographie, économie, technologie bornée par la physique connue (D129) ; IA au niveau civilisation, menu d'actions faisables (D127, D130) ; décideur de référence sans IA ; choix local ou API (D126) ; fil raconté par l'IA (D125) | Voir une civilisation naître, progresser et réagir à ce que fait le dieu | S7.1, S7.2, S7.3 | E6 |
| **E8** Géopolitique | États et factions (D130), commerce, alliances, guerre, géopolitique liée aux avancées scientifiques | Suivre un monde multipolaire | S8.1 | E7 |
| **E9** Expansion spatiale | Lancements, colonies, commerce interplanétaire puis interstellaire, contact entre civilisations | Voir une civilisation coloniser son système, puis une étoile voisine | S9.1 | E8 |
| **E10** Physique spéculative (optionnelle) | **E10.1** catalogue d'hypothèses publiées et sourcées (ex. Alcubierre 1994, Morris-Thorne), chacune avec coût et probabilité de découverte (D133 A) ; **E10.2** théories inventées par l'IA, fiction étiquetée (D133 B, plus tard) | Activer un univers où une civilisation peut découvrir une propulsion spéculative | S10.1 | E9 |

Socle IA (fournisseur local / API, contrat d'actions typées, validation, provenances IA, fournisseur bouchon de test) : livré en E5 avec l'explicateur et le scénario en langage naturel, pour le roder sur des usages sans enjeu (D134).

### Place de l'IA (E5 à E10)

Principe : « la physique calcule, l'IA décide et raconte » (D125, D127). Les garde-fous sont des `[proposition PO]`, à préciser dans la spec de l'étape concernée.

| Sujet | Règle | Source |
|---|---|---|
| Où elle intervient | Décisions des civilisations, puis États et factions (E7 à E9) ; récit du fil (E7) ; théories inventées (E10.2) ; en E5 : scénario en langage naturel traduit en fichier ADR-0014 validé par schéma et montré avant application, explicateur du créateur contraint aux calculs et sources du moteur | D123, D125, D130, D133, D134 |
| Où elle est interdite | Calculer ou estimer une grandeur physique, biologique, démographique, climatique ou économique ; écrire un résultat (elle choisit une action, le moteur calcule l'issue) ; modifier le journal autrement que par une action typée validée ; agir pendant le rejeu ; décider à la place de l'utilisateur, ou l'utilisateur à la place d'une civilisation | D123, D127 |
| Menu d'actions | Le moteur fournit la liste des actions faisables, chiffrées (énergie, distance, delta-v, temps de lumière) ; l'IA en choisit une et donne sa raison | D127 ; détail `[proposition PO]` |
| Validation | Schéma versionné, faisabilité revérifiée ; échec → action par défaut du décideur de référence, journalisée « refusée » | `[proposition PO]` |
| Information causale | Une civilisation ne voit que ce que la lumière lui a apporté | `[proposition PO]` |
| Attente | La simulation attend la décision par défaut ; option « flux continu » : délai dépassé → décideur de référence, journalisé | D134 |
| Reproductibilité | Par le journal : le rejeu relit les décisions, 0 appel IA ; changer le passé jette et redemande les décisions postérieures (nouvelle branche marquée) | D134 |
| Hors ligne, coût | Local, API (activation explicite, plafond de coût affiché) ou sans IA (décideur de référence, étiqueté), interchangeables | D126, D134, ENF-13, ENF-16 |
| Tests | Fournisseur bouchon qui rejoue des réponses enregistrées ; aucune IA réelle en CI | `[proposition PO]` |
| Secrets | Clé API dans le magasin d'identifiants de Windows, jamais dans une sauvegarde, un scénario ou le dépôt public | `[proposition PO]` |
| Étiquetage | « décidé (IA) », « raconté (IA) », « fiction (IA) » + modèle et version | ENF-24 |
| Niveau de simulation | Biosphère agrégée ; civilisations puis États individualisés ; individus visibles localement réévalués après E10 | D134 (Q-D) |

### Rattachement des objectifs U-01 à U-11

| Objectif | Étape principale | Contributions |
|---|---|---|
| U-01 Réalisme visuel type SpaceEngine | E4 (complet) | E1 système solaire (D15), E2 aspect des objets créés, E3 étoiles et galaxies |
| U-02 Univers réel + procédural | E3 | E1 socle : ENF-21, ENF-23, ENF-24 |
| U-03 Exploration à toute échelle | E3 | E1 socle ENF-21 ; E4 surface ; E9 civilisations à l'échelle interstellaire |
| U-04 Événements et conséquences | E1 | Étendu à chaque étape (objets créés, procéduraux, surfaces, biosphères en E5 et E6, civilisations qui réagissent en E7 à E9) |
| U-05 Créer des planètes | E2 | E4 environnement de la planète créée |
| U-06 Créer des étoiles | E2 | E3 placement dans la galaxie |
| U-07 Emplacement d'apparition (D25) | E2 (orbite, position, système existant) | E1 apparition par position / vitesse et tir visé (EF-21 à EF-23) ; E3 n'importe quel système |
| U-08 Environnement d'une planète créée | E4 | E2 paramètres physiques qui le déterminent |
| U-09 Vie et civilisations | E5 à E9 (E5 biosphère, E6 évolution, E7 civilisations, E8 géopolitique, E9 expansion) | E1 socle ENF-22, ENF-25 ; journal (ADR-0021), provenance ENF-24 |
| U-10 Liberté totale de création | E2 | E3 à E5 (vie semée, êtres posés, D131) ; hors domaine autorisé et marqué (D27) ; E10 physique spéculative |
| U-11 Physique réelle | E1 | Transverse, toutes étapes ; l'IA ne produit aucune grandeur physique (D127) ; E10 optionnelle, étiquetée « spéculatif » ou « fiction (IA) » |

## E1.2 : lunes, aplatissement, ombres et éclipses

Cadrage du 2026-11-23 (entretien owner, D99 à D111 ; puis D112 à D114). Spec : [004-e1.2-lunes-ombres-eclipses.md](../specs/004-e1.2-lunes-ombres-eclipses.md) (CA-90 à CA-166, par dizaines), critères rattachés à EF-04 et EF-04b ; EF-45 existe (D107). Schéma d'intégration : ADR-0029, acceptée (D109, condition levée par D120). **Close le 2026-12-23 (D146)** ; la section garde le texte du cadrage.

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
| Scène de référence E1.2 = scène E1.1 + lunes de D99 + ombres activées, qualité par défaut ; scène de charge inchangée (m3, orchestrateur, 2026-11-23) | — | [exigences.md § Conventions](exigences.md#conventions) |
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
| Rapport de système complet après un événement | E2 (D107), livrable E2.2a (EF-66) |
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

## E2.1 : Créateur

Cadrage du 2026-12-23 (entretien owner, D147 à D158). Critères détaillés : [exigences.md § Création](exigences.md#création-dastres-e21), 30 critères au total (D156). « Orch. » = choix mineur de l'orchestrateur, 2026-12-23.

### Dans le périmètre d'E2.1

| Élément | Source | Exigences |
|---|---|---|
| Liste fermée. Planète : masse, rayon, orbite, composition, albédo, rotation, inclinaison. Étoile : masse, rayon, température, rotation. Valeurs liées calculées par défaut, déverrouillables, alors marquées « hors modèle » | D154 | EF-47 |
| Étoiles de la séquence principale seules, domaine 0,179 à 31 M☉ ; au-delà, « extrapolé » comme EF-19 | Orch., D27 | EF-47 |
| Création dans le système solaire et l'espace proche, jusqu'à 6 685 au | D147 | EF-48 |
| Placement par formulaire (orbite ou position), aperçu 3D de l'orbite avant validation | D155 | EF-48, EF-49 |
| Avertissements non bloquants : stabilité, ralentissement. Lune créée acceptée, avec avertissement de ralentissement | D151, Orch. | EF-50 |
| Toutes les étoiles éclairent ; ombres exactes, atmosphères et anneaux suivent la plus lumineuse ; limite affichée | D148 | EF-51 |
| Étoile créée visible et lumineuse, à la couleur de sa température | Entretien owner, 2026-12-23 | EF-52 |
| Température d'équilibre instantanée affichée | D154, S2.1 | EF-53 |
| Surfaces générées par graine (roche, glace, gaz), étiquetées « généré » ; **détachable vers E2.2** | D149 | EF-54 |
| Système isolé loin du Soleil ; **détachable vers E3.1**, ne bloque pas S2.1 | D147 | EF-55 |
| Seuils de vitesse avec des astres créés, à confirmer au banc d'entrée ; l'objectif de 1 an/s sur la scène de charge (ENF-26) ne bloque pas E2.1 | D150, D151 | ENF-27 |
| Sauvegardes E1.2 toujours lisibles | Orch. | ENF-28 |
| Formulaire E1 conservé pour les météores, les astéroïdes et les tirs visés | Orch. | EF-21 à EF-23 |
| Tous ces paramètres restent modifiables sur un astre créé ; valeurs liées recalculées sans écraser une valeur déverrouillée. Corps réels : EF-16 inchangée | D158 | EF-47 |
| Saut de date inchangé : les astres créés ne suivent pas | D57, Orch. | EF-07 |

Conséquence attendue par l'owner : une étoile créée trop près de la Terre l'arrache à son orbite, ou l'absorbe s'il y a contact. En E2.1, la dynamique N-corps et la fusion (EF-25) le calculent, avec l'avertissement de marée (EF-29b) ; la rupture de la planète est simulée en E2.2a et animée en E2.3.

### Hors périmètre d'E2.1

| Élément | Statut |
|---|---|
| Rupture par marée, interstellaires, supernova forcée, rapport de système complet | E2.2a |
| Évolution de l'étoile et de la température, vent, supernova naturelle | E2.2b |
| Animations d'une planète détruite et d'une supernova | E2.3 (D152) |
| Atmosphère, anneaux et champ magnétique d'une planète créée | Étape 4 (D154) |
| Éclair et matière éjectée d'un impact, vus de l'espace | E2.3 (D173) |
| Cratère d'un impact | Étape 4 (D86) |
| Modeleur de planète | E4.3 `[proposition PO]` (D149) |
| Placement à la souris | Exclu (D155) |
| Éclipse d'une étoile secondaire | Non rendue, limite affichée (D148) |
| Géantes et naines blanches à la création | E2.2b, par le curseur d'âge (D181, EF-69) |
| Étoiles à neutrons et trous noirs à la création | Cadrage d'E2.4 (D181) ; dès E2.2a, ils apparaissent comme restes d'une supernova (EF-56) |
| Aplatissement (J2) d'un astre créé | Non modélisé, mention affichée `[proposition PO]` |
| Mode libre (constantes modifiables) | Réévalué après E2 (D27) |

### Lots d'E2.1

| # | Lot | Contenu | Détachable |
|---|---|---|---|
| 0 | Entrée | Fichiers de test E1.2 figés (ENF-28), optimisation courte du noyau massif, banc d'entrée avec planète à 0,05 au (D150, seuils D151) | Non |
| 1 | Physique | Paramètres et valeurs liées, trajectoire orbitale, température d'équilibre | Non |
| 2 | Lumière | Éclairage par plusieurs étoiles, étoile lumineuse | Non |
| 3 | Interface | Formulaire, aperçu 3D, avertissements | Non |
| 4 | Surfaces générées | EF-54 | Oui, vers E2.2 (D149) |
| 5 | Système isolé | EF-55 | Oui, vers E3.1 (D147) |
| 6 | Recette | Campagne de performance, captures, vidéo | Non |

### Critères de clôture d'E2.1

| # | Critère | Preuve |
|---|---|---|
| K1 | Banc d'entrée (lot 0) mesuré ; seuils D151 confirmés, ou écart présenté à l'owner avec les mesures avant le lot 1 | `measurements/` |
| K2 | S2.1 tenu | Tests |
| K3 | EF-47 à EF-53 et ENF-28 vérifiées ; EF-54 et EF-55 vérifiées, ou détachées par une mention consignée | Tests, revue |
| K4 | ENF-27 tenue sur la scène de référence E2.1 et sa variante (une seule campagne finale, D156) | `measurements/` |
| K5 | Captures validées par l'owner : planète éclairée par deux étoiles, étoile créée, une planète par type de surface si EF-54 est livrée `[proposition PO]` | Captures |
| K6 | Vidéo jouée par l'owner : création d'un système, puis étoile créée près de la Terre et ses conséquences `[proposition PO]` | Release GitHub, SHA-256 (D84) |
| K7 | Aucune régression : deux niveaux de tests verts (D138). Tout écart est accepté par une décision owner consignée, jamais en silence (règle C7 d'E1.2) | Sortie de tests, `decisions-owner.md` |

## E2.2a : événements, visiteurs et avance longue

Cadrage du 2026-12-24 (entretien owner, D177 à D182). Critères détaillés : [exigences.md § E2.2a et E2.2b](exigences.md#e22a-et-e22b). Modèles et sources : [options-e2.2.md](../physics/options-e2.2.md). « Orch. » = tranché par l'orchestrateur, 2026-12-24, en application de « la physique publiée décide » (D27, D168). « E2.2 » seul désigne E2.2a et E2.2b ensemble.

### Dans le périmètre d'E2.2a

| Élément | Source | Exigences |
|---|---|---|
| **Avance** de quelques siècles à environ 10 000 ans avec le moteur actuel, hors écran si besoin : la borne haute 2076 de l'horloge et des sauvegardes est levée. Dates de départ et « Aller à une date » inchangées (1976 à 2076) | D178 | EF-63, EF-07 |
| Précision affichée, qui se dégrade avec la durée | D178 | EF-64 |
| Rapport de système après un événement important, ou à la demande | D107, Orch. (m11) | EF-66, EF-62 |
| Rupture par marée d'une planète ou d'une lune, naturelle ou forcée : un amas si l'orbite est liée, deux lors d'un passage rapide ; petits corps : avertissement seulement | D180, Orch. | EF-65, EF-59, EF-29b |
| Supernova **forcée** sur toute étoile, reste (étoile à neutrons ou trou noir), orbites défaites, énergie reçue | D153, D168, D180 | EF-56, EF-59 |
| Petite étoile forcée à exploser : entièrement détruite, « hors modèle » | Orch. | EF-56 (2) |
| Étoile assez massive que l'on fait exploser avant l'heure : « avancée par vous », sans « hors modèle » | Orch. (m4) | EF-56 (2), EF-59 (2) |
| Étoile très massive : le formulaire explique qu'elle peut s'effondrer en trou noir sans exploser ; explosion forcée possible | Orch. | EF-56 (5) |
| Planète près d'une supernova : énergie reçue, et « destruction possible, estimation » si elle atteint l'énergie de liaison ; elle reste en place, une commande permet de la détruire. Aucun seuil inventé | Orch. | EF-56 (4), (7) |
| Énergie reçue calculée aussi d'un système isolé à l'autre | Orch. (m10) | EF-56 (4) |
| Deux étoiles qui se touchent : fusion conservée ; on explique pourquoi il n'y a pas d'explosion et on propose de la forcer | Owner (2026-12-24), Orch. (m17) | EF-56 (6), EF-25 |
| ʻOumuamua et Borisov avec l'accélération mesurée par le JPL ; **3I/ATLAS ajouté** (petit ajout au périmètre, signalé à l'owner) ; bouton « Voir le passage » | D07, Orch. (m12, m18) | EF-38 |
| Visiteurs inventés, préréglages au nom technique | D07, Orch. (m14) | EF-39 |
| Trou noir : disque noir à sa taille physique, sans déviation de la lumière, limite affichée ; marqueur s'il est trop petit | Orch. (m16) | EF-56 (3), EF-11 |
| Commandes : « Forcer une supernova » dans la fiche de l'étoile, « Forcer la rupture » dans celle de la planète ou de la lune, visiteur dans « Créer » | Orch. (m15) | EF-39, EF-56, EF-65 |
| Sauvegardes d'E1.2 et d'E2.1 toujours lisibles | ADR-0032 | ENF-28, ENF-29 |

### Hors périmètre d'E2.2a

| Élément | Statut |
|---|---|
| Vieillissement, vent, supernova naturelle, bonds, futur par graine | E2.2b (D180) |
| Animations d'une planète détruite et d'une supernova | E2.3 (D152) |
| Fragments simulés, marées à long terme, forces non gravitationnelles et dégazage des autres comètes, fusion réaliste d'étoiles, trou noir actif | E2.4 (D159) |
| Effet d'une supernova sur l'air et le climat | Étape 4 (D159) |
| Avance vers le passé, dates de départ hors de 1976 à 2076 | Non demandé, non planifié `[proposition PO]` |
| Lumière déviée par un trou noir | E2.4, dernier lot de la partie 4 (D194) |

### Lots d'E2.2a

Deux agents en parallèle au maximum, jamais sur le même fichier. Reporter un lot détachable retire une partie d'une décision de l'owner : son accord est nécessaire. Les lots A0 à A6 et B0 à B9 sont sans rapport avec les événements A1 à A14 du catalogue ni avec le banc B0 d'E1.2.

| # | Lot | Contenu | Dépend de | Détachable |
|---|---|---|---|---|
| A0 | Entrée | Fichiers d'E2.1 figés avant tout code ; ADR du temps (origine de la date, format), valable aussi pour les bonds d'E2.2b ; erreur contre DE441 et coût du moteur au-delà de 100 ans mesurés | — | Non |
| A1 | Avance longue | Borne 2076 levée (horloge, chargement, sauvegarde), avance hors écran, précision affichée (EF-63, EF-64, ENF-29) | A0 | Non |
| A2 | Rapport de système | EF-66 | A0 | Non : sert à A3 et A4 |
| A3 | Rupture par marée | EF-65 | A2 | Non : EF-57 en dépend |
| A4 | Supernova forcée | EF-56, sauf (1). Demande la masse du cœur en fin de vie, donc cette partie du modèle d'étoile d'EF-35, sans vieillissement affiché | A2 | Non : EF-58 en dépend |
| A5 | Visiteurs | EF-38, EF-39 | A0 | Oui, vers E2.2b |
| A6 | Recette | Campagne de performance, captures | A1 à A5 | Non |

### Critères de clôture d'E2.2a

Niveau de validation d'E2.1 repris (D156 ; Orch., m1) : contrôle complet pour la physique, le déterminisme et la sauvegarde, une seule campagne de performance, quelques captures, vidéo facultative (D175).

| # | Critère | Preuve |
|---|---|---|
| KA1 | Lot A0 mesuré avant A1 : erreur à +600, +1 000 et +10 000 ans contre DE441, durée d'une avance ; tolérances fixées sur ces mesures (D178) | `measurements/`, `docs/physics/` |
| KA2 | S2.2 tenu | Tests |
| KA3 | EF-56 (sauf (1)), EF-59, EF-63 à EF-66 et ENF-29 vérifiées ; EF-38 et EF-39 vérifiées, ou détachées avec l'accord de l'owner | Tests, revue |
| KA4 | Seuils d'ENF-27 (D151, inchangés) tenus sur la scène de référence E2.1 et sa variante ; débit autour d'un reste compact et après une explosion mesuré et consigné | `measurements/` |
| KA5 | Captures validées par l'owner : reste d'une supernova, amas de débris, visiteur au plus près du Soleil `[proposition PO]` | Captures |
| KA6 | Aucune régression : deux niveaux de tests verts (D138) ; tout écart accepté par une décision owner consignée | Sortie de tests, `decisions-owner.md` |

## E2.2b : vie des étoiles et bonds

Cadrage du 2026-12-24 (D177 à D182). Mêmes conventions et mêmes sources qu'E2.2a.

### Dans le périmètre d'E2.2b

| Élément | Source | Exigences |
|---|---|---|
| Évolution d'une étoile : éclat, rayon, température, masse, étape de vie, frise « Évolution » dans sa fiche | D05, D180, Orch. (m15) | EF-35 |
| **Curseur d'âge** à la création : géantes et naines blanches comprises | D181 | EF-69 |
| Masse changée sur une étoile âgée : fraction de vie conservée. Valeur déverrouillée : elle reste celle de l'utilisateur | Orch. (dont m5) | EF-35 (6), (7) |
| **Bonds** de milliards d'années : toute la partie vieillit, Soleil compris, à une seule date | D178, D179 | EF-67 |
| Événements planifiés dans la période sautée : annoncés, puis « ignorés » ; ni arrêt ni pause d'office ; choix « Aller juste avant l'explosion » | Orch. (m3, m7) | EF-67 (4), (7) |
| Astéroïdes et lunes pendant un bond : orbites gardées, positions non prédites, limites affichées | Orch. (m8, m9) | EF-67 (8) |
| **Un futur possible par graine**, annoncé, rejouable, avec « Autre futur » | D177 | EF-68 |
| Vent et perte de masse pendant un bond ; puis à vitesse normale pour les seules étoiles à fort vent | D180 | EF-36 |
| Températures qui suivent l'étoile | D180 | EF-37 (1) |
| Planète engloutie, **marée du Soleil géant prise en compte** : la Terre est avalée, comme dans l'étude publiée | D180, Orch. | EF-37 (2), (3) |
| Planètes créées redessinées ; planètes réelles inchangées, « aspect actuel, non recalculé » | D182 | EF-37 (4), (5) |
| Supernova naturelle, ou effondrement en trou noir sans explosion, expliqué | D153, Orch. | EF-56 (1), (5) |
| Défilé du bond : un film des états calculés | D180 | EF-70 |
| Sauvegardes d'E1.2, d'E2.1 et d'E2.2a toujours lisibles | ADR-0032 | ENF-29 |

### Hors périmètre d'E2.2b

| Élément | Statut |
|---|---|
| Éventail de futurs avec probabilités | Voulu, après le futur unique (D177) ; livrable à fixer |
| Millions d'années calculés pour de bon (intégration symplectique) | Reporté (D178) ; livrable à fixer. Un bond de cette durée reste possible, positions inconnues |
| Création directe d'étoiles à neutrons et de trous noirs | E2.4 (D181), partie 4 `[proposition PO]` |
| Marées en dehors du cas de l'étoile géante pendant un bond ; échange de masse entre étoiles | E2.4 (D159) |
| Aspect recalculé des planètes réelles, climat, océans | Étape 4 (D182) |
| Zone habitable | E5, avec les critères d'habitabilité `[proposition PO]` |

### Lots d'E2.2b

Mêmes règles qu'en E2.2a.

| # | Lot | Contenu | Dépend de | Détachable |
|---|---|---|---|---|
| B0 | Entrée | Fichiers d'E2.2a figés ; écart du modèle d'étoile avec une grille indépendante et saut avec les valeurs d'E2.1 mesurés | E2.2a | Non |
| B1 | Vie des étoiles | EF-35, EF-69 | B0 | Non |
| B2 | Bond | EF-67, EF-68, EF-64 étendue, ENF-29 | B1 | Non |
| B3 | Vent pendant un bond et engloutissement | EF-36 (1) à (3), EF-37 (2), (3) | B2 | Non |
| B4 | Températures | EF-37 (1) | B1 | Non |
| B5 | Aspect des planètes | EF-37 (4) ; la mention des planètes réelles (5) est livrée avec B4 | B4 | Oui, (4) seul |
| B6 | Supernova naturelle | EF-56 (1), (5) | A4, B2 | Non |
| B7 | Vent à vitesse normale | EF-36 (4) | B3 | Oui |
| B8 | Défilé du bond | EF-70 | B2 à B4 | Oui |
| B9 | Recette | Campagne de performance, captures | tous | Non |

### Critères de clôture d'E2.2b

Niveau de validation : comme E2.2a.

| # | Critère | Preuve |
|---|---|---|
| KB1 | Lot B0 mesuré avant B1 ; tolérances du modèle d'étoile fixées sur ces mesures | `measurements/`, `docs/physics/` |
| KB2 | S2.3 tenu | Tests |
| KB3 | EF-35 à EF-37, EF-56 en entier, EF-64, EF-67 à EF-69 et ENF-29 vérifiées ; EF-36 (4), EF-37 (4) et EF-70 vérifiées, ou détachées avec l'accord de l'owner | Tests, revue |
| KB4 | Seuils d'ENF-27 (D151) tenus sur la scène de référence E2.1 et sa variante ; durée d'un bond (EF-67 (5)) tenue | `measurements/` |
| KB5 | Captures validées par l'owner : Soleil géant, naine blanche, planète créée avant et après un bond `[proposition PO]` | Captures |
| KB6 | Aucune régression : comme KA6 | Sortie de tests, `decisions-owner.md` |

## Exigences architecturales transverses (dues dès E1)

Elles ne livrent pas de fonctionnalité visible en E1 mais évitent une refonte aux étapes 2 à 10. Prouvées en E1 par des tests synthétiques.

| Exigence | Pourquoi dès E1 | ID |
|---|---|---|
| Coordonnées multi-échelles (surface ↔ univers, ~10⁻³ à 10²⁷ m) | Le système solaire d'E1 doit déjà vivre dans le repère où vivront galaxies et surfaces | ENF-21 |
| Simulation multi-niveaux de fidélité (N-corps, orbites analytiques, figé ; plus tard évolution lente, biosphère) | Impossible de simuler l'univers en N-corps ; le niveau doit être une propriété de chaque région, affichée | ENF-22, EF-44 |
| Procédural déterministe par graine, indépendant de l'ordre de visite, versionné | Un univers qui change à chaque visite ou après une mise à jour casse l'exploration et les sauvegardes | ENF-23 |
| Distinction réel / dérivé / généré / créé / modifié / estimé / spéculatif sur chaque objet et chaque valeur | Principe « honnête » ; impossible à rajouter après coup dans le modèle de données | ENF-24, EF-44 |
| Système d'événements extensible, applicable à tout objet et toute échelle | Demande owner (D04) ; les étapes 2 à 10 ajoutent des événements (dont les actions de civilisation journalisées) sans toucher au noyau | ENF-09 (adaptée) |
| Modèle d'objets extensible (nouvelle catégorie d'objet sans toucher au noyau) | Étoiles créées, galaxies, terrains, biosphères, civilisations arrivent aux étapes 2 à 10 | ENF-25 |

## Liste fermée des paramètres modifiables en E1

Masse, rayon, position, vitesse, pour tout corps, Soleil compris (EF-16, inchangé). Toute autre demande va au backlog de l'étape où elle a sa place. La liste fermée des paramètres de création d'E2.1 est fixée par D154 (EF-47).

## Hors périmètre

| Élément | Statut |
|---|---|
| Version web, navigateur, hébergement, vitrine publique | Abandonné (D22) |
| Accès grand public, machines modestes (iGPU, GTX 1660) | Abandonné (C-01, D22) |
| Code privé (C-05) | Levé (D128) : dépôt public, licence `MIT OR Apache-2.0` (D132) |
| Distribution publique d'un binaire (Steam, site, exécutable publié pour des tiers), monétisation | Exclu (D134) : dépôt public ≠ produit distribué |
| Extraction de briques sur crates.io | Option non engagée (D132) |
| Décisions des civilisations prises par l'utilisateur | Exclu (D123, D131) : l'utilisateur agit en dieu, l'IA décide pour les civilisations |
| IA qui calcule une grandeur ou écrit un résultat | Exclu (D127) : voir [§ Place de l'IA](#place-de-lia-e5-à-e10) |
| Individus visibles à la surface (agents individuels) | Réévalué après E10 (D134) |
| Autres OS que Windows 11 x64 | Non ciblé (voir point tranché Q11) |
| Multijoueur, réalité virtuelle, mobile, console | Exclu |
| Pilotage de vaisseaux, missions spatiales réelles (type NASA Eyes) | Exclu ; la caméra libre suffit à l'exploration |
| Cosmologie dynamique (expansion, formation des structures), dynamique N-corps des galaxies | Exclu ; galaxies statiques ou à niveau de fidélité bas (ENF-22) |
| Trous noirs avec lentille gravitationnelle | E2.4, dernier lot de la partie 4 (D194, révise « après E3 ») |
| Autres effets relativistes visuels (aberration, décalage des couleurs) | Plus tard, à évaluer après E3 |
| Carte du système ou de la galaxie | Voulue par l'owner (D196) ; portée et place à fixer au cadrage, rien n'est conçu ([notes](notes-carte-et-galaxie.md)) |
| Forces de marée, pression de radiation, forces non gravitationnelles (comètes) | Hors E1 et hors E2.1 ; E2.4 (D159). Deux exceptions en E2.2 (Orch., 2026-12-24) : accélération mesurée des trois visiteurs réels (EF-38), marée d'une étoile géante pendant un bond (EF-37) |
| Modèle de rupture par marée (limite de Roche) | E2.2a (EF-65) ; en E1 et E2.1, avertissement intégré au rapport d'impact (Q7, EF-29b) |
| Entrée atmosphérique des impacteurs | Hors E1 ; E4.2 ; mention « atmosphère non modélisée » en E1 (EF-27) |
| Fragmentation physique simulée des débris | Hors E1 ; E2.4 (D159) |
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
| Q-A | **Tranchée (D27)** : option B, mode libre réévalué après E2. Énoncé d'origine : « Créer ce qu'on veut » (U-10) contre « physique réelle » (U-11) : que faire d'une création hors des lois connues (planète de densité 0,01 g/cm³, étoile de 1 000 M☉, changer G) ? | **A** refuser tout ce qui sort des domaines publiés ; **B** autoriser, simuler par extrapolation, afficher « hors domaine » (modèle d'EF-19) ; **C** B + un « mode libre » explicite qui permet de changer les constantes, marqué « non physique » partout | **B** pour E2, C réévalué après E2 : cohérent avec D05 / EF-19, garde « vrai d'abord » sans brider la création | Spec E2 |
| Q-B | **Tranchée (D26)** : option C. Énoncé d'origine : cible de fluidité des étapes lourdes (E3 galaxie, E4 surfaces) sur la machine de référence | **A** 60 fps médian partout, la qualité s'adapte ; **B** 60 fps en E1–E2, ≥ 30 fps accepté en E3–E5 ; **C** 60 fps en qualité « par défaut », ≥ 30 fps en qualité « ultra » | **C** : garde la fluidité qui inquiétait l'owner, sans plafonner le réalisme visé (U-01) | Spec E3 ; oriente l'étude technique dès maintenant |
| Q-C | Budget disque des données réelles (catalogues d'étoiles, relief réel de la Terre, de la Lune, de Mars) | **A** ≤ 10 Go installé ; **B** ≤ 50 Go ; **C** ≤ 200 Go | **B** : couvre des catalogues d'étoiles filtrés et des reliefs de résolution moyenne ; réévalué en E4 | Spec E3 |
| Q-D | **Tranchée (D127, D130, D134, via Q-V6)** : évolution par modèles explicites et reproductibles ; biosphère agrégée, civilisations puis États individualisés ; individus visibles localement réévalués après E10. Énoncé d'origine : niveau de simulation de la vie et des civilisations (E5) | **A** agrégé et statistique (biomasse, diversité, niveau technologique par planète) ; **B** A + espèces et civilisations individualisées ; **C** agents individuels visibles à la surface | **A** puis B : seul niveau tenable sur des milliards d'années et étiquetable honnêtement ; C seulement localement, plus tard | Plus rien (tranchée) |
