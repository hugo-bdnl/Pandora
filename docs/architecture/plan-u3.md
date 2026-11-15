# Plan du lot U3 : événements depuis l'interface (formulaires, journal, rapport d'impact, avertissements)

**Livré (2026-11-15) :** code `4fd26e8`, barrière 1685/1685. Commits clés : `d7fc60d` (U3a couture), `c88a07f` (U3p),
`df09368`, `387229b`, `81602f2`, `8a9650e`, `398ddf7` (U3b à U3f), `293c2fb` et `5cc35d0` (revues), `36904e7` (U3g
mesures), `41dc771` (défauts vus à l'écran). Écarts principaux : un état « maintenant » (position, vitesse, tir visé)
n'est accepté qu'en pause ; position et vitesse seulement « maintenant » ; notices `Info` fermées après 8 s ; index
partagé du journal (`ui::event_index`) ; exposant négatif écrit `10^-8`. Détail au § 10 ; amendements A-20 à A-27, W-7,
W-8 insérés le 2026-11-15 (contrat révision 6, workspace révision 4, `sequences.md` § 6, `budget-performance.md` § 2.5).

**Statut : à exécuter.** Quatre décisions sont à remonter à l'owner (§ 0). Q1 est attendue avant la vague 3. Q2, Q3
et Q4 sont attendues avant la vague 2 ; sans réponse, une valeur par défaut est indiquée pour chacune.

_solution-architect, 2026-11-14. État du code : commit `51ac485` (barrière 1489/1489). HEAD `585f051` ne change que
la documentation (D74). Exécutant : ui-dev, deux agents au plus, tests écrits d'abord et vus en échec, puis une passe
`reviewer`. Un sous-lot de physics-dev (U3p) touche `world` et `model`. Le lot R3 (render-dev) tourne en parallèle
(D74). La couture avec R3 est décrite au § 2.2. Les amendements de contrat et de workspace sont proposés au § 3.3 ; ce
plan ne modifie aucun de ces documents. **Aucun ADR nouveau** : aucune décision de ce lot ne change une règle d'un ADR
accepté. Q3 option C passe par la pause et respecte ADR-0022 point 5 ; les autres décisions restent dans l'interface._


**Décisions (2026-11-15).** Owner : Q1 = regrouper par paire (D75), Q3 = pause pendant la saisie (D76). Orchestrateur : Q2 = oui (section « Avancé », +0,2 j), Q4 = case « Mettre en pause à l'impact » cochée par défaut ; écart de charge accepté ; A-20 à A-27, W-7, W-8 acceptés ; couture § 2.2 acceptée (U3a seul en vague 0, puis `product.rs`, `lib.rs`, `bridge.rs` à R3).

## 0. Décisions à remonter à l'owner

Vérifié : ni `docs/adr/` (0001 à 0024) ni `decisions-owner.md` (D01 à D74) ne fixent ces points. Décisions liées :
- D53 : le journal reste au retour arrière ;
- D54 : on annule la cause, pas l'impact ;
- D55 : une masse-test reste sans gravité, et le formulaire l'indique ;
- D57 : un saut sur un système modifié demande confirmation ;
- D62 : une masse inconnue est absorbée ;
- ADR-0022 point 5 : `SubmitNow` ;
- EF-29b : un avertissement par entrée.

### Q1. Avertissements « rupture par marée » répétés (ligne SUIVIS « U3 (owner) »)

Un corps sur une orbite qui plonge sous la limite de Roche à chaque révolution produit un avertissement par entrée
(EF-29b). Le test `h6_threads_and_cadence_change_neither_the_warnings_nor_the_hash` en compte **439 en un an**.
À 1 an/s, cela donne 439 avertissements par seconde. Le bandeau, limité à 64 notices, n'affiche alors plus que ces
avertissements.

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| A. Une notice par entrée | 439 notices par seconde à 1 an/s ; les autres messages sont chassés du bandeau | 0 | EF-29b appliquée au mot, interface inutilisable dans ce cas |
| **B. Regroupement par paire** (recommandé) | Une ligne par couple (corps, primaire), par exemple « Rupture par marée non simulée : Rocher sous la limite de Roche de la Terre, 439 entrées, dernière le 2027-03-02 », avec un bouton « Voir le rapport » (dernière entrée). Dans le journal, une ligne par paire, qui se déplie | Inclus (U3e, U3f) | Chaque entrée reste au journal du monde et compte : le critère d'EF-29b, testé par P6, ne change pas |
| C. Seule la première entrée par paire est signalée | Une seule notice ; les suivantes sont comptées dans le journal, sans notice | Inclus | Une nouvelle entrée après une longue sortie passe inaperçue |

**Recommandation : B.** C'est une règle d'affichage seulement, réversible, sans changement de physique ni de journal.
Attendue avant la vague 3, car U3e et U3f en dépendent.

### Q2. Proposer le changement de fidélité (`set-fidelity`) dans l'interface ? (question P5d, ligne SUIVIS)

Ce changement permet de passer la région solaire réelle en mode analytique (coniques de Kepler, sans interaction
entre planètes) ou en mode figé (ADR-0013, ENF-22). Le rapport porte alors l'avertissement
`event-warning-fidelity-not-modelled`.

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| A. Non proposé en E1.1 (scénarios seulement) | Rien de nouveau | 0 | ENF-22 n'est visible qu'en lecture (badge de fidélité d'U2) |
| **B. Proposé dans une section « Avancé » du formulaire** (recommandé) | « Fidélité de la région : N-corps, analytique, figé », avec une explication et l'avertissement « non modélisé » dans le rapport ; annulable comme tout événement | + 0,2 j (U3c) | Un utilisateur peut dégrader la précision en connaissance de cause |

**Recommandation : B**, comme le recommandait déjà le plan P5d. Sans réponse avant la vague 2 : A.

### Q3. Que veut dire « maintenant » quand le temps défile ?

Le monde calcule en avance sur l'image affichée : de 0,25 s de temps réel, et jusqu'à 32 jours simulés à 1 an/s
(31 jours mesurés, `measurements/p6/ca45-summary.md`). Selon ADR-0022 point 5, `SubmitNow` en marche place
l'événement à l'instant du **monde**, pas à la date affichée. Pour un tir visé, la date d'impact est calculée depuis
la date affichée. Le tir échoue si l'impact tombe dans cette avance : le tir de démonstration (impact 20 jours après le
départ) échouerait donc à 1 an/s.

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| A. ADR-0022 tel quel | En marche, l'événement s'applique jusqu'à 32 jours après la date affichée ; le journal montre la vraie date. Le tir visé « maintenant » est désactivé en marche (il faut une date ou la pause) | 0 | Écart visible à grande vitesse ; une contrainte de plus pour le tir visé |
| B. Pause, envoi, reprise à la validation | L'événement tombe à la date affichée, à deux images près (≈ 12 jours à 1 an/s, 1/30 s à 1 s/s) | Inclus | Un court recalcul (barre de progression) quand le monde était en avance |
| **C. Pause pendant la saisie** (recommandé) | Ouvrir un formulaire met le temps en pause. « Créer » applique l'événement **exactement** à la date affichée, puis le temps reprend s'il défilait. Fermer sans créer le fait aussi reprendre | Inclus | Le temps s'arrête pendant la saisie (comme dans Universe Sandbox, **NON VÉRIFIÉ**) |

**Recommandation : C.** La date est exacte, la règle est simple, et le tir visé fonctionne à toute vitesse. Aucune
règle d'ADR ne change : c'est `SubmitNow` en pause (ADR-0022 point 5). Sans réponse avant la vague 2 : A.

### Q4. Mettre en pause à l'impact ?

À 1 an/s, l'impact d'un météore créé par l'utilisateur passe en moins d'une image. Le rapport s'ouvre seul (§ 2.6),
mais la scène a déjà avancé de plusieurs jours.

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| A. Pas de pause automatique | Le rapport s'ouvre, le temps continue | 0 | L'instant de l'impact est manqué à grande vitesse (les boutons −1 j existent) |
| B. Pause à chaque impact | Toute fusion arrête le temps, même une collision entre masses-tests | Inclus | Interruptions fréquentes avec 10⁴ masses-tests |
| **C. Case « Mettre en pause à l'impact » dans le formulaire de création**, cochée par défaut (recommandé) | Pause quand la date affichée atteint l'impact d'un corps créé ainsi | + 0,15 j (U3f) | Pause à deux images au plus après l'impact (≈ 12 jours à 1 an/s). Une pause exacte demanderait une commande d'hôte « pause à t » (+ 0,3 j physics-dev), non proposée |

**Recommandation : C.** Sans réponse avant la vague 2 : A.

## 1. Périmètre

**Dans U3**

| Élément | Référence | Sous-lot |
|---|---|---|
| Couture avec R3 : types de vue, état de `Ui`, crochets dans `ui.rs` et `product.rs`, `SubmitNow` | § 2.2, A-20 à A-22 | U3a |
| Clés `event-*`, `impact-*`, `crater-*`, `regime-*`, `debris-*`, `roche-*`, `tidal-*`, `spawn-*`, noms des modèles et des types d'événement ; test statique | EF-33, ADR-0016, plan P6 § 10 | U3b |
| Vue du journal sans blocage (`HostHandle::events`), état local de l'objet (`SelectedState::local`), clé distincte de la notice D57 `Info` | A-23 à A-25 | U3p (physics-dev) |
| Formulaires : modifier (EF-16 à EF-19), créer (EF-21 à EF-23), supprimer (EF-20), fidélité (si Q2 = B) ; maintenant ou à une date (EF-14) ; refus locaux avec message | EF-14, EF-16 à EF-23, D55, Q3 | U3c |
| Branchement dans `app` : vue du journal, limites et préréglages tirés de `content`, conversion de date, routage `SubmitNow` ; tests de contrat avec `content` | A-21, A-22 | U3d |
| Journal des événements : statut, motif d'un événement ignoré, annulation (EF-15, D54), regroupement des avertissements de marée (Q1) | EF-14, EF-15, EF-29b | U3e |
| Rapport d'impact et avertissements : fenêtre du rapport, badges de chaque grandeur, mentions, rapport retenu jusqu'à la date affichée, notices ; inspecteur (L et T d'une étoile, boutons d'événement) ; pause à l'impact (Q4) | EF-18, EF-19, EF-26 à EF-29b, EF-44 | U3f |
| Mesures : CA-45 depuis l'interface, EF-19 en moins de 1 s, coût de l'interface, contrôle à l'écran ; tir visé sur la Lune, du formulaire au rapport | CA-45, ENF-01 | U3g |

**Hors lot**

| Élément | Lot | Raison |
|---|---|---|
| Sauvegarde, chargement, scénario de démonstration EF-30 | U4 | Spec § 6.1 ; U3 prépare EF-30 (le rapport s'ouvre seul, § 2.6) |
| Détection, fusion, lois d'impact, règle de Roche | P6 (livré) | U3 affiche ces résultats ; aucune physique n'est modifiée |
| Motifs de `EventError::{InvalidPayload, AimFailed}` en clés i18n (aujourd'hui du texte français) | physics-dev, lot à fixer | Touche `events`, `content` et `world` ; U3 empêche les cas courants par ses refus locaux et affiche le motif brut après un libellé traduit (§ 8) |
| Croissance du journal du monde sous des entrées de Roche répétées (439 par an) | physics-dev | Question de mémoire du noyau, pas d'affichage |
| Pause exacte à l'instant d'un impact (commande d'hôte « pause à t ») | non proposé | Q4, option non retenue |
| Sélection des étoiles et des masses-tests | après R3, D68 | Inchangé depuis U2 |

**Lignes de `docs/SUIVIS.md` traitées**

| Ligne (résumé) | Traitement |
|---|---|
| U3 : clé `event-warning-star-mass-range` et motif « hors domaine » | **Absorbée** (U3b). Le motif `provenance-reason-star-mass-out-of-range` est **déjà** enregistré (`main.ftl:49`, lot U2) : cette partie de la ligne est close |
| U3 (owner) : un `tidal-warning` par révolution (439 par an) | **Remontée à l'owner** (Q1) ; affichage en U3e et U3f |
| U3 : clés `tidal-distance`, `event-aim-failed`, `event-aim-unavailable` | **Absorbée** (U3b) |
| P5d / U2 : masse < 1 kg acceptée à `submit` | **Absorbée** (U3c). Constat à `51ac485` : `modify.rs:191` (`validate`) refuse déjà moins de 1 kg quand la cible massive existe au moment de la saisie. Reste le cas d'une cible créée par un événement planifié. Le formulaire refuse localement toute masse < 1 kg pour une cible massive, avec un message (test c4) |
| CA-45 : machine non renseignée ; « U3 refait la mesure depuis l'interface » | **Absorbée** (U3g, § 6.2). Sans `PANDORA_MACHINE`, le résumé est marqué « mesure non officielle » au lieu d'écrire « non renseignée » |
| U2 (D57) : la notice `Info` réutilise la clé du refus | **Absorbée** : nouvelle clé `world-jump-changes-dropped` (U3p côté hôte, U3b pour les textes, U3f pour le bandeau) |
| U2 / U3 (P5d) : `event-warning-fidelity-not-modelled`, `event-report-set-fidelity` | **Absorbée** (U3b) |
| U2 / U3 (P5d) : `Submit` daté juste devant la date présentée, refusable en marche | **Absorbée** : « maintenant » passe par `SubmitNow` (Q3). Une date passée est refusée localement (`ui-event-date-past`) ; le refus de l'hôte reste affiché |
| U2 / U3 (P5d) : question owner sur `set-fidelity` | **Remontée à l'owner** (Q2) |
| U2p : `rule.inputs` d'une fusion désigne la valeur fusionnée | **Laissée, explicitement** : c'est un détail du badge de l'inspecteur (ligne U2e), sans critère U3 |
| Revue vague 4 : tir visé non mesuré avec masses-tests, coût du tir recalculé à chaque rejeu | Laissée (physics-dev). Le tir de U3g (§ 6.3) est consigné à titre indicatif |
| U2 : clé `ui-region-<nom>` par région ; `is_occluded` dans `pick` ; patience côté `world` pour `state_of` ; `log` absent d'`ui` | Laissées (hors U3) |

## 2. Décisions d'architecture du lot

### 2.1 Disposition et flux par image

Disposition, dans le style d'U2 : chaque élément est un `egui::Area` ancré au bord, sauf les deux fenêtres.

| Zone | Contenu | Fichier |
|---|---|---|
| Barre du haut, à droite (avant la langue) | Bouton « Événements » : ouvre le panneau (1 clic) | `ui.rs` (U3a) |
| Panneau de gauche, sous la recherche | Deux onglets : « Créer » (choix du type, puis formulaire) et « Journal » (liste, annulation) | `panels/events.rs` (journal), `panels/event_form/*.rs` (formulaires) |
| Panneau du corps (droite) | En plus : luminosité et température d'une étoile ; boutons « Modifier… », « Supprimer… », « Viser ce corps… » qui ouvrent le formulaire prérempli | `panels/inspector.rs` |
| Fenêtre « Rapport » | Titre, grandeurs avec unité et badge, mentions, avertissements, détail des sources ; fermable | `panels/impact_report.rs` |
| Bandeau des notices | En plus : bouton « Voir le rapport », lignes de marée regroupées (Q1), notice D57 `Info` sans bouton | `panels/notices.rs` |

**Règle de testabilité** (reprise d'U2 § 2.1). Chaque panneau a :
- une fonction **pure** qui rend un modèle d'affichage, avec les textes déjà traduits et les commandes prêtes ;
- une fonction de dessin egui fine.

Les formulaires suivent la même règle : `event_form::modify::model(state, view, catalog) -> ModifyModel` et
`event_form::modify::commands(state, view) -> Result<Vec<UiCommand>, FormRefusal>`. Les critères se testent sur ces
fonctions, et quelques tests de bout en bout passent par `egui_kittest` (dépendance de développement d'U2, aucune
dépendance nouvelle).

**Flux par image** (ordre d'U2 inchangé). `product.rs` collecte les notices, puis `product_events` (nouveau)
rafraîchit la vue du journal (§ 2.3) et construit `UiView` :
- `event_log`, `event_statuses` ;
- `event_limits`, `spawn_presets` ;
- `tdb_of_text`.

`Ui::frame` rend des commandes, puis `dispatch` les route (`Submit`, `SubmitNow`, `Cancel`, `Pause`). Les commandes
jouent à l'image suivante (règle de R0).

### 2.2 Couture avec R3 (fichiers partagés)

R3 (render-dev) possède `crates/render/**` et `crates/data/src/stars.rs`. Il touchera probablement aussi :
- `crates/app/src/bridge.rs`, pour passer les étoiles au rendu ;
- `crates/app/src/product.rs`, pour charger le catalogue au démarrage ;
- éventuellement `crates/app/src/lib.rs`, pour un module nouveau.

**Partagés avec U3 : `product.rs` et `lib.rs`.** `bridge.rs` n'est jamais touché par U3.

**Couture proposée.**
1. **U3a passe en premier**, seul, en vague 0 (0,25 j). Il fait toutes les modifications d'U3 dans `product.rs`, en trois points d'insertion de moins de 40 lignes :
   - un champ `events: product_events::EventsCache` ;
   - un appel à `EventsCache::refreshed` dans `collect_notices` ;
   - les champs nouveaux d'`UiView` dans `run_ui`.

   Il fait aussi celles de `lib.rs` (une ligne `pub mod product_events;`) et fixe l'identifiant d'événement dans `notice_view`.
2. Une fois U3a fusionné, **`product.rs`, `lib.rs` et `bridge.rs` appartiennent à R3** pour le reste des deux lots.
   U3 n'y revient plus : sa logique d'`app` vit dans `product_events.rs` (nouveau), `product_ui.rs` et `dispatch.rs`.
3. Si R3 doit éditer `product.rs` avant la fusion d'U3a, l'orchestrateur décale R3 de cette durée. Il ne doit jamais
   y avoir deux éditions parallèles.
4. `i18n` : U3 n'écrit que les fichiers suivants :
   - `keys/{events,impact,ui,world}.rs` ;
   - `locales/*/{errors-events,impact,main,errors-world}.ftl` ;
   - `tests/u3_event_keys.rs` (nouveau).

   R3 garde `keys/{data,render}.rs` et `locales/*/errors-{data,render}.ftl`. Ni l'un ni l'autre ne touche
   `catalog.rs` ni `keys/mod.rs` : U3 ne crée aucune ressource Fluent nouvelle. Si R3 a besoin d'une clé `ui-*`
   (`main.ftl`), il la demande au sous-lot U3 qui possède `i18n` dans la vague en cours.
5. `ui` : U3 ne touche ni `panels/{view,time,search,credits}.rs` ni `ui/Cargo.toml`. Un réglage d'exposition D38
   éventuel de R3 dans `view.rs` reste donc possible.
6. Fichiers racine : U3 n'ajoute **aucune dépendance**, donc ni `Cargo.toml`, ni `Cargo.lock`, ni
   `lab/tests/workspace_graph.rs`. Les tests en temps réel d'U3 (d7, g2) sont isolés dans `.config/nextest.toml` par
   l'**orchestrateur** à l'intégration, pas par un agent.

Cette couture est à confirmer avec l'auteur de `plan-r3.md` et l'orchestrateur avant la vague 0.

### 2.3 Données d'événements : vue du journal sans blocage (U3p, U3d)

**Constat.** L'interface ne sait pas aujourd'hui quels événements existent :
- `HostHandle::event_log()` attend le verrou du monde (`host.rs:452`, « diagnostic, tests »). L'appeler à chaque image bloquerait la présentation pendant un rejeu (ENF-20) ;
- un `Submit` à une date future n'émet aucune notice ;
- `notice_view` jette l'`EventId` des rapports (`product.rs:211`).

**Décision (A-23).** `World::events_view() -> EventsView` et `HostHandle::events() -> EventsView`, sur le motif
d'`objects()` : `try_lock` du monde, sinon le cache, rafraîchi avec les objets à chaque `refresh`.

```rust
pub struct EventsView {
    pub log: EventLog,                              // copie d'Arc, O(1)
    pub applied: Option<EventKey>,                  // curseur : clé <= curseur = traité
    pub skipped: BTreeMap<EventId, SkipReason>,     // seuls les ignorés : copie O(nombre d'ignorés)
}
impl EventsView { pub fn status(&self, id: EventId) -> Option<EventStatus>; } // = World::event_status
```

Le statut se déduit du curseur et des événements ignorés, ce qui évite de copier 10⁴ statuts à chaque fois. Le test
p1 vérifie l'égalité avec `World::event_status` pour chaque événement.

**Côté `app`** (`product_events.rs`, U3d) :
- la vue est relue au plus 4 fois par seconde, et aussitôt après une notice `EventApplied`, `Report`, `EventSkipped`, `Rejected` ou `Progress` clos ;
- `SkipReason` est converti en `ui::SkipView { key: MessageKey, args }` (l'interface ne dépend pas de `world`) ;
- `UiView` reçoit `event_log: &EventLog`, ce qui est permis (`ui` dépend d'`events`), et `event_statuses: &EventStatusesView`.

**Statut affiché à la date affichée.** Un événement dont l'époque est postérieure à la date affichée apparaît
« planifié », même si le monde, en avance, l'a déjà appliqué. Le même principe vaut pour les rapports (§ 2.6).

**État local de l'objet (A-24).** `SelectedState` reçoit `local: StateVector`, l'état dans le repère local de la
région au même instant. `World::state_at` le calcule déjà (`world.rs:563`) sans le rendre. Le formulaire de
modification en a besoin pour préremplir la position et la vitesse, et pour convertir une saisie héliocentrique vers
le repère de la charge utile de `modify-body`. Aucun hachage ni format de scénario n'en dépend.

### 2.4 Formulaires (U3c)

**Types proposés.** La liste est fermée (EF-16, R05). Les constantes de type de `ui` (`ui::panels::event_form::kinds`)
sont vérifiées égales aux `KIND` de `content` par le test d2.

| Formulaire | Type (`kind`) | Champs | Charge utile |
|---|---|---|---|
| Modifier un corps | `modify-body` | **Exactement** masse (kg), rayon (m), position (m, vecteur), vitesse (m/s, vecteur) (EF-16) ; loi de rayon après un changement de masse : « par défaut », « densité constante », « rayon constant », et « relation stellaire » pour une étoile seulement (EF-17) | `properties` avec `mass` / `radius` (unités `Kg` / `M`) pour les seuls champs changés ; `state` si position ou vitesse changent ; `radius_law` **omis** pour « par défaut » (la loi par défaut de la cible s'applique, EF-17) |
| Créer un corps | `spawn-body` | Type (météore, astéroïde, planète, étoile) avec préréglage ; nom (1 à 64 caractères) ; masse ; rayon ; trajectoire : libre barycentrique, relative à un corps, ou visée (EF-21 à EF-23) | Forme de `spawn.rs` ; `object` omis (attribué par le monde, `assign_object_ids`) ; `region` = celle du corps de référence ou de la cible, sinon la région choisie |
| Supprimer | `remove-body` | Aucun (le corps sélectionné) | `{ "object": id }` |
| Fidélité (si Q2 = B) | `set-fidelity` | Région, niveau | `{ "region", "level" }` |

**Quand.** Deux choix : « Maintenant » ou « À la date » (texte UTC). La date est convertie par `UiView::tdb_of_text`
(A-21), fourni par `app`, avec **les mêmes règles que `JumpUtc`** : format, plage 1976 à 2076, date inexistante. Une
époque antérieure à la date affichée est refusée localement (`ui-event-date-past`). « Maintenant » se traduit selon
Q3 :

| Q3 | Commandes émises |
|---|---|
| A | `SubmitNow` ; tir visé « maintenant » désactivé en marche |
| B | `Pause(true)`, `SubmitNow`, puis `Pause(false)` si le temps défilait |
| C | `Pause(true)` à l'ouverture du formulaire si le temps défilait ; « Créer » : `SubmitNow`, puis `Pause(false)` si c'est le formulaire qui avait mis la pause ; fermer : `Pause(false)` dans ce même cas. Une action de l'utilisateur sur le temps pendant la saisie retire cette reprise automatique |

Le choix est une fonction pure (`now_commands(policy, paused_by_form, …)`) : passer d'une option à l'autre ne change
qu'une constante.

**Saisie des nombres.** Valeurs en unités SI (EF-16). La virgule et le point sont acceptés comme séparateur décimal,
avec un exposant `e` ou `E`. Les espaces, y compris U+202F, sont ignorés. Le texte `NaN`, `inf` ou vide est refusé.
Chaque champ affiche sa valeur relue dans la langue courante (« = 5,972 × 10²⁴ kg »), et une masse d'étoile est
affichée en masses solaires.

**Refus locaux, avec message, et aucune commande émise** (EF-16, critère « refusée avec message ») :
- masse ≤ 0 ;
- rayon ≤ 0 ;
- valeur non numérique ;
- valeur hors des bornes de `content::bounds` (masse > 10³³ kg, rayon > 10¹² m, |r| > 10¹⁵ m, |v| ≥ 0,1 c) ;
- masse < 1 kg pour une cible massive (ligne SUIVIS) ;
- nom vide ou de plus de 64 caractères ;
- paramètre d'impact hors de [0 ; 0,9] ;
- impact pas dans l'intervalle ]départ ; départ + 1 an].

Les bornes viennent de `UiView::event_limits` (A-21), rempli par `app` depuis `content::bounds`,
`spawn::MASSIVE_THRESHOLD_KG`, `sim::aim` et `content::stellar` ; le test d2 vérifie leur égalité, comme les constantes
de `pick` en U2. Les refus de l'hôte (`event-*`, `world-*`) restent affichés dans le bandeau.

**Indications non bloquantes :**
- masse-test : « sans gravité en E1.1 (D55) ; la masse sert au bilan d'impact » ;
- météore ou astéroïde : « masse-test » sous 10¹⁶ kg, « corps massif » à partir de ce seuil (EF-21) ;
- étoile hors de 0,179 à 31 M☉ : aperçu « hors domaine, valeurs extrapolées » (EF-19), l'avertissement faisant foi restant celui du rapport.

**Position et vitesse (modifier).** Les champs sont actifs seulement si l'état affiché est exact
(`selected_state_exact`). Ils sont préremplis à la date affichée. Repère au choix :
- « relatif au primaire » (défaut, comme le panneau du corps) ;
- « barycentrique de la région ».

La saisie relative est convertie par `local = saisi + (local − héliocentrique)`, avec les deux états lus au même
instant (A-24). En marche avec Q3 = A, l'état saisi serait appliqué à l'instant du monde : la modification de position
ou de vitesse « maintenant » demande alors la pause, et l'interface le dit.

**Préréglages** (EF-21 « préréglages par type [proposition PO] »). Aucune valeur n'est écrite de mémoire :

| Type | Masse, rayon | Source |
|---|---|---|
| Météore | R = 10 m, ρ = 3 000 kg/m³ (m = 1,2566 × 10⁷ kg) | Scénario de démonstration EF-30 (`data/scenarios/demo-meteor-moon.pandora.json`) |
| Astéroïde | R = 1 km, ρ = 3 000 kg/m³ (masse-test) | `impacts.md` § Règle sans état, « Valeurs de test » |
| Planète | GM / G et rayon de la Terre | `data/bodies/bodies.json` (JPL), passés par `app` |
| Étoile | GM☉ᴺ / G, R☉ᴺ | `content::stellar` (IAU 2015 B3), passés par `app` |

Défauts du tir visé, tous repris du scénario EF-30 :
- cible : le corps sélectionné, sinon la Lune ;
- impact 20 jours après le départ ;
- vitesse 20 000 m/s ;
- direction (0,3 ; −0,5 ; 0,8) ;
- b = 0,7071, affiché « angle ≈ 45° » ;
- azimut 1,0 rad.

### 2.5 Journal des événements (U3e)

Une ligne par événement, dans l'ordre du journal `(époque, seq)` :
- n° ;
- date UTC ;
- type traduit (`ui-event-kind-<kind>`) ;
- objet : nom de la cible, nom du corps créé, ou couple pour une marée ;
- origine : utilisateur ou simulation ;
- statut à la date affichée (§ 2.3) : planifié, appliqué, ou ignoré avec son motif traduit (et le motif brut d'`AimFailed` ou d'`InvalidPayload`, précédé d'un libellé traduit, § 8).

Actions :
- « Annuler », sur les événements de l'utilisateur seulement (EF-15). Un impact ou une marée n'a pas ce bouton (D54), et une bulle d'aide renvoie à sa cause ;
- « Voir le rapport », si l'interface en garde un ;
- « Aller à », qui vole vers l'objet s'il existe (`FlyTo`).

Avertissements de marée regroupés par paire si Q1 = B.

**Échelle.** Le journal peut dépasser 10⁴ événements avec les entrées de Roche. Les lignes sont dessinées par
`egui::ScrollArea::show_rows` (lignes visibles seulement). L'index des lignes (noms, groupes) est recalculé seulement
quand le journal change : longueur, dernier `EventId` ou curseur. C'est la règle du cache de recherche d'U2.

### 2.6 Rapports et avertissements (U3f)

`HostNoticeView` reçoit `event: Option<EventId>` (A-22), rempli par `notice_view` pour `Report`, `EventApplied` et
`EventSkipped`. L'interface garde au plus 256 rapports par `EventId`, sur le modèle de la file de l'hôte.

| Règle | Raison |
|---|---|
| Un rapport est **retenu jusqu'à ce que la date affichée atteigne l'époque** de son événement (lue dans `event_log`) ; époque inconnue : affiché tout de suite | Le monde calcule en avance (jusqu'à 32 jours) : le bilan d'un impact ne doit pas précéder l'impact à l'écran |
| Un rapport réémis pour le même `EventId` (rejeu après un retour arrière) remplace l'ancien ; un rapport dont l'événement a quitté le journal est retiré | Un retour arrière retire les événements de simulation, qui sont redétectés ensuite |
| Rapport d'**impact** : la fenêtre s'ouvre seule (dernier impact) ; rapport de **marée** : jamais, ligne du bandeau seulement ; rapport porteur d'avertissements (création, corps massif, fidélité) : notice `Warning` avec la liste des avertissements traduits et « Voir le rapport » | EF-30 (bilan sans intervention) ; EF-19 (avertissement en moins de 1 s) ; Q1 |
| Notice `EventApplied` d'un événement de **simulation** : masquée (son rapport la remplace) ; notice d'un événement de l'utilisateur : inchangée (`ui-notice-event-applied`) | Une notice par entrée de Roche saturerait le bandeau |
| Notice D57 `Info` : nouvelle clé `world-jump-changes-dropped`, sans bouton ; le refus `Warning` garde sa clé et son bouton | Ligne SUIVIS U2 (D57) |

**Contenu de la fenêtre.**
- Titre traduit.
- Une ligne par grandeur : libellé, valeur, unité, badge de provenance (`format::badge`) et détail (`badge_detail` : modèle « Collins et al. 2005 », etc.).
- Les mentions (`warnings`) traduites, en liste.

**Unités d'affichage.** `DisplayUnit` reçoit les variantes ajoutées par A-26 :

| Grandeur | Affichage |
|---|---|
| J | « 4,2 × 10¹⁵ J » |
| kg TNT | « 1,0 × 10⁶ t TNT » (kg / 1 000) |
| m | m sous 10 km, km au-delà |
| m³ | notation scientifique |
| J/kg, kg·m²/s | notation scientifique |
| rad | degrés, une décimale |
| m/s | km/s |

Les symboles sont des constantes de code (règle L15 d'U2).

Critères portés par le contenu, tous en FR et en EN :
- EF-27 : la mention « atmosphère non modélisée » est présente pour la Terre, Vénus et Mars ;
- EF-28 : libellé « régime estimé, non simulé » ;
- EF-29 : chaque ligne de débris porte le badge « estimé » **et** le mot « estimation » / « estimate » dans son libellé ;
- EF-29b : la mention de rupture par marée apparaît dans le rapport d'impact quand un franchissement précède l'impact.

### 2.7 Panneau du corps (U3f)

Lignes ajoutées quand la propriété existe : « Luminosité » (W, en L☉ dans le détail) et « Température effective »
(K), chacune avec son badge. Une étoile modifiée affiche ainsi les badges suivants :
- « modifié (événement n) · loi : relation stellaire (Eker et al. 2018) » (EF-18, ADR-0024) ;
- hors de 0,179 à 31 M☉ : « spéculatif · hors domaine de validité » avec son motif (EF-19, D27).

Le Soleil au lancement n'a ni L ni T (ligne SUIVIS P5c) : les lignes n'apparaissent qu'après un changement de masse.

Boutons : « Modifier… », « Supprimer… », « Viser ce corps… ». Chacun ouvre le formulaire prérempli avec l'objet.
Après la suppression d'un objet, sa sélection est retirée : il n'est plus dans `ObjectStore` (EF-20, test f15).

### 2.8 Clés i18n (U3b)

Règle d'ADR-0016 : une constante par clé dans le module du producteur, le texte dans `locales/{en,fr}/`.

| Module (fichier `.ftl`) | Clés |
|---|---|
| `keys/events.rs` (`errors-events.ftl`) | Les 10 clés d'`EventError` (`event-unknown-kind`, …, `event-aim-unavailable`, `event-aim-failed`) ; 5 titres (`event-report-{impact,spawn,tidal,massive,set-fidelity}`) ; 7 avertissements `event-warning-*` (`star-mass-range`, `nonstellar-giant`, `radius-below-schwarzschild`, `1pn-terms-omitted`, `1pn-out-of-domain`, `test-mass-accuracy`, `fidelity-not-modelled`) |
| `keys/impact.rs` (`impact.ftl`) | 19 grandeurs (`impact-speed`, `impact-angle`, `impact-energy`, `impact-energy-tnt`, `impact-mutual-potential`, `impact-third-body-energy`, `impact-angular-momentum`, `crater-*` × 5, `regime-*` × 3, `debris-*` × 2, `roche-fluid-limit`, `tidal-distance`) ; 24 mentions (plan P6 § 10 : `impact-regime-*` × 9, `impact-crater-not-applicable-*` × 6, `impact-atmosphere-not-modelled`, `impact-icy-target-extrapolation`, `impact-grazing-unreliable`, `impact-out-of-ls-calibration`, `impact-estimate`, `impact-tidal-disruption-not-simulated`, `impact-mass-unknown`, `impact-survivor-lighter`, `spawn-aim-massive-projectile-approximate`) |
| `keys/world.rs` (`errors-world.ftl`) | `world-jump-changes-dropped` (A-25) |
| `keys/ui.rs` (`main.ftl`) | `ui-model-<id>` des 7 modèles d'impact et de marée (`impact-geometry`, `impact-energy-reduced-mass`, `collins-2005-crater`, `leinhardt-stewart-2012-regime`, `roche-fluid-murray-dermott-1999`, `impact-perfect-merge`, `tidal-entry-geometry`) ; `ui-event-kind-<kind>` des 6 types ; libellés du rapport, du journal, des notices et des boutons de l'inspecteur (U3f) ; libellés des formulaires (U3c, vague 2) et du journal (U3e, vague 3) |

Arguments numériques : les arguments `*_tdb_s` sont affichés en UTC (règle d'U2). Les autres arguments sont affichés
tels quels.

**Test statique** (`i18n/tests/u3_event_keys.rs`, nouveau fichier pour ne pas toucher le test d'U2). Il lit
`crates/{content,events,world}/src/**/*.rs` jusqu'au premier `#[cfg(test)]` de chaque fichier. Il extrait les
littéraux `"(event|impact|crater|regime|debris|roche|tidal|spawn|provenance|stellar|collins|leinhardt|radius)-[a-z0-9-]+"`.
Chacun doit être dans `keys::ALL`, ou avoir une clé `ui-model-<littéral>` ou `ui-event-kind-<littéral>`. Le test
échoue sur toute clé produite sans texte, présente ou future.

### 2.9 Tests de l'interface

Même stratégie qu'U2 § 2.9 : modèles purs, `egui_kittest` 0.36.2 en dépendance de développement (déjà présente), et
tests de contrat dans `app`, qui dépend de `content`, pour prouver que chaque charge utile produite par un formulaire
est acceptée par le vrai type d'événement. Les scènes de test d'U3 sont dans `ui/tests/support/events.rs` (nouveau,
écrit par U3a seul) :
- journal construit avec des `EventEnvelope` ;
- rapports construits ;
- statuts ;
- limites factices égales aux bornes documentées.

## 3. Écarts, décisions mineures, amendements

### 3.1 Écarts entre contrat, documents et code

| # | Constat | Résolution |
|---|---|---|
| E1 | `HostHandle::event_log` attend le verrou ; aucune vue du journal pour l'interface | A-23 (§ 2.3) |
| E2 | `notice_view` jette l'`EventId` des rapports (`product.rs:211`) | A-22 |
| E3 | Contrat : `SubmitNow` « Pas encore de UiCommand (U3) » | A-20 |
| E4 | `ui` ne peut dépendre ni de `content` ni de `sim` : les bornes, le seuil de 10¹⁶ kg, les préréglages et les `KIND` lui sont inconnus | A-21 (`EventLimits`, `SpawnPreset`, transmis par `app`) ; tests d'égalité d2 |
| E5 | Aucune clé `event-*`, `impact-*` ou des autres préfixes n'est enregistrée : `keys/{events,impact}.rs` ont `ALL = &[]`, `impact.ftl` et `errors-events.ftl` sont vides | U3b, test statique |
| E6 | `SelectedState` ne porte pas l'état local : un formulaire ne peut ni préremplir ni convertir position et vitesse | A-24 |
| E7 | Rapports reçus jusqu'à 32 jours avant que la date affichée atteigne l'événement | Rapport retenu jusqu'à son époque (§ 2.6) |
| E8 | `DisplayUnit` n'a ni J, ni m³, ni rad… | A-26 |
| E9 | Workspace § 3 : `events` « lecture seule pour U3 » ; `world` et `model` réservés à physics-dev | U3p (physics-dev), W-8 |
| E10 | Spec § 6.1 : U3 = 3 j | 3,6 j ui-dev + 0,4 j physics-dev (+ 0,2 j si Q2 = B, + 0,15 j si Q4 = C), § 4 ; à accepter par l'orchestrateur |

### 3.2 Décisions mineures prises

- Supprimer (EF-20) est inclus : quelques lignes, et c'est le seul accès à EF-20 depuis l'interface. Aucune
  confirmation n'est demandée, puisque l'annulation existe (D53).
- Saisie en unités SI, avec une relecture formatée. Les deux séparateurs décimaux sont acceptés.
- Les dates d'événement passent par `tdb_of_text`, qui applique les règles de `JumpUtc`. Une date passée est refusée
  localement.
- Statut du journal et rapports : jugés à la date **affichée**.
- Le rapport d'impact s'ouvre seul ; celui de marée jamais. Les notices `EventApplied` des événements de simulation
  sont masquées.
- Préréglages repris des valeurs documentées (§ 2.4). Défauts du tir visé : ceux du scénario EF-30.
- Repère de saisie de la modification : relatif au primaire par défaut.
- Clés : aucune ressource Fluent nouvelle (la couture avec R3 laisse `catalog.rs` intact).
- Rapports gardés : 256 au plus. Journal : virtualisé.
- Aucune dépendance nouvelle.

### 3.3 Amendements proposés (texte à insérer par l'orchestrateur après le lot)

Les libellés A-20 et suivants, W-7 et W-8 évitent les numéros déjà pris : A-4 à A-9, A-11, A-12, A-14, A-19, et les
points ouverts W-1 à W-6 du § 6 du workspace.

**A-20, contrat, `pandora-ui`, `UiCommand`.** Ajout de `SubmitNow { kind: String, payload: serde_json::Value }`.
`dispatch` le route vers `HostCommand::SubmitNow`. `SubmitNow` ferme les confirmations D57 en attente, comme `Submit`.
La phrase « Pas encore de UiCommand (U3) » est retirée de `HostCommand::SubmitNow`.

**A-21, contrat, `pandora-ui`, `UiView`** (ajouts) :

```rust
pub event_log: &'a EventLog,                         // HostHandle::events().log
pub event_statuses: &'a EventStatusesView,           // curseur + ignorés (motif traduit par l'UI)
pub event_limits: &'a EventLimits,                   // bornes de content::bounds, seuil 1e16 kg, sim::aim, domaine stellaire
pub spawn_presets: &'a [SpawnPreset],                // § 2.4, un par type
pub tdb_of_text: fn(&str) -> DateInput,              // mêmes règles que JumpUtc (app)
pub struct EventStatusesView { pub applied: Option<EventKey>, pub skipped: BTreeMap<EventId, SkipView> }
pub struct SkipView { pub key: MessageKey, pub args: Vec<(String, String)> }
pub struct EventLimits { pub mass_max_kg: f64, pub massive_mass_min_kg: f64, pub radius_max_m: f64, pub position_max_m: f64,
    pub speed_max_m_per_s: f64, pub massive_threshold_kg: f64, pub impact_parameter_max: f64, pub aim_span_max_s: f64,
    pub star_domain_solar: (f64, f64), pub solar_mass_kg: f64, pub name_max_chars: usize }
pub struct SpawnPreset { pub kind: SpawnKindView, pub mass_kg: f64, pub radius_m: f64 }
pub enum DateInput { Tdb(f64), Format, OutOfRange { min: String, max: String }, Invalid }
```

**A-22, contrat, `pandora-ui` / `pandora-app`.** `HostNoticeView` reçoit `event: Option<EventId>` : `Report(id, _)`,
`EventApplied(id)` et `EventSkipped { event, .. }` le remplissent. `app::product_events` (nouveau module public) :
`EventsCache` (vue du journal relue au plus 4 fois par seconde et après une notice d'événement), `event_limits()`,
`spawn_presets(&DataSet)`, `tdb_of_text`. `dispatch` : `SubmitNow` → `HostCommand::SubmitNow` ; un `Submit` d'époque
antérieure à `TimeContext::present_tdb_s` donne la notice locale `ui-event-date-past` et aucun ordre.

**A-23, contrat, `pandora-world`.** `pub struct EventsView { log, applied, skipped }` avec `status(id)` ;
`World::events_view(&self) -> EventsView` ; `HostHandle::events(&self) -> EventsView` (`try_lock`, sinon le cache
rafraîchi par `refresh`). `HostHandle::event_log` reste réservé au diagnostic.

**A-24, contrat, `pandora-model`.** `SelectedState::local: StateVector` : état dans le repère local de la région, au
même instant que `heliocentric`.

**A-25, contrat, `pandora-world`.** La notice `Info` d'un saut confirmé qui a perdu des changements porte la clé
`world-jump-changes-dropped`, avec les mêmes arguments. Le refus `Rejected` garde `world-jump-drops-runtime-objects`.

**A-26, contrat, `pandora-ui::format`.** `DisplayUnit` reçoit les variantes `J`, `TntKg`, `M`, `M3`, `JPerKg`,
`KgM2PerS`, `Deg`, `MPerSAsKmPerS`, `W`, `K`. `pub fn display_unit_of(unit: Unit, key: &str) -> DisplayUnit` choisit
l'affichage d'une grandeur de rapport.

**A-27, contrat, `pandora-i18n`.** `keys::events` et `keys::impact` sont remplis ; `keys::world` reçoit
`world-jump-changes-dropped`. Une règle s'ajoute : toute clé produite par `content`, `events` ou `world` a sa
constante, sinon le test `u3_event_keys` échoue.

**W-7, `workspace-e1.1.md` § 3** (ui-dev, U3) :
- `ui` : `panels/{events,impact_report,inspector,notices}.rs`, `panels/event_form/{mod,number,modify,spawn,remove,fidelity}.rs` (nouveaux), `ui.rs` et `lib.rs` (couture U3a), `format.rs` (A-26), `tests/support/events.rs` (nouveau) ;
- `i18n` : les fichiers du § 2.2 point 4 ;
- `app` : `product_events.rs` (nouveau), `dispatch.rs`, `product_ui.rs`, et, **en vague 0 seulement**, `product.rs` et une ligne de `lib.rs` ;
- les tests d'`app` nouveaux.

Règle de couture : « Les lots U ne modifient pas `app`, sauf U1, U2 **et U3** (couture en vague 0, puis
`product_events.rs`, `dispatch.rs`, `product_ui.rs`) ». Pendant R3, `product.rs`, `lib.rs` et `bridge.rs` sont à R3
une fois U3a fusionné.

**W-8, `workspace-e1.1.md` § 3** (physics-dev, U3p) :
- `world/src/{host.rs, world_events.rs, world.rs, lib.rs}` ;
- `model/src/state_vector.rs` ;
- les constructions de `SelectedState` dans les tests : `app/src/product_ui.rs` (module de test), `ui/tests/support/mod.rs`, `ui/tests/ca53_badges.rs`, une ligne chacune, en vague 1, où aucun agent ui-dev n'écrit ces fichiers.

## 4. Sous-lots

| # | Contenu | Fichiers possédés | Dépend de | Parallèle avec | Est. (j) |
|---|---|---|---|---|---|
| U3a | Couture : types A-20 à A-22 (corps `unimplemented!` ou vides), état de `Ui`, crochets dans `ui.rs` (bouton, panneau, fenêtre), `product_events.rs` minimal, `product.rs`, `notice_view`, routage `SubmitNow`, `support/events.rs` | `ui/src/{ui,lib,command}.rs`, `ui/src/panels/mod.rs`, `ui/src/panels/event_form/mod.rs` (squelette), `ui/tests/support/events.rs`, `app/src/{product,product_events,lib,dispatch}.rs` | — | — (vague 0) | 0,25 |
| U3b | Clés et textes FR / EN, test statique | `i18n/src/keys/{events,impact,ui,world}.rs`, `i18n/locales/*/{errors-events,impact,main,errors-world}.ftl`, `i18n/tests/u3_event_keys.rs` | U3a | U3p | 0,5 |
| U3p | A-23 à A-25 | W-8 | — | U3b | 0,4 (physics-dev) |
| U3c | Formulaires (et fidélité si Q2 = B) | `ui/src/panels/event_form/*.rs`, `ui/tests/{ca41_forms,ca43_spawn,u3c_kit}.rs` ; clés `ui-form-*` (`keys/ui.rs`, `main.ftl`, seul éditeur d'`i18n` de la vague 2) | U3a, U3b, Q2, Q3 | U3d | 0,9 (+ 0,2) |
| U3d | `product_events.rs`, `dispatch.rs`, `product_ui.rs` ; tests de contrat et en temps réel | `app/src/{product_events,dispatch,product_ui}.rs`, `app/tests/{u3_contract,u3_host_events}.rs` | U3p, U3a | U3c | 0,5 |
| U3e | Journal, annulation, regroupement des marées | `ui/src/panels/events.rs`, `ui/tests/{ca40_journal,u3e_kit}.rs` ; clés `ui-journal-*` (seul éditeur d'`i18n` de la vague 3) | U3c, U3d, Q1 | U3f | 0,5 |
| U3f | Rapport, notices, inspecteur, unités, pause à l'impact (Q4) | `ui/src/panels/{impact_report,notices,inspector}.rs`, `ui/src/format.rs`, `ui/tests/{ca44_report,u3f_notices,u3f_inspector}.rs` ; ses clés sont posées par U3b (liste au § 2.8) ; toute clé oubliée est demandée à U3e | U3c, U3d, Q1, Q4 | U3e | 0,6 (+ 0,15) |
| U3g | Mesures, tir visé de bout en bout, contrôle à l'écran | `ui/tests/u3g_cost.rs`, `app/tests/{u3g_ca45_ui,u3g_meteor_moon}.rs`, `measurements/u3/` | tous | — | 0,35 |

**Total : 3,6 j ui-dev + 0,4 j physics-dev, plus 0,2 j si Q2 = B et 0,15 j si Q4 = C, contre 3 j en spec (E10).**

L'écart vient de trois sources :
- 70 clés du noyau en retard depuis P5 et P6 (E5) ;
- la vue du journal et l'état local absents de l'API (E1, E6) ;
- la couture avec R3 (U3a).

Repère : U2, estimé à 4 j, a été livré en une session (L16).

**Règles communes** (celles d'U2) :
- tests d'abord et **vus en échec**, sortie citée dans le compte rendu ;
- fonctions de moins de 50 lignes, fichiers de moins de 800 lignes ;
- aucun littéral affiché dans `ui` (test u2a-7, qui couvre les panneaux nouveaux) ;
- aucune valeur attendue d'un test existant n'est modifiée ;
- `ui/tests/support/{mod,events}.rs` ne sont écrits que par U3a, sauf la ligne `local` de W-8 ;
- commandes de chaque agent : `cargo nextest run -p <crate> --locked`, `cargo clippy -p <crate> --all-targets --locked -- -D warnings`, `cargo fmt --check` ;
- U3p passe aussi le clippy déterministe (`-F clippy::disallowed_methods`) et vérifie que les hachages attendus ne changent pas ;
- en fin de lot, contrôle du débordement : `git diff --stat 51ac485..` comparé à ce tableau (piège vu en U2, L13).

### U3a. Couture

Premier commit, avant tout autre code d'U3 :
- les types A-20 à A-22 ;
- les champs de `Ui` (`EventsPanelState`, `FormState`, `ReportsState`, définis dans leurs modules avec des corps vides) ;
- les appels dans `Ui::frame`, qui ne seront plus modifiés ;
- dans `product.rs` : `EventsCache::default()`, les champs d'`UiView` (journal vide, limites provisoires) et l'`EventId` dans `notice_view` ;
- dans `dispatch.rs` : le routage de `SubmitNow`.

| # | Test | Critère |
|---|---|---|
| a1 | `notice_view_keeps_the_event_id` (`product.rs`) | `Report(4, r)`, `EventApplied(4)`, `EventSkipped { event: 4, .. }` donnent `event = Some(4)` ; les autres variantes donnent `None` |
| a2 | `submit_now_reaches_the_host` (`dispatch.rs`) | `SubmitNow` → `HostCommand::SubmitNow` avec le même `kind` et la même charge |
| a3 | `a_submit_dated_before_the_present_is_refused_locally` | Aucun ordre ; notice `ui-event-date-past` |
| a4 | `submit_now_retires_pending_d57_confirmations` (`ui`) | Comme `Submit` |

**Fin.** Suite complète, puis fusion **avant** toute édition de `product.rs` par R3 (§ 2.2).

### U3b. Clés

| # | Test | Critère |
|---|---|---|
| b1 | `u3_every_key_produced_by_content_events_and_world_is_registered` | § 2.8, aucun littéral sans texte |
| b2 | `ef27_atmosphere_mention_in_both_languages` | « atmosphère non modélisée » (FR), « atmosphere not modelled » (EN) dans `impact-atmosphere-not-modelled` |
| b3 | `ef28_regime_label_says_estimated_not_simulated` | « régime estimé, non simulé », « estimated regime, not simulated » |
| b4 | `ef29_debris_labels_say_estimate` | `debris-*` : « estimation » (FR), « estimate » (EN) |
| b5 | `ef29b_tidal_mention_in_both_languages` | « rupture par marée non simulée », « tidal disruption not simulated » |
| b6 | `ef19_star_mass_range_warning_names_the_domain` | « 0,179 » et « 31 » (FR), « 0.179 » et « 31 » (EN) |
| b7 | `d57_info_and_refusal_keys_differ` | Deux clés, deux textes ; l'`Info` est au passé (« ont été perdus ») |
| b8 | Parité u2a-1 et u2a-2 (existants) | Inchangés, verts avec les clés nouvelles |

### U3p. Vue du journal, état local, clé D57 (physics-dev)

| # | Test | Critère |
|---|---|---|
| p1 | `events_view_status_equals_world_event_status` (mondes des tests P5a, P6c, P6e) | Pour tout `EventId` du journal, `view.status(id) == world.event_status(id)` |
| p2 | `host_events_follow_submit_cancel_rewind_and_jump` ; `host_events_never_wait_for_the_world_lock` (rejeu long en cours : réponse du cache en moins de 1 ms) | Journal et statuts à jour ; aucune attente du verrou |
| p3 | `selected_state_local_is_the_local_state_bit_for_bit` | `local` = `local_state` (bits) ; `local − heliocentric` = état local du primaire (bits) |
| p4 | `a_confirmed_jump_that_loses_changes_notifies_with_its_own_key` | `Notice` avec `world-jump-changes-dropped` ; le refus garde sa clé |
| p5 | Hachages existants | Inchangés |

### U3c. Formulaires

| # | Test | Critère |
|---|---|---|
| c1 | `ef16_modify_form_offers_exactly_mass_radius_position_velocity` | 4 paramètres, unités kg, m, m, m/s ; aucun autre champ modifiable |
| c2 | `ef16_invalid_values_are_refused_with_a_message` : masse 0, −1, « abc », vide, « NaN » ; rayon 0 ; composante de position non numérique ; masse 2 × 10³³ | Aucune commande ; message traduit nommant le champ, en EN et en FR |
| c3 | `ef16_numbers_accept_both_separators_and_exponents` | « 5,972e24 », « 5.972E24 », « 5 972 000 » (avec U+202F) donnent la même valeur ; « 1e400 » est refusé |
| c4 | `p5d_a_massive_target_below_one_kilogram_is_refused_locally` ; `d55_a_test_mass_may_weigh_half_a_kilogram` | Refus avec `massive_mass_min_kg` ; masse-test de 0,5 kg acceptée, avec la mention D55 |
| c5 | `ef17_default_radius_law_is_omitted` ; `ef17_a_chosen_law_is_sent` ; `ef17_stellar_law_only_for_stars` | Pas de `radius_law` pour « par défaut » ; sinon la loi choisie ; « relation stellaire » absente pour une planète |
| c6 | `ef19_star_mass_out_of_domain_is_previewed_not_blocked` | 40 M☉ : aperçu « hors domaine », commande émise |
| c7 | `ef16_state_is_prefilled_from_the_exact_state_and_sent_in_the_region_frame` | Saisie relative au primaire convertie par `local = saisi + (local − helio)`, sans changement de bits quand rien n'est modifié ; champs inactifs si l'état n'est pas exact |
| c8 | `ef21_four_types_with_presets_and_the_test_mass_threshold` | 4 types ; préréglages = `spawn_presets` ; 9,99 × 10¹⁵ kg → « masse-test », 10¹⁶ kg → « corps massif » |
| c9 | `ef22_free_trajectory_payloads` | Barycentrique et relative : état saisi tel quel, `reference` = corps choisi, `region` = sa région |
| c10 | `ef23_aimed_payload` | `impact_epoch_tdb_s` = départ + N j ; b hors de [0 ; 0,9] et N hors de ]0 ; 365,25] refusés ; défauts EF-30 |
| c11 | `ef20_remove_payload` | `{ "object": id }` |
| c12 | `ef14_now_follows_the_q3_policy` (A, B, C) ; `ef14_a_dated_event_uses_tdb_of_text` | Suites de commandes du § 2.4 ; refus de date affichés dans le formulaire |
| c13 | `q2_set_fidelity_form` (si Q2 = B) | `{ region, level }` ; explication présente |
| c14 | `ca41_change_the_earth_mass_in_the_interface` (kittest) | Panneau de la Terre → « Modifier… » → masse → « Créer » : commandes attendues ; au plus 4 actions |

### U3d. Branchement dans `app`

| # | Test | Critère |
|---|---|---|
| d1 | `u3_every_form_payload_is_accepted_by_content` | Charges de c1 à c13, construites par les fonctions pures d'`ui`, acceptées par `parse` et `validate` du vrai type (`content::builtin()`), sur la scène des 14 corps |
| d2 | `ui_kinds_equal_content_kinds` ; `event_limits_equal_content_bounds` ; `presets_come_from_documented_values` | Égalité des constantes ; préréglage planète = Terre de `bodies.json`, étoile = valeurs nominales IAU de `content::stellar` |
| d3 | `every_registered_kind_has_a_label_in_both_languages` | `ui-event-kind-<kind>` pour chaque `kind` de `builtin()` |
| d4 | `ca44_a_real_impact_report_renders_every_item_in_both_languages` | Rapport de `content::impact::report::impact_report` (météore sur la Lune, impact rasant, cible sans surface) mis en modèle par `ui` : toutes les lignes ont un badge, aucun `⟦` |
| d5 | `the_events_view_is_read_at_most_four_times_per_second_and_after_event_notices` | Compteur d'appels sur 60 images |
| d6 | `tdb_of_text_follows_the_jump_rules` | Mêmes refus et mêmes bornes que `JumpUtc` (d1 à d3 d'U2) |
| d7 | `ef19_the_out_of_domain_warning_reaches_the_ui_within_one_second` (hôte réel, échantillon de masses-tests, pause, `SubmitNow` : Soleil × 40) | Notice de rapport avec `event-warning-star-mass-range` en moins de 1 s, sur 5 essais. Test en temps réel, isolé par l'orchestrateur |
| d8 | `a_created_body_appears_in_the_journal_and_can_be_cancelled` (hôte réel) | `SubmitNow` d'un météore → ligne « appliqué » → `Cancel` → ligne retirée, objet absent |

### U3e. Journal

| # | Test | Critère |
|---|---|---|
| e1 | `ef15_only_user_events_can_be_cancelled` (D54) | « Annuler » sur `User` ; aucun bouton et une bulle d'aide sur `Simulation` |
| e2 | `ef14_status_is_judged_at_the_presented_date` | Époque > date affichée → « planifié », même si le monde l'a appliqué |
| e3 | `skipped_events_show_a_translated_reason` | `event-aim-failed` : libellé traduit, puis le motif brut |
| e4 | `q1_tidal_warnings_are_grouped_by_pair` (si Q1 = B) | 439 entrées, une paire → une ligne « 439 » avec la date de la dernière ; deux paires → deux lignes |
| e5 | `rows_name_targets_created_bodies_and_pairs` | Noms traduits des 14 corps, nom saisi d'un corps créé |
| e6 | `the_row_index_is_rebuilt_only_when_the_log_changes` | Même longueur, même dernier id, même curseur : index réutilisé |
| e7 | `ef15_cancel_from_the_journal` (kittest) | « Événements » → « Journal » → « Annuler » : `Cancel(id)` en 3 clics |

### U3f. Rapport, notices, inspecteur

| # | Test | Critère |
|---|---|---|
| f1 | `ef26_energy_in_joules_and_tnt` | « × 10ⁿ J » et « t TNT », en FR et en EN |
| f2 | `ef27_crater_rows_and_atmosphere_mention` | Rapport avec cratère et mention : lignes de cratère en m ou km, mention traduite |
| f3 | `ef28_regime_is_labelled_estimated_not_simulated` | Mention de régime et libellé présents |
| f4 | `ef29_every_debris_row_is_estimated` | Badge « estimé » et mot « estimation » / « estimate » sur 100 % des lignes `debris-*` |
| f5 | `ef29b_roche_mention_inside_the_impact_report` ; `ef29b_tidal_report_shows_distance_and_limit` | Mention et `roche-fluid-limit` ; distance et limite en km |
| f6 | `ef44_every_report_item_has_a_badge_in_both_languages` | 100 % des lignes ont un badge traduit, non vide, sans `⟦` |
| f7 | `reports_wait_for_the_presented_date` | Retenu tant que la date affichée est avant l'époque, montré ensuite |
| f8 | `a_reemitted_report_replaces_the_old_one` ; `reports_of_events_gone_from_the_log_are_dropped` | Une ligne par `EventId` ; retrait après un retour arrière |
| f9 | `an_impact_report_opens_by_itself_a_tidal_report_does_not` | Fenêtre ouverte pour l'impact ; marée au bandeau seulement |
| f10 | `ef19_warnings_of_a_report_make_a_warning_notice` | Notice `Warning` listant les avertissements traduits, bouton « Voir le rapport » |
| f11 | `event_applied_of_simulation_events_is_hidden` | 439 `EventApplied` d'entrées de Roche : aucune notice |
| f12 | `d57_the_info_notice_has_its_own_key_and_no_button` | Clé `world-jump-changes-dropped`, sans bouton |
| f13 | `ef18_star_rows_show_luminosity_and_temperature` ; `ef19_extrapolated_values_are_speculative_out_of_domain` | Lignes L et T avec badges ; « spéculatif · hors domaine » et motif |
| f14 | `q4_pause_at_the_impact_of_a_created_body` (si Q4 = C) | Date affichée ≥ époque de l'impact d'un corps créé avec la case cochée : `Pause(true)` une fois ; case décochée : rien |
| f15 | `inspector_buttons_open_prefilled_forms` ; `ef20_a_removed_body_leaves_the_selection` | Formulaire de l'objet ; sélection retirée quand l'objet quitte `ObjectStore` |

### U3g. Mesures et clôture

Protocoles du § 6, plus le test `u3g_meteor_on_the_moon_from_the_form_to_the_report` (hôte réel, échantillon) :
1. La charge du formulaire de tir visé (défauts EF-30) est envoyée.
2. Le temps passe à 30 j/s.
3. Le test attend la notice de rapport de l'impact, puis met le rapport en modèle par `ui`.

Critère : présence de l'énergie, du cratère et du régime, et des mentions « estimé, non simulé ». C'est le chemin
d'EF-30, à l'action de lancement près.

**Fin.** Fichiers du § 6 présents et critères tenus ; barrière complète (orchestrateur) ; revue `reviewer`.

## 5. Parallélisme et ordre

| Vague | Agent A (ui-dev) | Agent B | Barrière |
|---|---|---|---|
| 0 | U3a (couture ; `app` et `ui`) | — | Suite complète ; fusion, puis R3 libre sur `product.rs` |
| 1 | U3b (`i18n`, petit crate) | U3p (physics-dev : `world`, `model`) | Suite complète |
| 2 (Q2, Q3, Q4) | U3c (`ui`) | U3d (`app`, gros crate) | Suite complète, revue courte |
| 3 (Q1) | U3e (`ui/panels/events.rs`) | U3f (`ui/panels/{impact_report,notices,inspector}.rs`, `format.rs`) | Suite complète |
| 4 | U3g | — | Suite complète, mesures, revue finale |

Aucun fichier commun dans une vague. Un seul éditeur d'`i18n` par vague :
- vague 1 : U3b ;
- vague 2 : U3c ;
- vague 3 : U3e (U3f lui transmet ses clés oubliées).

Fichiers repris d'une vague à l'autre :
- `ui/src/panels/event_form/mod.rs` : U3a, puis U3c ;
- `app/src/{product_events,dispatch}.rs` : U3a, puis U3d ;
- `keys/ui.rs` et `main.ftl` : U3b, puis U3c, puis U3e.

Mémoire (16 Go) : au plus un gros crate par vague (`app` en vagues 0 et 2, `world` en vague 1). Arrêter
`rust-analyzer` et régler `CARGO_BUILD_JOBS=6` (SUIVIS, outillage). Une arborescence de travail par agent, supprimée
après la fusion. En vague 3, les deux agents compilent `ui` dans deux arborescences, ce qui est acceptable (petit
crate).

## 6. Protocoles de mesure

Machine de référence au repos (D18), arbre propre, commit consigné, profil `release`.

### 6.1 Coût de l'interface (budget `ui` : 1,5 ms, `budget-performance.md` § 2.1)

`ui/tests/u3g_cost.rs` (`#[ignore]`), même cadre qu'`u2f_cost` (1920 × 1080, 2 000 images de `Ui::frame` +
`tessellate`). Cas mesurés :
- panneau « Créer » ouvert (formulaire de tir visé) ;
- journal ouvert avec 10⁴ événements, dont 9 000 entrées de Roche sur 3 paires ;
- fenêtre de rapport d'impact ouverte (40 lignes) ;
- 64 notices avec rapports.

Sorties : `measurements/u3/ui-cost.{md,csv}`. **Critère** : médiane ≤ 1,0 ms et p99 ≤ 1,5 ms par cas.
Indicatif : coût de `EventsCache::refreshed` (copie de la vue, conversion des ignorés) avec 10⁴ événements, ≤ 0,5 ms.

### 6.2 CA-45 depuis l'interface (ligne SUIVIS)

`app/tests/u3g_ca45_ui.rs` (`#[ignore]`, release, jeu complet obligatoire). Il reprend la scène et les classes de
`world/tests/p6f_ca45_latency.rs` :
- 20 essais masse-test et 20 essais massif ;
- 1 an/s, 6 fils, 3 s de chauffe ;
- présentation à 60 Hz.

Le chemin est celui du produit à chaque image. À l'image de l'essai, la commande vient de la **fonction pure du
formulaire** (« Créer » d'un météore ou d'un astéroïde, « maintenant » selon Q3) : `present_tdb_s`, `latest_into`,
notices, `EventsCache`, puis `dispatch`. L'envoi à l'hôte se fait à l'image suivante, comme dans le produit.

Latence mesurée : de l'image où l'interface émet la commande jusqu'à la première image **exacte** dont l'instant est
au moins `t_e` et qui contient le corps créé (ou ne contient plus le corps retiré).

**Critère (CA-45)** : médiane de 20 essais ≤ 0,5 s par classe.

Sorties : `measurements/u3/ca45-ui.{csv,md}`. Machine et état de charge par `PANDORA_MACHINE` et `PANDORA_NOTE` ; sans
eux, le résumé est marqué « mesure non officielle ». Commande : `cargo nextest run -p pandora-app --release --locked
--run-ignored ignored-only -E 'test(u3g_ca45)' --no-capture`.

### 6.3 Contrôle à l'écran (consigné dans `measurements/u3/README.md`, captures)

1. Panneau de la Terre → « Modifier… » → masse × 2 → « Créer ». Capture du badge « modifié (événement n) », du rayon recalculé avec sa loi, et de l'entrée du journal.
2. Soleil × 40 → avertissement « hors domaine » au bandeau en moins de 1 s ; L et T « spéculatif ».
3. « Viser ce corps… » sur la Lune avec les défauts EF-30, à 1 j/s puis à 1 an/s → impact, rapport ouvert seul (énergie, TNT, cratère, régime « estimé, non simulé », débris « estimation »), pause si Q4 = C.
4. « Annuler » sur le tir → le météore et le rapport disparaissent.
5. Saisie dans un formulaire : la caméra ne bouge pas ; un clic sur « Créer » ne sélectionne aucun corps. C'est la sémantique `consumed` d'U2 § 2.8, dont les gestes non joués en U2 (L12) sont à reprendre ici.
6. ENF-01 statique avec le journal ouvert : `pandora --metrics measurements/u3/static`, 45 s, comparé à `measurements/u2/static`.

## 7. Couverture

| Exigence | Sous-lot | Tests ou mesure |
|---|---|---|
| EF-14 (immédiat ou planifié) volet UI | U3a, U3c, U3e | a2, a3, c12 (`ef14_now_follows_the_q3_policy`), e2 ; exactitude de `t_e` prouvée par P5 (CA-40) |
| EF-15 (annuler) volet UI | U3d, U3e | d8, e1 (`ef15_only_user_events_can_be_cancelled`), e7 ; identité au bit prouvée par P5 |
| EF-16 (4 paramètres, SI, refus avec message) | U3c, U3d | c1 (`ef16_modify_form_offers_exactly_mass_radius_position_velocity`), c2, c3, c4, c7, c14, d1 |
| EF-17 (loi de rayon, défaut densité constante) | U3c | c5 (`ef17_default_radius_law_is_omitted`) ; `TOL-27` prouvée par P5c |
| EF-18 (étoile : R, L, T) volet UI | U3f | f13 (`ef18_star_rows_show_luminosity_and_temperature`) ; `TOL-28` prouvée par P5c ; § 6.3 point 2 (R) |
| EF-19 (hors domaine : avertissement en moins de 1 s, valeurs extrapolées) | U3b, U3c, U3d, U3f | b6, c6, d7 (`ef19_the_out_of_domain_warning_reaches_the_ui_within_one_second`), f10, f13 |
| EF-20 (supprimer) volet UI | U3c, U3f | c11, f15 (`ef20_a_removed_body_leaves_the_selection`) |
| EF-21 (types, préréglages, seuil de 10¹⁶ kg) | U3c, U3d | c8 (`ef21_four_types_with_presets_and_the_test_mass_threshold`), d2 |
| EF-22 (trajectoire libre) volet UI | U3c, U3d | c9, d1 ; `TOL-29` prouvée par P6 |
| EF-23 (tir visé) volet UI | U3c, U3g | c10 (`ef23_aimed_payload`), `u3g_meteor_on_the_moon_from_the_form_to_the_report` ; `TOL-24` prouvée par P6 |
| EF-26 (énergie, TNT) | U3f, U3d | f1 (`ef26_energy_in_joules_and_tnt`), d4 |
| EF-27 (cratère, mention atmosphère) | U3b, U3f | b2, f2 (`ef27_crater_rows_and_atmosphere_mention`) ; R : § 6.3 point 3 |
| EF-28 (régime « estimé, non simulé ») | U3b, U3f | b3, f3 ; R : § 6.3 point 3 |
| EF-29 (débris « estimation ») | U3b, U3f | b4, f4 (`ef29_every_debris_row_is_estimated`) |
| EF-29b (marée, mention dans le rapport) | U3b, U3e, U3f | b5, e4 (Q1), f5 (`ef29b_roche_mention_inside_the_impact_report`), f11 ; « une fois par entrée » prouvé par P6 (h1 à h6) |
| EF-44 (badges des grandeurs du rapport) | U3f, U3d | f6 (`ef44_every_report_item_has_a_badge_in_both_languages`), d4 |
| EF-33 (clés FR / EN) | U3b | b1 (`u3_every_key_produced_by_content_events_and_world_is_registered`), u2a-1, u2a-2, u2a-7 |
| CA-41 volet UI (EF-16 à EF-19) | U3c, U3d, U3f | c1 à c7, c14, d1, d7, f13 ; R : passe `reviewer` et § 6.3 |
| CA-42 (EF-20, lot P5) | — | Hors U3 dans la spec ; c11 et f15 en plus |
| CA-43 volet UI (EF-21 à EF-23) | U3c, U3d, U3g | c8 à c10, d1, d2, tir visé de U3g |
| CA-44 volet UI (EF-24 à EF-29b) | U3b, U3d, U3e, U3f | b2 à b5, d4 (`ca44_a_real_impact_report_renders_every_item_in_both_languages`), e4, f1 à f11 ; R : § 6.3 |
| CA-45 (latence en moins de 0,5 s depuis l'interface) | U3g | § 6.2 (`u3g_ca45_ui`) |
| ENF-01 (avec les panneaux d'événements) | U3g | § 6.1 (p99 ≤ 1,5 ms), § 6.3 point 6 |
| D55, D54, D57, D62 | U3c, U3e, U3f | c4, e1, f12 ; mention `impact-mass-unknown` (b1, d4) |

## 8. Risques, points de revue, questions ouvertes

| Risque | Parade, point de revue |
|---|---|
| R3 édite `product.rs` ou `lib.rs` pendant U3 | Couture § 2.2 : U3a en vague 0, fusionné avant ; ensuite ces fichiers sont à R3 |
| Motifs `InvalidPayload` et `AimFailed` en français dans l'interface anglaise (EF-33) | Refus locaux qui couvrent les cas courants ; motif brut affiché après un libellé traduit ; nouvelle ligne SUIVIS « motifs en clés » pour physics-dev |
| Flot d'avertissements de marée (439 par seconde à 1 an/s) | Q1 ; f11 ; e6 ; coût mesuré au § 6.1 avec 10⁴ événements |
| Rapport avant l'impact à l'écran (monde en avance de 32 jours) | Rapport retenu jusqu'à la date affichée (f7) |
| « Maintenant » placé jusqu'à 32 jours après la date affichée (ADR-0022 point 5) | Q3 ; tir visé « maintenant » désactivé en marche si Q3 = A |
| Charge utile d'un formulaire refusée par le vrai type (schéma recopié dans `ui`) | d1 (tous les formulaires contre `content`), d2 (constantes) |
| Statut ou journal faux sous verrou (cache périmé de 50 ms) | p2 ; relecture après chaque notice d'événement (d5) |
| Copie de la vue du journal coûteuse avec 10⁴ événements | Statut par curseur et ignorés (§ 2.3), relecture au plus 4 fois par seconde, mesure indicative au § 6.1 |
| Fichiers de formulaire de plus de 800 lignes | Un fichier par formulaire (`event_form/*.rs`) |
| Nouveau `SelectedState::local` : constructions cassées dans `app` et `ui` | W-8 : U3p corrige ces trois lignes en vague 1, sans éditeur ui-dev concurrent |
| Pause à l'impact jusqu'à 12 jours après l'impact à 1 an/s (Q4 C) | Consigné ; la pause exacte est une évolution de l'hôte, non proposée |
| Test temps réel d7 instable sous charge | Isolé dans `.config/nextest.toml` par l'orchestrateur à l'intégration |

**Questions ouvertes (non owner) :**
- orchestrateur et auteur de `plan-r3.md` : confirmer la couture du § 2.2 (U3a en vague 0 ; propriété de `product.rs`, `lib.rs` et `bridge.rs` par R3 ensuite ; clés `ui-*` de R3 demandées à U3) ;
- orchestrateur : variante `UiCommand::SubmitNow` (A-20) et ouverture de `world` et `model` à U3p (W-8), avant la vague 0 ; écart de charge E10 ;
- astrophysicist : relire les libellés FR / EN des mentions d'impact (régimes de Leinhardt & Stewart 2012, cratère de Collins et al. 2005) et le préréglage « astéroïde » (R = 1 km, ρ = 3 000 kg/m³, valeur de test d'`impacts.md`) avant la vague 2 ;
- physics-dev : motifs d'`AimFailed` et d'`InvalidPayload` en clés i18n (lot à fixer par l'orchestrateur).

## 9. Documents à aligner après le lot

- **`contrat-api-e1.1.md`** (solution-architect) : A-20 à A-27 ; retirer « Pas encore de UiCommand (U3) » ; panneaux `events`, `impact_report`, `event_form`.
- **`workspace-e1.1.md`** : W-7, W-8 ; fichiers ajoutés :
  - `ui/src/panels/event_form/`, `ui/tests/support/events.rs` ;
  - `app/src/product_events.rs` ;
  - `i18n/tests/u3_event_keys.rs`.
- **`budget-performance.md`** § 2.1 : ligne `ui` complétée avec la mesure du § 6.1.
- **`sequences.md`** : séquence formulaire → `SubmitNow` → hôte → `Report` → rapport retenu → fenêtre.
- **`STATUS.md`, `SUIVIS.md`** (orchestrateur) :
  - charge (E10) ;
  - lignes absorbées retirées (§ 1) ;
  - nouvelles lignes : motifs en clés (physics-dev), croissance du journal sous entrées de Roche (physics-dev).

## 10. Écarts à la livraison

_Constatés à la clôture (code `4fd26e8`, commits `d7fc60d` à `41dc771`, `measurements/u3/README.md`, lignes U3 de
`docs/SUIVIS.md`) ; le code fait foi._

| # | Prévu (§) | Livré |
|---|---|---|
| L1 | Q3 = C : pause pendant la saisie, « maintenant » toujours accepté (§ 2.4) | Pause à l'ouverture et reprise à la validation (D76). Si l'utilisateur relance le temps pendant la saisie, une position, une vitesse ou un tir visé « maintenant » est **refusé localement** (`ui-form-pause-for-state`, bouton « Mettre en pause », formulaire gardé, `5cc35d0`) ; les autres types partent en `[Pause(true), SubmitNow, Pause(false)]` |
| L2 | Position et vitesse modifiables à une date (§ 2.4) | Seulement « maintenant » : refus local `ui-form-state-now-only` en mode daté, car un état daté remplacerait tout l'état (revue U3, B1, `293c2fb`) |
| L3 | Statuts et rapports lus par `EventLog::get` (§ 2.3) | Index partagé `ui::event_index::EventIndex` (module public non prévu), reconstruit quand (longueur, condensé des `(id, seq)`) change : une image à 10⁴ événements passe de 13,5 ms à ≈ 1 ms ; `Ui::event_index_builds` pour les tests |
| L4 | Types A-21 dans `ui.rs` (§ 3.3) | Dans `ui/src/events_view.rs` (module public) ; `SpawnKindView` ajouté |
| L5 | A-23 : repli de `HostHandle::events` sur un cache rafraîchi par `refresh` | Repli sur la **dernière vue publiée par le fil de simulation** (après chaque commande et chaque tranche) ; `EventStatus` et `SkipReason` exposés par `world` |
| L6 | A-26 : `DisplayUnit::MPerSAsKmPerS` | Absent ; `Plain` (notation scientifique sans unité) ajouté |
| L7 | Numéro d'événement = identifiant | Rang dans le journal (base 1) partout : journal, bandeau, rapport (`41dc771`) |
| L8 | Durée de vie des notices non fixée | `Info` fermée après 8 s (`INFO_LIFETIME_S`, valeur de l'orchestrateur) ; `Warning` et `Error` jusqu'à fermeture |
| L9 | Exposants en chiffres supérieurs | Exposant négatif écrit `10^-8` (glyphe U+207B absent des polices d'egui), zéro écrit `0` ; police complète en suivi |
| L10 | Fichiers du § 4 | En plus : `event_form/{draw,draw_body,input,refusal,when}.rs`, `panels/events/journal.rs`, `panels/impact_report/model.rs`, `panels/time.rs` (bouton pause de largeur fixe), `app/tests/{support/mod,u3f_report_render,u3g_events_cache}.rs`, `world/tests/{u3p_events_view,p5a_event_journal}.rs`, trois tests temps réel isolés dans `.config/nextest.toml` |
| L11 | Couture § 2.2 | Tenue : `product.rs` modifié par U3a seul ; R3 n'a touché que `lib.rs` (une ligne) et `shell.rs` ; `bridge.rs` intact |
| L12 | Mesures § 6 | Coût de l'interface : médianes 0,19 à 0,76 ms, p99 ≤ 0,98 ms (**non officiel**, machine non au repos) ; CA-45 depuis l'interface 0,33 s et 0,30 s ; ENF-01 panneau ouvert 166,4 i/s, p99 9,20 ms en 1080p : **tenus**. Points 2, 4, 5 du § 6.3 non rejoués |
| L13 | Durée 3,6 j ui-dev + 0,4 j physics-dev (+ 0,35 j) | Réalisé en une session, le 2026-11-15 |
