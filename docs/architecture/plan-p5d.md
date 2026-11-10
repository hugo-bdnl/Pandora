# Plan du lot P5d : `set-fidelity`, hôte, app

_solution-architect, 2026-11-10, état du code `24cd4e8`. Exécutant : physics-dev (`world`, `content`), render-dev
(`app`). Aucun nouvel ADR : chaque point vient d'un ADR accepté (0013, 0020, 0021, 0022) ou d'une décision mineure
listée au § 5._

**Statut : exécuté** (commits `b0ed6fe` à `f9166cf` et correctifs de revue). Signatures livrées :
[contrat-api-e1.1.md](contrat-api-e1.1.md) (`pandora-content`, `pandora-world`, `pandora-ui`). Écarts à la livraison :

| Étape | Écart | Suite |
|---|---|---|
| S1 critère 1 | Test sur 60 masses-tests synthétiques, pas sur les 10⁴ de l'échantillon | Suivi (`SUIVIS.md`) |
| S1 | Garde de lecture avant `t_e` ajoutée après revue dans `AnalyticRegion::state` et `FrozenRegion::state` (`OutOfRange`), en plus de `earliest_readable_tdb_s` | Contrat à jour |
| S3 point 3 | Reconstruction N-corps réimplémentée dans `world_fidelity.rs` (`nbody_region`), identique à `solar_nbody_region` sauf `t_g = t_e` et `dt_max` des masses-tests par la règle de D61 : deux sites à tenir alignés | Factoriser si un troisième site apparaît |

## 1. Périmètre

**Dans P5d**

| Élément | Référence |
|---|---|
| Restauration d'un snapshot dont le propagateur n'a pas le type du propagateur vivant (`Rewind`, `Cancel`, `submit` rétroactif, repli sur l'ancre) | ADR-0021 « Préalables P5d » |
| Événement `set-fidelity` (contenu) et `Change::SetFidelity` (monde) : N-corps, analytique, figé dans les deux sens, à l'instant exact, journalisé, rejouable, annulable ; niveau publié | ADR-0013 points 3 à 5, ENF-22, CA-51 (volet P5), EF-14, EF-15 |
| Classe `Massif` : synchronisation dure de la région avant le changement de niveau | ADR-0022 point 1 (ligne `SetFidelity`) |
| `Jump` confirmé après un changement de niveau : même monde que le constructeur unique | ADR-0020, D57 |
| Hôte : `Submit` et `Cancel` branchés par les variantes à rappel ; événement immédiat ; horloge figée pendant le rejeu, saut d'horloge ≤ 32 j après un événement `Massif` | ADR-0021 point 10, ADR-0022 point 5 et « Effets » |
| App : remontée des notices `EventSkipped` et `Notice` vers le bandeau (`product.rs` les jette aujourd'hui) | ADR-0021 règle 6 (notice) ; suivi « masse < 1 kg » de `SUIVIS.md` (volet signal, le libellé reste U2) |

**Hors lot**

| Élément | Lot | Raison |
|---|---|---|
| Mesure de CA-45 (20 essais, médiane ≤ 0,5 s) | P6 | Spec § CA-45 et ADR-0022 preuve 11 la rangent en P6 ; P5d livre le chemin et un test fonctionnel du saut d'horloge |
| `UiCommand::SubmitNow`, formulaires, barre de progression, libellés des notices | U2, U3 | `crates/ui` appartient à ui-dev ; P5d expose la commande côté hôte seulement |
| `Export`, `Import` | P8 | Restent `world-command-unavailable` |
| Contacts, fusions, `spawn-body`, `impact` | P6 | Spec lot P6 |
| `sim-cli events` (`events_cmd.rs`, `unimplemented!("lot P5")`) | à attribuer | Aucun ADR ni ligne de la spec ne le met dans P5d |
| T14 de bout en bout, `plan.removed` dédoublonné (revue P5b) | P6 | Déjà reporté dans `SUIVIS.md` |

**Ce que « app » recouvre.** À la fin de P5d, le chemin `UiCommand::Submit` / `Cancel` → `dispatch` → `HostCommand` →
`World` fonctionne et est testé sans fenêtre ; les refus, événements ignorés et notices arrivent dans
`ProductSource::notices`. **Le produit ne démarre toujours pas**, mais pas pour la raison écrite dans `STATUS.md` :
`content::builtin()` est implémenté depuis P5a. Les blocages réels sont, dans l'ordre d'appel de `ProductSource::new` :
`Catalog::new` (i18n, U2), `CameraRig::new` (navigation, U1), `Ui::new` et `Ui::frame` (U2). De même,
« `HostCommand::Submit` indisponible avant P6 » est faux : ADR-0021 point 10 le place en P5d. À corriger dans
`STATUS.md` par l'orchestrateur.

## 2. Étapes

| # | Étape | Fichiers (propriétaire) | Dépend de | Parallèle |
|---|---|---|---|---|
| S1 | Instanciation d'un propagateur depuis son snapshot ; lecture exacte à `t_e` ; borne de lecture | `world/src/region/{mod,nbody,analytic,frozen}.rs`, `world/src/time_travel.rs`, test `world/tests/p5d_restore.rs` (physics-dev A) | — | avec S2 ou S4 |
| S2 | Type `set-fidelity` | `content/src/events/set_fidelity.rs`, `content/src/builtin.rs` (+1 ligne), `content/src/lib.rs` (en-tête) (physics-dev B) | — | avec S1 ou S4 |
| S3 | `Change::SetFidelity` dans le monde | nouveau `world/src/world_fidelity.rs`, `world/src/{world_events,world_massive,event_status,error,lib}.rs`, test `world/tests/p5d_fidelity.rs` (physics-dev A) | S1, S2 | avec S4 |
| S4 | Hôte : `Submit`, `SubmitNow`, `Cancel` | `world/src/host.rs`, test `world/tests/p5d_host.rs` (physics-dev B) | — (utilise `modify-body`, P5a/P5b) | avec S1 ou S3 |
| S5 | App : notices | `app/src/product.rs` (render-dev) | S4 | seule |

Ordre conseillé (2 agents au plus) : vague 1 S1 ∥ S4 ; vague 2 S2 puis S3 (A) ∥ S5 (render-dev) ; barrière complète par
l'orchestrateur. S4 n'édite ni `error.rs` ni `lib.rs` (clés de refus de l'hôte en `MessageKey::from_static`, comme
`world-command-unavailable`) : aucun fichier partagé entre vagues parallèles.

### S1. Reconstruction depuis le snapshot

- `PropagatorSnapshot` gagne `fidelity()` et `instantiate(&self, ctx: &RebuildContext) -> Result<Box<dyn
  RegionPropagator>, WorldError>` ; `RebuildContext { shards, test_mass_categories }` vient de `World`
  (`cfg.threads`, catégories). Pour `NBodySnapshot` : propagateur neuf **de la forme du snapshot** (paramètres de pas,
  champ, config de l'intégrateur portés par le snapshot, jamais de valeur par défaut : modele-dynamique.md § Snapshots),
  puis le `restore` existant. Analytique et figé : copie de la valeur.
- `World::restore_snapshot` : pour chaque région, même niveau → `can_restore` puis `restore` sur le vivant (chemin
  actuel, bits inchangés) ; niveau différent → `instantiate`. Toutes les instances et vérifications d'abord, échange
  ensuite : tout ou rien conservé.
- `RegionPropagator::exact_states_at(&mut self, t_e)` : N-corps = `hard_sync(t_e, false)` puis lecture (état exact,
  pas la sortie dense) ; analytique et figé = `state(i, t_e)`.
- Analytique et figé construits par un changement de niveau rendent `earliest_readable_tdb_s() = Some(t_e)` (champ de
  la valeur, donc dans le snapshot, hors hachage : `pandora-analytic/2` et les hachages attendus ne changent pas).
- `jump_unchecked` : la condition « une région 0 » porte sur la structure, plus sur `fidelity == NBody` (le monde neuf
  est N-corps par construction).

**Critères (tests d'abord, `p5d_restore.rs`)** :
1. Pour N-corps (10⁴ masses-tests de l'échantillon), analytique, figé : restaurer sur le vivant ou instancier depuis le
   même snapshot, puis avancer d'un an → `state_hash` égal bit à bit, même nombre de pas massifs et de sous-pas, à 1, 2,
   3, 6 fils (EF-08, D5).
2. Snapshot d'un type, propagateur vivant d'un autre (monde composé par `from_parts`) : `rewind_to` aboutit, hachage
   égal à l'exécution directe ; refus d'une instance (snapshot corrompu) → monde inchangé.
3. Repli sur l'ancre (politique « ancre seule ») à travers un changement de type : hachage égal (ADR-0021 preuve 2).
4. `exact_states_at` en milieu de bloc : état d'une masse-test égal à la coupe exacte sur une copie (bit à bit), écart à
   la sortie dense ≤ `TOL-37`.
5. Tous les tests existants de `world` passent sans modification d'un hachage attendu.

### S2. Type `set-fidelity`

`kind` `set-fidelity`, `schema_version` 1, charge `{ "region": u64, "level": "NBody" | "Analytic" | "Frozen" }` (forme
serde de `pandora_model::Fidelity`). `validate` : schéma seul (`EventContext` ne porte pas les régions ; le monde juge
la région à l'application). `apply` : un seul `Change::SetFidelity`, aucun objet créé ; `migrate` : identité en v1.

**Critères** : tests unitaires schéma (champ manquant, niveau inconnu, région non entière → refus) ; `builtin` compte
3 types ; diff limité aux trois fichiers ci-dessus, aucune ligne du noyau (CA-40, ENF-09).

### S3. Changement de niveau dans le monde

Séquence (`process_event` aiguille vers `world_fidelity.rs` avant `process_massive` ; `plan_massive` n'est plus
atteint par `SetFidelity`) :
1. Refus avant toute écriture (événement `Skipped`, ADR-0021 règle 6) : région inconnue ; niveau égal au niveau courant ;
   `SetFidelity` accompagné d'autres changements ; vers analytique sans primaire ou avec un orbiteur non lié
   (modele-dynamique.md, « refusé ») ; vers N-corps sans corps massif, avec un objet `Static`, ou primaire hors de
   l'indice local 0.
2. Snapshot « événement » (curseur avant E), puis `exact_states_at(t_e)`.
3. Nouveau propagateur à `t_e` : N-corps = `NBodyRegion::new` avec `t0 = t_g = t_e`, rôles et GM du magasin,
   `dt_max` des masses-tests par `test_mass_dt_max_s` (règle de D61, classe `Massif`) ; analytique =
   `AnalyticRegion::with_masses` (GM du magasin, 0 pour une masse-test) ; figé = `FrozenRegion::new`.
4. Vers N-corps : contrôle de recouvrement à `t_e` de tous les objets de la région (règle O-2 de
   evenements-corps-massifs.md § 5.2, jusqu'à P6).
5. `regions[rank].fidelity` mis à jour (`Arc::make_mut`), moteur remplacé ; rapport avec l'avertissement
   `event-warning-fidelity-not-modelled` vers analytique ou figé (limites de modele-dynamique.md). Échec après l'étape
   2 → restauration du snapshot « événement ».

**Critères (`p5d_fidelity.rs`)** :
1. CA-51 / ENF-22, système fictif à 1 pc : `set-fidelity` planifié, appliqué à `t_e` exact ; saut analytique → N-corps
   nul (bit à bit), N-corps → analytique ≤ 1 m ; système solaire bit-identique avec et sans l'événement fictif.
2. Région solaire (14 corps, échantillon de masses-tests) : N-corps → analytique, saut de chaque objet ≤ `TOL-41`
   (a, e) ; → figé → N-corps : recopie bit à bit ; `check_field_consistency` vrai après retour en N-corps.
3. EF-15 : `Cancel` de chaque transition après application, à 1, 2, 3, 6 fils → hachage égal à la référence (même
   journal privé de E, mêmes enveloppes) ; `Rewind` avant puis ré-avance → hachage égal à l'exécution directe, trois
   allers-retours (ADR-0021 preuves 1, 3, 11).
4. `FrameState::fidelity_by_region` et `regions()` publient le nouveau niveau dès `t_e`, l'ancien avant.
5. `publish` à `t < t_e` après le changement : `earliest_readable_tdb_s() == t_e`, aucune lecture du nouveau modèle
   avant `t_e`.
6. `JumpConfirmed` après un passage en analytique : région N-corps, hachage égal à `World::new_solar` à la même date.
7. ENF-08 : deux exécutions de 10 ans avec `set-fidelity`, `Rewind` et `Cancel` → même hachage.
8. Chaque refus du point 1 : `Skipped`, motif nommé, hachage inchangé.
9. Indicatif, `#[ignore]`, `--release`, jeu complet : durée murale de chaque transition, consignée dans
   `measurements/p5/` (entrée de CA-45 en P6).

### S4. Hôte

- `Submit` : `t_e` ≥ instant du monde → ajout seul ; date présentée ≤ `t_e` < instant du monde →
  `submit_with_progress` ; `t_e` < date présentée → refus `world-event-before-present` (sequences.md § 3, ADR-0021 point 5).
- `SubmitNow { kind, payload }` (nouvelle variante, ADR-0022 point 5) : en marche, `t_e` = instant du monde, ajout
  seul ; en pause, `t_e` = date présentée, par `rebuild` si le monde est en avance.
- `Cancel` : `cancel_with_progress`.
- Rappel commun : `Progress` 0 puis fractions puis 1 (toujours clos) ; `compute_s` mesuré par tranche (seule lecture de
  l'heure murale, exemption D5) ; `stop` = `shared.stop` ; horloge figée à la date présentée pendant le rejeu, reprise à
  l'heure murale de la fin avec facteur et pause d'avant ; cache de présentation non rafraîchi pendant le rejeu.
- Notices : `EventApplied`, `Report`, `EventSkipped` des rapports de rejeu ; erreurs → `Rejected`.

**Critères (`p5d_host.rs`)** : `SubmitNow` en marche à 1 an/s → aucun rejeu (`last_replay_wall_s` inchangé, aucun
snapshot invalidé), `t_e − t_présenté ≤ 32 j` ; en pause → `t_e` = date présentée exacte ; `modify-body` sur un corps
massif avec `t_présenté < t_e` → horloge ramenée à `t_e`, saut ≤ 32 j (ADR-0022 « Effets », précurseur de CA-45) ;
`present_tdb_s()` constant pendant un `Cancel` long ; `stop()` pendant un `Cancel` de 10 ans rend la main en moins de
deux tranches, monde et journal d'avant (ADR-0021 preuve 9) ; `Submit` avant la date présentée → `Rejected`, journal
inchangé ; état final par l'hôte = état par appels directs au `World` (hachage).

### S5. App

`collect_notices` traduit `EventSkipped` (sévérité `Warning`, clé du motif) et `Notice` (`Info`) en `HostNoticeView` ;
`EventApplied` et `Progress` restent ignorés jusqu'à U2/U3. **Critère** : test unitaire de la conversion, sur le modèle de
`the_sample_fallback_becomes_a_warning_banner_with_the_missing_path` ; `dispatch` inchangé (ses tests `Submit`/`Cancel`
passent).

## 3. Risques et points durs

| Risque | Parade |
|---|---|
| Instance neuve ≠ restauration sur le vivant (état caché hors snapshot : `resume`, anneau, tampons, config de l'intégrateur) | S1 critère 1 ; un champ manquant au snapshot est une erreur, pas un défaut |
| Lecture par sortie dense au lieu de l'état exact (écart ≤ 1 m qui fausserait CA-51) | `exact_states_at` = coupe ; S1 critère 4 |
| `Jump` refusé après un passage en analytique (condition actuelle sur le niveau) | S1 ; S3 critère 6 |
| Présentation à `t < t_e` lisant le nouveau modèle à rebours | `earliest_readable_tdb_s = t_e` ; saut d'horloge déjà géré par `produce` |
| Orbite non liée dans le jeu complet (comète, objet interstellaire) : l'événement entier est ignoré | Règle « refusé » de modele-dynamique.md ; motif nommant l'objet ; à constater sur le jeu complet (S3 critère 9) |
| Saut > 1 m pour `a/(1 − e)` grand (comètes) | Tolérance par objet `TOL-41`, le 1 m d'ENF-22 reste exigé pour le système fictif |
| Hachage : un nouveau champ haché casserait les hachages attendus | `readable_from` hors hachage ; S1 critère 5 |
| Verrou du monde tenu pendant un long rejeu | Connu (ADR-0021 « Risques ») ; image de secours, `stop` entre tranches |

## 4. Physique

`modele-dynamique.md` (§ Régions analytiques et figées, § Snapshots et reprise) et `TOL-41` suffisent pour le chemin
et les tolérances. Une seule question, non bloquante, pour l'astrophysicist (voir § 5).

## 5. Décisions

**Prises (mineures)** : `instantiate` sur le snapshot plutôt qu'une fabrique dans `World` (un seul chemin de restauration,
le `restore` existant) ; restauration sur le vivant gardée à niveau égal ; `exact_states_at` dans le trait ;
`readable_from` hors hachage ; niveau inchangé → `Skipped` ; `SetFidelity` seul dans son événement ; primaire hors
indice 0 → `Skipped` (pas de réordonnancement) ; `dt_max` par la règle de D61 ; recouvrement de toute la région vers
N-corps ; avertissement `event-warning-fidelity-not-modelled` ; charge utile en forme serde de `Fidelity` ;
`HostCommand::SubmitNow` ; refus de l'hôte sans toucher `error.rs`.

**Owner** : aucune décision bloquante. Une, pour U3 : proposer `set-fidelity` sur la région solaire réelle dans
l'interface (le noyau le permet, ENF-22) ou seulement sur les régions fictives ou générées. Recommandation : le
proposer avec l'avertissement « non modélisé », vers figé et retour en N-corps sans réserve, vers analytique en
signalant que les lunes deviennent des coniques autour du Soleil.

**Astrophysicist** : « Pour un passage analytique ou figé → N-corps de la région solaire, le N-corps est reconstruit
à `t_e` avec `t_g = t_e`, prédicteurs neufs et `dt_max` des masses-tests donné par la règle de D61. Confirmez-vous que
cette règle s'applique telle quelle, et la liste des limites à signaler (§ Limites du niveau analytique) suffit-elle
pour une région réelle en analytique ? »

**Documents alignés après le lot** (solution-architect, fait le 2026-11-10) : `contrat-api-e1.1.md` (`PropagatorSnapshot`,
`RegionPropagator::exact_states_at`, `HostCommand::SubmitNow`), `sequences.md` § 3 (« première frame non envoyée »
remplacé par ADR-0022 point 5).
