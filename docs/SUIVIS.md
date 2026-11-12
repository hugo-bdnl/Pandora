# Suivis et reports

_Une ligne par point. L'orchestrateur retire la ligne quand le point est clos. Tenu à jour avec `STATUS.md`._

## Par lot à venir

- U2 (ui-dev) : clés i18n P4, P5a et P7 à enregistrer ; notice des dates refusées avant 1972 ; `Rewind` vers
  ]date présentée ; instant du monde] ; panneau d'objet vide une image sous verrou ; `world-out-of-range` avec la borne
  UTC ; clic sur marqueur (CA-65) ; `non_gravitational` non affiché (EF-44) ; libellé d'époque depuis `SourceState`.
- CA-80 : coût réel des masses-tests, 13 perturbateurs manquants (≥ 1,2 an/s), `time.rs:377` borne l'instant présenté.
- CA-61 ouvert : banc B4 (métrique perceptuelle, licence et seuil à proposer à l'owner avant Q2).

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
- Revue P6a : θ = 15° exact non testé ; g_Terre de Collins Table 6 (9,81) non relu dans la source primaire.
- CA-45 (owner) : mesure provisoire ; à refaire machine au repos, arbre propre (`plan-p6.md` § 6.1, sans variable
  d'environnement) avant de déclarer le critère clos.
- CA-80 (revue P6f) : une image coûte ~4,6 ms sous le verrou du monde avec le jeu complet (~28 % du temps à 60 Hz) ;
  le monde rattrape l'horloge de justesse après un événement massif ; piste : copie hors verrou.
- Revue P6f : sortie brute du test monde sur le jeu complet non archivée (hachage `3c0903…` après `Cancel`) ;
  `--threads` de `bench` sans borne haute ; fonctions de test > 50 lignes (`p6f_ca45_latency.rs`, `ef30_demo_…`).

## Transverses

- Avant E3 : ADR chargement / niveau de détail selon la caméra ; propagation f, g en variables universelles ;
  `workspace-e1.1.md` à mettre à jour (écarts L0).
- Avant P8 : `digests` non consommés (phrase d'ADR-0019 fausse) ; éphémérides de la dérivation absentes de la liste.
- Avant Q3 (render-dev) : `"testMassSet"` à la racine de `run.json`.
- R3 : pré-exposition adaptative, Soleil ponctuel derrière le limbe, phase des anneaux > 6°, nuages et spéculaire
  océan, aplatissement de Saturne, Soleil à 5772 K, liseré des anneaux, gel de r2-run1 à rejouer.
- Physique : O-3, O-5, banc ENF-06 ; `TOL-39` (b) sur l'écart brut ; test unitaire `is_signalled` ; écart 137052
  (1,33 km) cause non établie ; 2P `K273/26` chez JPL : un clone sans cache diverge (copier `.cache/`).
- Tests instables sous charge exécutés seuls (`.config/nextest.toml`) ; `wait_indefinitely` dans `gpu_headless.rs`.
- W-5 : `RenderError::DriverTooOld` jamais produit. P7 : `message_key` `unimplemented!()` ; `data/sources.json`
  gravity-2021-r0, reid-brunthaler-2004. CA-60 : re-référencer seulement après revue des images si autre GPU.
