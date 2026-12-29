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
  > **Précisé le 2026-12-18 ([Amendement 7](#amendement-7-2026-12-18-lot-4b--gm-du-barycentre-dans-le-global))** : le GM
  > du point du global est celui du système physique de DE440, lunes non simulées comprises.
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
> **Précisé le 2026-12-01 ([Amendement 3](#amendement-3-2026-12-01-lot-1d--contacts-des-masses-tests-et-événement-massif-sur-un-membre), point B).**
> Au lot 1d, un événement massif sur un membre passe par un expédient transitoire. Texte d'origine conservé.
> **Précisé le 2026-12-01 ([Amendement 4](#amendement-4-2026-12-01-lot-1d--reformation-dun-système-à-la-naissance-dune-région-n-corps)).**
> « Pas de reformation » vaut pour une région qui continue ; une région N-corps qui naît peut reformer un système.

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
> **Précisé le 2026-12-01 ([Amendement 3](#amendement-3-2026-12-01-lot-1d--contacts-des-masses-tests-et-événement-massif-sur-un-membre), point A)** : contacts des masses-tests avec les membres.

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

## Amendement 3 (2026-12-01, lot 1d) : contacts des masses-tests et événement massif sur un membre

Le statut de l'ADR est inchangé. Ce bloc consigne deux décisions de l'orchestrateur, prises pendant le lot 1d d'E1.2
([spec 004 § 6](../specs/004-e1.2-lunes-ombres-eclipses.md#6-lots-1-à-4)), sur des cas que le texte ne couvrait pas.
Il traite le premier point « reste à faire » de l'Amendement 2, point 5.

**A. Contacts des masses-tests dans la zone P-B (EF-24).** Avant le lot 1d, une masse-test dans un système retenu
ignorait la sphère du barycentre mais ne voyait aucun membre comme candidat de contact : le tir visé sur Jupiter
échouait. Implémentation : `b60313c`, `crates/sim/src/testmass/contact.rs` ; côté monde `nbody_subsystems.rs`,
`nbody_contacts.rs`, `nbody_codec.rs`.

1. **Appartenance.** Une masse-test est « dans » un système retenu si sa distance au barycentre est ≤ `R_out`
   (1,25 `R_PB`, Amendement 2 point 1) et si le bit du système est posé dans `retention.mask`.
2. **Candidats.** Dans ce cas, la sphère du barycentre est ignorée. Chaque membre (planète en tête, puis les lunes)
   devient un candidat de contact « corps virtuel » :
   - indice : `n_massive` + rang dans la liste plate des membres de `PbConfig::systems` (ordre des systèmes, puis des
     orbites) ;
   - position et vitesse : `r_B(t) + ρ(t)`, lues dans l'anneau global et dans l'anneau annexe du membre ;
   - rayon et GM : ceux du membre.
3. **Critère.** Contact si `|x − r_membre| ≤ R_membre + R_particule`, détecté au début du sous-pas ou au premier
   franchissement vers l'intérieur, par le même mécanisme `first_crossing` que pour les corps massifs.
4. **Pas.** Le limiteur reste `member_encounter_limit_s` (Amendement 2, point 2). Pas d'entrée de Roche sur les membres
   au lot 1d. *Levée par l'[Amendement 6](#amendement-6-2026-12-02-lot-1f--retrait-dun-membre-visée-dun-membre-contact-sur-lellipsoïde), point I.*
5. **Hors zone retenue, rien ne change** : le barycentre a le rayon de la planète et correspond au local de la planète.
6. **Monde.** Un indice ≥ `n_massive` correspond à `Local::Member { system, member }`. Le codec accepte des corps
   référencés jusqu'à `n` + nombre de membres vivants.
7. **Limite.** La visée automatique (`frame: aimed`) sur une lune ne voit pas les membres : suivi pour 1e/1f.

Justification : cohérence avec la règle P-B (§ 5, Amendement 2). Une masse-test proche d'un système voit les membres et
non le barycentre ; elle a donc les mêmes membres comme candidats de contact.

**B. Événement massif sur un membre au lot 1d : expédient transitoire.** Le système est d'abord dissous (repli en un
bloc, § 4) à `t_e`, puis l'édition est appliquée au bloc. La dissolution n'est pas journalisée séparément. Le code porte
le marqueur `// expédient lot 1d, à remplacer en 1e` (`crates/world/src/region/nbody.rs`). Le chemin définitif du § 4
(« Événement utilisateur sur un membre » : coupe dure, barycentre recalculé, système conservé) relève des lots 1e et 1f
(événements sur les lunes).

**Conséquences.**
- **Plus facile** : le tir visé sur Jupiter aboutit ; un contact avec une lune est attribué au bon local, avec le même
  détecteur que pour les corps massifs.
- **Limites connues, à lever en 1e/1f** :
  - visée automatique sur un membre (`frame: aimed`) : les membres ne sont pas des cibles ;
  - entrée de Roche sur les membres : non détectée, seul le contact au rayon l'est (*levée par
    l'[Amendement 6](#amendement-6-2026-12-02-lot-1f--retrait-dun-membre-visée-dun-membre-contact-sur-lellipsoïde), point I*) ;
  - journalisation de la dissolution de l'expédient B : absente (confirmé en revue). Après un événement sur un membre,
    le journal ne montre ni survenue `HierarchyBreak`, ni événement `dissolve-subsystem`, ni notification EF-45. Le
    système reste dissous jusqu'à `Cancel`, `Rewind` ou la reformation de l'[Amendement 4](#amendement-4-2026-12-01-lot-1d--reformation-dun-système-à-la-naissance-dune-région-n-corps),
    avec le coût du bloc (risque 2 ci-dessus) ;
  - CA-134 (a), notification d'une lune rendue non liée par un événement : ne peut pas passer par ce chemin avant le
    lot 1e, **reporté au lot 1e**. Pour le cas (b) (lune juste sous le seuil), l'expédient dissout le système pour rien,
    avec le coût du bloc.
- **Suivi** : retrait du marqueur et de l'expédient au lot 1e, vérifié en revue.

## Amendement 4 (2026-12-01, lot 1d) : reformation d'un système à la naissance d'une région N-corps

Le statut de l'ADR est inchangé. Décision de l'orchestrateur après la revue du lot 1d, sur un cas que le § 4 ne couvrait
pas. Implémentation : `crates/world/src/world_fidelity.rs` (lignes 334 à 446 à la date de l'amendement).

**Règle.**
- **Une région qui continue ne reforme jamais un système** : le § 4 (« pas de reformation, seuls `Cancel` et `Rewind`
  le rétablissent ») est inchangé pour elle.
- **Seule une région qui naît** (passage Analytique ou Figé vers N-corps, ADR-0013) peut reformer un système dissous,
  à trois conditions, toutes requises :
  1. le système existe dans le jeu de données, et sa planète et toutes ses lunes sont présentes dans le magasin et massives ;
  2. les GM et rayons du magasin (planète et lunes) égalent, bit à bit, ceux du jeu de données ;
  3. aucun critère de rupture de hiérarchie n'est vrai à `t_e`, contrôlé par le même `first_break` que la région en
     cours.

  Sinon, les membres naissent en un bloc dans le global, comme après une dissolution.

**Justification (revue).**
- **Rejeu identique** : la reformation ne dépend que de l'état du magasin à `t_e` et du journal (D1 à D7).
- **Le blocage par une édition de GM ou de rayon est nécessaire** : `build_subsystems` lit les GM de `SystemDef` et non
  du magasin. Sans la condition 2, il annulerait une édition en silence.
- **Hiérarchie cohérente** : le même critère `first_break` garantit qu'un système reformé ne serait pas dissous de
  nouveau au premier pas.

**Conséquences.**
- Un système dissous par l'expédient de l'Amendement 3 (point B) peut se reformer après un aller-retour de fidélité,
  si l'édition n'a changé ni GM ni rayon. Sinon il reste dissous.
- La reformation n'a pas d'événement propre au journal : elle est décidée à la construction de la région
  (`formed_systems`), donc recalculée au rejeu.

## Amendement 5 (2026-12-02, lot 1e) : événement sur un membre, hiérarchie à `t_e`, temps de lumière

Le statut de l'ADR est inchangé. Décisions de l'orchestrateur, après la revue du lot 1e (`reviewer`, `astrophysicist`).
Physique : [lunes-et-aplatissement.md § 6 et § 6.1](../physics/lunes-et-aplatissement.md),
[ombres-eclipses.md § 2](../physics/ombres-eclipses.md#2-temps-de-lumière-ef-04b-3).

**A. Événement utilisateur sur un membre : chemin définitif du § 4.** L'expédient de l'Amendement 3 (point B) est retiré,
avec son marqueur. Un changement de GM, de rayon ou d'état d'une planète ou d'une lune d'un système vivant fait une
coupe dure à `t_e`. Le système est ensuite reconstruit sur les états absolus des membres : GM du système = somme
ordonnée, barycentre = moyennes pondérées. Les constantes de figure et la table P-B suivent le `μ_P` courant. Le système
reste vivant tant qu'il est lié.
- **Exception, jusqu'au lot 1f** : le retrait d'un membre (EF-20) replie encore son système en un bloc à `t_e`, sans
  survenue au journal. *Levée par l'[Amendement 6](#amendement-6-2026-12-02-lot-1f--retrait-dun-membre-visée-dun-membre-contact-sur-lellipsoïde), point A.*

**B. Hiérarchie contrôlée à `t_e`.** Après tout événement massif, les critères de rupture du § 4 sont évalués à `t_e`
sur l'état d'après l'événement, pour tous les systèmes vivants : édition d'un membre, corps créé ou déplacé dans la
sphère d'intrusion (`R_H` ; `lunes-et-aplatissement.md` § 6.0 si la planète n'est pas liée à l'étoile ou sans étoile, 2026-12-29), GM du Soleil. Avant, ils l'étaient seulement en fin de pas. Une rupture passe par `HierarchyBreak` puis
`dissolve-subsystem`, datée de `t_e`, journalisée ; c'est la source de la notification EF-45 (CA-134 (a)).

**C. Temps de lumière dans la vue de publication (QO-2, § 7).**
- **Interface** : `pandora_world::light_time`, avec `PublishView::retarded_positions_into`.
- **Calcul** : τ₀ = |x − r(t)|/c, puis deux applications du point fixe ; l'erreur vaut au plus (v/c)³·τ (TOL-71).
- **Repères** : le récepteur et la caméra sont géométriques à `t`, seul l'éclairement est retardé.
- **Contrat de lecture** : sans verrou et sans allocation en régime établi.
- **Hors domaine**, la lecture rend une erreur, jamais une valeur approchée :
  - instant retardé antérieur à `earliest_readable_tdb_s` ;
  - objet pas encore créé à l'instant retardé.
- **Repli** : il appartient au rendu (lot 2e).

**Conséquences.**
- CA-134 (b) : un système encore lié n'est plus dissous pour rien. Le coût en un bloc ne survient plus que pour une
  vraie rupture ou pour un retrait.
- Suivi au lot 1f : chemin définitif du retrait d'un membre, visée d'un membre, entrées de Roche sur les membres.

## Amendement 6 (2026-12-02, lot 1f) : retrait d'un membre, visée d'un membre, contact sur l'ellipsoïde

Le statut de l'ADR est inchangé. Décisions de l'orchestrateur pour le lot 1f d'E1.2, après la revue de l'astrophysicist.
Physique : [lunes-et-aplatissement.md § 6, § 6.1 et § 10](../physics/lunes-et-aplatissement.md),
[modele-dynamique.md, « Tir visé sur une planète aplatie ou sur une lune »](../physics/modele-dynamique.md#tir-visé-sur-une-planète-aplatie-ou-sur-une-lune-lot-1f-de12-2026-12-02).
Implémentation : `b8f5586` (retrait), `344fb78` et `ca58307` (ellipsoïde, visée). Écrit au commit `b808b3c`, complété
après les passes 2 à 4 du lot : points D à J, commits `e380a9d` à `bfe1dc5`. Passe 5 (points D, G, I) : commits
`fd03970` à `283e312`.

**A. Retrait d'une lune (EF-20) : chemin définitif du § 4.** L'exception de l'Amendement 5 (point A) est levée.
- **Le système reste vivant tant qu'il garde au moins une lune.** Les membres restants gardent leurs états absolus ; GM
  du système et barycentre sont recalculés comme pour une édition (Amendement 5, point A), la lune retirée comptant pour
  un GM nul. Elle sort des membres, des orbites P-B et du modèle de force.
- **Rangs d'origine.** `Live::ranks` porte le rang d'origine (ordre de `SystemDef`) de chaque membre restant. La figure
  propre s'indexe par ce rang (`SystemDef::model_for_ranks`), jamais par la position ; les indices locaux
  (`Local::Member`) sont recalés sur les positions restantes.
- **Hachage D7 et codec.** `Live::ranks` n'y entre que s'il n'est pas l'identité : les octets d'un monde sans retrait sont
  inchangés. Le hachage le prend système par système. Le codec v2 (lot 1g) écrit les rangs de tous les systèmes vivants,
  identité comprise : la lecture rend les mêmes rangs, donc le même hachage (point E).
- Puis contrôle des déclencheurs à `t_e` (Amendement 5, point B). Un retrait ne fait que réduire `μ_S`, donc `R_H`.

**B. Planète ou dernière lune retirée : repli journalisé.** Le système est replié en un bloc à `t_e`, **avant** le
retrait. Un événement de simulation `dissolve-subsystem` est journalisé à `t_e`, charge `{system, motif, member}` :
- `motif` : `planet-removed` ou `last-moon-removed`. Deux motifs distincts, car le message EF-45 diffère ;
- `member` : l'objet du membre en cause (la dernière lune retirée), ou `null` (planète retirée, intrusion) ;
- nom de clé `member` et non « moon » : ENF-25 interdit ce littéral dans `crates/world/src`.

Au rejeu, l'événement trouve le système déjà replié par le retrait du même instant ; il est appliqué sans effet, et reste
la trace de la dissolution (source d'EF-45). Ce point remplace « sans survenue au journal » de l'Amendement 5 (point A)
et lève la limite « journalisation absente » de l'Amendement 3 (point B) pour le retrait.

**C. Visée d'un membre (EF-23).** Les membres (lunes et planète) sont des cibles du tir visé. Le bac à sable de visée
(`AimModel`) porte les mêmes termes que la production : zonal du global, et, pour chaque système vivant ou dissous, la loi
de force du bloc (figure propre, 1PN planète–lune) avec le GM courant de la planète, plus le zonal J2/J4 de la planète.
Le bac à sable n'a pas de sous-système : les systèmes vivants y sont présentés en bloc (même loi que la dissolution,
`TOL-68`). Le point de départ sur une cible aplatie est posé sur l'ellipsoïde (rayon `r_e(n̂)`). Mesures CA-107 (Titan,
Io) et CA-113 : voir modele-dynamique.md. Lève la limite 7 de l'Amendement 3 (point A).

**D. Contact sur l'ellipsoïde de révolution (D104, EF-24).**
- **Masses-tests contre les planètes à système** (Jupiter, Saturne, Uranus, Neptune ; Pluton reste une sphère) : contact
  si la distance signée de leur centre à l'ellipsoïde (`a`, `c` de `pck00011`, axe = pôle IAU du zonal), calculée par la
  méthode d'Eberly (`TOL-78` (b)), est ≤ `R_p`. La forme suit le rayon courant de la planète et existe quel que soit l'état
  du système (membre 0 d'un système vivant, ou corps du global après dissolution).
- **Arrêt de la recherche de l'instant** : `CrossingTolerance::SURFACE` (largeur 10⁻⁸ s ou profondeur ≤ 4 × 10⁻¹⁰ du
  rayon), constante dérivée de `TOL-78` (a), pas une tolérance de plus.
- **Contact massif–massif sur l'ellipsoïde, livré** (`b0423c6`) : même critère pour un corps massif du global contre une
  planète aplatie du global, donc hors systèmes vivants (dont la planète est le membre 0) et après dissolution. Le
  **garde-fou** qui refusait un projectile massif visé sur une planète aplatie (`event-aim-failed` ; 64 s d'écart au pôle
  de Saturne à 60 km/s avec le contact sphérique) **est levé** : le tir massif est accepté.
- **Limiteur de rencontre des corps massifs** (`8db41cc`, passe 5) : pour une planète aplatie du global, il prend le plus
  grand du rayon et du rayon équatorial (`Integrator::set_equatorial_radii`, posé par la région depuis les formes du
  global). Tir au pôle : |implicite − 1| = 3,5 × 10⁻¹⁰, pour `TOL-78` (a) = 10⁻⁹.
- **Contacts internes à un système** : livrés, voir point F. **Forme de la planète** : voir point H.

**E. Format.** *Remplacé au lot 1g* : codec `nbody-ias15` v2, voir l'[amendement du 2026-12-03 d'ADR-0027](0027-partie-instantanee-etat-complet.md#amendement-2026-12-03-lot-1g-de12--conteneur-v2-codec-nbody-ias15-v2-champ-zonal-stocké-budget-de-rejeu).
Les rangs d'origine y sont écrits pour tous les systèmes vivants et le primaire de Roche y est un indice local typé (le
bit 62 du lot 1f n'existe plus).

**F. Contacts internes à un système (CA-113, EF-24)** (`a483088`, `52a3723`, `bc53fd1`).
- **Détection** sur le polynôme d'un pas naturel du sous-système :
  - planète–lune : distance signée du centre de la lune à l'ellipsoïde de la planète (point D, pôle à l'instant) ≤
    `R_lune` ; une planète sans ellipsoïde (Pluton) est une sphère ;
  - lune–lune : sphères, `|r_1 − r_2| ≤ R_1 + R_2`.
- **Limiteur de rencontre du sous-système** : le pas est borné à la moitié de l'espace restant jusqu'à la surface ; sans
  lui un pas enjambe la planète. Sans paire en approche, aucune borne : pas inchangés bit à bit.
- **Arrêt** du sous-système au contact ; le contact est effacé par toute reprise ou coupe dure.
- **Monde** : `Occurrence::Contact` avec des indices `Local::Member`. Fusion par `impact`, puis `apply_member_edits`
  (chemin du point A) : le membre le plus massif survit ; GM, position et vitesse du centre de masse conservés (tests
  `570f2b8`). Si la fusion laisse le système sans lune, la dissolution est journalisée avec le motif `last-moon-removed`
  (point B).
- **CA-113 bouclé** : Titan lancée sur Saturne touche l'ellipsoïde. L'instant concorde avec un oracle indépendant
  (`tools/physics-lab/e12_1f_ca113_oracle.py`, RK4) à 1,05 × 10⁻⁷ s, pour `TOL-24` de 10 s (`d21a085`,
  [validation.md](../physics/validation.md)). Contact et fusion Io–Europe en sphères : `437981a`.

**G. Couverture naturelle avant la coupe** (`447ffbb`, `f2635d1`). Quand un contact est en attente à `t_c`, les
sous-systèmes sont d'abord couverts par pas naturels, bornés par le limiteur, jusqu'à `t_c` (point fixe) : un contact
interne plus précoce devient le contact en attente, et `examined_until` est ramené à lui. Puis la résolution reprend au
début du pas naturel qui contient `t_c` et le **recoupe** à `t_c` : ce pas n'est pas refait en entier, il n'existe que
sous sa forme coupée.
- **Entrées de Roche** (passe 5) : celles des pas de couverture sont relevées (`fd03970`) ; celles du pas coupé à `t_c`
  sont relevées sur le polynôme coupé, sans effet dynamique, car la coupe est fixée par l'historique (`283e312`, M1b).
- **Contacts** : le balayage de contact reste réservé aux pas naturels ; aucun pas coupé n'est balayé pour le contact (D7).

**H. Forme de la planète** (`e380a9d`). Les demi-axes sont mis à l'échelle de `R_courant / R_données` (inchangés bit à bit
si le rayon est celui des données). Après `LastMoonRemoved`, la planète est retrouvée comme corps du global par son corps
aplati du champ zonal (pôle, `R_ref`, J2). Pas de registre persistant des formes, donc codec et hachages D7 inchangés :
choix de l'orchestrateur.

**I. Limite de Roche sur les membres (EF-29b)** (`6adacdb`). Lève la limite 4 de l'Amendement 3 (point A).
- Paires planète–lune relevées sur les pas naturels du sous-système ; masses-tests face aux membres, vus comme corps
  virtuels (franchissement et examen à l'instant).
- `PendingEntry` indexe des `Local` typés, remappés à la dissolution et à l'édition de membres (point A).
- **Édition d'un membre** (`fb852f4`, passe 5) : seules les entrées dont un membre édité est partie sont retirées ; les
  autres sont gardées. Les masses-tests face aux membres édités sont réexaminées à `t_e` (R-2 b), membres vus comme corps
  virtuels. `MassiveApplied::changed_member_ranks` porte les membres édités ; `arm_tidal_check` et `tidal_entries_at`
  acceptent les indices virtuels.
- **Garde-fou** (`f210adb`) : un examen différé exécuté sur un état commun périmé de plus de 1 ms
  (`ARMED_TIME_TOLERANCE_S`) est refusé. Aucun chemin actuel n'y mène.
- Codec : point E.

**J. Rechargement avec une masse-test dans la couronne** (`bfe1dc5`). Après restauration, une masse-test encore à rejouer
est un événement en attente : `sweep_to` couvre alors le bloc par les sous-systèmes. Avant, la masse-test lisait l'anneau
annexe au-delà de sa fin.

**Conséquences.**
- **Plus facile** : retirer une lune ne coûte plus le bloc ; chaque dissolution par retrait ou par fusion est au journal
  et notifiée ; une lune peut être visée, avec la même loi de force qu'en production ; le contact d'un météore, massif ou
  non, sur Saturne a lieu à la surface réelle (au lieu de 64,5 s trop tôt au pôle) ; une lune peut tomber sur sa planète
  ou sur une autre lune (CA-113 complet).
- **Plus difficile** : la lecture
  de la figure par rang et le remappage des `Local` (contacts, Roche) sont des invariants de plus à tenir dans le
  sous-système, le bloc et le bac à sable.
- **Limites connues** :
  - la Terre et Mars restent des sphères de rayon moyen (écart de surface ≤ 14,3 km, erreur de modèle publiée § 10) ;
  - deux événements au même instant, dont un retrait de membre après l'armement d'un examen de Roche virtuel (point I) :
    non gérés ;
  - série d'Io d'un an (CA-107) : à jouer une fois avant la clôture d'E1.2 (condition de l'astrophysicist) ; le test
    existe, ignoré par défaut (`17ec498`).

## Amendement 7 (2026-12-18, lot 4b) : GM du barycentre dans le global

Le banc 4b a mesuré le Soleil à 3,04 km de Horizons à + 10 ans (`TOL-06`, 3 km), contre 0,39 km en E1.1. Cause :
le global portait `μ_S`, la somme des GM simulés, et perdait les lunes non simulées. Pour Saturne, Japet, Hypérion et
Phœbé manquent, soit −3,2 × 10⁻⁶ du système. Décision (orchestrateur, sur la revue de l'astrophysicist ;
`lunes-et-aplatissement.md` § 4.2) :

- le point du global porte le GM système de DE440 ;
- le résidu `δ_B = GM_k − μ_S` est tenu à part. Les masses-tests le voient au barycentre sous `R_PB`, et il est
  abandonné à la dissolution (`TOL-69` amendé) ;
- la dynamique interne des sous-systèmes ne change pas.

Simuler Japet (option B) toucherait D112 : suivi, décision de l'owner.
