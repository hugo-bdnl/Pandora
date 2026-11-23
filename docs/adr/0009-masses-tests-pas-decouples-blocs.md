# ADR-0009 : Masses-tests à pas découplé du pas massif : anneau de polynômes, blocs dyadiques, validation par bloc

- Statut : Accepté (2026-10-12, décision owner D21). Remplace le paragraphe « Règles d'architecture valables
  pour B et C » d'ADR-0008 ; le reste d'ADR-0008 (options, mesures D1–D5) reste en vigueur, modifié par § Impact.
  Worker et shards relus en fils natifs par ADR-0010 (2026-10-20), fond inchangé.
- Décideurs : owner (Hugo), solution-architect, physics-dev (diagnostic mesuré), astrophysicist (schéma numérique)

## Contexte
Mesures physics-dev du 2026-10-12 (scène `r1`, 14 corps massifs + 10⁴ masses-tests, Ryzen 5 5500) : 0,10 an/s en mode B,
0,43 an/s en mode C k = 5 (passage à l'échelle jusqu'aux 6 cœurs physiques) ; massif seul 14,9 an/s (`r1`) et
0,445 an/s (`bench`, 300 corps). 99 % du temps est passé dans les masses-tests, parce qu'ADR-0008 aligne leurs
sous-pas sur les fins de pas massifs (~1,6 j) alors que leur pas naturel est de 30 à 55 j. CA-23 (P2 tenu, occupation
≤ 80 % par Worker) et CA-33 (1 an/s) échouent d'un facteur 2,5 à 10. D21 : découpler les pas avant la campagne de
mesure ; optimiser jusqu'à l'objectif avec marge, pas au-delà. Contraintes conservées : EF-03 (massifs bit-identiques
avec ou sans masse-test), EF-14 (événement appliqué exactement à `t_e`), EF-24 (contact le plus précoce), ENF-08 / D5
(résultat indépendant de k, du rendu et de l'horloge), ADR-0005 (journal + snapshots), ADR-0007 (transport).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| 1. Statu quo ADR-0008 (sous-pas alignés sur les pas massifs) | Validation simple, pas massif par pas massif | Mesuré 0,10 an/s (B) et 0,43 an/s (C k = 5) : échec CA-23 | Mesures physics-dev, commit aee03e9 |
| 2. Pas libres par particule (pas adaptatif quelconque), massifs lus dans l'anneau | Le moins de sous-pas | Chaque particule évalue les polynômes à ses propres nœuds (8 nœuds × n corps par sous-pas, coût du même ordre que la force elle-même) ; état commun pour snapshots et événements à reconstruire par troncature | Rein & Spiegel 2015 (sortie dense, éq. 6–7) |
| **3. Pas par blocs dyadiques alignés sur une grille absolue, massifs lus dans l'anneau, table des nœuds partagée par niveau** | Sous-pas proches du pas naturel ; positions massives aux nœuds calculées une fois par niveau et par bloc pour toutes les particules ; bornes de bloc = état commun naturel ; résultat fonction pure de (état à l'ancre, journal) | Particules en avance sur le présent (1 à 2 blocs) ; validation et rejet par bloc, plus coûteux après un événement ; anneau en mémoire | Pas par blocs : Makino 1991, PASJ 43, 859 (pas individuels en puissances de 2) **NON VÉRIFIÉ** (référence non relue) ; schéma : astrophysicist |
| 4. Réduction des perturbateurs (modèle massif simplifié pour les masses-tests) | Divise le coût par force | Touche l'exactitude (D4) ; complémentaire de 3, pas alternatif | Pistes de l'astrophysicist (`docs/physics/`) |
| 5. Option A (masses-tests dans l'IAS15 global) | Un seul intégrateur | EF-03 rompu par construction (ADR-0008, modele-dynamique.md) ; coût × 10 | ADR-0008 |
| 6. Portage WASM immédiat | Gain par force | Prévu avant R1.1 (D19) ; ne corrige pas un facteur 20 à 30 de sous-pas inutiles | ADR-0001, D19 |

## Décision
**Option 3.** Vocabulaire : *polynôme* P_j = sortie dense du pas massif accepté j sur l'intervalle semi-ouvert
[t_j, t_j+1) ; *anneau* = file ordonnée des P_j produits en avance ; *ancre* T_a = T0, dernier saut de date ou dernier
événement appliqué ; *bloc* m = [T_a + m·H, T_a + (m+1)·H), H = pas du niveau 0 ; *point de synchronisation* = borne
de bloc ou instant d'événement, où **toutes** les masses-tests terminent un pas. Frontières : t_M (fin du dernier pas
massif), t_V (fin du dernier bloc validé), t_present (horloge de présentation). Valeurs de H, du critère de niveau,
des niveaux partagés et des tolérances : `docs/physics/masses-tests-pas-decouples.md` (astrophysicist, en rédaction).

1. **Production en avance du massif.** L'intégrateur massif avance seul ; ses pas ne sont **jamais** coupés par les
   blocs ni les frames, seulement par un événement ou un contact (EF-14, EF-03). Chaque pas accepté est poussé dans
   l'anneau (format `packPolynomial` existant, 3 + 30n float64). L'anneau garde tout P_j qui recoupe [début du plus
   ancien bloc non validé ou encore affiché, t_M] ; cible : t_M ≥ fin du bloc le plus lointain demandé (règle 4).
   Taille nominale 2 blocs : ≈ 128 j / ~1,3–1,6 j ≈ 80 à 100 polynômes, soit ≈ 0,35 Mo (n = 14) et ≈ 7 Mo (n = 300)
   par copie. Anneau extensible : sa taille n'influe **jamais** sur le résultat (performance seulement), publiée en
   statistique. Pour chaque point de synchronisation vivant, le Worker garde l'**état de reprise** complet de
   l'intégrateur (contenu exigé d'un snapshot) au début du pas massif qui le contient.
2. **Propagation par blocs.** Chaque masse-test fait des pas H/2^ℓ alignés sur la grille issue de T_a ; ℓ choisi par
   son seul critère (physique). Les massifs en un nœud t sont lus dans le P_j tel que t ∈ [t_j, t_j+1). Un bloc n'est
   lancé que lorsque t_M ≥ sa fin. Les positions massives aux nœuds d'un niveau partagé forment une table par bloc,
   fonction pure de l'anneau et de la grille, calculée localement par chaque shard ; au-delà des niveaux partagés
   (rencontres proches), évaluation par particule.
3. **Validation.** Un bloc est validé quand tous les shards l'ont rapporté pour la génération courante et que le
   contact le plus précoce du bloc a été résolu (règle 5). Tout ce qui est ≤ t_V est définitif pour le journal courant ;
   rien d'au-delà ne part vers le rendu ni n'entre au journal (un événement produit par la simulation n'est journalisé
   qu'une fois validé). L'unité de validation devient le bloc, plus le pas massif.
4. **Émission des frames.** Une frame t_k part si t_k ≤ t_V : massifs par sortie dense du P_j qui contient t_k,
   masses-tests par sortie dense de leur sous-pas couvrant t_k (enregistrements gardés par le shard jusqu'au retrait du
   bloc ; usage **visuel uniquement**, jamais réinjectés dans la physique ; mémoire bornée par particule, au-delà
   sous-échantillonnage visuel). Grille des frames et `leadFrames` = 2 inchangés. Cible de calcul des particules :
   t_V ≥ fin du bloc contenant t_present + leadFrames·Δ, plus un bloc d'anticipation ; en pause, rien. Avance des
   particules sur le présent : entre H et 2H (avec H ≈ 64 j : 0,18 à 0,35 an, soit 0,18 à 0,35 s à 1 an/s).
5. **Contact le plus précoce et rejet.** Chaque shard rapporte, par bloc, ses contacts (t_c, masse-test, corps). Le
   Worker attend les k rapports du bloc puis retient le minimum selon l'ordre total (t_c, bodyId du corps massif,
   bodyId de la masse-test), qui prolonge `(t_c, bodyId)` d'EF-24 ; l'ordre d'arrivée n'intervient jamais. Rejet :
   génération + 1 ; massif repris de l'état de reprise du bloc, ré-intégré jusqu'à `stepTo(t_c)` ; shards restaurés au
   début du bloc (état gardé pour chaque bloc non validé), re-propagation sur [début, t_c] avec arrêt exact en t_c ;
   re-détection et itération jusqu'à stabilité (modele-dynamique.md, B/C point 4) ; l'impact est alors appliqué (règle 6).
   Un contact massif–massif est détecté par l'intégrateur massif en avance : il reste provisoire tant que son bloc
   n'est pas validé ; un contact de masse-test antérieur l'invalide.
6. **Événements = points de synchronisation.** À t_e : pas massif arrêté en t_e, toutes les masses-tests terminent un
   pas en t_e, événement appliqué, grille ré-ancrée (T_a = t_e), snapshot « événement ». Événement immédiat : t_e =
   instant de la première frame non encore envoyée (≈ t_present + leadFrames·Δ, comme aujourd'hui) ; planifié : t_e
   donné. Si t_e < t_M : fenêtre (t_e, …] invalidée (génération + 1), reprise comme en règle 5 jusqu'à t_e. Les frames
   déjà envoyées (< t_e) restent valides. Latence perçue ≈ re-propagation de [début du bloc, t_e] + premier bloc après
   t_e ≤ 2H de calcul particules ; à la capacité limite de CA-23 (1,25 an/s) et H = 64 j : ≤ 0,28 s, horloge bornée
   en t_e pendant ce temps. Budget `[proposition architecte]` ≤ 0,5 s à 1 an/s, mesuré au lot « événements » de R1.
   Annulation, retour arrière, rejeu : inchangés (snapshot + journal, ADR-0005).
7. **Snapshots.** Pris uniquement en un point de synchronisation t_S ≤ t_V. Contenu : masses-tests en t_S (et l'état
   que le schéma transporte d'un bloc à l'autre : niveau, pas suggéré, prédicteur s'il est gardé), état de reprise
   massif du pas qui contient t_S, ancre et indice de bloc, plus le contenu de budget-performance.md § 4.1. Test :
   restaurer S puis N blocs = N blocs sans restauration, bit à bit.
8. **Mode C** (protocole interne `shard-protocol`, hors I1 ; séquence : [sequences.md § 2.2](../architecture/sequences.md)).
   Vers shard : `shard-init` (+ T_a, H), `ring-push` (génération, n° de pas, polynôme(s), marque d'événement),
   `block-run` (génération, bloc, début, fin, fin forcée), `block-validated` (libère l'état de début et les polynômes
   ≤ t_V), `block-retire` (libère les enregistrements), `shard-sample` (t_k ≤ t_V), `rollback` (nouvelle génération,
   bloc, instant de coupure), `event-apply` (ajout/retrait de masses-tests en t_e, ré-ancrage). Depuis shard :
   `block-report` (génération, bloc, contacts, statistiques), `shard-samples`, `shard-error`, `shard-ready`. Tout
   message porte la génération ; un message d'une génération périmée est ignoré. Le Worker n'envoie aux shards que
   des données issues de l'état et du journal (polynômes, bornes de grille, t_e, t_c), jamais d'instant dérivé de
   l'horloge réelle. Mode B = même orchestration en processus, un seul shard, sans messages : B ≡ C(k = 1) par
   construction.
9. **Invariants de déterminisme (D5, ENF-08).** Une trajectoire de masse-test est fonction pure de son état à l'ancre,
   de l'anneau et du journal ; partition contiguë sans interaction ; tables recalculées à l'identique par chaque shard ;
   réduction des contacts par ordre total ; aucune dépendance à t_M − t_V, à la taille de l'anneau, au warp, aux fps
   ni à l'ordre d'arrivée des messages.
10. **Échelle d'optimisation (D21), arrêt dès que CA-23 passe sur `r1` au pire des 3 runs** : (a) ce découplage, B puis
    C ; (b) réduction des perturbateurs (option 4, sous contrôle D4) ; (c) réglage de k ; (d) WASM avancé. La scène
    `bench` n'est pas une cible : son massif seul plafonne à 0,445 an/s, le découplage ne peut pas la faire passer
    (go conditionnel D19 attendu).

## Impact sur ADR-0008 et la spec 001
| Élément | Changement |
|---|---|
| Option A | Abandonnée comme candidate (EF-03, coût) ; conservée comme **référence de test** de D4 uniquement |
| D1 / CA-23, D2 / CA-24 | Mesurés pour B et C seulement (12 runs au lieu de 18) ; statistiques ajoutées (ci-dessous) |
| D3 / CA-20 | Exigé pour B et C (attendu : passe par construction) ; plus mesuré pour A |
| D4 / CA-21 | Inchangé (B/C contre A) ; tolérance du schéma découplé selon `docs/physics/` |
| D5 / CA-22 | Étendu : k = 1, 2, max **et** B ≡ C(k = 1) ; plus invariance à la cadence de production (warp, taille d'anneau) |
| CA-15 | Étendu aux masses-tests : nombre de sous-pas identique en 1 / 60 / 3 600 tranches, modes B et C |

## Conséquences
- Plus facile : sous-pas au plus près du pas naturel (gain attendu × 20 à 30 sur les sous-pas, **NON VÉRIFIÉ** avant
  mesure) ; un aller-retour Worker ↔ shards par bloc au lieu d'un par pas massif ; état commun naturel aux bornes de bloc.
- Plus difficile : machine à états à générations (rejet, événement) ; re-propagation d'au plus 2 blocs par événement ou
  impact ; démarrage retardé d'un à deux blocs de calcul (dans les 10 s de chauffe).
- Mémoire : anneau + enregistrements ≈ 1 à 10 Mo par shard sur `r1`, ≤ 50 Mo par shard sur `bench` (budget § 4).
  Si le schéma garde un prédicteur par masse-test, le snapshot grossit (≈ 80 Ko par float64 et par masse-test sur `r1`)
  et la politique § 4.1 est réduite d'autant.
- Risques suivis : copie structurée de l'anneau vers k shards à n = 300 (≈ 72 Ko par polynôme et par shard, coût
  **NON VÉRIFIÉ**, repli : anneau en `SharedArrayBuffer`, ADR-0007) ; déséquilibre de charge entre shards (rencontres
  proches) ; latence d'événement (budget règle 6) ; 9 shards sur 6 cœurs physiques (SMT) faussant l'occupation.

## Amendement (2026-11-23, ADR-0029, D109)

Les lunes d'E1.2 sont intégrées en sous-systèmes internes à la région N-corps ([ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) points 2 et 5). Ce qui change ici :
- **Consommateurs de l'anneau** : chaque sous-système lit l'anneau de polynômes massifs comme une masse-test (sous-pas non coupés aux frontières des pas massifs, § 2.2 de `masses-tests-pas-decouples.md`). L'anneau retient les polynômes depuis l'instant le plus ancien requis par une masse-test **ou** un sous-système. Chaque sous-système a son propre anneau.
- **Champ vu par une masse-test** : au-delà de `R_PB` d'un système (1,24 au pour Jupiter, 0,97 au pour Saturne ; autres valeurs : astrophysicist), la masse-test voit le barycentre du système ; en deçà, elle voit la planète et ses lunes, lues sur l'anneau du sous-système. Le choix est fait au début de chaque sous-pas, sur l'état de début, et ne bascule pas dans le sous-pas.
- **Règle 7 (reprise)** : un sous-système reprend au même point de synchronisation que les masses-tests (début du bloc), où il est coupé.
- `dt_max` après un événement massif : règle D61 appliquée à l'état global seul (D110).
