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
