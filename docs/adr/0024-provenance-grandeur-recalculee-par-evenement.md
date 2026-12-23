# ADR-0024 : Provenance d'une grandeur recalculée par une loi lors d'un événement (précise ADR-0012)

- Statut : Accepté (D72, 2026-11-14)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, astrophysicist, ui-dev

## Contexte
ENF-24 : « la valeur d'origine d'une grandeur modifiée reste consultable ». EF-44 : après EF-16, « modifié (événement n),
valeur d'origine et source consultables » ; D27 : une valeur extrapolée est marquée « hors domaine ». ADR-0012 règle
l'état dynamique (le noyau écrit `Modified { event, Original::State }` à chaque `Change::SetState`) mais pas une
**grandeur recalculée par une loi** dans un événement. Constat sur le code (commit `3fafec4`) :

- `content/src/events/mass_laws.rs` : après un changement de masse, le rayon (et L, T d'une étoile) reçoit
  `Derived { modèle, [GM de l'objet] }` ou `Speculative { modèle, motif }`. Le rayon d'origine (Archinal et al. 2018,
  source 9) et sa source disparaissent de la provenance ; l'événement n'y figure pas.
- `content/src/events/impact.rs` (`merge_provenance`) : le GM de la cible après fusion reçoit
  `Derived { "merge", [GM de la cible, GM du projectile] }`. Après le changement, la première entrée désigne la valeur
  fusionnée elle-même, la seconde un objet retiré : ni l'origine ni la source ne sont consultables.
- `World::apply_change` (`world_events.rs`, `world_massive.rs`) écrit `SetProperty` tel quel ; seul `modify.rs` produit
  `Modified` pour une grandeur **saisie**.

Le point a été relevé à la revue P5c (`docs/SUIVIS.md`, « ADR-0012 contre ENF-24 / EF-44, solution-architect avant U2 »).
Le panneau d'U2 (EF-10, EF-44) l'expose : rayon de la Terre après « masse × 2 » affiché « dérivé », sans événement ni
valeur d'origine. Contraintes : provenance hors du hachage D7 et hors du scénario v1 (ADR-0020 points 4 et 6) ; CA-53
compare les provenances par valeurs sérialisées.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| A. Statu quo ; l'UI remonte la chaîne (rayon → entrée GM → `Modified` du GM) | Aucun changement de noyau | Rayon d'origine et sa source non consultables : écart à ENF-24 maintenu ; fusion : entrées qui se désignent elles-mêmes ; rien pour `Speculative` | `mass_laws.rs`, `impact.rs` |
| B. Nouvelle entrée `DerivedInput::Prior { event, original: Arc<Original> }` | Badge « dérivé » gardé ; 3 fichiers | `Speculative` sans entrée : le cas « hors domaine » (D27) reste sans origine ; `origin()` à étendre aux `Derived` ; chaque événement doit penser à ajouter l'entrée | ADR-0020 (variante prévue) |
| **C. Champ `rule: Option<Box<Provenance>>` dans `Modified`, posé par le noyau** | Une seule règle pour tout recalcul (lois de rayon, fusion, événements futurs) ; `origin()` et le chaînage inchangés ; `Speculative` couvert ; même principe que `SetState` (« le noyau l'écrit, pas le type d'événement ») | Forme d'une variante acceptée modifiée : ≈ 29 sites de construction ou de filtrage (`content`, `events`, `model`, `world` et leurs tests), mécaniques ; badge « modifié » au lieu de « dérivé » pour ces valeurs | ADR-0012, ADR-0020 |
| D. Envelopper dans `Modified` sans champ (la loi se lit dans l'événement) | 1 fichier | La loi et la marque « hors domaine » (D27) quittent la provenance : D27 non tenu dans le panneau | — |

## Décision
**Option C** (proposée).

1. `crates/model/src/provenance.rs` : `Modified { event: EventId, original: Arc<Original>, rule: Option<Box<Provenance>> }`.
   `rule` : comment la nouvelle valeur a été obtenue (`Derived` ou `Speculative`) ; `None` = valeur saisie.
   `badge()` et `origin()` inchangés. `is_complete` : original complet **et** `rule` complète si présente.
2. **Le noyau pose la règle.** `World` (application de `Change::SetProperty`, chemins ordinaire, massif et contacts) :
   si l'objet a déjà la grandeur et que la provenance reçue n'est pas `Modified`, il écrit
   `Modified { event: id de l'enveloppe, original: Original::Quantity(ancienne), rule: Some(reçue) }`. Grandeur absente :
   provenance reçue telle quelle (`Created`, `Derived`, `Speculative`). Les types d'événement ne changent pas, sauf
   `modify.rs`, qui ajoute `rule: None`.
3. Hachage D7, format de scénario v1 et `CURRENT_VERSION` inchangés (provenance hors des deux, ADR-0020 points 4 et 6).
4. Le panneau d'U2 affiche « modifié (événement n) », la loi (`rule`) et, pour `Speculative`, le motif « hors domaine »
   (D27), puis la valeur d'origine et sa source par `origin()`.

Preuves (physics-dev, sous-lot U2p de `plan-u2.md`) :
- `content` : `a_mass_change_keeps_the_original_radius_and_its_source` (Terre, masse × 2, densité constante) ;
  `an_extrapolated_star_keeps_the_out_of_domain_rule_and_the_original` ;
- `world` : `a_merge_keeps_the_target_original_gm` ; `cancel_restores_the_recomputed_quantities` (CA-53, valeurs
  sérialisées identiques) ; `the_state_hash_ignores_the_rule` ;
- `model` : `modified_is_complete_only_if_its_rule_is_complete`.

## Conséquences
- Plus facile : toute loi future (fragments, création d'étoile par fusion) hérite de la règle sans code ; EF-44 et
  ENF-24 se vérifient sur le rayon comme sur la masse.
- Plus difficile : filtrages `Modified { event, original }` à compléter par `..` ; revue des chemins `SetProperty` du
  monde.
- Risques : le badge de ces valeurs devient « modifié » (la loi passe au détail) ; à confirmer par l'owner avec cet ADR.
  Le GM du **projectile** d'une fusion reste consultable par le rapport d'impact (U3), pas par la provenance de la cible.
- Réversible : un type et trois sites d'écriture, aucun fichier persistant. Sans acceptation, U2 livre l'option A
  (affichage de la chaîne) et l'écart reste dans `docs/SUIVIS.md`.

## Notes de livraison (lot U2, 2026-11-14, code `e00a001`)
La décision est inchangée ; le code fait foi sur ces points (le texte ci-dessus, accepté, n'est pas réécrit) :
- **Nom de la loi de fusion** : le modèle s'appelle `impact-perfect-merge` (`content/src/events/impact.rs`,
  `MODEL_MERGE`, déjà ce nom à `3fafec4`), et non `"merge"` comme l'écrit le Contexte.
- **Preuves placées dans `world`** (`content` ne dépend pas de `world`, nécessaire pour appliquer l'événement) :
  `a_mass_change_keeps_the_original_radius_and_its_source`, `an_extrapolated_star_keeps_the_out_of_domain_rule_and_the_original`,
  `cancel_restores_the_recomputed_quantities`, `the_state_hash_ignores_the_rule` dans `world/tests/p5c_world.rs` ;
  `a_merge_keeps_the_target_original_gm` dans `world/tests/p6c_impacts.rs` ; `modified_is_complete_only_if_its_rule_is_complete`
  dans `model/tests/store_and_provenance.rs`. Affichage : `ef44_a_radius_recomputed_after_a_mass_change_shows_the_event_the_law_and_the_original`
  (`ui/tests/ca53_badges.rs`).
- **Sites d'écriture** : une fonction, `world_events::recorded_quantity`, appelée par le chemin ordinaire
  (`world_events.rs`) et le chemin massif (`world_massive.rs`) ; les contacts (`world_contacts.rs`) réécrivent le
  `Change` puis passent par ces chemins. Elle enveloppe **toute** provenance reçue autre que `Modified` (le point 2
  dit `Derived` ou `Speculative` ; aucun événement n'envoie autre chose aujourd'hui).
- **Sérialisation** : `rule` est omise quand elle vaut `None` (`skip_serializing_if`), d'où des provenances
  sérialisées identiques pour une valeur saisie.
- **Reste ouvert** (`docs/SUIVIS.md`) : après une fusion, `rule.inputs` désigne la valeur fusionnée elle-même.

## Amendement 1 (2026-12-23) : la chaîne de modifications ne s'allonge pas
Quand la valeur remplacée est déjà `Modified`, la nouvelle provenance porte l'événement en cours, sa `rule`, et l'original **premier** (celui
que rend `Provenance::origin()`). Les étapes intermédiaires restent au journal ; le panneau n'affiche que la première valeur.
- **Motif** : chaque modification ajoutait un niveau JSON, et `serde_json` refusait de relire la partie après 30 à 40 modifications du même
  corps (défaut présent depuis E1.2). La limite de lecture n'est pas relevée : un fichier hostile ferait déborder la pile.
- **Code** : une seule fonction construit un `Modified`, `Provenance::modified`. Une chaîne imbriquée déjà enregistrée se lit comme avant et
  s'aplatit à la modification suivante. Hachage d'état, format de sauvegarde et versions inchangés.
- **Limite** : une partie d'E1.2 déjà au-delà de la limite reste illisible.
- **Preuves** : `review_a_…` dans `world/tests/e21_create_review.rs` (400 modifications, 60 fusions, partie relue, hachage égal) ;
  `a_new_modification_keeps_the_first_original_and_flattens_a_nested_chain` dans `model/tests/store_and_provenance.rs`.
