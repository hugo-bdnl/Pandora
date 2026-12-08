# Vision v3 de Pandora : proposition (trace)

_Statut : **validée (D134), reportée dans [vision.md](vision.md), [perimetre.md](perimetre.md), [risques.md](risques.md), [exigences.md](exigences.md)**, 2026-12-08. Ce fichier est gardé comme trace de la proposition ; les documents cités font foi. Les recommandations Q-V1 à Q-V9 sont retenues ([decisions-owner.md](decisions-owner.md), D134) ; les critères chiffrés non tranchés par l'owner restent `[proposition PO]` dans les documents de référence._

## 1. Vision

**En une phrase.** Un simulateur d'univers natif et photoréaliste, parti du vrai ciel, où l'utilisateur joue les dieux (il crée des astres et la vie, déclenche des événements) et regarde un univers dont **la physique calcule tout** et dont les civilisations, **décidées par une IA**, écrivent leur propre histoire.

**En un paragraphe.** Pandora part de l'univers réel (éphémérides JPL, catalogues) et génère le reste de façon procédurale et déterministe. L'utilisateur y a des pouvoirs de dieu (D131) : modifier la physique d'un corps, provoquer des impacts, créer étoiles et planètes, semer une biosphère primitive ou poser des êtres (des humains meurent si leur corps n'est pas adapté, sauf si l'utilisateur change la règle). Il ne décide **jamais** à la place des civilisations (D123) : une IA choisit leurs actions (technologie, colonisation, commerce, guerre), d'abord au niveau des civilisations puis des États et des factions (D130). Le moteur vérifie chaque action (énergie, distance, delta-v, temps de lumière) et l'inscrit au journal d'événements ; l'évolution du vivant, la démographie, le climat et l'économie restent des modèles explicites et reproductibles (D127). Un fil d'actualité raconte l'univers sans qu'on ait à le chercher (D125). Tout est étiqueté : réel, calculé, décidé par l'IA, spéculatif, fiction.

## 2. Conservé, ajouté, modifié

### Conservé

Natif Rust + wgpu sur la machine de l'owner, 60 fps par défaut / ≥ 30 fps « ultra » (D36, D18, D26) ; ordre strict, une étape = un produit, jalon mesuré (D24, D124) ; E1 à E4 sur le fond ; ENF-21 à ENF-25, journal du monde (ADR-0021), scénario versionné (ADR-0014) ; création hors domaine marquée (D27) ; toute valeur physique sourcée (U-11, ENF-24).

### Ajouté

| Ajout | Source |
|---|---|
| Mode « dieu » : biosphère semée, êtres posés, règle de survie modifiable | D131 |
| IA décideuse des civilisations, puis des États et factions, y compris géopolitique | D123, D125, D130 |
| Fil d'actualité de l'univers | D125 |
| Choix du modèle d'IA dans l'application : local ou API | D126 |
| Technologie toujours en progrès ; mode optionnel « physique spéculative » (catalogue sourcé, puis théories inventées par l'IA, fiction) | D129, D133 |
| Dépôt public, `MIT OR Apache-2.0` | D128, D132 |
| Nouvelles provenances : « décidé (IA) », « raconté (IA) », « fiction (IA) » | `[proposition PO]`, extension d'ENF-24 |
| Décideur de référence sans IA, déterministe (règles simples), pour les tests et le mode hors ligne | `[proposition PO]` |
| Usages secondaires de l'IA : scénario en langage naturel traduit en fichier ADR-0014 validé par schéma ; explicateur du créateur (« pourquoi pas de forêt ici ? ») à partir des calculs et sources du moteur | `[proposition PO]` |

### Modifié

| Élément actuel | Proposition |
|---|---|
| E5 unique « vie et civilisations » | Éclatée en étapes E5 à E10 (§ 3), question Q-V1 |
| Mode « Observateur du vivant » | Devient **Dieu observateur** : crée la vie, provoque, lit le fil, ne gouverne pas |
| C-05 « code privé » | Levée (D128) ; distribution publique toujours exclue tant que l'owner ne la rouvre pas (Q-V8) |
| ENF-13 « aucun appel réseau » | Réseau autorisé **uniquement** vers le fournisseur d'IA choisi, sur activation explicite ; tout le reste fonctionne hors ligne (Q-V4) |
| ENF-16 « 0 € » | Inchangé pour le développement ; en mode API, le coût est un plafond réglé par l'utilisateur et affiché (Q-V4) |
| Q-D (niveau de simulation de la vie) | Reformulée par D127 et D130 : Q-V6 |
| S5.1 | Scindé : voir « Déterminisme » ci-dessous |

### Principes produit : comment ils cohabitent avec l'IA

| Principe | Règle proposée `[proposition PO]` |
|---|---|
| **Vrai d'abord** | L'IA ne produit **aucune grandeur physique**. Elle choisit parmi des actions que le moteur a déjà jugées faisables, chiffrées et sourcées. La physique, la biologie, la démographie, le climat et l'économie restent des modèles publiés. |
| **Honnête** | Chaque décision porte « décidé (IA) » + modèle, version, fournisseur ; chaque récit porte « raconté (IA) » ; les modèles du vivant portent « modèle spéculatif » ; la physique spéculative porte « spéculatif » + référence ; les théories inventées portent « fiction ». |
| **Déterminisme** | Deux régimes. (1) Tout ce qui ne dépend pas de l'IA (physique, biosphère, évolution sans êtres intelligents, décideur de référence) reste une fonction pure de (graine, journal, version) : ENF-08 et ENF-23 inchangées. (2) Les décisions de l'IA ne sont pas reproductibles à la source ; elles deviennent reproductibles **parce qu'elles sont inscrites au journal** : le rejeu (ADR-0021 : état = ancre + journal) relit les décisions et n'appelle jamais l'IA. |
| **Conséquences visibles** | Toute action de civilisation produit une entrée du fil liée à l'événement du journal et à ses chiffres. |

**Ce que cela change à S5.1.** Aujourd'hui : « résultat bit-identique à graine égale ». Proposition :

| Critère | Régime | Énoncé proposé |
|---|---|---|
| S5.1 (biosphère) | Graine | Inchangé pour la vie sans intelligence : bit-identique à graine et journal égaux, sur 10⁹ ans simulés |
| S7.1 (civilisations) | Journal | Partie rejouée depuis le journal : bit-identique, **0 appel au fournisseur d'IA** pendant le rejeu (mesuré) ; deux parties neuves à même graine peuvent diverger dès la première décision, et l'écran l'indique |
| S7.2 (référence) | Graine | Avec le décideur de référence sans IA, une civilisation est bit-identique à graine égale (test de non-régression du moteur) |

Conséquence : changer le passé (`Cancel`, ou événement inséré avant une décision) invalide les décisions postérieures ; elles sont redemandées à l'IA et l'histoire nouvelle est marquée comme une branche (Q-V7).

## 3. Feuille de route en livrables autonomes

Chaque livrable est un produit utilisable seul, clos par un jalon mesuré avec preuves. Les découpages internes d'E2 à E4 et toutes les étapes E5 à E10 sont des `[proposition PO]`. Les tolérances à créer seront des `TOL-xx` dans `docs/physics/tolerances.md`.

### E1 à E4 (fond inchangé, découpage proposé)

| Livrable | Contenu | Ce qu'on peut faire | Jalon | Dépend de |
|---|---|---|---|---|
| **E1.1** (clos, D98) | Système solaire natif, 4 événements, rapport d'impact | Modifier, supprimer, créer, percuter | S1.1 à S1.4 | — |
| **E1.2** (en cours) | 12 lunes en N-corps, aplatissement, ombres, éclipses | Voir de vraies éclipses, frapper une lune | S1.5 | E1.1 |
| **E2.1** Créateur | Étoile et planète créées (liste fermée), placées sur orbite ou position choisie | Construire un système, voir sa dynamique et sa température d'équilibre | S2.1 | E1.2 |
| **E2.2** Astres vivants | Évolution stellaire (EF-35), vent (EF-36), effets sur les planètes (EF-37), rupture par marée, interstellaires (EF-38, EF-39) | Vieillir une étoile, voir ses planètes changer | Luminosité d'une étoile créée suivie sur sa vie, écart au modèle publié ≤ `TOL-xx` | E2.1 |
| **E3.1** Voisinage réel | Étoiles proches et exoplanètes cataloguées (EF-40, EF-41) | Voler jusqu'aux systèmes réels proches | 100 % des objets avec provenance (EF-44), vol sans pause > 100 ms | E2.2 |
| **E3.2** Voie lactée | Galaxie procédurale par graine | Explorer des systèmes jamais vus, stables | S3.2 | E3.1 |
| **E3.3** Univers | Autres galaxies, vol à toute échelle | Aller jusqu'à 1 Mpc | S3.1 | E3.2 |
| **E4.1** Sols nus | Relief réel puis procédural, corps sans atmosphère | Se poser sur la Lune, voir le cratère d'un impact | S4.1 sur la Lune ; cratère aux dimensions EF-27 | E3.3 |
| **E4.2** Atmosphères | Atmosphère au sol, nuages, océans, climat (modèle publié), entrée atmosphérique | Se poser sur Terre et Mars | S4.1 sur Terre et Mars | E4.1 |
| **E4.3** Mondes créés | Surfaces et climat des planètes créées et procédurales | Visiter sa propre planète | S4.1 sur une planète créée ; température de surface au modèle ≤ `TOL-xx` | E4.2 |

### E5 à E10 (ex-E5, éclatée)

| Livrable | Contenu | Ce qu'on peut faire | Jalon | Dépend de |
|---|---|---|---|---|
| **E5 Habitabilité et biosphère primitive** | Critères d'habitabilité publiés ; biosphère microbienne agrégée qui évolue seule ; êtres posés et verdict de survie par limites physiologiques publiées ; règle de survie modifiable (marquée « non physique ») ; fil d'actualité par gabarits, sans IA | Savoir où la vie est possible et pourquoi ; semer la vie ; poser des humains | S5.1 ; humains posés sur une planète hors limites publiées : morts, cause chiffrée affichée ; règle modifiée : survie, étiquette « non physique » présente ; 100 % des entrées du fil liées au journal | E4.3 |
| **E6 Évolution du vivant** | Évolution agrégée sur 10⁹ ans (diversification, extinctions, oxygénation…) par modèles publiés ; réaction aux impacts et à la luminosité stellaire ; émergence possible de l'intelligence | Regarder une planète passer des microbes à une biosphère complexe ; provoquer une extinction | Un impact donné produit une extinction mesurée et un rapport d'écart avec la partie sans impact ; bit-identique à graine égale | E5 |
| **E7 Civilisations et IA décideuse** | Démographie, économie, technologie bornée par la physique connue ; IA au niveau civilisation (menu d'actions faisables, D127) ; décideur de référence ; choix local ou API (D126) ; fil raconté par l'IA | Voir une civilisation naître, progresser et réagir à ce que fait le dieu | S7.1, S7.2 ; ≥ 95 % des décisions IA valides au schéma du premier coup, 100 % des actions invalides refusées et journalisées (critères `[proposition PO]`) | E6 |
| **E8 Géopolitique** | États et factions (D130), commerce, alliances, guerre, géopolitique liée aux avancées scientifiques | Suivre un monde multipolaire | Une civilisation scindée en ≥ 2 États ; aucune guerre entre États hors de portée (temps de transit calculé > durée de la décision : refus testé) | E7 |
| **E9 Expansion spatiale** | Lancements, colonies, commerce interplanétaire puis interstellaire, contact entre civilisations | Voir une civilisation coloniser son système, puis une étoile voisine | 100 % des lancements refusés si delta-v requis > delta-v disponible ; aucune information plus rapide que la lumière : délai réaction ≥ distance / c (test) | E8 |
| **E10 Physique spéculative** | **E10.1** catalogue d'hypothèses publiées (Alcubierre 1994, Morris-Thorne…) avec coût et probabilité de découverte (D133 A) ; **E10.2** théories inventées par l'IA (D133 B) | Activer un univers où une civilisation peut découvrir une propulsion spéculative | Mode désactivé : 0 technologie spéculative ; activé : 100 % des technologies débloquées étiquetées « spéculatif » + référence, ou « fiction » en E10.2 | E9 |

Socle IA (fournisseur local/API, contrat d'actions typées, validation, provenances IA, bouchon de test) : à livrer au plus tard avec E7 ; proposé en E5 avec l'explicateur et le scénario en langage naturel pour le roder sur des usages sans enjeu (Q-V2).

## 4. Place de l'IA dans le produit

### Où elle intervient

- Décisions des civilisations, puis États et factions (E7 à E9, D123, D130) ; récit du fil (E7, D125) ; théories inventées, fiction (E10.2, D133).
- `[proposition PO]`, E5 : scénario en langage naturel → fichier ADR-0014 validé par schéma et montré avant application ; explicateur du créateur, contraint aux calculs et sources du moteur, chaque phrase liée à une valeur affichée.

### Où elle est interdite

- Calculer ou estimer une grandeur physique, biologique, démographique, climatique ou économique.
- Écrire un résultat (« la guerre fait 10⁶ morts ») : elle choisit une action, le moteur calcule l'issue (D127).
- Modifier le journal autrement que par une action typée validée ; agir pendant le rejeu.
- Décider à la place de l'utilisateur, ou l'utilisateur à la place d'une civilisation (D123).

### Garde-fous `[proposition PO]`

| Garde-fou | Règle |
|---|---|
| Menu d'actions | Le moteur fournit à l'IA la liste des actions faisables, chiffrées (énergie, distance, delta-v, temps de lumière) ; l'IA en choisit une et donne sa raison |
| Validation | Schéma versionné, faisabilité revérifiée ; échec → action par défaut du décideur de référence, journalisée « refusée » |
| Information causale | Une civilisation ne voit que ce que la lumière lui a apporté |
| Cadence | Décisions à intervalles simulés bornés, jamais à chaque pas ; la simulation attend la décision (Q-V5) |
| Hors ligne | Sans fournisseur, le décideur de référence prend le relais, étiqueté |
| Tests | Fournisseur bouchon qui rejoue des réponses enregistrées ; aucune IA réelle en CI |
| Secrets | Clé API dans le magasin d'identifiants de Windows, jamais dans une sauvegarde, un scénario ou le dépôt public |
| Étiquetage | Provenances « décidé (IA) », « raconté (IA) », « fiction (IA) » + modèle et version |

### Coût

| Mode | Coût | Limite |
|---|---|---|
| Local | 0 € ; modèle téléchargé par l'utilisateur, licence vérifiée | Mémoire vidéo partagée avec le rendu (RX 6700) : à mesurer contre ENF-01 |
| API | Payant à l'usage, plafond fixé par l'utilisateur, consommation affichée | Réseau, disponibilité, retrait de modèles |
| Sans IA | 0 € | Décisions simples, étiquetées |

D126 : gratuit de préférence pendant le développement, qualité pour la release, choix rouvert à l'étape concernée.

## 5. Forces, faiblesses, risques

**Forces.** Différenciation inédite (aucun outil de vision.md ne réunit univers explorable, physique agissante et sociétés autonomes). Architecture déjà prête : journal (ADR-0021), événements et objets extensibles (ENF-09, ENF-25), provenance (ENF-24) accueillent les décisions IA sans refonte. Frontière « la physique calcule, l'IA décide » testable. Chaque étape reste un produit fini, même si E10 n'arrive jamais.

**Faiblesses.** La partie la plus neuve (E7) arrive après cinq étapes lourdes (assumé par D124). Pas de science validée des civilisations : plausibles au mieux, jamais vérifiables contre une référence. Qualité, coût et disponibilité des modèles d'IA hors du contrôle du projet.

### Risques (à verser dans risques.md, numéros à partir de R34)

| # | Risque | Prob. | Impact | Mitigation |
|---|---|---|---|---|
| R34 | Projet « colossal » jamais fini, motivation qui s'use | Élevé | Élevé | Livrables autonomes, jalon mesuré, aucune anticipation (D124) |
| R35 | Reproductibilité cassée par l'IA (rejeu qui rappelle l'IA, décision non journalisée) | Moyen | Élevé | Rejeu = journal seul, test « 0 appel IA » ; décideur de référence déterministe |
| R36 | Coût, latence, disponibilité de l'IA ; modèle retiré | Élevé | Moyen | Plafond affiché, cadence bornée, local / API / sans IA interchangeables |
| R37 | Mémoire vidéo : modèle local et rendu sur la même carte | Moyen | Élevé | Mesure dès le socle IA ; modèle local hors GPU ou rendu dégradé assumé |
| R38 | Actions IA invalides ou hallucinées | Élevé | Moyen | Menu d'actions faisables, schéma, refus journalisé |
| R39 | Décisions plates ou stéréotypées (toujours la guerre) | Moyen | Moyen | Banc de scénarios de référence jugés par l'owner, mesures de diversité des actions |
| R40 | Glissement de l'IA vers le calcul (« elle dit combien ») | Moyen | Élevé | Contrat sans champ numérique libre ; revue de toute nouvelle action |
| R41 | Clé API ou données personnelles exposées (dépôt public) | Faible | Élevé | Magasin d'identifiants, contrôle CI anti-secret |
| R42 | Modèles du vivant et de l'économie sans source publiée | Moyen | Moyen | Règle R14 étendue : source relue avant spec ; sinon « modèle spéculatif » |
| R19 (existant) | Simulation de la vie | — | — | À mettre à jour avec D127 et le découpage E5 à E10 |

## 6. Questions ouvertes pour l'owner

| # | Question | Options | Recommandation PO |
|---|---|---|---|
| Q-V1 | Découpage de l'ex-E5 | **A** une étape E5 avec jalons internes E5.1 à E5.6 ; **B** six étapes E5 à E10, chacune avec sa porte | **B** : chaque marche a sa porte D124, et E10 reste optionnelle sans bloquer la clôture d'E9 |
| Q-V2 | Première apparition de l'IA | **A** E7 seulement ; **B** socle + explicateur + scénario en langage naturel en E5 ; **C** scénario en langage naturel dès E2 | **B** : rode fournisseur, schéma et coût sur des usages sans enjeu, sans toucher aux civilisations ni à l'ordre |
| Q-V3 | Reproductibilité des civilisations | **A** par le journal (rejeu sans IA) ; **B** par la graine (IA locale à température nulle) ; **C** A + B | **A** : B dépend du matériel, du pilote et du modèle, donc fragile ; le journal est déjà la vérité du monde (ADR-0021) |
| Q-V4 | Réseau et coût (ENF-13, ENF-16) | **A** IA locale seulement, aucun réseau ; **B** API sur activation explicite, plafond de coût affiché, tout le reste hors ligne ; **C** API par défaut | **B** : respecte D126 sans renoncer au hors ligne |
| Q-V5 | Attente d'une décision IA | **A** la simulation attend ; **B** délai dépassé → décideur de référence, journalisé ; **C** A par défaut, B en option « flux continu » | **C** : exact par défaut, fluide si l'owner le veut |
| Q-V6 | Niveau de simulation (ex Q-D) | **A** tout agrégé ; **B** biosphère agrégée, civilisations puis États individualisés ; **C** B + individus visibles localement | **B**, C réévaluée après E10 |
| Q-V7 | Changer le passé avant une décision IA | **A** décisions postérieures jetées et redemandées, nouvelle branche marquée ; **B** gardées si encore faisables | **A** : une décision prise sur des informations qui n'existent plus est incohérente |
| Q-V8 | Distribution publique d'un binaire | **A** reste exclue ; **B** rouverte après E4 ; **C** dès maintenant | **A** jusqu'à décision contraire : dépôt public ≠ produit distribué ; évite support et machines non cibles |
| Q-V9 | Règle de survie modifiable (D131) | **A** interrupteur « corps toujours adaptés » ; **B** limites physiologiques réglables une à une ; **C** A + B | **C**, tout marqué « non physique », comme le mode libre de D27 |
