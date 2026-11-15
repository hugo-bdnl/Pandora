# P6c2 : coûts de `advance_to` (MJ1) et mémoire d'une longue avance (MJ2), avant et après correctif

**Statut : indicatif.** Machine de développement partagée (Windows 11, 12 processeurs logiques ; `rustc 1.99.0`), non
mise au repos. Nom du processeur non relevé (la commande de lecture a été refusée par l'environnement).

## MJ1 : surcoût d'une avance sans survenue, jeu complet (10 000 masses-tests)

- Test : `advance_without_occurrence_cost_on_the_full_set` de `crates/world/tests/p6c_advance_cost_measure.rs`
  (`#[ignore]`). Monde de production à `DEFAULT_T0_TDB_S`, `data/testmasses/full/` (14 + 10 000 objets), chauffe d'un jour,
  puis 5 tours de 4 000 appels `advance_to(t + 1 s)` (le motif du réveil de l'hôte, `host.rs` `produce`). Aucun appel ne
  franchit de frontière de bloc. Statistique : médiane par appel, puis médiane des 5 médianes. Résolution du chronomètre :
  100 ns.
- Commande : `cargo test -p pandora-world --locked --release --test p6c_advance_cost_measure -- --ignored --nocapture`
- « Avant P6c2 » : commit `d05f7f9`, arborescence git séparée (`git worktree`), même fichier de mesure copié.
- « Avant correctif » : `3f4fa73` (HEAD de départ), `advance_to` copie le monde à chaque appel.
- « Après » : cette arborescence.

| Version | Médiane par appel (médiane des médianes) | Minimum des médianes | Maximum des médianes |
|---|---|---|---|
| `d05f7f9` (avant P6c2) | 0,10 us | 0,10 us | 0,10 us |
| `3f4fa73` (copie à chaque appel) | 994 us | 917 us | 1 043 us |
| Après correctif (copie paresseuse) | 6,90 us | 6,80 us | 6,90 us |
| Après correctif, balayage de survenues neutralisé (expérience, non livrée) | 0,20 us | 0,20 us | 0,20 us |

Lecture. La copie intégrale coûtait environ 1 ms par appel (le réveil de l'hôte dure 1 ms) ; elle est supprimée : -99,3 %.
Le reliquat de 6,9 us n'est PAS du bruit par rapport à `d05f7f9` : il vient entièrement du balayage de survenues que la
boucle d'avance du monde fait à chaque appel depuis P6c2 (`NBodyRegion::occurrences` parcourt les 10 000 particules par
`TestMassPropagator::contacts()` pour y lire un champ). La même mesure avec ce parcours neutralisé donne 0,2 us. Une
suppression complète exigerait un index des particules gelées tenu par le propagateur (une quinzaine de sites de
mutation de `particles` dans `crates/sim/src/testmass/propagator*.rs`) ou une mémoïsation invalidée à chaque mutation de
la région : non fait, à décider (0,7 % du réveil de 1 ms).

## MJ2 : blocs de sortie dense retenus pendant une avance d'un seul tenant

- Tests : `crates/world/tests/p6c_cost.rs` (scène Soleil, Terre, Lune et une masse-test, `threads = 1`). Le compteur est
  `RegionPropagator::retained_blocks` (lecture seule), relevé après chaque `occurrences_until` et `advance_to` de la
  région par un propagateur espion.
- Commande : `cargo nextest run -p pandora-world --locked --test p6c_cost --no-capture`

| Cas | Avant (`world_advance.rs` de `3f4fa73`) | Après |
|---|---|---|
| 4 ans d'un seul tenant, sans contact (45,7 blocs de 32 j) | 46 blocs retenus | 3 |
| 1 an d'un seul tenant, impact à 335,6 j (10,5 blocs) | 11 | 3 |
| `rewind_to` de 2 ans à 1,5 an (un `advance_to` d'un seul tenant) | 18 | 3 |

Borne imposée par le test : 5 (= `retained_spans` + 2). L'ancien comportement garde un bloc par 32 j de fenêtre (46 blocs
pour 4 ans), soit de l'ordre de 5 Mo par bloc pour 10 000 masses-tests d'après l'estimation de la revue (non mesuré ici :
la scène de test n'a qu'une masse-test).

Égalité de bits : le hachage `state_hash` du cas « impact à 335,6 j, 1 an d'un seul tenant » est
`7410b552fa3748492f0de21bdd1e1b082917b308ff47f0c2563009cd210b5070` AVANT et APRÈS le correctif, et égal à celui de
tranches de 1 j (affirmé par le test).
