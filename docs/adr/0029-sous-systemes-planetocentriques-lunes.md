# ADR-0029 : Lunes d'E1.2 en sous-systèmes planétocentriques forcés par l'intégration globale (D100)

- Statut : Accepté (owner, 2026-11-25, D120) : condition du banc d'entrée B0 levée, campagne officielle PASS sur
  B0-1 à B0-7 (`measurements/b0/runs/official/`, commit `505303a`). Historique : accepté sous condition de B0 le
  2026-11-23 (D109). Révision de D61 : D110 ; seuil B0-5 (masses-tests ≤ ×1,2) : D111 ; Miranda : D112, D121.
- Décideurs : owner (Hugo) ; solution-architect (rédaction) ; consultés : astrophysicist (chiffres de l'oracle),
  physics-dev (code de `sim` et `world::region`)

## Contexte
D99 : 11 lunes en N-corps réel (Io, Europe, Ganymède, Callisto, Titan, Triton, Charon, Ariel, Umbriel, Titania,
Obéron) ; Mars passe au corps, sans lunes ; la Lune reste dans l'intégration globale comme en E1.1. D100 : chaque
planète est intégrée avec ses lunes dans un sous-système forcé par l'intégration globale (schéma des éphémérides JPL :
DE440 intègre les barycentres des systèmes, Park et al. 2021 § 3.1, vérifié par l'astrophysicist) ; repli en
intégration d'un seul bloc quand un événement casse la hiérarchie. D102 : banc de coût avant tout code de production,
aucune dégradation. D103 : éclipses ±1 min, transits galiléens ±2 min à 10 ans, en `TOL-xx` par lune. D104 : J2 (J4
pour Jupiter et Saturne) dans la dynamique, forme aplatie pour la collision. D107 : notification EF-45 d'une lune non
liée ou percutée. D108 : fichiers d'E1.1 refusés (« fichier antérieur aux lunes »), sans migration. D101, D105 et D106
(rendu, textures, preuves) ne touchent pas cette décision.

Chiffres de l'astrophysicist (oracle REBOUND IAS15, ε = 10⁻⁹, PRS23 ; **à remesurer sur Pandora**, B0) :

| Grandeur | Valeur |
|---|---|
| Pas massifs par an | 290 en E1.1 ; 7 402 si les lunes sont dans le bloc (imposé par Io) |
| Coût du massif | ×36 en un bloc ; ×10 à 15 en sous-systèmes |
| Débit en sous-systèmes (estimé) | ≈ 1,5 an/s en série, jusqu'à 1,7 an/s en parallèle (ENF-05 : ≥ 1 an/s ; D73 borne l'interface à 1 an/s) |
| Écart sous-système / bloc | Jupiter 0,042 km à 1 an, 3,6 km à 10 ans ; Saturne 0,55 km à 10 ans |
| Règle P-B (masses-tests) | Au-delà de 1,24 au de Jupiter et 0,97 au de Saturne, le barycentre seul fait une erreur ≤ 10⁻¹³ m s⁻² |
| D61 (`dt_max` après événement massif) | Tombe à 4 j par la paire Jupiter–Io si elle est vue : ×8 sur le coût des masses-tests |

Contraintes : ADR-0010 règle 4 (D1 à D7, hachage identique pour 1, 2, 3, 6 fils) ; ADR-0013 (régions
indépendantes, aucune force entre régions) ; ADR-0009 (anneau de polynômes massifs, sous-pas non coupés aux
frontières) ; ADR-0015, ADR-0021, ADR-0027 (snapshot, annulation, reprise bit-identique) ; ADR-0023 (survenues,
événements de simulation) ; ADR-0028 (vue de publication hors verrou, fil `pandora-sampler`) ; ADR-0018 (Horizons au
build, ANISE différé).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. Sous-systèmes dans la région N-corps : l'intégration globale porte le barycentre de chaque système ; chaque système (planète + lunes) a son IAS15, forcé en sens unique par la sortie dense globale** | Pas global inchangé (≈ 290 pas/an) ; coût ×10 à 15 ; schéma des éphémérides JPL ; trajectoire globale indépendante des lunes, donc testable bit à bit ; systèmes indépendants entre eux, donc parallèles sans réduction | Approximation : le global ne voit qu'un point au barycentre (3,6 km à 10 ans pour Jupiter) ; deux niveaux d'intégration, un repli à écrire | D100 ; Park et al. 2021 § 3.1 ; mesures de l'astrophysicist |
| A'. Même schéma, chaque sous-système en **région** au sens d'ADR-0013 | Réutilise l'enveloppe de région (niveau, snapshot) | ADR-0013 interdit toute force entre régions (règle « aucune force entre régions ») et suppose une origine fixe : il faudrait remplacer ADR-0013 ; une lune qui s'échappe changerait de région (primitive de transfert, prévue en E3) ; le niveau de fidélité n'a pas de sens par système | ADR-0013 |
| B. Intégration d'un seul bloc (lunes dans l'IAS15 global) | Exact au sens du modèle, aucun code nouveau | ×36 sur le massif (7 402 pas/an) : ENF-05 hors d'atteinte sans dégradation, refusé par D102 ; D61 à 4 j : ×8 sur les masses-tests | Mesures de l'astrophysicist |
| C. Lunes sur éphémérides (vecteurs Horizons interpolés) | Coût quasi nul, précision des éphémérides | Pas de N-corps : aucune réponse à un événement (D99, EF-16) ; écarté par D100 | D100 |

## Décision
**Option A.** Les numéros ci-dessous suivent les 8 questions posées ; chacune est tranchée ou ouverte avec son
propriétaire.

### 1. Où vit un sous-système
Une structure **interne à `NBodyRegion`**, pas une région : la région du système solaire reste unique, avec un seul
niveau de fidélité (ADR-0013 inchangé, règles 1, 3, 4 et 5).

- `pandora-sim` (physics-dev) : nouveau module `crates/sim/src/subsystem/` : IAS15 multi-corps forcé par un champ
  externe, bâti sur `ias15_core` (aucune copie de l'algorithme) ; terme J2/J4 dans un fichier séparé de `forces.rs`
  (D104). Le champ externe est lu par la même primitive de lecture de l'anneau que les masses-tests (ADR-0009 § 2.2) :
  un sous-pas lit le polynôme global qui contient chaque nœud, sans coupe aux frontières des pas globaux.
- `pandora-world` (physics-dev) : nouveaux fichiers `region/nbody_subsystems.rs` (avance, lecture des membres),
  `region/nbody_hierarchy.rs` (critères de rupture, dissolution), `region/nbody_subsystem_codec.rs`. `Local` gagne
  `Member { system, member }`. Le barycentre d'un système est un corps de l'état global **sans objet** dans le magasin ;
  les objets Jupiter, Saturne, Uranus, Neptune et Pluton deviennent les planètes elles-mêmes (EF-02 à reformuler par
  le product-owner).
- Position d'un membre : `r_i(t) = r_B(t) + ρ_i(t)`, `r_B` lu sur le polynôme global, `ρ_i` sur le polynôme du
  sous-système. Le repère et les équations internes (planétocentrique ou barycentrique du système, forme du terme de
  marée, orientation des pôles pour J2) sont **ouverts : astrophysicist**, dans `docs/physics/`. Invariant fixé ici : le
  global voit un point de GM égal à la somme des GM du système, et le sous-système garde son barycentre à l'origine.
- Niveau `Analytic` (précise ADR-0013 règle 2) : le primaire d'un membre est sa planète, pas le Soleil ; le barycentre
  suit sa conique autour du Soleil. Formules et tolérance analogue à `TOL-41`/`TOL-42` : astrophysicist.

### 2. Forçage et ordre des pas
Couplage **en sens unique** : le global ne lit jamais un sous-système. Par tranche de production :

```text
1. global      : pas naturels jusqu'à t_G ≥ horizon (fin du bloc de masses-tests en cours, comme en E1.1)
2. sous-systèmes (un par système) : pas naturels dont la fin ≤ t_G ; coupe aux points de synchronisation ;
                arrêt quand le pas suivant (dt connu avant le pas) dépasserait t_G ; reprise à la tranche suivante
3. masses-tests : blocs ADR-0009, une fois l'anneau global ET les anneaux des sous-systèmes couvrant le bloc
4. survenues   : global, sous-systèmes, masses-tests ; ruptures de hiérarchie (point 4) ; la plus précoce (ADR-0023)
```

- Les pas d'un sous-système ne sont jamais coupés par `t_G` ni par l'horloge : un arrêt ne fait que différer le pas
  suivant, qui sera le même. Seuls les points de synchronisation coupent (point 4 d'ADR-0023, plus la dissolution) :
  ce sont des fonctions de l'état et du journal, jamais du nombre de masses-tests (EF-03).
- L'anneau global retient les polynômes depuis l'instant le plus ancien requis par un consommateur (masse-test ou
  sous-système). Chaque sous-système a son anneau, consommé par la publication et par les masses-tests proches.

### 3. Déterminisme et parallélisme
- Le global est séquentiel et inchangé. Chaque sous-système lit des polynômes immuables (`Arc`) et n'écrit que son
  état : `par_iter` sur les systèmes dans le pool rayon, sans aucune somme entre systèmes (D4). Dans un système,
  noyau `Pairwise` en ordre d'indice (5 corps au plus). Transcendantes de J2/J4 et de l'orientation des pôles par
  `libm` / `det_math` (D3).
- Hachage D7 : état global, puis sous-systèmes par indice croissant, puis masses-tests.
- Preuves exigées (extension de CA-14 et CA-15) : hachage identique pour 1, 2, 3, 6 fils, à 1 an et à 100 ans ;
  hachage du **global seul** identique avec et sans avance des sous-systèmes (preuve du sens unique) ; hachage des
  massifs identique avec et sans masses-tests (EF-03).

### 4. Repli en intégration d'un bloc (dissolution)
- **Granularité : le système entier.** À la rupture, le corps barycentre du global est remplacé par la planète (même
  indice), les lunes sont ajoutées en fin d'état massif dans l'ordre `(système, membre)` ; états absolus
  `r_B + ρ_i`, `v_B + v_i` à l'instant exact ; GM conservés. Pas de reformation d'un sous-système en E1.2 (seuls
  `Cancel` et `Rewind` le rétablissent). Promotion d'une seule lune : optimisation possible plus tard, si B0 montre un
  coût de repli gênant.
- **Déclencheurs**, évalués en fin de pas du sous-système et à l'instant de tout événement massif : lune non liée
  (énergie relative ≥ 0), lune au-delà d'une fraction du rayon de Hill (≈ 0,5 proposé), corps massif du global entré
  dans le système, planète retirée. **Seuils et grandeurs exacts ouverts : astrophysicist** (`docs/physics/`).
- **Chemin** : survenue `HierarchyBreak { system, motif }` (nouvelle variante d'`Occurrence`, ADR-0023 point 1), puis
  événement de simulation `dissolve-subsystem` (origine `Simulation`, bande `seq` ≥ 2⁶³, ADR-0023 point 4) appliqué
  par une coupe dure du global et du système, comme un événement massif. Son rapport porte le motif : c'est la source
  de la notification EF-45 (D107), regroupée comme les avertissements de marée (D75, ui-dev).
- **Événement utilisateur sur un membre** (masse, rayon, état, retrait) : coupe dure du global et du système ; les
  membres gardent leurs états absolus, le barycentre et son GM sont recalculés (positions à l'arrondi près) ; puis
  contrôle des déclencheurs à `t_e`. Un corps créé (EF-21) entre toujours dans le global ; s'il est dans un système,
  c'est une intrusion. Contacts internes à un système (forme aplatie, D104) : même résolution qu'ADR-0023 point 2,
  coupe comprise du global (masse éjectée = GM du barycentre changé).
- **Annulation et snapshots** : la dissolution est une conséquence, retirée du journal par `Rewind` et `rebuild`
  (ADR-0021 règle 8) et recalculée au rejeu. `NBodySnapshot` porte la liste des systèmes non dissous, et, pour chacun,
  l'état exact au début du bloc courant (point de synchronisation, même instant de reprise que les masses-tests,
  ADR-0009 règle 7) avec l'état IAS15 complet ; `locals` (ADR-0021 règle 3) reflète la structure. `can_restore`
  refuse une structure incohérente. Plafond ADR-0015 inchangé (512 Mio), taille d'une place remesurée en B0.

### 5. Masses-tests (P-B) et D61
> **Amendé le 2026-11-24 ([Amendement 2](#amendement-2-2026-11-24-d118-d119--modèle-des-masses-tests-près-des-systèmes)).**
> Le choix par sous-pas, les valeurs de `R_PB` et les points ouverts ci-dessous sont remplacés. Texte d'origine conservé.

- Une masse-test voit le barycentre d'un système si, au début de son sous-pas, elle en est à plus de `R_PB` du
  système ; sinon elle voit les membres (anneau du sous-système). Le choix est fait par sous-pas, sur l'état de début :
  aucune bascule dans un sous-pas, résultat indépendant du nombre de fils. `R_PB` : 1,24 au (Jupiter), 0,97 au
  (Saturne) ; **Uranus, Neptune, Pluton et l'éventuelle hystérésis : astrophysicist.**
- D61 s'applique à l'**état global** : un membre de sous-système n'y entre jamais, la paire Jupiter–Io est donc exclue
  par construction. Après dissolution, les membres y entrent et D61 peut tomber à 4 j : coût accepté dans ce seul cas,
  mesuré en B0. Le texte révisé de § 6.3 et le rejeu de `TOL-53` : astrophysicist ; **D61 étant une décision owner, sa
  révision est soumise à l'owner.**

### 6. Format de sauvegarde
- Nouvelle version de codec de `NBodySnapshot` (sections des sous-systèmes), nouvelle version du conteneur
  `pandora-save` (ADR-0027) et du format `pandora-scenario` (ADR-0014) ; empreinte de `bodies.json` et des années
  d'éphémérides nouvelle.
- D108 sans dérogation aux ADR : l'étape de migration « E1.1 → E1.2 » existe et **refuse toujours**, avec la clé
  `save-pre-moons` / `scenario-pre-moons` (« fichier antérieur aux lunes »), état courant intact (ADR-0027 point 7,
  ADR-0014 point 2). Démo du météore et scénario de démo régénérés.
- Conditions initiales (ADR-0004 et ADR-0018 maintenus) : barycentres DE441 inchangés ; membres placés par leurs
  vecteurs relatifs au barycentre du système (Horizons, centre = barycentre du système, paramètres exacts dans
  `validation.md` : astrophysicist) ; GM des lunes omises intérieures ajouté à la planète (`Provenance::Derived`,
  ADR-0020). Les fichiers par année d'éphémérides portent ces vecteurs (taille à mesurer).

### 7. Publication des positions (ADR-0028)
- La vue de `NBodyRegion` gagne les anneaux des sous-systèmes, partagés par `Arc` en tronçons immuables : prise de vue
  en O(nombre de systèmes), aucune copie de polynômes. Le plan de lecture distingue `Member` : deux évaluations
  (`r_B`, `ρ_i`) et une addition, bits identiques à `RegionPropagator::state`. Corps lus en série : 14 → 25.
- Seuil inchangé : `latest_into` ≤ 0,45 ms en médiane (seuil d'arrêt d'ADR-0028) ; mesuré en B0 puis en Q.

### 8. Banc d'entrée B0 (D102), avant tout code de production
Prototype dans `pandora-lab` (ADR-0017), sur la machine de référence. L'ADR est validé si :

| # | Mesure | Seuil |
|---|---|---|
| B0-1 | Pas par an, global et par système, contre l'oracle (290 ; Io ≈ 7 402 dans son système) | Écart expliqué |
| B0-2 | Débit physique, scène E1 + 11 lunes + 10⁴ masses-tests, 1 et 6 fils | ≥ 1 an/s (ENF-05), simultané au rendu ≥ 60 fps (ENF-01) dès que le produit le permet |
| B0-3 | Écart sous-systèmes / bloc à 1 et 10 ans, par lune | ≤ chiffres de l'oracle (3,6 km Jupiter à 10 ans) ; `TOL-xx` D103 : astrophysicist |
| B0-4 | Hachage 1, 2, 3, 6 fils ; global seul avec et sans sous-systèmes | Identiques |
| B0-5 | Coût des masses-tests avec P-B et D61 sur l'état global, contre E1.1 | Rapport ≤ 1,2 `[proposition architecte]` |
| B0-6 | Débit après dissolution de Jupiter ; saut à la dissolution | Mesuré et présenté (hors ENF-05) ; saut ≤ arrondi |
| B0-7 | Coût de lecture d'un membre ; taille d'une place de snapshot | Projection `latest_into` ≤ 0,45 ms ; plafond 512 Mio tenu |

## Conséquences
- **Plus facile** : coût proche d'E1.1 pour le global ; parallélisme naturel entre systèmes ; le global reste
  bit-identique au modèle « barycentres », ce qui isole les erreurs des lunes ; base pour les systèmes générés d'E3.
- **Plus difficile** : deux niveaux d'intégration à garder cohérents (barycentre, GM, snapshot, codec) ; un chemin de
  dissolution de plus à tester ; `NBodyRegion` grossit (nouveaux fichiers, aucun au-delà de 800 lignes).
- **Risques** : (1) débit sous ENF-05 si l'estimation de 1,5 an/s ne tient pas (**NON VÉRIFIÉ** sur Pandora) → D102 ;
  (2) après dissolution, coût ×36 et D61 à 4 j : scénarios lents, signalés par la notification ; (3) l'approximation du
  point barycentre est consignée comme limite connue (`precision-annoncee.md`, astrophysicist).
- **Ownership pour E1.2** : `crates/sim/src/subsystem/` et J2/J4 → physics-dev (lot 1) ; `world::region` sous-systèmes,
  hiérarchie, codec → physics-dev (lot 2, après lot 1) ; vue de publication → physics-dev (lot 3) ; notification EF-45
  → ui-dev ; données `tools/data/` → physics-dev ; `docs/physics/` → astrophysicist. Aucun fichier partagé entre lots
  parallèles (ADR-0010 règle 7).
- **ADR précisés** (amendements datés à poser à l'acceptation, sans réécriture) : ADR-0009 (sous-systèmes consommateurs
  de l'anneau ; masses-tests lisant les membres sous `R_PB` ; *amendé : raccord C² et `dt_in`, voir Amendement 2*), ADR-0013 règle 2 (primaire d'un membre), ADR-0015 § 1 et
  ADR-0021 règle 3 (contenu du snapshot), ADR-0022 point 6 et ADR-0023 points 1 et 3 (coupe des sous-systèmes,
  survenue `HierarchyBreak`, point de synchronisation « dissolution »), ADR-0028 point 2 (vue). Versions seulement :
  ADR-0014, ADR-0027. Inchangés : ADR-0004, ADR-0018, ADR-0010.

Sources : D99 à D108 (`docs/00-cadrage/decisions-owner.md`, 2026-11-23) ; Park, Folkner, Williams, Boggs 2021, *The
JPL Planetary and Lunar Ephemerides DE440 and DE441*, AJ 161:105, § 3.1 (cité par l'astrophysicist) ; mesures oracle
REBOUND 5.2.2 de l'astrophysicist (hors dépôt, à reproduire en B0).

## Amendement 1 (2026-11-23, spec 004, D112 à D114)

Le texte ci-dessus est conservé ; ce bloc le précise et le corrige là où il est daté.

1. **Lots.** Les « lot 1 / 2 / 3 » de la section « Conséquences, Ownership » sont une numérotation interne. Ils
   correspondent aux sous-lots de la [spec 004 § 6](../specs/004-e1.2-lunes-ombres-eclipses.md#6-lots-1-à-4) : 1c
   (`crates/sim/src/subsystem/`), 1d (`world::region` : sous-systèmes, hiérarchie, dissolution, codec, P-B), 1e (vue de
   publication). J2/J4 sont livrés en 1b, les données en 0c et les formats en 1g. Le « lot 2 » du cadrage (m10) reste
   la chaîne de rendu (render-dev).
2. **EF-02.** La mention « EF-02 à reformuler par le product-owner » du § 1 est périmée : EF-02 a été reformulée dans
   `docs/00-cadrage/exigences.md` (planètes au corps).
3. **B0-2.** Le banc mesure le débit sur la scène E1 + lunes + 10⁴ masses-tests, sans J2 ni ombres. Le débit final
   sur la scène de référence E1.2 (J2/J4 et ombres actives, mesure simultanée à ENF-01) est prouvé par CA-150 de la
   spec 004 (voir aussi CA-91).
4. **Miranda (D112).** Miranda devient la 12ᵉ lune, sous réserve de B0 (sinon procédure D102). Le sous-système
   d'Uranus monte à environ 9 275 pas/an, contre 7 411 pour Jupiter (oracle de l'astrophysicist). B0-1 et B0-2 le
   mesurent.
5. **Ordre des travaux (D114, dérogation à D102).** Le rendu des ombres (lot 2, render-dev) démarre pendant B0. Tout
   le code des lunes (physique, sous-systèmes : lots 1a à 1g) attend le verdict de B0.
6. **Temps de lumière (QO-2, tranché par l'orchestrateur).** Le retard de lumière des occulteurs est calculé dans la
   vue de publication (ADR-0028) par physics-dev, au lot 1e. Le rendu lit des positions d'occulteurs déjà retardées
   (lot 2e) ; il ne recalcule rien. Modèle : [ombres-eclipses.md § 2](../physics/ombres-eclipses.md#2-temps-de-lumière-ef-04b-3).
7. **Points laissés ouverts à l'astrophysicist : tranchés.** Synthèse :
   [lunes-et-aplatissement.md § 1](../physics/lunes-et-aplatissement.md#1-points-ouverts-dadr-0029--décisions) ;
   tolérances `TOL-60` à `TOL-79` dans [tolerances.md](../physics/tolerances.md). Détail :
   - repère et équations internes : repère barycentrique du sous-système,
     [§ 3](../physics/lunes-et-aplatissement.md#3-repère-et-équations-du-mouvement-dun-sous-système) ;
   - critères de rupture et « lune non liée » :
     [§ 6](../physics/lunes-et-aplatissement.md#6-hiérarchie--critères-de-rupture-et-lune-non-liée-ef-45) ;
     dissolution : [§ 7](../physics/lunes-et-aplatissement.md#7-dissolution-repli-en-un-bloc) ;
   - `R_PB` : [§ 5](../physics/lunes-et-aplatissement.md#5-masses-tests--règle-p-b-r_pb-et-j2). Les valeurs y
     remplacent celles du § 5 ci-dessus : Jupiter 1,31 au, Saturne 0,98, Uranus 0,31, Neptune 0,33, Pluton 0,040 au,
     sans hystérésis ;
   - niveau `Analytic` d'un membre : [§ 8](../physics/lunes-et-aplatissement.md#8-niveau-analytic-dun-membre) ;
   - Horizons : `CENTER='500@b'` pour les membres et les lunes repliées, barycentres DE441 en `500@0`,
     [validation.md](../physics/validation.md#extraction-horizons-des-sous-systèmes) et
     [§ 4](../physics/lunes-et-aplatissement.md#4-conditions-initiales-ef-02-2-r27) ;
   - D61 → D110 : [evenements-corps-massifs.md § 6.3](../physics/evenements-corps-massifs.md#63-dt_max-après-un-événement)
     (état global seul, rejeu de `TOL-53` en B0).

## Amendement 2 (2026-11-24, D118, D119) : modèle des masses-tests près des systèmes

Le statut de l'ADR est inchangé (verdict de B0 à venir, D109). Ce bloc remplace le § 5 ; le texte d'origine est conservé.
Spécification : [lunes-et-aplatissement.md § 5.1 et § 5.2](../physics/lunes-et-aplatissement.md#51-r_pb). Implémentation
du prototype B0 : `crates/sim/src/testmass/pb.rs` et `contact.rs` (`84ca9b7`). Mesures : `measurements/b0/README.md`.

**Pourquoi le choix par sous-pas est abandonné.** La force dépendait de la grille de pas : la règle et une référence plus
fine ne basculaient pas aux mêmes instants. Le saut, au plus `a_lim` = 10⁻¹³ m s⁻², s'accumulait d'une traversée à
l'autre : 37 à 149 m à + 20 ans au rejeu de `TOL-53` après Soleil × 1,5 à × 2. Avec le raccord, on mesure 0,64 à 1,73 m.

1. **Champ vu (D119) : raccord C² seul.** La force dépend de la seule position de la masse-test :
   `a = a_E1.1 + w(d) (a_membres + a_Z − a_B)`, où :
   - `a_E1.1` est la force d'E1.1, qui contient le point barycentre `a_B` ;
   - `a_membres` est l'attraction de la planète effective et des lunes, lues sur l'anneau du sous-système ;
   - `a_Z` est le zonal J2, J4 de la planète, avec le pôle du début du sous-pas (§ 5.2 de la spec) ;
   - `d = |x_n − r_B(t_n)|` ;
   - `w` est le poids quintique `1 − s³(10 − 15s + 6s²)`, avec `s = (d − R_PB)/(0,25 R_PB)` : `w` vaut 1 sous `R_PB`
     et 0 au-delà de `R_out = 1,25 R_PB`.

   `w` est calculé **à chaque nœud**. La masse-test ne garde aucun état et le modèle ne fait aucun choix par sous-pas :
   déterministe et indépendant du nombre de fils (D2, D4). Où que le poids soit nul à tous les nœuds, la force est celle
   d'E1.1, bit à bit. Le 1PN solaire s'ajoute ensuite, comme avant.

   Les valeurs de `R_PB` sont des constantes, sans hystérésis (Amendement 1, point 7) : Jupiter 1,31 au, Saturne 0,98,
   Uranus 0,31, Neptune 0,33, Pluton 0,040.
2. **Pas sous `R_out` (D118).** Le plafond de pas intérieur `dt_in(d)` est le terme de paire de D61 évalué à la distance
   réelle. Exemple pour Jupiter : 4 j de 1 à 1,31 au, 2 j de 0,3 à 0,65 au, 1 j sous 0,1 au.
   - **Décision en début de sous-pas.** La distance est la plus petite atteignable en ligne droite pendant le pas candidat,
     avec un plancher à 0,1 `R_H`. On itère jusqu'au point fixe sur une puissance de deux de jours.
   - **Constantes figées avec `dt_max`.** Les orbites osculatrices des lunes sont recalculées avec `dt_max`, sur la
     fonction `osc` de D61, et portées par le snapshot.
   - **Grille inchangée.** Le pas reste ≤ `dt_max`, donc la grille d'ADR-0009 ne change pas.
   - **Limiteur de rencontre.** Les membres des systèmes retenus remplacent leur barycentre comme candidats.

   D61 sur l'état global (D110) et le seuil B0-5 ≤ ×1,2 (D111) sont inchangés.
3. **Erreur de modèle publiée (D119).** L'erreur du barycentre seul au-delà de `R_PB` est publiée dans
   `precision-annoncee.md` (astrophysicist). Elle est mesurée à + 20 ans contre les membres toujours vus : 27 m pour le
   système réel, jusqu'à 0,8 km avec le Soleil × 2. Elle reste bornée par `TOL-72`.

   `TOL-53` mesure l'erreur de pas, sur la même loi de force que le produit. Au rejeu de développement, il passe : pire
   cas 5,08 m. Coût B0-5 sur le jeu d'E1.1 : ×1,09 à ×1,12 à 1 fil (marge faible), avec des séries jusqu'à 1,17 à 6 fils.
4. **Piste (b) (§ 5.3 de la spec) : option désactivée, non retenue.** Elle ajoute le quadripôle moyen au-delà de `R_PB`
   (`PbConfig::quadrupole_far`, `false` par défaut).
   - **Gain** : environ 30 fois plus précis, moins de 32 m sur tous les cas.
   - **Coût** : ×1,19 à ×1,24, au-dessus de D111 dans 3 séries sur 4.

   Son optimisation est un suivi. Une adoption reviendrait à l'owner.
5. **Reste à faire avant le code de production (lot 1d).**
   - Détection de contact EF-24 sur les membres : le prototype ignore le barycentre retenu mais n'ajoute pas les membres
     aux candidats de contact.
   - Recalcul des orbites figées après un événement.
   - Amendement daté d'ADR-0009 (ligne « Champ vu par une masse-test », qui décrit encore le choix par sous-pas).
