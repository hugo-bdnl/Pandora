# Suivis et reports

_Une ligne par point. L'orchestrateur retire la ligne quand le point est clos. Tenu à jour avec `STATUS.md`._

## Par lot à venir
- **Cadrage, puis E3** : carte (souhait owner, D196) et peuplement de la galaxie, voir `docs/00-cadrage/notes-carte-et-galaxie.md`.
- Lot 4d : anneau F de Saturne non dessiné (la matière s'arrête à 136 780 km) ; il lui faut sa zone et ses paramètres sourcés. Bords en escalier (limbe, anneaux, ombre du globe, pointillé d'un pixel sur l'horizon vu du sol) et luminosité anneaux / globe non validée au-delà de 6° de phase.
- Lot 4d : calottes sud non cartographiées de Pluton et Charon grises et lisses, frontière franche très visible ; neige d'hiver figée sur la texture de la Terre.
- Lot 4d : les scènes figées `measurements/4d/scenes/` ne sont reliées au monde du produit par aucun test (`gen/` hors workspace) : une régression d'orientation ou de temps de lumière resterait verte. Test côté `pandora-app` à ajouter (`ca60_t0`, `c_io_shadow`).
- Lot 4d : TOL-76 ne voit pas un changement de `T_aer` (même constante des deux côtés) ; `e12_4d_image_diff` le voit à +0,03 par la seule fraction de pixels (marge 7).
- Recette : imposer `PANDORA_REQUIRE_TEXTURES=1`, sinon les tests d'image passent au vert sans textures (D48).
- Lot 3d : « Simulation en retard » ne signale un retard qu'à la borne de 2076 ; sous la borne, une physique qui ne suit pas la vitesse demandée n'est pas signalée (défaut antérieur : `clamped` n'a jamais mesuré un retard). À brancher sur un vrai écart publié / voulu, sans clignotement.
- Lot 3d : le monde en retard à la borne est testé par fonction pure et par lecture d'image, pas par un hôte réellement débordé (40 s de test, abandonné).
- Lot 3c : glisser commencé sur un libellé gardé par l'interface ; libellés en retard d'une image à la bascule réel / agrandi ; test M5 (rang des boutons) non rouge avec des ids de rang.
- Exposition (2026-12-16) : une surface étendue pesant moins de 48 échantillons pondérés (ex. 1 % d'un écran 1080p sous 0,09 cd/m²) reste à la sensibilité maximale ; marge face au Soleil ponctuel réduite à 1,6 en 640 x 480 ; face nuit de la Terre testée à une seule longitude.
- Lot 3e : `load_coverage` relit 386 Mo de textures au démarrage pour un seul petit mip (0,11 s cache chaud, froid non mesuré) : lire l'en-tête et le niveau utile. Coût de l'étiquette 0,09 ms pour un corps plein écran (build de test), à remesurer en 4c.
- Lot 3b : une planète ou un corps absorbé ou retiré s'affiche encore « #id » (ligne « n'est plus retenue par », `impact_report/model.rs:39`) ; élargir la table `MoonNames` à tous les corps des données.
- Lot 2e → 4a : `ProductSource::light_time` et la ligne `light_time` de `shell::redraw` sans test (fenêtre et GPU requis) ; les débrancher resterait muet. À couvrir par la recette.
- Lot 2e : pré-filtre des ombres, borne de vitesse de l'image × 1,5 ; un corps qui accélère de plus de 50 % pendant `tau` peut perdre son ombre (rare, documenté dans `shadows/light_time.rs`).
- Test instable : `timestamps_alignment gpu_samples_describe_their_own_frame` (frame légère 2,18 ms pour un seuil de 2 ms, barrière du lot 2d, 2026-12-15 ; seul : 6/6) ; seuil absolu à remplacer par un rapport lourde/légère (`render-dev`).
- Audit 1-4 (R0) : refus « eps massif 1e-60 » et `n2` mesurés à 9,7 à 10,2 s et 8,0 à 8,4 s (contre 4,8 à 5,9 s dans ADR-0027) ; garde-fous de test passés à 15 s. Remesurer à poste au repos avant et après `cb919a0` (2c), puis recalibrer le budget de 25 M ou amender ADR-0027.
- Audit 1-4 (hors lot) : avec des sous-systèmes vivants, P-B plafonne l'état à 64 corps (`pb.rs:176`) ; `process_dissolve` propage l'erreur sans restaurer : une dissolution franchissant 64 corps ferait échouer l'avance au lieu d'ignorer l'événement. À tracer (`physics-dev`).
- Audit 1-4 (hors lot) : les refus au plafond P-B passent encore par `capture` puis `restore_snapshot` ; exposer le plafond effectif via le propagateur.
- Build : `target/` à 76 Go (1 622 binaires de test, jusqu'à 12 variantes chacun) ; regrouper les tests d'intégration en un binaire par crate (`solution-architect`, `qa-engineer`). D'ici là, `cargo clean` périodique.
- Audit 2026-12-08 (5 et omis) : écriture atomique dupliquée (`write.rs`, `save/container.rs`) ; `EventLog` en O(n) par accès ; `FileFlow::after` ferme sur tout `Rejected` ; chemins `C:\Users\<prénom>` dans des fichiers versionnés.
- Atmosphère ellipsoïdale (2026-12-15) → 4c : passe `atmosphere` au limbe à 400 km 2,42 → 2,63 ms sur RX 6700 (3 passes) ; l'indicatif de 1,2 ms de `budget-performance.md` § 2.2 date de la cible web, le § 2.5 natif ne fixe rien : y inscrire un sous-budget. `markers::is_occluded` n'applique pas la borne 0,99 × distance du mode agrandi (`BodyShape::drawn_equatorial_m`).
- CA-99 → lot 2a (déjà fusionné) : assombrissement centre-bord Pierce & Slaughter 1977 (0,29462 / 0,98032 / −0,27494) à reporter dans `photometry.rs:61`, `shadow.part.wgsl` (`SH_A*`, `SH_TOTAL` 0,405350), `sphere.wgsl:202`, tests `shadows/disc.rs:267` et `shadows/tests.rs:394` ; rejouer TOL-70 et TOL-76 (`render-dev`).
- CA-99 → 4b : TOL-64 marge 1,04 seulement aux contacts U2/U3 (écart transverse) ; Callisto contrôlée en 2037 (banc jusqu'au 2037-06-14).
- Lot 0c : grille des sous-systèmes en JSON (83 Mo, ~40 Mo compressés dans l'historique) ; fusion et ids tranchés au lot 1a (fusion au chargement, planètes 5 à 10, lunes 14 à 25).
- Lot 1a → 1c/1d : bloc de 26 corps mesuré ×60 à ×92 (0,57 an/s) contre ×36 annoncé par ADR-0029 : expliquer l'écart à B0-6 ; Analytique refusé tant qu'une lune est dans le bloc (primaire d'un membre, physique § 8 ; `p5d_fidelity` c2/c3/c6/c7, `q5`, `p5d_host a_level_change` sur E1.1 en attendant).
- Lot 1a → 1d (M2) : `dt_max` D61 des masses-tests jusqu'à 1 350 s après un événement massif (terme du primaire appliqué aux lunes) ; exclure les membres via `Local::Member` ; réactiver `e12_1a_dt_max` `the_26_body_dt_max_stays_at_or_above_4_days_over_2026`.
- Lot 1a : `p5b_world t12` cas « GM de Jupiter ×2 » sur E1.1 (Io sous Roche, cascade de conséquences) ; `p5d_host` horloge après massif bornée par ADR-0022 à 26 corps (grille de `dt_max`, lié à M2).
- Tests instables (hors lot 1a) : `the_clock_stays_frozen_during_a_long_cancel` 1/15 (fenêtre entre reprise d'horloge et `Progress(1.0)`, course hôte non écartée) ; `d94_host_prefetch`, `d93_save_load_hash` et `p5a_event_journal p15b` sensibles à la charge à 26 corps (exécutés seuls).
- Lot 3f : avertissement « Limite de Roche franchie : rupture par marée non simulée » trompeur pour un météore de 10 m (déjà en E1.1, règle R-4 d'`impacts.md`) : formulation ou seuil à revoir (`astrophysicist`).
- Lot 3g : `d94_host_view` (images périmées) sensible à la charge ; seul échec de la barrière du lot 0 d'E2.1 (2026-12-23, 2684/2685, 20 images périmées sur 233), passe seul ; déplacé au niveau lent, exécuté seul (`d2731cc`). Non comparé sous charge au code d'avant.
- Lot 3h (barrière 2026-12-17, machine chargée, 28 min) : `r2_exposure::the_tone_curve_keeps_the_chromaticity_of_unclipped_pixels` a échoué à la création du graphe (tampon GPU `exposure-histogram` invalide, ressource GPU sous charge) ; `u4_demo_plays_without_intervention`, `d94_host_prefetch` (3) et `d94_host_view` aussi ; les 6 passent seuls.
- Lot 1g : budget de rejeu 25 M (refus hostile 6,7 s au repos, ~9,7 s sous charge, borne 10 s du chien de garde U4f) ; marge sur le pire bloc légitime 1,6 à 26 corps, 1,0 à 36 ; piste R29 « enregistrer à frontière de bloc » ; borne de 10 s à inscrire ou non dans EF-31b (`product-owner`).
- Lot 1g : `ca143` scénarios cite `89ba96c` ; le harnais classe le refus par budget sous `sim-invalid`.
- Lot 1b → 1c/1d : J2 des géantes sur les masses-tests en `w_app` (bloc transitoire), passer au poids P-B ; cumul P-B + zonal refusé en attendant.
- Lot 1c → 1d : `testmass/pb.rs` garde `PoleModel` (sans nutation de Jupiter), passer à `IauPole` avec le P-B de production ; brancher `drop_ring_before` des sous-systèmes sur le plus ancien consommateur ; reprendre l'ordre de `Montage::advance_to` ; figer l'ordre des membres d'Uranus (Miranda dernière) ; vraie preuve du sens unique au niveau `NBodyRegion` ; débit à mesurer au niveau monde (sim : 2,8 an/s à 1 fil) ; origine de grille constante requise par les lectures de `TideField`.
- Lot 1c → 1d (astrophysicist) : Miranda dégradée (17,07 km à 10 ans contre 12,07 au B0), ablation pôle/1PN/forçage ; Jupiter : barycentre forcé à 1, 3, 10 ans pour distinguer √t de t (TOL-79) ; Obéron : voir lot 4f.
- Lot 1f : ΔJ_n des lunes repliées appliqués sous leur orbite (r < a_f) : Titan touche Saturne 1,43 s trop tôt (sous TOL-24) ; couper les ΔJ_n pour r < 2 a_f (`physics-dev`, avis astrophysicist).
- Lot 1f : Roche lune–lune non relevée (Miranda face à Ariel, Umbriel, Titania, Obéron éligible par R-1, rapports 0,018 à 0,049).
- Lot 1f : Terre et Mars sans forme de collision (sphère moyenne, 14,3 et 13,3 km au pôle) ni J2 dans le bac à sable de visée.
- Lot 1f : examens armés non remappés lors d'une dissolution hors événement massif (rupture de hiérarchie) ; retrait de lune et dissolution au même instant sans test dédié (m-c).
- Lot 1f : M1, m-a et m-b corrigés sans test rouge (défensifs) ; cas « deux contacts internes de deux systèmes » et pas non dépisté dépassant l'anneau sans test.
- Lot 1f → 3b : notification CA-135 de collision d'une lune et EF-45 (`dissolve-subsystem {system, motif, member}`, motifs `planet-removed`, `last-moon-removed`).
- Lot 1e : preuve « 0 allocation » de la lecture retardée affaiblie (tampon stable seulement, CA-03 interdit un `GlobalAlloc` maison) ; `solution-architect` à saisir pour `stats_alloc` (MIT, dev) au catalogue D30 et à `workspace_graph`.
- Lot 1e → 3b : CA-134 (a) de bout en bout (≤ 1 s réelle via l'hôte, notification visible).
- Lot 1d : rejet de pas pendant la coupe de couverture (`step_to`) sans test dédié ; règle `t_c` appliquée, test unitaire forçant `dt_new < 0,25 dt` à écrire dans `pandora-sim`.
- Lot 1d : `BlockIntegrator` (B0-3) sans champ zonal des planètes telluriques (1,4e-9 m/s² sur la Lune) ; sans effet sur TOL-68 (b).
- Lot 2b → 2c (astrophysicist) : écrire le seuil TOL-70 (b) en 1/θ☉ au-delà de 9,5 au (D122) et le vérifier sur les ombres d'Uranus, Neptune et Pluton.
- Lot 2b → 2c : forme du rendu par table (`shape.rs`, clé « saturn ») ; passer a et c par `BodyDraw` depuis la forme de la simulation ; point Terre–Lune avec Terre ellipsoïdale à ajouter à TOL-70 (a).
- Lot 2b → 4c : coût des ombres à remesurer au repos (scène verdict 2a à 2,38 ms indicatif, pire cas 2b +0,78 ms) ; texture de Saturne sans convention documentée (latitude planétocentrique retenue, NON VÉRIFIÉ).
- Lot 1a → ADR-0020 : amendement daté pour `DerivedInput::SourceValue` (`solution-architect`).

- U2 (ui-dev) : clés i18n P4, P5a et P7 à enregistrer ; notice des dates refusées avant 1972 ; `Rewind` vers
  ]date présentée ; instant du monde] ; panneau d'objet vide une image sous verrou ; `world-out-of-range` avec la borne
  UTC ; clic sur marqueur (CA-65) ; `non_gravitational` non affiché (EF-44) ; libellé d'époque depuis `SourceState`.
- CA-80 : coût réel des masses-tests, 13 perturbateurs manquants (≥ 1,2 an/s), `time.rs:377` borne l'instant présenté.

- P5d / U2 : masse < 1 kg acceptée à `submit`, ignorée à `apply` (la validation ne lit pas le monde) : à signaler
  dans l'interface.
- P5c ou P6 (revue P5b) : T14 de bout en bout au niveau monde (0, −1, NaN, 2 × 10³³ kg, dernier massif, avec
  `state_hash`) ; dédoublonner `plan.removed` (`world_massive.rs:285`) ; T1 suppose une règle à 32 j (l'affirmer) ;
  T11 à 1/2/3/6 fragments contre 1/2/4/7 dans la spec.
- astrophysicist : Lune × 300 mesurée à 0,049 m par T16 contre 1,5 m au § 6.3 ; règle `dt_max` non mesurée pour une
  masse-test proche d'une paire lourde (forçage en d⁻⁴) ; trop prudente au-delà de e ≈ 0,9.

- Revue P5c : message « sous ~0,08 M☉, ce ne serait pas une étoile » non émis (seuil non vérifié dans etoiles.md,
  astrophysicist) ; rayon dérivé après changement de masse : origine et source non consultables par la provenance
  (ADR-0012 contre ENF-24 / EF-44, solution-architect avant U2) ; L et T d'une étoile à rayon ou densité constante
  suivent la relation (etoiles.md muet) ; L, T du Soleil à fournir par `data/bodies/` (`SUN_HORIZONS_ID` dans le
  code) ; `PropertySpec` de luminosité et température absents de la catégorie `star`.
- U3 : clés i18n `event-warning-star-mass-range` et motif de provenance « hors domaine ».

- Revue P5d : test de restauration S1 à 10⁴ masses-tests (60 aujourd'hui) ; restauration partielle si un `restore`
  sur le vivant échoue après `can_restore` (`time_travel.rs:191`) ; saut `TOL-41` non mesuré sur le jeu complet
  (comètes) et orbites non liées vérifiées à une seule date ; `earliest_bits` non rafraîchi après un rejeu ;
  `Cancel` / `Rewind` par l'hôte à travers un changement de niveau non testés ; chemin `refresh` du cache de secours
  non exercé par le test d'hôte ; `nbody_region` (`world_fidelity.rs`) duplique `solar_nbody_region` : à factoriser ;
  monde à plusieurs régions : image déclarée exacte avec objets omis avant `t_e` (comme le N-corps hors anneau).
- U2 / U3 (P5d) : clés i18n `world-fidelity-*` (8), `event-warning-fidelity-not-modelled`,
  `event-report-set-fidelity`, `world-event-before-present`, `world-replay-stopped` à enregistrer ; clés pour
  `EventApplied` et `Progress` ; `Submit` daté juste devant la date présentée refusable en marche ; question owner :
  proposer `set-fidelity` sur la région solaire réelle (recommandation architecte : oui, avec avertissement).

- Revue vague 4 : tir visé non mesuré avec masses-tests dans la scène (`dt_max` de production) ; tir d'un an à
  19,6 ms, recalculé à chaque rejeu ; `bodies_removed` sans test unitaire dans `sim` ; entrée de Roche massive au-delà
  du temps validé non vue en échec ; plusieurs régions non testées.
- U3 (owner) : un `tidal-warning` par révolution sous la limite de Roche (439 par an dans h6) : limiter ou regrouper à
  l'affichage ? Clés i18n `tidal-distance`, `event-aim-failed`, `event-aim-unavailable` à enregistrer.
- astrophysicist : consigner dans impacts.md (R-2) que l'instant initial compte comme une création (décision
  orchestrateur, revue P6e2).
- Revues P6c1, P6c2 : `advance_to` sans survenue à 6,9 µs contre 0,1 µs avant P6 (balayage des 10⁴ particules par
  `contacts()` ; index des particules gelées à écrire) ; `earliest_contact` + 52 % sur le pas massif seul ; mémoire en
  octets d'une longue avance non mesurée (blocs retenus : 3) ; remise en état non testée pour un échec dans
  `rewind_to` ni à plusieurs régions ; `dt_max` (D61) après fusion non vérifié ; restauration d'un snapshot pris en
  milieu de bloc après un événement de masse-test (`nbody.rs:526`) ; `p9b`, `p9c` de `p5a_boundaries` sans lecture du
  contact ; tests P6c2 et P6e1 non vus en échec avant le code ; `seq` des impacts monotone, non rejoué à l'identique.
- astrophysicist : Domingos et al. 2006 (stabilité des satellites) cité de seconde main dans
  evenements-corps-massifs.md § 5.5.
- Q3 (revue P6b) : surcoût de débit de la détection, + 4 à 7 % à 6 fils, hors bande ± 5 % (`measurements/p6/
  p6b-throughput.md`), à mesurer en release ; deux minima de distance contre le même corps dans un sous-pas : le plus
  étroit peut être manqué (jugé improbable, non garanti) ; `propagate_particle` ≈ 83 lignes ; commentaire périmé de
  `sim/src/lib.rs` (« collision reste un squelette »).
- Q4 (qa-engineer) : recopier le rapport CA-24 dans `docs/specs/` à la release ; en-tête de la fixture
  `p5b_events.txt` cite encore l'ancien emplacement du script (`tools/oracle/` depuis D71) ; (non bloquant) départs
  décalés de 1 ulp sur 100 ans pour chiffrer la dispersion d'arrondi de la Lune.
- astrophysicist (Q4) : colonne « Mesuré » de `TOL-01` à `TOL-06` et `TOL-10` à `TOL-14` avec les valeurs natives de
  Q4, plancher de `TOL-10` (8,1e-16) ; vérifier « de Sitter ignoré » dans modele-dynamique.md (NON VÉRIFIÉ).
- Revue P6a : θ = 15° exact non testé ; g_Terre de Collins Table 6 (9,81) non relu dans la source primaire.
- CA-45 : le test n'écrit ni la machine ni son état dans le résumé (« non renseignée », complété à la main) ; U3
  refait la mesure depuis l'interface.
- CA-80 (revue P6f) : une image coûte ~4,6 ms sous le verrou du monde avec le jeu complet (~28 % du temps à 60 Hz) ;
  le monde rattrape l'horloge de justesse après un événement massif ; piste : copie hors verrou.
- Revue P6f : sortie brute du test monde sur le jeu complet non archivée (hachage `3c0903…` après `Cancel`) ;
  `--threads` de `bench` sans borne haute ; fonctions de test > 50 lignes (`p6f_ca45_latency.rs`, `ef30_demo_…`).

## E1.2 : points non retenus, pour plus tard (cadrage du 2026-11-23)

- Lunes moyennes de Saturne (D99) : écarts contre Horizons inexpliqués ; à reprendre quand l'astrophysicist les explique.
- Phobos et Deimos (D99) : non simulés ; Mars part de l'état DE441 du barycentre 4 (lot 1d, défaut `B + w` corrigé).
- Effets secondaires d'éclairage, lumière renvoyée par les géantes sur leurs lunes (D101).
- Vues d'éclipse prédéfinies dans l'interface (D106) : non prévues ; candidates après E1.2 si l'owner les demande.
- Rapport de système complet après un événement (D107) : livrable E2.2.
- Comblement procédural des zones non cartographiées des lunes (D105) : spec E4.

## Surfaces générées (E2.1, lot 4)

- Une carte compte comme prête avant la fin de sa copie, et les calculs en cours ne comptent pas dans le budget de 384 Mio : dépassement
  passager possible (`app/src/surfaces.rs`).
- Finesse refusée faute de mémoire : mémorisée jusqu'au prochain recalcul du corps, même si la mémoire se libère.
- Carte de 1 024 en 3 à 11 s depuis le partage des fils ; à comparer si l'attente gêne.
## Supernova et fusion d'étoiles (cadrage E2.2 et E2.4)

- Étoile créée sur une autre : le modèle physique publié décide, pas une préférence (owner, 2026-12-24). Deux étoiles ordinaires fusionnent
  sans exploser ; les cas qui explosent (naines blanches, étoile massive en fin de vie) sont à sourcer. À cadrer en E2.2 :
  expliquer à l'utilisateur pourquoi, lui proposer l'explosion forcée (EF-56) ; destruction par une supernova selon l'énergie reçue (1/d²). Fusion réaliste de deux étoiles : E2.4 (A7).

## Temps long (E2.2)

- Défaut : `World::submit` accepte un événement daté après 2076 que le chargement refuse, la partie serait illisible
  (`world_events.rs:251`, `world_save.rs:443`) ; la saisie de l'interface bloque déjà ces dates. Corrigé au lot A1.1 (ADR-0033).
- A2 (rapports) : au-delà de 256 notices, une avance perd ses plus anciens rapports sans le dire (`host/advance.rs`) ; le signaler, comme le demande EF-62 (4).
- `impacts.md` (EF-29b) : texte de rupture des petits corps à aligner sur `evenements-astres.md` § 2.1, au lot A3.
- Éventail de futurs (D177) et millions d'années calculés (D178) : aucun livrable ; à placer à la clôture d'E2.2b, coûts mesurés.
- Écarts inexpliqués à DE441 sur le long terme : Lune ~200″/siècle, Neptune et Pluton ; dérive commune de 0,6 km/an sans doute due aux
  objets transneptuniens absents ; 13 gros astéroïdes absents (Cérès, Pallas). `measurements/e22-entree/LECTURE.md`.
- Colonne « Aujourd'hui » de `catalogue-evenements.md` : décrit encore E1.2.

## Transverses

- Avant E3 : ADR chargement / niveau de détail selon la caméra (idée owner du 2026-12-24 : ne garder en mémoire que la zone regardée,
  court chargement accepté lors d'un grand saut, zones inutiles déchargées ; la zone déchargée doit rester juste au retour) ; propagation f, g en variables universelles ;
  `workspace-e1.1.md` à mettre à jour (écarts L0).
- U4 (P8) : clés i18n `world-scenario-unsupported`, `world-scenario-mismatch` et celles de plan-p8.md § 10 à
  enregistrer ; `scenario-syntax` porte le détail brut de `serde_json` (ligne, colonne, en anglais) : à présenter ;
  appeler `HostHandle::set_scenario_config` au démarrage ; restaurer la vue par `imported_view`.
- W1 (P8) : entrée de `data/scenarios/demo-meteor-moon.pandora.json` dans `assets/LICENSES.md` (fichier généré par
  le projet, sans contenu tiers ; aucun test ne l'exige aujourd'hui).
- Revue P8 : le fuzz ne construit un monde que pour les entrées valides du corpus, pas pour les entrées mutées
  (le défaut M1 venait de là) ; `ObjectId` créés non contrôlés à l'export (`to_bytes` n'a pas les registres) ;
  `p8e_fuzz/ctx.rs` recopie la liste de `builtin()` (type d'essai `spawn-dummy`) ; fuzzer non guidé par la couverture ;
  reprise d'un fichier de 100 ans non mesurée (ordre de grandeur 30 s).
- Outillage : barrière arrêtée deux fois faute de mémoire (16 Go, VS Code + `rust-analyzer` ≈ 5,5 Go) ; arrêter
  `rust-analyzer` pendant le travail des agents, `CARGO_BUILD_JOBS=4` ; après un arrêt, `cargo clean -p <crate>` si
  l'éditeur de liens échoue ; supprimer les worktrees d'agents à chaque intégration.
- Avant Q3 (render-dev) : `"testMassSet"` à la racine de `run.json`.
- R3 : pré-exposition adaptative, Soleil ponctuel derrière le limbe, phase des anneaux > 6°, nuages et spéculaire
  océan, Soleil à 5772 K, liseré des anneaux, gel de r2-run1 à rejouer.
- Physique : O-3, O-5, banc ENF-06 ; `TOL-39` (b) sur l'écart brut ; test unitaire `is_signalled` ; écart 137052
  (1,33 km) cause non établie ; 2P `K273/26` chez JPL : un clone sans cache diverge (copier `.cache/`).
- Tests instables sous charge exécutés seuls (`.config/nextest.toml`) ; `wait_indefinitely` dans `gpu_headless.rs`.
- W-5 : `RenderError::DriverTooOld` jamais produit. P7 : `message_key` `unimplemented!()` ; `data/sources.json`
  gravity-2021-r0, reid-brunthaler-2004. CA-60 : re-référencer seulement après revue des images si autre GPU.
- U1e2 (décision orchestrateur, 2026-11-13) : `NavOutput::altitude_m` = altitude de **surface** (d − R) du corps dont la
  sphère d'exclusion est la plus proche (et non d − ρ) ; A-1 amendé en ce sens à la clôture. Sens du glisser « le monde
  suit le pointeur » accepté (réglable après D1).
- U1e1 : relâcher une des deux Maj efface `fast` même si l'autre reste tenue (mineur) ; `from_winit` non testé
  unitairement (`DeviceId` exige `unsafe`), sémantique `consumed` d'egui à vérifier à l'écran (U1g ou U2).
- Après la vague 2 de U1 (orchestrateur) : retirer les `#[allow(dead_code)]` posés par U1a (`first_contact`, `point_along`, `push_out_*`,
  `FreeState::travel_goal_m`, tête de `zoom_pan.rs`).
- U1c (décisions orchestrateur, revue vague 1) : interruption d'un vol par l'utilisateur = départ de la dernière pose de
  vol rendue (f4) ; `with_mode(Orbit | Follow)` pendant un vol = libre à la pose courante, sans pivot (plan § 2.3).
- U1 : plan § 2.1 à amender : vitesse libre ∝ altitude de surface ; arrivée de vol `d = R·√(1 + 9/tan²(fov/2))`.
- U1c : coût des détours ≈ 4,6 µs par cible et par image (0,07 ms pour 14 corps) ; filtrage spatial requis si Q4 B (10⁴
  objets). Non vérifié : détours quand un corps rapide (Lune à 1 an/s) croise le chemin ; repli `deflect_chord` jamais
  observé (possible discontinuité si images très espacées).
- U1e2 : `"star"` et `"399"` dupliqués
  (`bridge.rs`, `navigation::limits` privés) ; vue de départ à R/tan(fov/6) (D67, 31 % de la hauteur) contre arrivée de vol
  à ⅓ exact : à harmoniser après D1. Recherche : écritures non latines seulement mises en minuscules.
- U1 § 6.3 (manœuvre ENF-01) : reportée à la clôture de U2 (orchestrateur, 2026-11-14 ; owner à distance) ; mesure
  sans gestes : 167 fps, p99 8,3 ms (`measurements/u1/static/`).
- U1 : commits `wip` déjà poussés ; squash à la fusion dans `main` (squash merge) plutôt que poussée forcée.
- Docs d'architecture périmées sur la caméra (solution-architect, après U1) : `c4-composants.md`, `c4-contexte-conteneurs.md`
  (caméra web Three.js), `sequences.md` (séquence entrée → `NavInput` → `CameraRig::update` → rendu absente),
  `workspace-e1.1.md` § 2 (fichiers U1 manquants).
- U2a : clé absente affichée `⟦clé⟧` sans `log::warn!` (`log` absent des dépendances d'`i18n`) ; clé
  `provenance-reason-star-mass-out-of-range` non enregistrée (à ajouter par U2c si c4 l'affiche).
- U2b : égalité de `pick::MARKER_THRESHOLD_PX` / `MARKER_PICK_RADIUS_PX` avec `render::markers` à tester dans `app` (U2d).
- U2c → U2e : retirer l'`allow(dead_code, unused_variables)` sur `pub mod ui;` (`ui/src/lib.rs`) ; vérifier à l'écran les
  exposants (10²⁴) et U+202F dans la police egui (repli ASCII si carrés) ; `Ui` doit basculer sa langue et mémoriser le
  texte de date pour `JumpUtcConfirmed` (e5, e10).
- U2c : valeurs non finies « — » sans journal (`log` absent d'`ui`) ; unités en constantes de code (clés `ui-unit-*` inutilisées).
- U2d : bornes de date affichées en UTC exact de la plage TDB (« 1975-12-31 23:59:14 » à « 2076-12-30 23:58:50 »),
  gardées telles quelles (orchestrateur).
- Revue U2 vague 2 (constat 5) : après `SetScaleMode`, le premier clic utilise les rayons de l'ancienne échelle
  (`product.rs:271`, `:397`) ; une image seulement, laissé.
- U2p (ADR-0024) : `recorded_quantity` enveloppe toute provenance reçue ≠ `Modified` (l'ADR dit `Derived` ou
  `Speculative` ; aucun événement n'envoie autre chose aujourd'hui) ; `rule.inputs` d'une fusion désigne la valeur
  fusionnée, à clarifier à l'affichage (U2e) ; commentaire `model/src/store.rs:115` à mettre à jour ; tests de l'ADR
  placés dans `world` (dépendances).
- U2 (captures) : `state_of` ne prend le verrou du monde que par `try_lock` ; l'app réessaie 4 ms
  (`read_with_patience`), sans faire lever le pied au fil physique. À faire côté `world` : patience comme
  `latest_into` (`presenter_waiting`) ou état rendu avec l'image ; coût par image à vérifier en U2f.
- U2 : chaque nouvelle région exige sa clé `ui-region-<nom>` (EN, FR) ; sinon l'identifiant brut s'affiche.
- Barrière : `p5b_world::the_host_brings_the_clock_to_te_after_a_massive_event` a échoué une fois sous charge
  (2026-11-14), vert seul et à la passe suivante ; à isoler dans `.config/nextest.toml` si cela se reproduit.
- U2 (D57) : la notice émise après un saut confirmé réutilise `world-jump-drops-runtime-objects` (texte au
  conditionnel, bouton « Confirmer » sans danger) ; clé distincte « modifications perdues » à créer.
- Rendu (diagnostic U2) : occultation des marqueurs faite dans `render` ; `bridge::markers` ne l'applique pas encore
  (étiquettes non affichées, `pick` donne déjà la priorité au disque) : à brancher avec les étiquettes.
- R3 : aucune étoile dans le produit (catalogue non branché ; les points blancs sont les masses-tests). À décider à
  l'ouverture de R3 : parallaxe des étoiles proches au-delà de ~10³ au (Proxima à 1,3 pc, 10⁵ au = 1,5 pc).
- Docs après U2 (plan § 9) : `budget-performance.md` § 2.1 (ligne `ui` : 0,53 / 1,01 ms mesurés), README des ADR
  (ADR-0012 précisé par ADR-0024), `c4-*.md` et `sequences.md` ; contrat : `HostHandle::{time_tdb_s, state_hash,
  set_scenario_config, imported_view}`, `World::jump_to_confirmed`, `render::markers::is_occluded` absents.
- Données : toute modification de `data/sources.json` (ou d'un fichier de `data/` empreint) impose de mettre à jour les
  `data_digests` de `data/scenarios/demo-meteor-moon.pandora.json` (sinon `p8f_demo_file_roundtrips_on_the_sample` échoue).- R3a : Hipparcos lu dans `public.hipparcos` de l'archive Gaia (TAPVizieR injoignable le 2026-11-15) : ADR-0025 à amender
  à la clôture de R3 ; questions A-1 / A-2 (G−V des très rouges, couleur absente, domaine Ballesteros, 0,2″) à l'astrophysicist.
- Revue U3 (mineurs laissés) : sélection d'un autre corps pendant la saisie abandonne position et vitesse sans message
  (`modify.rs:117`) ; pendant un long rejeu, `selection_is_stale` peut retirer un corps créé qui revient ensuite
  (`inspector.rs:126`, 1 à 2 répétitions de `Select(None)`).
- U3f : L☉ᴺ = 3,828 × 10²⁶ W (IAU 2015 B3) recopiée dans `ui/src/panels/inspector.rs` (`ui` ne dépend pas de `content`) :
  test d'égalité avec `content` à ajouter dans `app`.
- U3 relecture 2 (5) : pour `Submit` et `Cancel`, `finish_ok` annonce la notice avant le `publish_events` de fin de `handle`, si bien que la notice peut précéder la vue (`host/events.rs:150`, `host.rs:684`).
- R3e : dans `measurements/r3/shots/plane.png`, les points blancs uniformes en bande horizontale autour de la Terre semblent être les petits corps (plan de l'écliptique), pas le plan galactique. Vérifier cette lecture et l'exposition de la face nocturne.
- R3e : `sky::install` prend ~160 ms, au-dessus de l'estimation du plan (< 100 ms, non mesurée). Le démarrage reste à 1,43 s, pour une limite CA-81 de 5 s.
- R3e : la capture 7 (centre galactique vu de la Terre) n'a pas de test d'image automatisé.
- Revue R3 (mineur) : `r3_real_sky_cost.rs:108` n'affirme pas la médiane ≤ 0,6 ms (D81). Ajouter l'assertion en profil release.
- Revue R3 (mineur) : `MAX_FILE_BYTES` (32 Mio, `data/src/root.rs:19`) laisse peu de marge pour `stars.bin` (27 Mo). Prévoir un plafond propre au catalogue, déduit de `stars.json`.
- U3 écran : un formulaire ouvert (Modifier, Créer) ou la fenêtre du rapport d'impact recouvre encore en partie le bandeau de notices. Décaler le formulaire.
- U3 écran : l'avertissement concatène les notes avec « . ; » (« Regime: cratering. ; Leinhardt… »). Choisir un séparateur propre.
- U3 écran : exposant négatif écrit `10^-8` faute du glyphe `⁻` dans les polices egui. Une police complète (licence à consigner) le rétablirait.
- Mesures du coût de l'interface U3 non officielles (machine pas au repos) : à refaire au repos. Surcoût de la cible HDR f32 seule (ADR-0026, A-5) non mesuré.
- Empreintes du scénario démo calculées sur des copies CRLF (bodies.json, ephemeris 2025 et 2026) : recalculées sur les fichiers LF (`.gitattributes` eol=lf). Toute empreinte se calcule sur la version LF.
- U4a/U4j : le produit garde `known_generators` vide. Décision orchestrateur révisée : pas de réexport depuis `world`, car il faudrait que `world → procgen` devienne une dépendance normale. Un fichier qui cite le générateur procédural est refusé dans le produit, ce qui est cohérent avec CA-64. U4e éditera `ui.rs` (`add_watch` de la démo).
- U4c (6) : le bandeau tronque le refus long d'un enregistrement sous `data/` (capture `measurements/u4/shots/09`).
- U4g : l'hôte n'expose pas les sous-durées d'un chargement (décodage, `instantiate`, rejeu) ; à ajouter si EF-31b (3) devient serré.
- U4g : une partie porte 3,0 Mo hors section (journal, magasin JSON) sur 7,9 Mo ; à compacter si la taille devient un enjeu.
- Revue U4 (7) : cohérences physiques d'une partie non recoupées au chargement (GM de `field` contre gabarit, rôle de catégorie contre `Local`, rayon et GM d'impact des particules, `forces` et 1PN) ; non exigé par ADR-0027 point 9, à reprendre si l'édition de fichiers à la main devient un usage.
- Revue U4 (5) : `HostNotice::Rejected` ne porte pas la commande d'origine ; le directeur de démo attribue les refus par compteur (`refused_ops`). Faire porter l'origine côté `world` au prochain lot qui touche les notices.
- Revue U4 (budget unique) : plafond de rejeu par fichier 17 × 10⁶ unités (~5 s) ; une partie légitime portant plus d'environ 28 masses-tests en orbite basse (période ~90 min) serait refusée au rechargement. Décision orchestrateur : accepté pour E1.1 ; à reprendre si les débris d'impact ou les satellites créés par l'utilisateur deviennent nombreux (enregistrer à frontière de bloc pour supprimer le rejeu, ou chargement annulable).
- Contrôle U4 (owner) : ergonomie caméra, sans changement demandé (expliqué dans `guide-utilisateur.md` § 3) ; candidats pour D1 : recadrage à la bascule d'échelle (distance × R'/R), Orbite / Suivi sur l'objet sélectionné, double-clic = vol.
- E4 (surfaces) : effets visuels d'un impact (éclair, éjectas, cratère au sol), D86.
- Guide utilisateur : 11 points « à vérifier » à l'écran avant la release (langue mémorisée, format des crans de vitesse, repère de « Direction d'arrivée », ordre du rapport d'impact, etc.) ; libellé `ui-view-exposure` sans contrôle dans le panneau Vue.
- Revue 4707a57 (mineurs) : test GPU b7 ne détecte pas le cas ×1,1 (vérifier le halo hors du limbe) ; pas de test monde du marqueur d'une masse créée après retrait et rechargement (prolonger q9).
- U4 démo : clés `ui-demo-*` (étapes de la démonstration) définies mais jamais affichées ; libellé d'étape à l'écran, candidat D1 (remarque owner, vidéo CA-46).
- W1 : points non vérifiés du registre (statut hors États-Unis des médias NASA et données JPL ; provenance amont des textures Solar System Scope) ; fichiers transitoires du `.gitignore` (`full.tmp/`, `*.part`, `saves/*.tmp`) signalés par ENF-14 s'ils traînent.
- D93 : à 5 ans/s, débit physique mesuré 1,8 an/s (banc `d93_host_presenter`) ; aucun critère à ce cran, à porter à l'owner avec les résultats Q3.
- Revue D93 (mineurs) : le cas `sim_stale = 1` n'est pas exercé par `read_host_frame` (`crates/app/tests/d93_sim_stale.rs`) ; le lot lit `0..engine.locals.len()`, objets absents compris.
- Barrière du 2026-11-19 : un échec intermittent non identifié (sortie tronquée), repassé vert sans changement ; garder `--no-fail-fast` et la sortie complète au prochain cas.
- Test `u4_demo_plays_without_intervention` intermittent : un `Select(None)` après `Pause(true)` n'est pas toléré (seul l'ordre inverse l'est) ; vu une fois pendant D94 étape C.
- Barrière du 2026-12-09 : sous charge parallèle, 3 à 8 tests `pandora-world` et `pandora-app` échouent ou s'arrêtent en `0xc0000409` (p5b_*, d94_host_*, u4_*), jeu différent à chaque passe ; tous verts en série (`--no-capture`). Piste : pression mémoire ou pile ; limiter `test-threads` des binaires lourds dans `.config/nextest.toml` (qa-engineer).
- Lot 2a : surcoût CPU des ombres quadratique (4,4 ns par paire : +0,3 ms à 300 corps, +4,4 ms à 1 000 corps tous visibles). Rien à faire en E1.2 (26 corps) ; pré-filtrage spatial à prévoir quand les scènes dépasseront ~300 corps visibles (créations, galaxie). Décision orchestrateur, pas de plafond.
- Lot 0d (D119) : piste (b) quadripôle au-delà de `R_PB` codée et désactivée (`PbConfig.quadrupole_far`), erreur de modèle environ 30 fois plus faible mais coût ×1,19 à ×1,28 ; à optimiser sous ×1,2 (D102) si un besoin de précision apparaît.
- Lot 0d → avant le code de production du lot 1d : contact EF-24 avec la planète et les lunes absent près d'un système retenu (`scan_encounters` retire le barycentre sans ajouter les membres ; seul le limiteur les voit).
- Lot 0d → lot 1d : orbites des membres (`member_orbits`) jamais recalculées après un événement ; la spec § 5.1 demande un recalcul avec `dt_max` à chaque événement.
- Lot 0d : ADR-0009 ligne 124 décrit encore la bascule par sous-pas et les anciens `R_PB` ; amendement daté à faire (`solution-architect`).
- Lot 0d : écarts mineurs code/spec à aligner dans la spec : 16 tours de rétention (spec 15), préfiltre `R_out + 10⁵ m/s × dt_max` non décrit, `R_far` figé au départ.
- Lot 0d : TOL-72 instantané prouvé par `crates/lab/tests/b0_tol72.rs` (marge 1,12 à 1,6, 3 époques Horizons seulement) ; `farcheck.rs` / `b0-far-accel.md` restent en force moyennée ; échantillonnage plus fin des phases des lunes (propagation) à faire au lot 1d.
- Lot 0d (optimisation B0-2, `5e00f29`) : piste SIMD explicite (`sqrtpd`/`divpd`, ≈ ×2 sur marée, paires, force des masses-tests) bloquée par `#![forbid(unsafe_code)]` : décision owner si un besoin de débit réapparaît ; partage de `sqrt(r2)` primaire / 1PN des masses-tests (1 à 2 %) ; mémoire des quotients par entrée d'anneau (≈ 15 × len f64) à surveiller.
- Lot 0d → lot 1 (avant 4b) : Obéron au-delà de l'alerte TOL-63, cause probable le repli de Puck absent de l'oracle (astrophysicist) ; ablation « Puck = 0 » à ajouter, puis recaler l'alerte d'Obéron (CA-103 sinon en échec) ; demi-grands axes de la signature à sourcer.
- Lot 0d → lot 1d (CA-109) : test TOL-72 final avec sphère dense, balayage des phases des lunes, Titan à l'apocentre (ou borne 3Q_max/d⁴) ; marge réelle 1,05 (Neptune) contre 1,12 sur 26 directions.
- Lot 0d : population de masses-tests proches de Jupiter ×1,71 à ×1,81 (hors D111) ; ligne B0 « sans Miranda » non mesurée (gain estimé 1,18 → 1,32 an/s à 1 fil), premier levier si CA-150 échoue.
- Lot 0d → avant la fusion : D116 à D119 absentes de `decisions-owner.md` sur `feat/e1.2-0d` (présentes sur `feat/e1.2-0a`) ; B0-7 PASS sur la référence en boucle serrée, 0,550 ms à la cadence de l'hôte (ADR-0028 dépasse déjà 0,45) : à présenter à l'owner avec D109.
- Lot 0d → lot 1d (astrophysicist) : point fixe de `dt_in` réduit `delta` au plancher (6 h), une masse-test n'est retenue que si elle entre dans la couronne pendant ce plancher ; préfiltre à vitesse réelle (`5efc416`) sans effet sous ~10⁴ km/s ; sémantique de rétention à revoir. `set_field` refuse un champ incompatible avec P-B (pas de setter de `PbConfig` côté monde).
- Lot 0d (`505303a`) : anneaux annexes partagés par `Arc<RingEntry>` ; coquilles de l'entrée partagée à 0 au lieu de ±inf (seul `contact.rs` lit les coquilles, sur l'anneau principal) : à reprendre si le contact EF-24 lit les membres (lot 1d). B0-5 à 6 fils : dispersion appariée ±5 à 10 %, verdict proche du bruit.
- Lot 0d (astrophysicist) : colonne « part des sous-pas sous `dt_in` » demandée par § 6.3 absente de `b0-5-tol53.md` ; `far-check` hors de `all` (`b0-far-accel.md` reste de dev) ; `validation.md` (banc B0-3) non relu ; Σ GM du global à 1 ulp près après dissolution (ordre de sommation, information) ; alerte Obéron proposée 18 / 180 km après le test « Puck = 0 ».
- Lot 0d : `evenements-corps-massifs.md` § 6.3 encore « en attendant la décision de l'owner », tableau d'avant le raccord (622 / 515 / 807 m) ; à aligner sur D119 (`astrophysicist`). Pas de numéro de tolérance pour l'erreur de modèle P-B (décision orchestrateur : publiée dans `precision-annoncee.md`, citée par TOL-72).
- Lot 4a (CA-163, décision orchestrateur) : seuil de 80 % lu par périmètre (`sim`, `subsystem/`, J2/J4, événements, `coords`, `procgen`, `world::region`), tous ≥ 91 %, PASS. Fichiers sous 80 % à renforcer hors recette : `sim/subsystem/block.rs` 60,7 %, `events/registry.rs` 56,5 %, `sim/integrator.rs` 70 %, `testmass/propagator_props.rs` 70,4 %, `region/nbody_subsystems_check.rs` 74,3 %, `region/mod.rs` 77,3 %.
- Lot 4a : tests ignorés en échec sous charge lors du rejeu de j12 : `d93_host_presenter` (indice hors bornes, d93_publish_state.rs:616, mesure prévue en release) et `f2g_game_only_ten_minutes` (non analysé) ; à vérifier au rejeu du groupe lent (4a-bis).
- Lot 4a : barrière commune possible pour les tests de l'hôte (compteur de commandes traitées dans `HostHandle`), au lieu de sonder l'horloge (`settle`) : même fragilité théorique dans u4_file_host, d93_save_load_hash, p8d_host_scenario, u4_game_resume.
- Lot 4b : `ef23_a_rounded_down_contact_time_goes_through_the_next_up_retry` vise Ariel à 45 480 m/s, cas qui dépend des bits de la visée ; à rebalayer si la visée change. À terme, confirmer aussi une masse-test candidate non gelée (`confirmed_contacts`), en gardant les tests de l'ellipsoïde.
- Lot 4b : les codecs N-corps v2 et analytique v1 sont refusés même sans sous-système (physique non dépendante de `δ_B`) ; effet accepté.
- Lot 4b : dérivation des masses-tests (règle 8 b) bornée pour d ≥ 1 au des géantes seulement ; rencontre proche d'une comète avec Jupiter non couverte (vérifier si le jeu de données en contient).
- Lot 4c : CA-153 à 4,98 s pour 5 s (marge 0,4 %) : premier critère à céder ; `load_coverage` (ligne lot 3e) est une piste.
- Lot 4c : clic de vitesse pendant un saut de date sans effet (campagne n° 1) : hypothèse d'un décalage de la barre du temps pendant la reconstruction (`crates/ui/src/panels/time.rs:256-293`), non vérifiée dans le produit (render-dev ou ui-dev).
- Lot 4c : débit de base du PC à 6 fils −26 % depuis le 2026-11-25 (B0 rejoué, même code) ; cause environnementale non isolée (SteelSeries, plan d'alimentation).
- Lot 4c (D102) : optimisations restantes non faites : recyclage des tampons (~0,1 s/an à 1 fil), recouvrement sous-systèmes / masses-tests ; à 1 fil le monde plafonne à 0,74 an/s.
- Lot 4c : sous-budget `atmosphere` au limbe (2,42 → 2,63 ms) à inscrire dans `budget-performance.md` § 2.5.
- Lot 4e (D142) → avant E2 : débit de la scène de charge (300 massifs + 10⁴ masses-tests) à 0,165 an/s pour 1 an/s visé ; à optimiser (`physics-dev`).
- Lot 4f (CA-103) : Obéron à 5,83 km (+ 1 an) et 59,1 km (+ 10 ans) pour une alerte `TOL-63` de 2 / 15 ; écart accepté (D143) ; test « Puck = 0 » à faire, cause non prouvée (`astrophysicist`).
- Lot 4c (D139) : coût des masses-tests ×1,25 à ×1,33 pour ×1,2, écart accepté ; à revoir avec les optimisations restantes de D102.
- Lot 4e (vidéo) : fenêtre blanche environ 7 s au lancement, zone de rendu plus petite que la fenêtre ; afficher un fond noir ou un écran de chargement dès l'ouverture, et mesurer le démarrage à froid (CA-153 n'est mesuré qu'à chaud, 4,98 s) (`render-dev`).
- Lot 4f (CA-14, D145) : `drawcalls` à 166-178 fps contre 198-203 le 28/10/2026, E1.1 comme E1.2 ; soumission CPU 3,7 → 4,4 ms ; chercher la cause sur le PC (pilote 26.10.1 → 26.12.1, Windows, programmes en fond), avec la baisse de 26 % du débit à 6 fils (4c).
- Lot 4e (vidéo) : la démo frappe la partie non éclairée de la Lune, l'impact ne se voit que par le rapport ; revoir la date ou le cadrage (`product-owner`).
- Campagne 4c n° 3 (CA-150) : 2 images de 25 à 27 ms sur 33 350, attente du GPU ou de l'affichage, cause non établie ; à surveiller à la prochaine campagne. Le programme `run_q4c.py` ne contrôle les processus qu'au départ.
- E2.1 (D164) : citer Pecaut & Mamajek 2013 et la table en ligne (version 2022.04.16) dans les crédits du produit (EF-34, lot 3). Citation déjà dans `crates/render/src/light/photometry_v.rs` et `assets/LICENSES.md`. **Pas dans `data/sources.json`** : son empreinte est dans chaque partie enregistrée, toute modification fait avertir les parties d'E1.2 au chargement (CA-167).
- **Débit estimé (lot 1 d'E2.1, CA-194)** : « pas par an × coût d'un pas du noyau » sous-estime d'un facteur ~14 le coût de la variante serrée (54 µs par pas pour le noyau seul, ~200 µs dans le monde sans masses-tests, ~615 µs avec 10^4). Calibrer sur le coût marginal dans le monde (`e21-cost`), pas sur le noyau.
- **Lot 3 d'E2.1** : le panneau (`crates/ui/src/panels/inspector.rs`) lit la `luminosity` du magasin, périmée après un changement de rayon seul ; afficher la luminosité calculée (`pandora_model::emission::luminosity_w`), comme le rendu.
- **Rendu, étoiles (lot 2 d'E2.1)** : au passage disque / point (2 px), une étoile paraît grossir d'un coup de ~2 à ~10 px ; flux continu, tache saturée. Comportement du Soleil d'E1.2, étendu aux étoiles créées.
- **Rendu, option owner** : le Soleil vu à travers l'atmosphère reste blanc (image validée d'E1.2) ; garder sa teinte (orangé au ras de l'horizon) serait plus réaliste. À proposer avec un lot de rendu de l'atmosphère (E4.2).
- **Exposition près d'une étoile (lot 2 d'E2.1)** : entre 2^16 et 2^18 cd/m², le plafond de mesure d'E1.2 reste actif ; une planète qui s'approche de son étoile paraît plus claire (vert 111 à 179 sur 255), puis revient à 111. À lisser, sans changer l'image d'E1.2.
- **Lumière, 5 étoiles ou plus (lot 2 d'E2.1)** : les sources au-delà de 3 secondaires sont fondues en une direction moyenne (ADR-0031 point 5), ce qui surestime leur lumière (~15 % pour deux étoiles égales à 60°).
- **`modify-body` (lot 1b-2 d'E2.1)** : `mass` et `gm` dans la même charge utile passent la saisie puis sont ignorés à l'application ; les refuser à la saisie pourrait rejeter un journal d'E1.2. Le formulaire ne doit envoyer que l'un des deux (lot 3).
- **`modify-body` (lot 1b-2 d'E2.1)** : changer le seul albédo coupe l'intégrateur massif, donc change les trajectoires à l'arrondi (déterministe).
- **Code mort (lot 1b-2 d'E2.1)** : `sim::subsystem::intrudes_hill_sphere` n'a plus d'appelant dans le produit.
- **`crates/world/src/host.rs`** : plus de 1 100 lignes, au-delà de la règle des 800 ; à découper hors d'un lot de comportement.
- **Interface (lot 3 d'E2.1)** : « Vitesse réelle : 3,2 × 10^-4 an/s » à écrire lisiblement (exposant, ou jours par seconde) ; TX-07 cite l'astre saisi au milieu de la liste, le mettre en tête (`ui-dev`).
- **Fil de rendu, aperçu d'orbite (lot 3 d'E2.1)** : 0,068 ms machine chargée pour 0,05 ms visés ; à remesurer à la campagne finale.
- **Fil de rendu (lot 6 d'E2.1)** : prochain gain si besoin, la fiche du corps (≈ 0,17 ms par image, dont 0,06 de modèle recalculé) ; `UniversePos::delta_m` garde la conversion `i128` lente pour ses autres appelants.
- **Stabilité S-4 (E2.1)** : appliquée au-delà de `e_p` = 0,5, son domaine publié ; limite négative vers 0,89 (`astrophysicist`).
- **Impacts d'astéroïdes sur une étoile** : chaque impact resynchronise les 10⁴ masses-tests (23 ms) ; option écartée par D165, à rouvrir si le débit ne suffit pas.
- Lot 3b d'E2.1 : les 64 notices gardées par `app` (`push_notices`) reçoivent encore les rapports d'impact des astéroïdes du catalogue, masqués au bandeau ; une étoile dans la ceinture peut donc chasser un avertissement ancien. Évincer ces rapports d'abord.
- Lot 5b d'E2.1 : deux systèmes isolés datés dans le futur (Alpha à +1 an, Beta à +2 ans) : l'évaluation ne voit pas Alpha et propose la même direction ; Beta est ignorée à sa date. Le dire dans le formulaire.
- Lot 5b d'E2.1 : primaire d'un système isolé double supprimé alors que la seconde étoile reste : `primary = None`, la fiche des planètes perd distance et vitesse. Désigner l'étoile restante (E3.1).
- **Fiche après une avance (lot A1.5 d'E2.2a)** : si une lune est modifiée, la fiche de ses voisines peut dire « orbite gardée » alors que le moteur les suit ; après suppression d'un corps d'un système isolé, TX-35 s'affiche à tort (`ui-dev`).
- **Notice d'une avance (lot A1.5 d'E2.2a)** : l'arrêt affiche aussi « Événement 1 appliqué », inutile pour l'utilisateur (`ui-dev`).
- **Attente d'une avance (lot A1.6 d'E2.2a, R51)** : 178 s pour 10 000 ans dans le produit contre 86 s au noyau seul ; le coût du monde n'a pas été profilé (`physics-dev`).
- **Taille d'une partie de l'an 12 000 (lot A1.6)** : 7,9 Mo mesurés, 1 à 2 Mo estimés par l'ADR-0033 § 5 ; sous la limite.
- **Rapport de système (lot A2a d'E2.2a)** : sans test : plusieurs anciennes compagnes séparées à la fois, égalité exacte de `a_AB`, lune affranchie au moment où l'étoile disparaît (`physics-dev`, avec A4a).
- **Rapport de système, écran (lot A2b d'E2.2a)** : largeur de 1200 points non vérifiée à 1536 × 864 ni à 1440p ; en A3 et A4, les nouveaux types d'événement nomment l'astre par `object`, sinon le compte des répétitions est partiel ; d'autres messages `scenario-*` disent encore « scénario » pour une partie (`ui-dev`).
- **Hôte d'un corps près de deux étoiles** (`creation-astres.md` § 6, limites écrites) : entre deux étoiles de masses proches, un corps peut être donné à la plus lointaine ; S-4 et S-5 jugent une lune face à chaque étoile séparément, pas face à la paire (`astrophysicist`).
- Une lune intacte qui plonge vers Saturne ou Neptune garde un `ΔJ4` hors de son domaine (`lunes-et-aplatissement.md` § 3.5) : corrigé pour les amas seulement (A3a).
- **Règle de l'hôte** : un astre posé par position et vitesse n'est pas reconnu comme « posé » (`creator/system.rs`, `centre.is_some()`), les avertissements de ses voisins peuvent différer d'une pose par éléments. Antérieur à A3a. Correctif : indicateur `posed` dans `SystemBody`.
- **Titan détruit** : débit −19 % (1,807 → 1,456 an/s, profil de test), système de Saturne dissous ; cause précise non mesurée.
- **Rupture, plafond de corps** : avec plus d'environ 46 astres créés, « Détruire » Jupiter ou une de ses lunes est ignoré (règle P-B, 64 corps massifs), avec une explication à l'écran ; `forecast` annonce deux amas même au plafond ; l'interface reconnaît ce cas au texte du moteur (`ui/src/disruption.rs`), une clé propre serait plus sûre.
- **Noms au journal et au bandeau** : `names.rs` et `journal.rs` parcourent tout le journal pour chaque astre disparu, à chaque image ; à lire dans `EventIndex` si un long journal ralentit l'image (non mesuré).
- **Pluton, énergie reçue** : le magasin lui donne le GM de son système (975,5 contre 869,3 km³/s²), rapport 1,26 fois trop bas ; mention fausse entre 667 et 749 au seulement.
- **Planètes sous une étoile à neutrons** : l'exposition automatique les montre comme sous un clair de Lune (~0,2 lux à 1 au), alors qu'EVA § 1.8 les dit presque noires. Gardé (l'œil s'adapte aussi) ; à revoir avec l'owner si l'image le trompe.
- **Caméra en mode Suivi, plusieurs étoiles** : si le Soleil disparaît ou devient trou noir, la source suivie change et la caméra pivoterait d'un coup (`navigation/src/orbit.rs`, lu, non testé).
- **Bandeau, « Événement N appliqué. »** : après un nouvel événement, les lignes déjà fermées des événements précédents reviennent 8 s (vu en vrai le 2026-12-29). Avec la ligne d'une avance (lot A1.5), à retirer ensemble (`ui-dev`).
- **Formulaire « Modifier », Soleil** : « = 1 masses solaires », pluriel fautif.
- **Visiteurs réels, solution de 3I** : JPL n° 55, temporaire. La relire avant la recette (`python tools/data/cli.py visitors` s'arrête si le numéro change).
- **Visiteur au niveau analytique, presque-parabole (A5a)** : refus seulement si `v∞² ≤ 0` ou trajectoire rectiligne ; tout près de la parabole et loin du périastre, le saut peut dépasser le mètre, comme `TOL-106` (a) l'admet.
- **Visiteur planifié « À la date » (A5b)** : en N-corps, le centre à une date future n'est pas connu ; avertissements et aperçu valent pour la date affichée, dit à l'écran, et un « hors bornes » n'est jugé qu'à la date.
- **Remarques des démonstrations d'E2.2a** (visiteur créé difficile à retrouver, message d'arrivée d'une avance, phrase coupée, retour 7 jours après le départ, attente de 100 ans plus longue que 1 000) : `measurements/e22a-final/DEMONSTRATIONS.md`.
- **PC plus lent depuis le 2026-12-24** : la même version E2.1 passe de 179 à 165 images/s et perd un peu plus de temps à 1 an/s (`measurements/e22a-final/ab-debit/LECTURE.md`). Cause non isolée ; à rapprocher de D145.
- **Fiche, valeur inconnue (A5b)** : plus de badge sur « — », donc plus d'accès à son détail de provenance.
- Intrusion (`lunes-et-aplatissement.md` § 6.0) : une planète encore liée, sur une orbite très allongée, garde l'ancienne règle loin de l'étoile (fausses intrusions possibles, avance lente) ; la corriger changerait les parties existantes. Rien vu en 120 ans à 0,52 M☉.
- H-6 : l'attente annoncée couvre l'avance seule ; importer ensuite le scénario exporté la rejoue et coûte autant (mesuré sur H1, 4,1 s puis 4,5 s).
- `world_fidelity.rs` (reformation des systèmes) : l'étoile est supposée être le premier corps massif, pas le primaire de la région ; Soleil retiré puis région refaite, Mercure tient ce rôle (verdict faux rare). Passer le primaire.
- `e22a_reload_hash.rs` : la réouverture avec une masse-test en attente n'est pas testée quand un contact ou une entrée de Roche tombe dans le même bloc (relu sans défaut).
