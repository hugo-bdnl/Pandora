# ADR-0028 : Vue de publication immuable : le fil de rendu lit les positions sans le verrou du monde (D94)

- Statut : Accepté (orchestrateur, 2026-11-19, dans le périmètre de D94)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, qa-engineer
- Portée : précise ADR-0009 (blocs gardés, échantillonnage visuel) et ADR-0013 (un propagateur par région). Ne change
  ni ADR-0015, ni ADR-0021, ni ADR-0027 (snapshots, journal, partie) : aucune donnée sauvegardée ni hachée ne change.

## Contexte

D94 : CA-84 (spec 003 § 5.2 et § 8.8, médiane du CPU actif du fil de rendu ≤ 2,0 ms) échoue à 2,275 ms en Q3 officielle
n° 2 (`measurements/q3/official/steps/ca80-scene/`), avec 10,5 % d'images `sim_stale`. Cause (`measurements/d93/`) :
le fil `pandora-host` garde `Mutex<World>` pendant une tranche de 32 j (25 à 50 ms, `host.rs` `produce`) ; la
présentation boucle sur `try_lock` + `yield_now` pendant `PRESENTER_PATIENCE` (4 ms, CPU actif), puis copie l'image de
secours, en retard d'environ 18 j : environ 225 reculs par 20 s à 1 an/s.

Relevé des `frames.csv` de la Q3 n° 2 (3 passes, toutes les lignes) :

| Passe | Médiane, toutes images | Images `sim_stale` | Images fraîches |
|---|---|---|---|
| 1 / 2 / 3 | 2,265 / 2,275 / 2,176 ms | 9,39 / 9,42 / 9,37 ms | 2,221 / 2,234 / 2,136 ms |

Supprimer les images périmées ne suffit donc pas : la médiane tomberait vers 2,2 ms. Il faut aussi réduire le coût de
`latest_into` dans une image fraîche (0,73 ms médiane au banc `d93_host_presenter`). Ce coût comprend les recherches
`BTreeMap` de l'index pour 10⁴ objets, le parcours du magasin et les lots intermédiaires, refaits à chaque image alors
qu'ils ne changent qu'avec le monde.

Contraintes : D1 à D7 ; positions identiques bit à bit (empreintes `GOLDEN` de
`crates/world/tests/d93_publish_state.rs`) ; D30b (aucune perte de qualité, CPU minimal) ; ENF-04 (4 Go) ; ADR-0017
(zones Tracy). Les ADR existants ne fixent aucun verrouillage : le `Mutex<World>` vient du lot P4 (`host.rs`).

## Options considérées

| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. Vue immuable partagée par `Arc`**, publiée par l'hôte à la fin de chaque tranche et de chaque commande ; la présentation clone l'`Arc` (verrou tenu le temps d'un clone) puis échantillonne sans verrou | Plus aucune attente ni image de secours tant que la physique suit ; mêmes fonctions d'évaluation sur les mêmes données, donc mêmes bits ; ni l'état physique ni le hachage D7 ne changent ; le plan de lecture (ordre de sortie, rôles) est calculé une fois par vue, pas à chaque image ; permet de retirer `refresh` (plusieurs ms toutes les 50 ms sur le fil physique) | Copie sur écriture des enregistrements de bloc (`Arc::make_mut`) aux 5 sites qui les modifient ; une vue garde au plus un bloc déjà élagué (quelques Mo, **NON VÉRIFIÉ**, mesuré à l'étape 1) ; l'échantillonnage tourne en même temps que la physique (concurrence de cœurs, mesurée) | [`Arc::make_mut`](https://doc.rust-lang.org/std/sync/struct.Arc.html#method.make_mut), [`Mutex`](https://doc.rust-lang.org/std/sync/struct.Mutex.html) ; `measurements/d93/README.md` « Question ouverte » |
| B. Double monde : la physique avance une copie, échange en fin de tranche | Lecture sans verrou, sémantique simple | Copier `World` à chaque tranche (propagateurs, blocs, anneau, snapshots : dizaines de Mo, **NON VÉRIFIÉ**), ou avancer deux mondes (CPU doublé, contraire à D30b) ; mémoire au moins doublée ; tous les champs de `World` doivent devenir `Clone` | ADR-0015 (cache 512 Mio) |
| C. Tranches plus courtes ou verrou découpé | Peu de code dans `host.rs` | Le bloc de 32 j est l'unité atomique de validation (ADR-0009) : une tranche plus courte ne raccourcit pas le calcul tenu sous le verrou. Découper la validation par fragments touche le cœur d'ADR-0009 pour un gain partiel (attente bornée, pas nulle) ; le coût par image fraîche reste inchangé | ADR-0009 règles 1 à 6 |
| C'. `RwLock<World>` | Aucun | `advance_to` prend `&mut World` : l'écrivain exclut les lecteurs pendant toute la tranche, aucun gain | [`RwLock`](https://doc.rust-lang.org/std/sync/struct.RwLock.html) |

Variante de transport de la vue pour A : `arc-swap` (lecture sans aucun verrou) contre `std::sync::Mutex<Arc<_>>`. Le
`Mutex` n'est tenu que le temps d'un clone d'`Arc`, environ 25 publications par seconde contre 165 lectures : la
contention est négligeable (**NON VÉRIFIÉ** par mesure, vérifié à l'étape 4). Une dépendance nouvelle passerait par le
catalogue (D30). On retient donc `std`.

## Décision

**Option A.** L'hôte publie une `PublishView` immuable, prise sous le verrou du monde à chaque fin de tranche et de
commande. La présentation, le panneau d'objet et les vues de l'interface la lisent sans jamais prendre ce verrou.

### Frontières et API

1. **`pandora-sim`** (`crates/sim/src/testmass/`), nouveau `read_view.rs` :
   - `Span.records` devient `Arc<Vec<Vec<f64>>>`. Chaque site qui le modifie passe par `Arc::make_mut` : ajout et
     retrait de particule, troncature au contact, rétro-propriétés (`propagator_events.rs`, `propagator_props.rs`),
     puis décodage et restauration. `events` et `start_state` restent hors de l'`Arc`, pour qu'un `record(event)` ne
     copie rien.
   - `pub struct TestMassReadView` (`Send + Sync`, `Clone` en O(blocs)) contient l'origine de grille, `t_common_rel_s`,
     pour chaque bloc `(start_rel_s, Arc<records>)`, et `Arc<[ParticleTail]>` avec `ParticleTail { x, v, contact_t_rel_s }`.
   - `TestMassPropagator::read_view(&self) -> TestMassReadView`, `TestMassReadView::sample_particle(t, i)`,
     `len()`, `validated_time_tdb_s()`.
   - Une seule implémentation de la fenêtre, de `span_containing`, de `sample_one` et de `sample_record`, appelée par le
     propagateur et par la vue : les bits sont les mêmes par construction.
2. **`pandora-world`, régions** (`crates/world/src/region/`) :
   - `pub trait RegionReadView: Send + Sync` avec `time_tdb_s`, `state(local, t)`, `positions_into(t, n)`, `model`,
     `fidelity`.
   - `RegionPropagator::read_view(&self) -> Option<Arc<dyn RegionReadView>>`, `None` par défaut : les doublures de
     test compilent sans changement.
   - Implémenté pour `NBodyRegion` : copie de l'anneau (environ 0,35 Mo, ADR-0009), état massif à l'instant du massif,
     `locals` passé en `Arc<Vec<Local>>` avec copie sur écriture, et `TestMassReadView`. Implémenté aussi pour
     `AnalyticRegion` et `FrozenRegion`.
3. **`pandora-world`, monde**, nouveau `crates/world/src/publish_view.rs` :
   - `pub struct PublishView` (champs privés) contient l'instant du monde, `ObjectStore` (`Arc`), les régions (`Arc`),
     les vues de région, les époques de création des objets ajoutés par événement, `grid_epoch_tdb_s`,
     `SnapshotStats`, et un **plan de lecture** `Arc` : sortie par `ObjectId` croissant, `(rang, local)` de chaque
     point, liste des corps avec leur `ObjectSample` statique. Le plan est recalculé seulement quand le magasin ou
     l'index change (compteur de génération).
   - Méthodes : `publish_reporting(t, &mut FrameState)` (même contrat que `World`), `publish`, `state_at(id, t)`,
     `time_tdb_s`, `objects`, `regions`, `snapshot_stats`.
   - `World::publication_view(&self) -> Option<Arc<PublishView>>` rend `None` si une région n'a pas de vue.
     `World::publish_reporting` et `World::state_at` passent par le même code que la vue : il n'y a qu'un seul chemin.
4. **Hôte** (`host.rs`, `host/`) :
   - `Shared.view: Mutex<Option<Arc<PublishView>>>`. La vue est publiée en fin de `produce`, après toute commande (au
     même point que `publish_events`) et après un saut, un retour arrière, un rejeu, un import ou un chargement, avant de
     relâcher le verrou du monde.
   - `latest_into`, `state_of`, `objects`, `regions`, `snapshot_stats` lisent la vue. Avec une vue, `refresh`, l'image
     de secours et `PRESENTER_PATIENCE` ne servent plus. Sans vue (doublures de test), le chemin actuel est gardé.
   - Le `Worker` garde les vues retirées et ne libère que celles dont `Arc::strong_count == 1`. Le fil de rendu ne
     libère donc jamais une vue, et ne paie jamais 10⁴ désallocations.
5. **`pandora-app`** : aucune API ne change (`latest_into` garde sa signature). `read_with_patience` autour de
   `state_of` devient inutile, mais son retrait est facultatif (étape 5).

### Invariants à tester

- I1, bits :
  - `PublishView::publish_reporting` rend les empreintes `GOLDEN` (T0 + 25 j et instant du monde) ;
  - `TestMassReadView::sample_particle` est égal à `TestMassPropagator::sample_particle` pour chaque particule, sur une
    grille d'instants qui couvre les 3 blocs, avant et après contact ;
  - le cas avec objet créé (`published_state_with_a_created_object_matches_the_per_object_reads`) passe par la vue.
- I2, isolation : une vue prise avant une tranche, un événement sur une masse-test (troncature), un retour arrière ou
  un saut rend exactement ses valeurs d'avant. Le monde, lui, rend les nouvelles. Aucune lecture ne voit une tranche à
  moitié faite : la vue n'est construite que sous le verrou, entre deux opérations complètes.
- I3, physique inchangée : `state_hash` D7, `d93_save_load_hash.rs`, les suites p4 à p6, u4 et la règle statique D4
  (aucun `sum` ni `reduce` dans les fichiers `par_*`) restent verts. La vue n'entre dans aucun hachage ni fichier.
- I4, `Send + Sync` : assertion statique sur `PublishView` et `TestMassReadView`.
- I5, mémoire : `PublishView::bytes()` est consigné ; le surcoût d'une vue retenue est au plus d'un bloc
  d'enregistrements.

### Budget et preuve

| Grandeur | Avant (D93) | Cible |
|---|---|---|
| Construction d'une vue, fil physique | sans objet | ≤ 0,3 ms médiane (**NON VÉRIFIÉ**) ; compensé par le retrait de `refresh` |
| `latest_into` médiane, banc `d93_host_presenter`, 1 an/s | 0,73 ms | ≤ 0,40 ms |
| `latest_into` p99 | 4,7 ms | ≤ 1,0 ms |
| Images périmées, 1 an/s | 16 % | 0 % hors démarrage et hors commande |
| Reculs de l'instant affiché par 20 s | environ 225 | 0 |
| Débit présenté | 1,000 an/s | ≥ 0,999 an/s |
| CA-84 (Q3) | 2,275 ms | ≤ 2,0 ms |

Ordre des preuves :
1. bancs `d93_publish_cost` (vue et monde) et `d93_host_presenter` (release, `--test-threads 1`) ;
2. **seuil d'arrêt** : si `latest_into` reste au-dessus de 0,45 ms en médiane, retour à l'architecte avant la Q3, avec
   une trace Tracy de l'échantillonnage pris en concurrence avec la physique ;
3. Q3 : étapes `ca80-scene`, `ca80-tracy`, `ca85-lab-path`, `u4-fuzz` (CA-72), puis `ca82-memory`.

### Plan d'étapes (séquentiel ; un fichier = un propriétaire)

| # | Agent | Fichiers | Sortie attendue |
|---|---|---|---|
| 1 | physics-dev | `crates/sim/src/testmass/{read_view.rs (neuf), mod.rs, propagator.rs, propagator_sample.rs, propagator_events.rs, propagator_props.rs, propagator_snapshot.rs, propagator_codec.rs}`, `crates/sim/tests/testmass_read_view.rs` (neuf) | Vue de propagateur, copie sur écriture, I1 (partie sim), I2 (événement), I4, taille d'un bloc mesurée |
| 2 | physics-dev | `crates/world/src/region/{mod.rs, read_view.rs (neuf), nbody.rs, analytic.rs, frozen.rs}` | `RegionReadView` des 3 régions, égalité vue et propagateur |
| 3 | physics-dev | `crates/world/src/{publish_view.rs (neuf), world.rs, lib.rs}`, `crates/world/tests/{d93_publish_state.rs, d94_publish_view.rs (neuf)}` | Plan de lecture, chemin unique, I1 à I3, I5, banc `d93_publish_cost` (vue) |
| 4 | physics-dev | `crates/world/src/host.rs`, `crates/world/src/host/{events.rs, save.rs, scenario.rs}`, `crates/world/tests/d93_publish_state.rs` (banc hôte, après l'étape 3) | Publication par l'hôte, vues libérées par le `Worker`, `refresh` retiré du cas avec vue, bancs du tableau ci-dessus, seuil d'arrêt |
| 5 (facultative) | ui-dev | `crates/app/src/product.rs`, `crates/app/tests/d93_sim_stale.rs` | Retrait de `read_with_patience` sur `state_of`, cas `sim_stale = 1` testé (suivi D93 de `docs/SUIVIS.md`) |
| 6 | qa-engineer | `measurements/q3/` | Q3 complète sur un arbre propre, CA-80, CA-84, CA-72 |

Chaque étape de 1 à 4 dépend de la précédente : elles ne se chevauchent pas. L'étape 5 démarre après l'étape 4, et
peut tourner en même temps que la 6 si la Q3 est relancée après elle. Chaque étape passe la commande de test unique, les deux clippy et `cargo fmt --check` de
`CLAUDE.md`.

### Séquence

```mermaid
sequenceDiagram
    participant H as pandora-host (Worker)
    participant W as Mutex<World>
    participant V as Mutex<Option<Arc<PublishView>>>
    participant R as fil de rendu
    H->>W: lock, advance_to(fin de tranche) [25-50 ms]
    R->>V: lock, clone Arc (ns), unlock
    R->>R: publish_reporting(t_présenté) sur la vue N (sans verrou)
    H->>H: vue N+1 = world.publication_view() (sous W)
    H->>V: lock, remplace par N+1, unlock ; garde N dans les vues retirées
    H->>W: unlock
    R->>V: lock, clone Arc N+1, unlock
    H->>H: libère N quand strong_count == 1
```

## Conséquences

- Plus facile :
  - la présentation ne dépend plus de la durée des tranches ; à 1 an/s, la vue couvre l'instant voulu tant que la
    physique garde son avance de 32 j ;
  - le panneau d'objet et l'image lisent la même vue, donc le même instant ;
  - une future région (galaxie, surfaces) n'a qu'à fournir une `RegionReadView`.
- Plus difficile : toute nouvelle mutation des enregistrements de bloc doit passer par `Arc::make_mut`. La règle est
  écrite dans `read_view.rs`, et I2 la vérifie.
- Hors périmètre : à 5 ans/s, la physique produit 1,8 an/s. Les images restent périmées parce que la physique est trop
  lente, et la vue n'y change rien.
- Risques et suivi :
  - (R1) l'échantillonnage parallèle (pool rayon global) tourne maintenant en même temps que le pool
    `pandora-testmass-*` : il peut se ralentir. Suivi par le seuil d'arrêt ; repli possible, mesuré, sur une
    lecture en série à partir du plan de lecture.
  - (R2) un événement sur une masse-test pendant qu'une vue est retenue copie un bloc d'enregistrements (quelques Mo,
    sur le fil physique) : mesuré à l'étape 1 ; si la copie dépasse 1 ms, on passe à `Arc` par particule.
  - (R3) mémoire : au plus une vue retirée en plus, consignée par I5 et CA-82.

## Amendement 1, 2026-11-20 : sortir l'échantillonnage du fil de rendu (Accepté, D95)

Statut de l'ADR inchangé (Accepté). Cet amendement est **Accepté** ; la décision owner du point A1-4 est D95 (option 4a, 2026-11-20).

### Contexte

Les étapes 1 à 4 sont livrées (`821ce96`). Résultats : images périmées 0 %, reculs 0, débit 1,000 an/s, p99 de la
répétition produit 5,4 ms (au lieu de 10). Mais **CA-84 échoue encore**.

| Source | Mesure |
|---|---|
| Répétition produit (release, 1080p, 165 Hz, 1 an/s, environ 2290 images) | CA-84 médiane **2,241 ms** ; 167 i/s ; `sim_stale` 0 % |
| Répétition Tracy (build de profilage), médianes par image | `next` 1,205 ms ; `next.latest_into` **0,746 ms** (p90 1,50, p99 4,09) ; `next.run_ui` 0,391 ; `bridge` 0,031 ; `update_camera` 0,010 |
| Banc `d93_host_presenter` (`measurements/d93/README.md`, D94) | `latest_into` : 0,26 ms en boucle serrée, 0,51 à 0,55 ms à la cadence de l'hôte, 0,645 ms physique arrêtée ; ventilation 391 µs (polynômes, pool rayon) + 153 µs (conversion, parallèle) + 79 µs (rassemblement, série) |

Le seuil d'arrêt de l'ADR (0,45 ms) est dépassé. La concurrence avec la physique (R1) n'en est pas la cause. Deux
causes restent :

- la cadence : à chaque image, les fils du pool rayon ont dormi environ 6 ms et leurs cœurs sont froids. Le surcoût
  est de 0,25 à 0,4 ms. La cause précise (réveil des fils, état C, caches) est **NON VÉRIFIÉE** ;
- un travail évitable, relevé à la lecture du code :
  - deux passes parallèles par image, soit deux réveils du pool (`region/read_view.rs` `local_positions`, puis
    `publish_view.rs` `converted`) ;
  - deux lots temporaires, environ 0,9 Mo par image (`Vec<Option<[f64; 3]>>`, `Vec<Option<UniversePos>>`) ;
  - une `FrameState` neuve par image dans `read_host_frame`, environ 0,5 Mo de `test_mass_positions`, alors que la
    doc de `latest_into` parle d'un « tampon réutilisé » ;
  - la vitesse calculée puis jetée (`eval_record`). La position n'en dépend pas : la calculer seule rend les mêmes
    bits.

Dans le fichier de mesures produit (`frames.csv`), le budget d'image est de 6,06 ms à 165 Hz, dont 2,24 ms de travail
actif. Le reste est une attente de synchronisation : acquisition et présentation (`cpu_wait_ms`, `metrics.rs`). Le fil
de rendu reste donc inactif environ 3,8 ms par image.

### Options

| Option | Gain sur le fil de rendu | CPU total (D30b) | Complexité, risque | Verdict |
|---|---|---|---|---|
| 1. Lecture en série depuis le plan | Négatif : environ 12 fois plus de travail sur le fil de rendu (estimation physics-dev, **NON VÉRIFIÉ**), donc plusieurs ms | Plus bas : aucun réveil | Faible | Rejetée : CA-84 empire |
| 2. Une seule passe parallèle écrite directement dans `test_mass_positions`, sans lot temporaire, plus le tampon d'image réutilisé et la position calculée seule | 0,15 à 0,23 ms (au plus 230 µs sur 620 selon physics-dev ; le reste **NON VÉRIFIÉ**) | Plus bas | Faible : `world` (et `sim` pour la position seule) ; mêmes bits (même expression) | Retenue comme **étape A**. Seule, elle ne suffit pas : 2,241 − 0,23 = 2,01 ms |
| 3. Pool dédié maintenu éveillé (attente active) | 0,25 à 0,4 ms | **Beaucoup plus haut** : N fils tournent à vide environ 4 ms par image, ce qui prend des cœurs à la physique (ENF-05) | Moyenne | Rejetée : contraire à D30b et à ENF-05 |
| 4a. Pipeline d'une image : à la fin de `next` (image N), le produit lit l'horloge et demande l'image N+1 ; un fil `pandora-sampler` l'échantillonne sur la vue pendant l'attente de synchronisation de l'image N ; l'image N+1 la récupère par échange de tampons | Presque tout `latest_into` sort du fil de rendu : 0,51 à 0,75 ms, moins environ 0,03 ms de demande et de récupération (**NON VÉRIFIÉ**) | Neutre, plus bas avec l'étape A. Une image identique (même instant et même `Arc` de vue, par exemple en pause) n'est pas recalculée | Moyenne : un fil, un créneau `Mutex` + `Condvar`, deux tampons ; `world` et `app` changent, `render` non. L'horloge est lue environ une période plus tôt (point A1-4) | **Recommandée** |
| 4b. Recouvrement dans l'image : demande au début de `next` avec l'instant lu comme aujourd'hui, échantillonnage pendant `update_camera`, `run_ui`, `apply_commands` et `bridge` des corps, attente juste avant les points | Fenêtre de recouvrement W ≈ 0,43 ms contre S ≈ 0,5 à 0,75 ms d'échantillonnage ; gain ≈ 0,40 ms | Neutre | Plus haute : il faut séparer les corps (14) des points dans `FrameState`, `bridge` et `RenderFrame`, donc toucher `render` pour une attente tardive. Marge mince | Repli si l'owner refuse 4a |
| 5. Échantillonner les points sur le GPU (polynômes en tampon de stockage) | Toute la phase « polynômes » | Plus bas en CPU | Très haute : 12 Mo de sortie dense à envoyer et à tenir à jour, `f64` lent sur RDNA2 (**NON VÉRIFIÉ**), bits différents du CPU (I1 cassé) | Rejetée pour E1.1 ; à revoir en étape galaxie |

### Arithmétique (médiane produit)

M0 = 2,241 ms. Cible : ≤ 2,0 ms, avec une marge au moins égale à l'écart entre passes de la Q3 n° 2 (0,10 ms). Seuil
visé : **≤ 1,85 ms**.

- On note L la part de `latest_into` dans la médiane produit. Elle n'a pas été mesurée hors Tracy. On l'encadre entre
  0,51 ms (banc à cadence, borne basse) et 0,746 ms (Tracy). On note C le coût de la demande et de la récupération :
  verrou, échange O(1), lecture d'horloge, réveil d'un fil, au plus 0,03 ms (**NON VÉRIFIÉ**, mesuré à l'étape B).
- **4a + A** : M ≈ M0 − L + C = 2,241 − 0,51 + 0,03 = **1,76 ms** (cas défavorable), ou 2,241 − 0,746 + 0,03 = 1,53 ms.
  La marge sous 2,0 ms va donc de 0,24 à 0,47 ms.
- Images en retard : le fil d'échantillonnage dispose d'environ 6,06 − 1,2 ≈ 4,8 ms. Le p99 de `latest_into` est de
  4,09 ms (Tracy), donc au plus environ 1 % des images seraient en retard. Dans ce cas, le fil de rendu attend le reste.
  Cette attente est comptée comme CPU actif : la définition de `metrics.rs` ne change pas. La médiane n'en est pas
  touchée.
- Pour comparaison :
  - A seule : 2,241 − 0,23 = 2,01 ms (échec) ;
  - 4b + A : 2,241 − 0,40 − 0,10 (étape A sur la part en attente) ≈ 1,74 à 1,85 ms (marge mince, et `render`
    change).

### Décision proposée

**Étape A (option 2), puis option 4a.** Les deux étapes gardent les bits de l'image : mêmes fonctions, même vue,
même instant demandé. Elles ne changent ni la physique, ni D1 à D7, ni le hachage D7, ni les fichiers.

1. **Étape A, coût total réduit.** L'image est construite en **une seule** passe parallèle.
   - Le plan donne à chaque entrée `Point` son rang dans `test_mass_positions`. Chaque plage écrit directement les
     `UniversePos` (évaluation plus conversion).
   - Les corps (14) sont lus en série.
   - Il n'y a plus de lot temporaire.
   - Chemin rapide seulement si `creations` est vide et que tout est lisible. Sinon, le chemin actuel garde les bits,
     l'ordre des erreurs et les objets omis.
   - La position est calculée seule, par la même expression qu'`eval_record`. La règle D4 s'applique : aucun `sum`
     ni `reduce` dans un fichier `par_*`.
2. **Pipeline (4a).**
   - `HostHandle` reçoit deux méthodes :
     - `request_frame(t_wanted_tdb_s, clamped)` ne bloque pas. Elle range la demande, met à jour `present_bits` et
       réveille le fil ;
     - `take_frame(&mut FrameState) -> TakenFrame { wanted_tdb_s, clamped, exact }` échange le tampon prêt avec
       `out`. Si la demande est en cours, elle attend la fin. S'il n'y a ni demande ni vue (premier appel, doublures
       de test), elle appelle `latest_into` en synchrone.
   - Le fil `pandora-sampler` appartient à `HostHandle`, comme `pandora-host`. Il est arrêté dans `stop` et nommé dans
     Tracy (ADR-0017).
   - Il appelle `sample` (même fonction que `latest_into`) sur la vue courante. Le pool rayon global sert pour la passe
     parallèle.
   - Il garde deux `FrameState` qu'il réutilise : aucune allocation par image en régime établi.
   - Si `t` (bits) et l'`Arc` de vue sont ceux du dernier calcul, il ne recalcule pas.
   - `latest_into` reste tel quel : tests, banc, doublures.
3. **Produit.**
   - `next` récupère l'image demandée à l'image précédente (`take_frame`). L'instant affiché, `sim_stale` et
     `sim_clamped` sont ceux de la demande.
   - Après `bridge`, `next` lit `present_tdb_s` et demande l'image suivante.
   - La `FrameState` devient un champ réutilisé de `ProductSource`.
   - `sim_stale` garde sa définition : instant de l'image comparé à l'instant demandé.
4. **Décision owner (A1-4).** Avec 4a, l'horloge de l'hôte est lue à la fin de la préparation de l'image précédente,
   et non plus au début de l'image affichée. Effets :
   - l'image et la date affichée restent cohérentes entre elles et à l'instant exact ;
   - la latence entre horloge et image augmente d'une période : 6,1 ms à 165 Hz, 16,7 ms à 60 Hz, 33 ms à 30 i/s ;
   - à 1 an/s, l'écart est constant (environ 2,2 j de simulation à 165 Hz), sans effet sur le débit ;
   - pause, saut et événement deviennent visibles une image plus tard : CA-45 garde un budget de 0,5 s, et une image
     de plus n'est pas mesurable à l'œil ;
   - aucune perte de qualité au sens de D30b.

   **Recommandation : accepter.** En cas de refus : option 4b, avec `render` dans le périmètre et une marge plus mince.

### Conséquences, risques, critère d'arrêt

- (R4) Les fils rayon de l'échantillonnage tournent pendant l'encodage du fil de rendu. Ils peuvent le préempter,
  et le CPU actif est mesuré en temps réel écoulé. Suivi : Tracy `ca80-tracy`. Levier, mesuré avant adoption : borner
  l'échantillonnage à un pool de N/2 fils.
- (R5) Une commande appliquée entre la demande et la récupération : l'image montre la vue d'avant pendant une image.
  C'est l'effet A1-4, pas une incohérence : la vue est prise entre deux opérations complètes (I2).
- Mémoire : deux `FrameState` d'environ 0,5 Mo, négligeable devant ENF-04.
- **Seuils** :
  - étape A : le banc `d93_publish_cost` (`PublishView::publish`, boucle serrée) passe de 0,257 ms à **≤ 0,20 ms** en
    médiane, avec les `GOLDEN` intactes ;
  - étape B : au banc hôte, `take_frame` ≤ 0,05 ms en médiane et ≤ 2 % d'images en retard ;
  - étape C : à la répétition produit `ca80-scene`, 3 passes, médiane **≤ 1,85 ms à chaque passe**, `sim_stale` 0 %,
    débit ≥ 0,999 an/s.
- **Arrêt et repli** :
  - si une passe dépasse 2,0 ms, ou si plus de 5 % des images sont en retard : arrêt, trace Tracy (`next.take_frame`,
    `sampler.publish`, encodage) et retour à l'architecte. Levier suivant : R4 ;
  - si la médiane est entre 1,85 et 2,0 ms : on accepte, la marge est consignée, et la Q3 tranche ;
  - si l'owner refuse A1-4 : 4b.

### Brief d'implémentation (séquentiel ; un fichier = un propriétaire)

| # | Agent | Fichiers | Sortie attendue |
|---|---|---|---|
| A | physics-dev | `crates/world/src/{publish_view.rs, region/read_view.rs, region/mod.rs}` ; facultatif `crates/sim/src/testmass/{particle.rs, read_view.rs}` (position seule, test d'égalité de bits avec `eval_record`) ; `crates/world/tests/{d93_publish_state.rs, d94_publish_view.rs}` | Une passe parallèle, aucun lot temporaire, chemin actuel en repli ; I1 (`GOLDEN`, cas avec objet créé, objets omis) ; seuil A |
| B | physics-dev | `crates/world/src/host.rs`, `crates/world/src/host/sampler.rs` (neuf), `crates/world/tests/d94_host_prefetch.rs` (neuf), banc hôte de `crates/world/tests/d93_publish_state.rs` (mode pipeline) | `request_frame` et `take_frame`. Tests : bits de `take_frame` égaux à ceux de `latest_into` (même vue, même `t`) ; `take_frame` sans demande ; `stop` avec une demande en cours ; demande puis commande ; capacité des tampons stable. Bancs du seuil B |
| C | ui-dev | `crates/app/src/product.rs` (`read_host_frame`, `fetch_frame`, `next`, champ `FrameState`), `crates/app/tests/d93_sim_stale.rs` | Demande en fin de `next`, récupération au début ; zones Tracy `next.take_frame` et `next.request_frame` ; cas `sim_stale` gardés. `shell.rs` et `render` ne changent pas |
| D | qa-engineer | `measurements/q3/` | Répétition `ca80-scene` (3 passes) et `ca80-tracy`, seuil C, puis Q3 (CA-80, CA-84, CA-45, CA-72, CA-82) |

B démarre seulement si l'owner accepte A1-4. A n'en dépend pas et peut commencer tout de suite. Chaque étape passe la
commande de test unique, les deux clippy et `cargo fmt --check` de `CLAUDE.md`.

## Amendement 2 (2026-11-23, ADR-0029, D109)

Point 2 (vue de `NBodyRegion`) complété ([ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) point 7) : la vue contient aussi les anneaux des sous-systèmes de lunes, partagés par `Arc` en tronçons immuables (prise de vue en O(nombre de systèmes), aucune copie de polynômes). Le plan de lecture distingue un membre de sous-système : position = `r_B` (anneau global) + `ρ_i` (anneau du sous-système), bits identiques à `RegionPropagator::state`. Corps lus en série : 14 → 25. Seuil d'arrêt inchangé (`latest_into` ≤ 0,45 ms en médiane), mesuré au banc B0 (B0-7).

## Amendement 3 (2026-12-23, D163, lot 1c d'E2.1) : horloge à deux vitesses
L'horloge publiée par l'hôte porte le facteur demandé, la vitesse présentée, un plafond (instant de la vue) et la vitesse réelle, mesurée sur
le temps présenté (0 si le monde est en erreur). Si une demande d'image précède le premier instant lisible de la vue et que la date présentée
l'a atteint, `pandora-sampler` échantillonne la date présentée et déclare l'image non exacte. Le fil de simulation attend jusqu'à la prochaine
tranche due : `sleep` si l'échéance est proche, `recv_timeout` sinon (il dure environ 15 ms sous Windows). Code : `world/src/host/pacing.rs`.
