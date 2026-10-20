# Périmètre et feuille de route : Pandora

_Version : 2026-10-15 (pivot univers, D22 à D25). IDs d'exigences : [exigences.md](exigences.md). Décisions : [decisions-owner.md](decisions-owner.md). Objectifs U-xx : [brief-v2-univers.md](brief-v2-univers.md)._

Les releases R1 / R1.1 / R2 / R3+ sont remplacées par **5 étapes** (D24). Une étape peut avoir des jalons internes (E1.1, E1.2). Une étape n'est close qu'avec preuves (tests, mesures, captures).

## Feuille de route

| Étape | Objectif | Objectifs U | Contenu | Jalon de sortie (mesurable) |
|---|---|---|---|---|
| **E1 : système solaire natif + événements** | Retrouver nativement tout le produit R1, sur une architecture prévue pour l'univers | U-04, U-11 ; U-01 (système solaire) ; socle de U-02, U-03, U-07 | **E1.1** : corps réels (EF-02, EF-03), temps, caméra et vol vers un objet, rendu D15, fond de ciel réel (EF-43), les 4 événements dans l'ordre D08, rapport d'impact, sauvegarde, FR/EN, crédits, exigences transverses ENF-21 à ENF-25. **E1.2** : lunes majeures + J2 (EF-04), ombres et éclipses (EF-04b) | **E1.1** : S1.1 à S1.4 de [vision.md](vision.md) ; toutes les exigences E1.1 vérifiées avec preuve. **E1.2** : EF-04 et EF-04b vérifiées, ENF-01 et ENF-05 toujours tenues avec les lunes |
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
| Choix du langage, ADR de plateforme | Hors de ce document : étude du solution-architect (D23) |

## Transition depuis le cadrage web

| Élément | Devenir |
|---|---|
| Prototype de performance go/no-go web (R0, spec 001, ADR-0001/0002/0006/0007) | Caduc (D22). Remplacé par l'étude et le prototype natifs du solution-architect (D23) |
| Branche `feat/perf-prototype` (TypeScript) | Référence d'algorithmes et de jeux de tests physiques à porter ; code jetable (C-04) |
| `docs/physics/` (constantes, IAS15, 1PN, impacts, tolérances, validation) | Conservé ; reste la référence des exigences E1 |
| Conception des événements (ADR-0005 sur le fond) | Conservée ; ENF-09 adaptée |

## Points tranchés après l'entretien (orchestrateur, 2026-10-11)

Statut au 2026-10-15 ajouté. Q1 à Q7 sont référencés par [decisions-owner.md](decisions-owner.md).

| # | Question | Décision | Statut v2 |
|---|---|---|---|
| Q1 | Plage de dates T0 | 1976-01-01 à 2076-12-31 TDB, un fichier par année chargé à la demande (EF-01) | Conservé |
| Q2 | iGPU de référence (ENF-02) | Intel Iris Xe par défaut | Caduc (C-01) |
| Q3 | Effets visuels obligatoires en R1 | D15 : textures, atmosphère Terre, anneaux, HDR + bloom ; ombres / éclipses ensuite | Conservé : E1.1 et E1.2 |
| Q4 | Rayon par défaut après changement de masse | Densité constante ; relation stellaire pour une étoile (EF-17, EF-18) | Conservé |
| Q5 | Réseau de mesure du chargement | 4G / 20 Mbit/s | Caduc (natif, ENF-03 adaptée) |
| Q6 | Navigateurs et portée du déterminisme | Chrome + Edge ; même machine, même navigateur | Adapté : déterminisme sur même machine et même binaire (ENF-08) |
| Q7 | Rupture par marée lors d'impacts | Avertissement en E1, modèle en E2 | Conservé |

## Points tranchés par le PO lors du recadrage (2026-10-15)

Points mineurs ; à confirmer par l'orchestrateur.

| # | Point | Décision PO |
|---|---|---|
| Q8 | Nommage | « Étape » E1 à E5 remplace « release » ; jalons internes E1.1, E1.2 |
| Q9 | Contenu R1.1 (lunes, J2, éclipses) | Intégré à E1 comme jalon E1.2 (même système solaire, coût mesurable) |
| Q10 | Contenu R2 / R3+ | Modèle stellaire, vent, interstellaires → E2 ; étoiles proches, exoplanètes → E3 |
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
