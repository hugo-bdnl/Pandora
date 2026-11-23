# ADR-0021 : Journal d'événements propre au monde — `Rewind` ne le touche pas, `Cancel` reste toujours possible

- Statut : Accepté (2026-11-04, décisions owner D53 à D55)
- Décideurs : owner (Hugo), solution-architect ; recommandation physics-dev (lecture b) ; à relire : physics-dev,
  astrophysicist, qa-engineer
- Portée : précise ADR-0005 ; remplace en partie ADR-0015 (§ 1 : « journal et file d'événements ; compteurs
  d'identifiants ») ; précise ADR-0014 point 1 (journal exporté). Lié : ADR-0022 (masses-tests).

## Contexte
EF-08 : retour à S → état bit-identique. EF-15 : après annulation, état bit-identique à celui obtenu sans l'événement, au
même instant. ADR-0005 : rejeu « état initial + journal ». ADR-0014 : un scénario = T0 + journal. ADR-0015 § 3 : les
snapshots sont un cache, en évincer ralentit et ne casse jamais. Mais ADR-0015 § 1 range « journal et file » **dans**
le snapshot. Pris à la lettre, § 1 contredit § 3 : le journal de l'ancre est vide, donc « ancre + journal » ne rejouerait
rien, et le journal obtenu dépendrait du snapshot choisi, donc du temps de calcul et des évictions.

État du code (f98a7a7), `WorldSnapshot` ne porte que `t_tdb_s`, `store`, `propagators` :

| Élément | Dans le snapshot ? | Conséquence |
|---|---|---|
| `Engine::locals`, `World::index`, `World::regions` | Non | Justes tant qu'aucun événement n'ajoute ou ne retire d'objet ; `rewind_to` après un ajout les laisse faux |
| `NBodySnapshot::locals` (indices côté propagateur) | Oui | Diverge alors de `Engine::locals` |
| `ObjectStore::next_id` | Oui, dans `store` | **Recule** à la restauration : un id déjà pris par un événement à venir du journal serait réattribué |
| `massive_template`, `forces`, GM et rayons de `TestMassConfig` | Non | Sans effet en P5a ; exigés en P5b (§ Préalables) |

## Options considérées
Journal face à `Rewind` :

| Option | Pour | Contre | Sources |
|---|---|---|---|
| (a) Journal du snapshot restauré | Lettre d'ADR-0015 § 1 ; `Rewind` efface aussi | **Dépend du cache** : un événement planifié soumis entre deux snapshots survit ou non selon le snapshot retenu, donc selon cadence et éviction (viole ADR-0015 § 3, ENF-08) ; ancre + journal impossible | ADR-0015, ADR-0014 § Preuves P5 |
| (a') Troncature déterministe : `Rewind(t)` retire tout événement d'époque > t | Déterministe ; simple à expliquer | Détruit le futur planifié, y compris jamais atteint ; revoir un impact impose de le recréer ; `Rewind` devient destructif et sans retour ; la démo EF-30 rembobinée n'a plus d'impact | EF-30 |
| **(b) Journal propre au monde, `Rewind` ne le touche pas** | État = fonction pure de (ancre, journal), quel que soit le cache ; annuler et revenir restent distincts (EF-15, EF-08) ; (a') s'obtient par `Rewind` + `Cancel`, l'inverse est impossible ; export = entrée exacte du rejeu | Remplace ADR-0015 § 1 sur ce point ; événements futurs à réévaluer si le passé change (règle 6) ; snapshots à invalider (règle 5) | ADR-0005 ; Fowler, Event Sourcing (cité par ADR-0005) |

`Cancel` d'un événement plus ancien que le plus ancien snapshot « événement » :

| Option | Pour | Contre |
|---|---|---|
| **Repli : snapshot valide le plus récent, l'ancre au pire, puis rejeu** | EF-15 sans exception ; ADR-0015 § 3 ; l'ancre n'est jamais évincée et précède tout événement (un `Jump` vide le journal) | Attente possible |
| Refus au-delà du dernier snapshot événement | Attente bornée | Contredit EF-15 ; annulabilité dépendante du cache, arbitraire pour l'utilisateur ; **ne gagne presque rien** (ci-dessous) |
| Plus de places « événement » | Simple | Sans effet sur l'attente (ci-dessous) |
| Rejeu local si E ne touche qu'une masse-test (les autres sont bit-identiques, ADR-0022) | Coût quasi nul | Second chemin de restauration à prouver ; à ne rouvrir que si la mesure l'exige |

**Chiffrage.** Tout snapshot postérieur à `t_e` contient E, donc est invalide : le rejeu couvre toujours
[`t_S`, maintenant], avec `t_S` ≤ `t_e`. **Le coût est fixé par l'âge de l'événement, pas par la présence d'un snapshot
juste avant lui.** Le « ≤ 1 s garanti » de budget-performance.md § 4.1 vaut pour `Rewind`, **pas pour `Cancel`**.

Seules mesures disponibles : [masses-tests-pas-decouples.md § 8](../physics/masses-tests-pas-decouples.md) (lot P3,
`r1`, 10⁴ masses-tests, machine de développement, **indicatif, hors campagne Q3**) : 0,85 s par an avec 1 fragment,
0,31 s avec 6, massif 13 ms par an. Majorant retenu, massif ajouté : 0,86 et 0,32 s par an. Plage complète 1976-2076 :
101 ans (EF-07).

| Distance entre `t_S` et l'instant courant | 6 fils | 1 fil |
|---|---|---|
| 1 an | ≈ 0,3 s | ≈ 0,9 s |
| 10 ans | ≈ 3,2 s | ≈ 8,6 s |
| 50 ans | ≈ 16 s | ≈ 43 s |
| 101 ans (pire cas, ancre) | ≈ 33 s | ≈ 87 s |

Sur `r1`, 1 s de calcul ≈ 3 ans simulés à 6 fils : les 40 places « récent » couvrent ≈ 124 ans, soit toute la plage. Le
repli sur un snapshot récent ou historique est donc la règle ; l'ancre seule reste un cas de cache évincé ou invalidé,
et son surcoût est au plus le préfixe [T0, `t_e`], à ajouter à un coût déjà dû.

**NON VÉRIFIÉ** : aucune mesure de `Cancel` ni de ré-intégration longue (`measurements/` n'a rien, `last_replay_wall_s`
n'est relevé par aucun banc) ; effet des rencontres proches du jeu complet (non extrait), des synchronisations dures
rejouées et de la prise de snapshots pendant le rejeu. Pour une scène massive plus grosse, seul repère mesuré : `bench`,
300 corps, massif seul, 0,60 s par an à 6 fils et 2,2 s par an à 1 fil (CA-23).

**Protocole de mesure (P5a, résultat dans `measurements/p5/`)** : scénario `pandora-lab` (ADR-0017) ou test `#[ignore]`,
`--release --locked`, machine au repos, 10⁴ masses-tests ; distance de 1, 10, 50, 100 ans ; politique par défaut, puis
ancre seule (`event_slots`, `recent_slots`, `history_slots` à 0) ; 1, 2, 3, 6 fils ; médiane de 5, lue dans
`SnapshotStats::last_replay_wall_s`. Critère `[proposition architecte]` : débit de rejeu ≥ 1 an/s (ENF-05) au pire, soit
≤ 101 s sur la plage. Échec : rouvrir l'option « rejeu local ».

## Décision
**Option (b) et repli systématique : l'état est une fonction pure de (ancre, journal), `Rewind` navigue sans modifier le
journal, `Cancel` retire un événement du journal puis reconstruit, sans jamais refuser pour une raison de cache.**

1. **Propriété.** `World` possède `log: EventLog`, seule source de vérité, et les compteurs monotones `next_event_id`,
   `next_seq`, `next_runtime_object_id`. Rien de cela n'est dans un snapshot ni restauré. Le journal contient passé et
   futur ; `Rewind` ne le change pas. Un `Jump` (nouveau scénario, ADR-0015) le vide, avec notice s'il n'était pas vide.
2. **Ordre.** `EventKey = (epoch_tdb_s, seq)`, comparé par `f64::total_cmp` puis `seq`. `advance_to(t)` applique, dans
   cet ordre, chaque événement de clé > curseur et d'époque ≤ t : l'état à `t_e` est **après** E. Le curseur `applied:
   Option<EventKey>` remplace l'indice de journal, qui ne survivrait pas à une insertion ou un retrait.
3. **Contenu du snapshot** (remplace la ligne d'ADR-0015 § 1). Ajouter `applied`, `locals: Vec<Arc<Vec<ObjectId>>>`
   (par région), `regions: Arc<Vec<Region>>`. `Engine::locals` passe en `Arc`. `index` n'est pas sauvegardé, il est
   recalculé depuis `locals` à la restauration. `WorldSnapshot::bytes` compte une seule fois chaque `store`, `locals`,
   `regions` distinct (le commentaire « non compté » devient faux dès qu'un événement change le magasin).
4. **Validité.** S précède la clé k si `S.t_tdb_s` ≤ `k.epoch_tdb_s` et `S.applied` < k. Seul un snapshot qui précède k
   peut servir à reconstruire après un changement du journal en k. `SnapshotRing::invalidate_from(k)` retire les autres
   (jamais l'ancre). Le hachage D7 reste sans journal : le journal est une entrée, pas un état.
5. **Primitive unique `rebuild`** (`cancel`, `submit` rétroactif), de cible `target` = instant courant du monde :
   capture de secours de l'état courant ; candidats du plus récent au plus ancien parmi ceux qui précèdent k, l'ancre en
   dernier ; restauration ; journal modifié ; `invalidate_from(k)` ; avance par tranches ≤ `SLICE_MAX_S`. Échec numérique
   du rejeu : retour à la capture de secours et à l'ancien journal, refus notifié, les snapshots retirés sont perdus
   (cache). `Cancel` d'un événement non encore appliqué (clé > `applied`) : retrait seul, aucun rejeu.
   `submit` à `t_e` ≥ instant du monde : ajout seul. `t_e` < ancre : refus. L'hôte garde le refus de `t_e` antérieur à
   la date présentée (sequences.md § 3) ; `t_e` entre date présentée et instant du monde passe par `rebuild`.
6. **Événement devenu inapplicable.** Si une cible manque ou si un changement échoue, à la première application comme au
   rejeu : l'événement reste au journal, statut `Skipped` + raison, notice, l'état reste celui d'avant lui (restauration
   du snapshot « événement » si un changement partiel avait eu lieu), le curseur passe. Jamais d'arrêt de la simulation.
   Ce choix est déterministe, donc rejoué à l'identique. Les statuts vivent dans `World`, pas dans le snapshot : le
   préfixe restauré est inchangé (règle 4), les statuts de clé > `applied` sont effacés.
7. **Identifiants.** `EventId` et `seq` ne sont jamais réutilisés. L'`ObjectId` d'un objet créé est attribué à `submit`
   depuis `next_runtime_object_id` et porté par la charge utile (ADR-0014), jamais lu dans `store.next_id()`, qui recule
   à la restauration. Un `AddObject` rejoué ou importé porte `next_runtime_object_id` à max(valeur, id + 1).
8. **Événements de simulation (P6).** Ce sont des conséquences, pas des commandes : `Rewind` et `rebuild` retirent du
   journal ceux de clé au-delà du point restauré, la détection les reproduit. `to_scenario` n'exporte que
   `EventOrigin::User`, passés et futurs ; l'import refuse `Simulation`. À époque égale, l'utilisateur passe d'abord
   (le `seq` d'un événement de simulation n'est pas reproductible). Les `ObjectId` qu'ils créent sont une fonction pure de
   l'état et du journal ; aucun identifiant non reproductible n'entre dans le hachage D7. `Cancel` d'un événement de
   simulation : refusé, on annule sa cause (décision owner O3 ; corrige « annulable » de sequences.md § 4).
9. **Rejeu et cache.** Le rejeu compte son temps de calcul : après chaque tranche, l'appelant fournit la durée mesurée
   (`host.rs` reste le seul à lire l'heure murale, exemption D5) et `account_compute` s'applique, sinon un `Cancel`
   long vide le cache et le suivant repart de loin. Les prises de snapshot ne changent pas l'état (ADR-0015 § 2).
10. **Hôte (P5d).** `World::cancel` et le `submit` rétroactif ont une variante à rappel `FnMut(f64) -> ReplaySlice` :
    fraction en entrée ; `compute_s` et `stop` en sortie. `Progress` est émis comme pour `Rewind` ; horloge figée à la
    date présentée au début, reprise à l'heure murale de la fin (comme I3) ; image de secours gelée ; `stop` testé entre
    deux tranches pour que l'arrêt de l'application n'attende pas la fin du rejeu.

### Préalables, par lot
- **P5a** : règles 1 à 7, 9. Le contrat d'`EventLog::due_in` devient « clé > curseur, époque ≤ t ».
- **P5b** : `NBodySnapshot` doit porter GM, rayons, primaire et 1PN en vigueur, `massive_template` et le nombre de corps
  de l'anneau : à ajouter avec les événements massifs, avec un test par champ.
- **P5d** : `set-fidelity` change le type du propagateur : `restore` ne peut plus se faire sur le propagateur vivant, et
  le repli sur l'ancre échouerait. Il faudra reconstruire le propagateur depuis le snapshot, avant d'ouvrir `set-fidelity`.

### Preuves exigées (P5a sauf mention)
Référence d'EF-15 : monde reconstruit depuis l'ancre avec **le même journal privé de E, mêmes enveloppes** (ids et `seq`
conservés), pas une seconde saisie, où les ids différeraient.

| # | Test |
|---|---|
| 1 | `Rewind` avant `t_e` : journal inchangé (égalité de valeur) ; ré-avance : hachage D7 égal à l'exécution directe ; trois allers-retours |
| 2 | Indépendance du cache : même séquence d'opérations avec politique par défaut, plafond bas, ancre seule : journal et hachage égaux |
| 3 | `Cancel` après application, 1/2/3/6 fils : hachage égal à la référence, même instant ; provenance et valeur d'origine rétablies (ENF-24) |
| 4 | `Cancel` d'un événement à venir : hachage inchangé, aucun rejeu |
| 5 | 25 événements, `Cancel` du premier (hors des 10 places) et ancre seule : hachage égal à la référence |
| 6 | Ajout, retrait, retrait + ajout à nombre égal, puis `Rewind` de part et d'autre : `state_of` et `publish` justes pour chaque objet, `locals` et `index` cohérents, y compris après `Cancel` |
| 7 | `Cancel` de E1 dont dépend E2 : E2 `Skipped`, notice, hachage égal à la référence ; E2 reste au journal et exporté |
| 8 | Événement à deux changements dont le second échoue : état égal à « sans l'événement » |
| 9 | Échec provoqué pendant `rebuild` : état, journal et hachage d'avant, refus notifié |
| 10 | Après `Cancel` ou `submit` rétroactif, aucun snapshot invalide n'est proposé ; deux événements au même `t_e` : `Cancel` du second repart d'un snapshot où le premier est appliqué |
| 11 | `Rewind(t_e)` exact : état après E ; `Rewind` juste avant : état avant E, E rejoué à la ré-avance |
| 12 | `Rewind` puis apparition : `ObjectId` distinct de tout id du journal ; `EventId` non réutilisé après `Cancel` |
| 13 | `Cancel` long puis second `Cancel` proche : le cache s'est repeuplé (compteurs de `SnapshotStats`), attente courte |
| 14 | ENF-08 : deux exécutions de 10 ans avec événements, `Rewind` et `Cancel` : hachage égal |
| 15 | `Jump` : journal vidé, notice si non vide |
| 16 | P8 : export après `Rewind` avec futur au journal, import, même durée : hachage égal ; `Simulation` exporté refusé. P6 : impact rejoué identique après `Rewind` ; `Cancel` de l'impact refusé |

## Ce que voit l'utilisateur (décisions owner)
**O1, retour arrière.** (b, recommandé) Revenir en arrière rembobine : les événements restent programmés et retombent à
l'identique quand le temps repart ; on peut revoir un impact autant de fois qu'on veut ; seul « Annuler » efface. Si on
change le passé, les événements suivants restent programmés ; ceux devenus impossibles sont ignorés et signalés.
(a') Revenir en arrière efface tout ce qui suit la date choisie, y compris ce qui était planifié et jamais arrivé ; pour
revoir un impact, il faut le recréer.

**O2, annulation ancienne.** (recommandé) Tout événement de la liste s'annule ; plus il est ancien, plus c'est long,
avec une barre de progression : ordre de grandeur 0,3 s par année simulée écoulée depuis l'événement, environ 30 s au
pire à 6 fils (chiffre indicatif, à confirmer par la mesure de P5a). Variante : refuser au-delà des 10 derniers événements,
sans gain réel d'attente pour ceux qui restent annulables.

**O3, impact (P6).** (recommandé) Un impact ne s'annule pas directement : on annule ce qui l'a provoqué. Variante :
« traverser » la cible, ce qui contredit la physique réelle du projet et EF-25. Cette règle restreint EF-15 aux
événements de l'utilisateur : à acter.

## Conséquences
- Plus facile : scénario, rejeu et annulation partagent un seul chemin ; `Rewind` reste non destructif ; ADR-0014 § Preuves
  P5 (rejeu depuis l'ancre) devient réalisable tel quel.
- Plus difficile : statut `Skipped`, invalidation des snapshots, cohérence `Arc` de `locals` ; une liste d'événements
  avec passé et futur pour U3.
- Risques : attente de `Cancel` longue (mesure ci-dessus) ; verrou du monde tenu pendant le rejeu (panneau d'objet, suivi
  P4 déjà ouvert) ; `Cancel` n'a pas de « refaire » : un événement annulé disparaît du journal et de l'export.
- Documents à aligner à l'acceptation, hors de `docs/adr/` : budget-performance.md § 4.1 (contenu, coût d'annulation),
  sequences.md § 3 et § 4, contrat-api-e1.1.md (`EventLog`, `World`), en-tête de `time_travel.rs`.

## Amendement (2026-11-23, ADR-0029, D109)

Règle 3 (contenu du snapshot) complétée ([ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) point 4) : `locals` reflète la structure en sous-systèmes (indice local `Member { system, member }`), et le snapshot porte la liste des sous-systèmes non dissous. La dissolution d'un sous-système est un événement de simulation (`dissolve-subsystem`) : la règle 8 s'y applique (retirée par `Rewind` et `rebuild`, recalculée au rejeu). `can_restore` refuse une structure incohérente.
