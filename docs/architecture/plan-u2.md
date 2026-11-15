# Plan du lot U2 : interface (sélection et panneau, badges, temps, FR / EN, crédits)

**Statut : livré le 2026-11-14, écarts au § 10** (code `e00a001`, barrière 1489/1489).

_solution-architect, 2026-11-14, état du code `3fafec4` (barrière 1392/1392). Exécutant : ui-dev (deux agents au plus,
tests écrits d'abord et vus en échec), puis une passe `reviewer`. Un sous-lot de physics-dev (U2p) dépend de l'ADR
proposé [ADR-0024](../adr/0024-provenance-grandeur-recalculee-par-evenement.md). Les amendements de contrat et de
workspace sont proposés au § 3.3. Ce plan ne modifie aucun de ces documents._

Statut initial : à exécuter. Cinq décisions sont à remonter à l'owner (§ 0). Aucune ne bloque la vague 1. Q2 et Q4
sont attendues avant la vague 2, Q1, Q3 et Q5 avant la vague 3.

**Décisions (2026-11-14).** Owner : Q1 = C (D72, ADR-0024 accepté), Q3 = A (D73). Orchestrateur : Q2 = A, Q4 = A,
Q5 = A (repli B si `cargo deny` ou egui 0.36 refuse) ; E12 accepté (3,5 j + 0,5 j) ; A-4 et W-3 acceptés ; Mars à
Pluton : libellé « masse du système » ; langue au lancement : anglais (D09), mémorisation hors U2.

## 0. Décisions à remonter à l'owner

Vérifié : ni `docs/adr/` (0001 à 0023) ni `decisions-owner.md` (D01 à D71) ne fixent ces points. D09 fixe les langues,
D27 la marque « hors domaine », D53 le journal au retour arrière, D57 la confirmation d'un saut sur un système modifié.

### Q1. Rayon recalculé après un changement de masse : quelle provenance ? (ADR-0024)

Aujourd'hui, si l'utilisateur double la masse de la Terre, le panneau peut dire « masse : modifiée (événement 3), valeur
d'origine 5,97 × 10²⁴ kg, source JPL ». Pour le rayon recalculé, il ne peut dire que « dérivé (densité constante) » :
le rayon d'origine, sa source et l'événement ont disparu. Le même défaut touche le GM d'une planète après une fusion.
ENF-24 exige que la valeur d'origine reste consultable.

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| A. Statu quo, l'interface remonte la chaîne | « dérivé (densité constante) de la masse, modifiée par l'événement 3 » ; rayon d'origine absent | 0 | Écart à ENF-24 gardé et consigné |
| B. Une entrée « valeur d'avant » dans `Derived` | Badge « dérivé », rayon d'origine visible ; rien pour une valeur extrapolée « hors domaine » | 0,3 j physics-dev | Couverture partielle (D27 non couvert) |
| **C. `Modified` porte la loi, posée par le noyau** (recommandé) | « modifié (événement 3) · loi : densité constante · valeur d'origine 6 371 km (Archinal et al. 2018) » ; « hors domaine » affiché pour une étoile extrapolée | 0,5 j physics-dev (U2p), en parallèle d'ui-dev | Badge « modifié » au lieu de « dérivé » pour ces valeurs ; modification mécanique de ≈ 29 sites |

**Recommandation : C.** Une seule règle pour toutes les lois présentes et futures (même principe que pour l'état
dynamique) ; réversible (provenance hors du hachage et du format de scénario). Sans réponse avant la vague 3, U2 livre A.

### Q2. Revenir à une date passée : retour arrière ou saut ?

Le produit a deux mécanismes. Le **retour arrière** (EF-08) revient à un état enregistré : les événements de
l'utilisateur sont gardés et rejoués (D53), l'état est identique au bit près. Le **saut** (EF-07) repart des
éphémérides : les modifications sont perdues, après confirmation (D57).

| Option | Ce que voit l'utilisateur | Compromis |
|---|---|---|
| **A. Un seul champ « Aller à la date », plus trois boutons « −1 h, −1 j, −30 j »** (recommandé) | Une date passée encore dans l'historique (après le lancement ou le dernier saut) = retour arrière, sans perte ; toute autre date = saut, avec confirmation si des modifications seraient perdues | L'utilisateur n'a pas à connaître la différence ; les boutons ne descendent jamais avant le début de l'historique |
| B. Deux commandes séparées (« Revenir en arrière » sur une frise de l'historique ; « Aller à la date ») | Le choix est explicite | Deux contrôles à comprendre ; la frise demande la liste des instants enregistrés (absente de l'API) |

**Recommandation : A.**

### Q3. Commande de vitesse du temps

EF-06 exige de 1 s/s à au moins 1 an/s, en avant. CA-80 mesure la fluidité à 1 an/s. Au-delà, la simulation physique ne
suit plus toujours (l'instant affiché est alors borné, signalé « simulation en retard »).

| Option | Ce que voit l'utilisateur | Compromis |
|---|---|---|
| **A. Crans 1 s/s, 1 min/s, 1 h/s, 1 j/s, 1 sem/s, 30 j/s, 1 an/s et un curseur logarithmique entre eux, maximum 1 an/s** (recommandé) | Vitesses courantes en un clic, réglage fin au curseur | Tout ce qui est proposé est couvert par une mesure (CA-80) |
| B. Même chose jusqu'à 10 ans/s | Survol d'une décennie en une seconde | Au-delà de 1 an/s, non mesuré : l'indicateur « simulation en retard » peut s'allumer |
| C. Jusqu'au maximum accepté par l'hôte (≈ 101 ans/s) | Toute la plage en une seconde | Images saccadées probables, non mesurées |

Vitesse au lancement : 1 s/s (temps réel, comme aujourd'hui). **Recommandation : A.**

### Q4. « Spéculatif » et « hors domaine » : un badge ou deux ? (risque ouvert par ADR-0012, « à confirmer à la revue d'U2 »)

En E1.1, une seule source produit une valeur spéculative : la relation masse–rayon d'une étoile hors de 0,179 à 31 M☉
(EF-19, D27).

| Option | Ce que voit l'utilisateur | Compromis |
|---|---|---|
| **A. Un badge « spéculatif », dont le détail dit « hors domaine de validité » et la raison** (recommandé) | « spéculatif · hors domaine de validité de la relation d'Eker et al. 2018 » | Aucun changement de noyau |
| B. Un badge « hors domaine » distinct | Deux badges différents | Nouvelle variante de `Provenance` (ADR, changement de noyau) sans second producteur aujourd'hui |

**Recommandation : A.**

### Q5. Présentation de l'écran de crédits (EF-34)

Le contenu est `assets/LICENSES.md` tel quel (critère d'EF-34), en anglais (c'est une donnée, pas une chaîne d'interface).

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| **A. Markdown mis en forme** (titres, listes, tableaux, liens cliquables) par `egui_commonmark` (MIT OR Apache-2.0) (recommandé) | Écran lisible, liens ouvrables | + 0,15 j ; dépendance à inscrire au catalogue (D30) ; version compatible avec egui 0.36 : 0.25.0, publiée le même jour qu'egui 0.36.0, **NON VÉRIFIÉ** | Si `cargo deny` ou la version échoue, repli sur B dans le même sous-lot |
| B. Texte brut en police à chasse fixe, défilant, sélectionnable | Tableaux Markdown bruts, lisibles mais austères | 0 | Aucune dépendance |

**Recommandation : A** (règle D30b : la qualité avant le délai), avec B en repli automatique.

## 1. Périmètre

**Dans U2**

| Élément | Référence | Sous-lot |
|---|---|---|
| Catalogue Fluent réel, parité FR / EN, clés du noyau enregistrées, noms des 14 corps, bascule à chaud | EF-33, ADR-0016 | U2a |
| Sélection au clic sur un corps ou sur son marqueur (`pick.rs`, `NavOutput::picked`) | EF-10, EF-11, CA-65 (W-2) | U2b |
| Panneau du corps : nom, masse, rayon, vitesse héliocentrique, distance au Soleil, unités, badge et source de chaque valeur, fidélité de la région | EF-10, EF-44, ENF-24, ADR-0012, ADR-0020 | U2c |
| Champ de recherche branché sur `navigation::search`, index construit depuis le catalogue | EF-10b, D68, plan U1 § 7 | U2c |
| Commandes du temps : pause, vitesse, saut de date, retour arrière, refus avec message, confirmation D57, progression | EF-05 à EF-08, D57, Q2, Q3 | U2d (app), U2e (ui) |
| Bandeau des notices de l'hôte, traduites | ADR-0016 point 3 | U2e |
| Modes de caméra et d'échelle à l'écran | EF-09, EF-12 (commandes existantes) | U2e |
| Écran de crédits en ≤ 2 clics | EF-34, Q5 | U2e |
| Mesures : coût de l'UI, manœuvre ENF-01 (plan U1 § 6.3), contrôle de `consumed` à l'écran | ENF-01, `budget-performance.md` § 2.1 | U2f |
| Option Q1 = C : `Modified { rule }` posé par le noyau | ADR-0024 | U2p (physics-dev) |

**Hors lot**

| Élément | Lot | Raison |
|---|---|---|
| Formulaires d'événements, rapport d'impact, avertissements, liste et annulation d'événements | U3 | Spec § 6.1 |
| Clés `event-*`, `impact-*`, `tidal-*`, `report-*`, `stellar-*`, `spawn-*` | U3 | Producteurs : événements (U3 les affiche) |
| Sauvegarde et chargement à l'écran, `world-scenario-*`, `scenario-*` présentés, `imported_view` | U4 | Spec § 6.1, SUIVIS U4 (P8) |
| Sélection d'une étoile (`StarTarget`, `StarView`) | après R3 | Catalogue d'étoiles non livré (`unimplemented!`) |
| Sélection et recherche des 10 000 masses-tests | lot ultérieur (D68) | `FrameState::test_mass_positions` sans identifiant |
| Mémorisation de la langue entre deux lancements | U4 ou plus tard | D09 appliqué à la lettre : anglais à chaque lancement (§ 3.2) |
| Étiquettes de texte des marqueurs (`MarkerDraw::label_px`) | non demandé | EF-11 n'exige que le marqueur cliquable |

**Lignes de `docs/SUIVIS.md` traitées**

| Ligne (résumé) | Traitement |
|---|---|
| U2 : clés i18n P4, P5a, P7 | **Absorbé** (U2a) : toutes les clés `world-*` et `time-*` produites par `world` et `app`, avec un test statique qui les retrouve dans le code (§ 2.2) |
| U4 (P8) : clés `world-scenario-unsupported`, `world-scenario-mismatch` | **Absorbé en partie** (U2a) : clés et textes enregistrés ; le reste de la ligne (présentation de `scenario-syntax`, `set_scenario_config`, `imported_view`) reste à U4 |
| U2 : notice des dates refusées avant 1972 | **Absorbé** (U2d) : `dispatch` rend une notice ; avant 1972 comme hors de 1976–2076, le message donne la plage en UTC (§ 2.5) |
| U2 : `Rewind` vers ]date présentée ; instant du monde] | **Absorbé** (U2d, U2e) : l'interface n'émet `Rewind(t)` que pour `t` dans [début de l'historique ; date présentée] (§ 2.5) |
| U2 : panneau d'objet vide une image sous verrou | **Absorbé** (U2d) : dernier `SelectedState` de l'objet sélectionné gardé quand `state_of` rend `None` |
| U2 : `world-out-of-range` avec la borne UTC | **Absorbé** (U2d, U2e) : refus local avec les bornes UTC ; tout argument `*_tdb_s` d'une notice affiché en date UTC |
| U2 : clic sur marqueur (CA-65) | **Absorbé** (U2b) |
| U2 : `non_gravitational` non affiché (EF-44) | **Laissé, explicitement**, au lot qui rendra les masses-tests sélectionnables (D68) : `Object` ne porte pas ces paramètres (seulement l'index de `data`), et aucune masse-test n'est sélectionnable en E1.1. Libellé proposé pour la ligne SUIVIS : « lot de sélection des masses-tests » |
| U2 : libellé d'époque depuis `SourceState` | **Absorbé** (U2c), preuve U2 d'ADR-0020 ; testé sur un `SelectedState` construit, la masse-test n'étant pas sélectionnable au clic en E1.1 |
| P5d / U2 : masse < 1 kg acceptée à `submit` | **Laissé à U3** : aucun formulaire de saisie de masse en U2 ; à afficher dans le formulaire d'EF-16 / EF-21 (D55) |
| Revue P5c : ADR-0012 contre ENF-24 / EF-44 | **Tranché par ce plan** : ADR-0024 proposé (Q1) ; les autres points de la ligne (seuil 0,08 M☉, L et T du Soleil, `PropertySpec`) restent à l'astrophysicist et à physics-dev |
| U2 / U3 (P5d) : clés `world-fidelity-*` (8), `world-event-before-present`, `world-replay-stopped` | **Absorbé** (U2a) |
| U2 / U3 (P5d) : `event-warning-fidelity-not-modelled`, `event-report-set-fidelity` | **Laissé à U3** (préfixe `event-`, affichés avec le rapport d'événement) |
| U2 / U3 (P5d) : clés pour `EventApplied` et `Progress` | **Absorbé** (U2a, U2d) : notice d'information `ui-notice-event-applied`, barre de progression `ui-progress-replay` |
| U2 / U3 (P5d) : `Submit` daté juste devant la date présentée ; question owner `set-fidelity` | **Laissé à U3** (formulaires) |
| U1e1 : sémantique `consumed` d'egui à vérifier à l'écran | **Absorbé** : lue dans le code d'egui-winit 0.36.2 (§ 2.8) ; contrôle à l'écran dans le protocole § 6.3 |
| U1 § 6.3 (manœuvre ENF-01) reportée à la clôture de U2 | **Absorbé** (U2f, § 6.2) |
| Pas de commande de vitesse du temps dans le bouchon U1g (`measurements/u1/static/README.md`) | **Absorbé** (U2e) |
| Plan U1 § 7 : `ca71_catalog_names_feed_the_search_index` | **Absorbé** (U2c) |
| U1e2 : `"star"` et `"399"` dupliqués | Laissé (hors périmètre, aucune ligne U2) |
| Docs d'architecture périmées sur la caméra | Laissé au solution-architect (hors U2) |

## 2. Décisions d'architecture du lot

### 2.1 Disposition et flux par image

Disposition (egui, `ui/src/ui.rs` assemble, un fichier par panneau) :

| Zone | Contenu | Fichier |
|---|---|---|
| Barre du haut | Champ de recherche et suggestions ; à droite : langue EN / FR, bouton « Crédits » | `panels/search.rs`, `ui.rs` |
| Barre du bas | Date UTC présentée, pause / reprise, crans et curseur de vitesse, champ « Aller à la date », −1 h / −1 j / −30 j, indicateur « simulation en retard », barre de progression | `panels/time.rs` |
| Panneau de droite (si sélection) | Nom, catégorie, région et fidélité, cinq lignes valeur + badge, détail dépliable (source, modèle, origine), bouton « Fermer » | `panels/inspector.rs` |
| Coin bas gauche | Mode de caméra (orbite, suivi, libre), échelle (réelle, agrandie) | `panels/view.rs` |
| Sous la barre du haut | Bandeau des notices (64 au plus, la plus récente en haut, fermeture une à une) | `panels/notices.rs` (nouveau) |
| Fenêtre | Crédits | `panels/credits.rs` |

**Règle de testabilité.** Chaque panneau a deux parties : une fonction **pure** qui rend un modèle d'affichage
(lignes, textes déjà traduits, boutons actifs) et une fonction de dessin egui fine. Exemple :
`inspector::rows(view, catalog) -> Option<InspectorModel>`, puis `inspector::show(ui, &model) -> Vec<UiCommand>`. Les
critères se testent sur le modèle ; quelques tests de bout en bout pilotent le vrai `Ui::frame` par `egui_kittest`
(§ 2.9).

**État de l'interface** (`Ui`, privé) : catalogue, texte de recherche, index de recherche et sa clé de fraîcheur
(`ObjectStore::table_id`, langue), texte du champ de date, dernier saut demandé (pour la confirmation D57), notices
fermées, crédits ouverts. Valeurs remplacées, jamais mutées en place (règle d'immuabilité) sauf l'état egui lui-même.

**Flux par image** (inchangé dans son ordre, `product.rs`) : horloge de l'hôte → `FrameState` publié → caméra (dont
sélection au clic) → `UiView` → `Ui::frame` → commandes → `dispatch` → ordres à l'hôte, actions de caméra, notices
locales. Les commandes jouent à l'image suivante (règle de R0). `UiView.warp_s_per_s` et `paused` sont lus dans
`HostHandle::clock()` (autorité de l'hôte), plus dans `DispatchState`.

### 2.2 Traductions (EF-33, ADR-0016)

**`Catalog`** (`i18n/src/catalog.rs`) : deux `fluent_bundle::concurrent::FluentBundle` (EN, FR) dans un `Arc`, langue
courante ; `with_lang` copie l'`Arc` (bascule à chaud sans relecture). Toutes les ressources de `RESOURCES_EN` et
`RESOURCES_FR` sont chargées. **`set_use_isolating(false)`** : sinon Fluent entoure chaque argument des marques U+2068
et U+2069 ([doc fluent-bundle](https://docs.rs/fluent-bundle/0.16.0/fluent_bundle/bundle/struct.FluentBundle.html#method.set_use_isolating)),
qu'egui dessinerait comme des carrés (**NON VÉRIFIÉ** à l'écran ; le test u2a-9 vérifie leur absence). Clé absente :
`⟦clé⟧` et `log::warn!` une fois par clé. Erreur d'analyse d'une ressource : `I18nError::Parse`, qui garde la langue et
le message ; `message_key` → `ui-i18n-parse`.

**Clés.** Règle d'ADR-0016 : une constante par clé dans `keys/<producteur>.rs`, texte dans `locales/{en,fr}/`.

| Module (fichier `.ftl`) | Contenu ajouté par U2 |
|---|---|
| `keys/world.rs` (`errors-world.ftl`) | Toutes les clés `world-*` écrites hors tests dans `crates/{world,app}/src` à `3fafec4` : 29, dont les 2 déjà présentes, les 8 `world-fidelity-*` et les 2 `world-scenario-*` (absorbées pour que le test u2a-6 soit complet ; U4 n'a plus qu'à les présenter) |
| `keys/time.rs` nouveau (`errors-time.ftl` nouveau) | `time-invalid-date`, `time-before-leap-table`, `time-invalid-warp` (préfixe distinct de `world-`, d'où un module) |
| `keys/bodies.rs` nouveau (`bodies.ftl` nouveau) | Noms des 14 corps : `body-sun`, `body-mercury`, …, `body-vesta` (minuscules du nom anglais de `data/bodies/bodies.json`) ; noms FR usuels (Soleil, Mercure, Vénus, Terre, Lune, Mars, Jupiter, Saturne, Uranus, Neptune, Pluton, Cérès, Pallas, Vesta) |
| `keys/ui.rs` (`main.ftl`) | Libellés des panneaux, badges (7) et leurs détails, fidélités (3), catégories, modèles connus (`ui-model-<id>`), unités, temps, dates refusées, confirmation D57, progression, crédits, notices locales |

Les clés de préfixe `event-`, `impact-`, `tidal-`, `report-`, `stellar-`, `spawn-` restent à U3, `scenario-*` (déjà
enregistrées) à U4 pour leur présentation. Le nom affiché d'un objet : clé `body-<nom anglais en minuscules>` si l'objet a un `horizons_id` et que la clé
existe ; sinon `Object::name` tel quel (objet créé par l'utilisateur).

**Arguments numériques.** Les arguments des notices sont des textes (`Vec<(String, String)>`, contrat). Règle de
présentation dans `ui` : un argument dont le nom finit par `_tdb_s` et qui se lit comme un `f64` fini est affiché en
date UTC (`UiView::utc_of`, § 3.3 A-5) ; les autres sont affichés tels quels. `world-out-of-range` devient ainsi
« … (2080-01-01 00:00 UTC) … ».

### 2.3 Panneau du corps et badges (EF-10, EF-44)

**Lignes du panneau** (`inspector::rows`), cinq valeurs, chacune avec unité, badge et détail :

| Ligne | Valeur | Provenance affichée |
|---|---|---|
| Nom | `display_name` (§ 2.2) | `Object::provenance` |
| Masse | propriété `mass` si présente ; sinon `GM / G`, avec `G = UiView::g_m3_per_kg_s2` (`sim::constants`, CODATA 2022 = 2018, `constantes.md`) | celle de la grandeur lue ; pour `GM / G`, celle du **GM** (réel, source JPL ; modifié par l'événement n après EF-16, critère d'EF-44), détail « convertie depuis GM avec G = 6,674 30 × 10⁻¹¹ » |
| Rayon | propriété `radius` | sa provenance |
| Vitesse héliocentrique | `SelectedState::heliocentric` (norme) | badge « dérivé » : modèle de la région (`SelectedState::model`) appliqué depuis l'état à l'ancre ; détail : date de l'ancre, puis la provenance de l'état (`SelectedState::provenance`) : réel + source, dérivé + époque E (ADR-0020), créé, modifié + événement |
| Distance au Soleil | `SelectedState::distance_to_sun_m` | idem |

Plus : catégorie (`Category::label`), région et sa **fidélité** (`Region::fidelity` : N-corps, analytique, figé),
badge de fidélité (EF-44, ENF-22). Une région affiche sa fidélité aussi dans la barre du bas quand il y en a plusieurs.

**Badges** : `format::badge(&Provenance) -> &'static str` rend la clé `ui-badge-<kind>` de `Provenance::badge()` ; le
détail (`format::badge_detail`) suit la variante :

| Variante | Détail affiché |
|---|---|
| `Real` | citation, URL, date d'extraction, licence de `SourceTable` (source consultable, critère EF-44) |
| `Derived` | modèle (`ui-model-<id>`, sinon l'identifiant), entrées : grandeur (nom de l'objet, clé) ou `SourceState` : « dérivé de Horizons (époque E) par propagation Pandora sur ancre − E » (`masses-tests-donnees.md` § 3.2, ADR-0020) |
| `Generated` | générateur, version, graine |
| `Created` | « créé par l'événement n » |
| `Modified` | « modifié par l'événement n » ; si Q1 = C, la loi (`rule`) ; valeur d'origine et sa provenance par `origin()` (source consultable) |
| `Estimated` | modèle |
| `Speculative` | modèle et raison (`reason`, clé i18n) ; Q4 A : préfixe « hors domaine de validité » |

Une ligne sans provenance est impossible par construction (ADR-0012 option A) ; le test CA-53 le vérifie quand même sur
le rendu (100 % des lignes avec un badge traduit, non vide, sans `⟦`).

**Nombres** (`ui/src/format.rs`, ADR-0016 point 4) : `format_value(value_si, DisplayUnit, lang) -> String` (A-6).
Unités d'affichage : masse en kg, notation scientifique à 4 chiffres significatifs (« 5,972 × 10²⁴ kg » en FR,
« 5.972 × 10²⁴ kg » en EN) ; rayon en km (« 6 371,0 km » / « 6,371.0 km », espace fine insécable U+202F en FR) ;
vitesse en km/s (3 décimales) ; distance en au (6 chiffres significatifs, au = 149 597 870 700 m exactement, UAI 2012
résolution B2, `constantes.md`), km dans le détail. Valeur non finie : « — » et `log::warn!`.

**État absent sous verrou.** `HostHandle::state_of` rend `None` quand le fil physique tient le verrou (`try_lock`).
`product_ui.rs` garde le dernier `(ObjectId, SelectedState, exact)` de l'objet sélectionné et le rend tant que
l'objet reste sélectionné ; le booléen `exact` (état à la date présentée ou dernier état publié) est transmis
(`UiView::selected_state_exact`) et affiché « ≈ » quand il est faux.

**Valeurs du Soleil et des barycentres.** Pour Mars à Pluton, `bodies.json` donne le GM **du système** (barycentre) :
la masse affichée inclut les lunes. Le détail de la source (« GM du système ») le dit ; libellé à relire par
l'astrophysicist (question ouverte, § 8).

### 2.4 Sélection au clic (EF-10, EF-11, CA-65, W-2)

`navigation/src/pick.rs` (fonction pure, publique) :

```rust
pub const MARKER_THRESHOLD_PX: f64 = 2.0;     // = render::markers::MARKER_THRESHOLD_PX (contrôlé par un test d'app)
pub const MARKER_PICK_RADIUS_PX: f64 = 8.0;   // = render::markers::MARKER_HALF_PX (idem)
/// Objet sous le clic dans l'image `view`, `None` sinon. `click_px` et `viewport_px` en pixels physiques.
pub fn pick(view: &CameraView, viewport_px: [u32; 2], click_px: [f32; 2], targets: &[NavTarget]) -> Option<ObjectId>;
```

Règle : pour chaque cible devant la caméra, centre projeté et diamètre apparent calculés **comme le rendu**
(`render::markers::project_to_px`, `apparent_diameter_px`, recopiés en f64 ; `navigation` ne dépend pas de `render`).
Rayon de prise = `max(rayon apparent, MARKER_PICK_RADIUS_PX)` : un corps sous 2 px (marqueur, EF-11) se prend dans le
glyphe ; un petit disque garde la même tolérance, sans discontinuité. Priorité : (1) les disques qui **contiennent** le
clic, le plus proche de la caméra (occultation) ; (2) sinon le centre le plus proche à l'écran ; égalité : plus petit
`ObjectId`. Masses-tests et étoiles : non sélectionnables en E1.1 (hors lot).

**Quelle image ?** Le clic porte sur l'image affichée, celle de l'appel précédent de `update`. `CameraRig` garde les
cibles de son dernier `update` (`shown_targets`, privé) ; `update` appelle `pick` avec la pose **avant** le pas et ces
cibles. À 1 an/s, la Terre avance de 1,6 × 10⁷ m par image (plan U1 § 2.1) : prendre les cibles de l'image suivante
ferait manquer un corps en mode libre. Premier appel sans image précédente : cibles courantes.

Sortie : `NavOutput::picked = Some(Selection::Object(id))` sur un clic qui touche ; `None` sinon. Un clic dans le vide
ne retire pas la sélection (le bouton « Fermer » du panneau le fait, `Select(None)`). Un clic pendant un vol
l'interrompt (règle d'U1) **et** sélectionne.

### 2.5 Temps (EF-05 à EF-08)

**Pause** : bouton bascule, libellé selon `UiView::paused` (horloge de l'hôte) → `Pause(!paused)`.

**Vitesse** (Q3 A) : crans 1 s/s, 60, 3 600, 86 400, 604 800, 2 592 000 s/s et 1 an/s = 31 557 600 s/s (année
julienne, `constantes.md`) ; curseur logarithmique continu de 1 à 31 557 600 s/s ; le cran actif est surligné quand
`|ln(w/cran)| < 10⁻⁶`. Affichage « 1 j/s », « 3,2 h/s » (pluriels Fluent). Toute valeur émise est dans
[`WARP_MIN_S_PER_S` ; 1 an/s] ; un refus de l'hôte arrive en notice `time-invalid-warp` (déjà produite).

**Date affichée** : `utc_of(UiView::t_tdb_s)` à la seconde, suffixe « UTC ». `UiView::clamped` (instant borné par
l'hôte, `time.rs:377`) affiche « simulation en retard » (clé `ui-time-clamped`).

**Saut et retour arrière** (Q2 A), traités par `dispatch` (U2d), qui reçoit un `TimeContext { present_tdb_s,
earliest_tdb_s }` (A-7) :

| Saisie (`UiCommand::JumpUtc(texte)`) | Résultat |
|---|---|
| Format invalide (`parse_utc` → `None`) | Notice locale `ui-date-format` (format attendu `AAAA-MM-JJ hh:mm:ss`), aucun ordre |
| Date inexistante (`TimeError::InvalidDate`) | Notice `time-invalid-date` (clé du noyau) |
| Avant 1972 (`BeforeLeapTable`) ou hors [1976-01-01 ; 2076-12-31] TDB | Notice `ui-date-out-of-range` avec `date`, `min`, `max` en UTC, calculés depuis `world::time::{RANGE_MIN_TDB_S, RANGE_MAX_TDB_S}` par `tdb_s_to_utc` (jamais écrits en dur) |
| `earliest_tdb_s ≤ t ≤ present_tdb_s` | `HostCommand::Rewind(t)` (journal gardé, D53) |
| Autre date de la plage | `HostCommand::Jump(t)` ; si l'hôte rejette avec `world-jump-drops-runtime-objects` (D57), l'interface propose « Confirmer le saut » → `UiCommand::JumpUtcConfirmed(texte)` (A-4) → `HostCommand::JumpConfirmed(t)` |

Boutons −1 h, −1 j, −30 j : `Rewind(max(present − Δ, earliest))`, désactivés quand `present − earliest < 1 s`. Aucune
commande de l'interface ne peut viser ]date présentée ; instant du monde] (ligne SUIVIS) : le futur passe par
l'horloge ou par un saut.

**Progression** : `HostNotice::Progress { replay_fraction }` n'est plus ignoré : `product.rs` garde la dernière fraction
(`None` après 1,0) → `UiView::replay_fraction` → barre « Recalcul en cours… n % ». `EventApplied(id)` → notice
d'information `ui-notice-event-applied` (argument `event`).

### 2.6 Recherche (EF-10b, D68)

`ui/src/names.rs` (nouveau) : `display_name(object, catalog)` et `search_entries(objects, categories, catalog) ->
Vec<SearchEntry>` : pour chaque objet qui n'est pas une masse-test (`DynamicsRole::TestMass` exclu, D68), les noms EN et
FR (`catalog.with_lang(En|Fr)`) et `Object::name`, dédoublonnés. L'index (`SearchIndex::new`) est reconstruit quand
`ObjectStore::table_id` change (événement, saut) ; la langue ne change pas l'index (il porte les deux). Le panneau :
≤ `MAX_HITS` suggestions dès la première lettre ; choix (clic ou Entrée sur la première) → `FlyTo(id)` **et**
`Select(Some(Object(id)))`. Texte saisi borné par `navigation::search::MAX_QUERY_CHARS` (validation à la frontière).

### 2.7 Crédits (EF-34)

`UiView::credits_markdown` = `assets/LICENSES.md` lu tel quel par `product.rs` (existant). Bouton « Crédits » de la
barre du haut (1 clic) → fenêtre ; le texte passé au rendu est **la même chaîne**, sans transformation (critère
« contenu égal »). Q5 A : `egui_commonmark` ; Q5 B ou repli : `TextEdit` multiligne en lecture seule, police à chasse
fixe. Fichier absent ou vide : message `ui-credits-missing`. Titre et bouton traduits, contenu en anglais (donnée).

Constat à transmettre à W1 : `LICENSES.md` contient un chemin local de l'owner (`C:\Users\…\Documents\…`), qui
apparaîtra tel quel dans l'écran de crédits (§ 8).

### 2.8 Branchement dans `app` et priorité des entrées

`product.rs` (U2d) : `UiView` complété (A-5) ; `notice_view` traite `EventApplied` et `Progress` ; plus de
`Ui::new(Catalog::new(..))` au changement de langue : `Ui` bascule son catalogue lui-même et émet `SetLang` pour
`DispatchState` (l'état des panneaux, dont le texte de recherche, survit à la bascule) ; notices locales de `dispatch`
ajoutées au bandeau. Les nouvelles fonctions pures vont dans `product_ui.rs` (nouveau ; `product.rs` reste < 600
lignes) : cache du `SelectedState`, `utc_of` (enveloppe de `world::tdb_s_to_utc` vers `ui::UtcView`), `TimeContext`
depuis l'hôte. `shell.rs` n'est pas modifié.

**Sémantique de `consumed` (ligne SUIVIS U1e1), lue dans `egui-winit-0.36.2/src/lib.rs`** : bouton et molette →
`egui_wants_pointer_input()` (pointeur au-dessus d'une zone egui ou egui en train de s'en servir) ; déplacement →
`egui_is_using_pointer()` (un glisser commencé dans la scène n'est pas volé en passant sur un panneau) ; clavier →
`egui_wants_keyboard_input()` (un champ de texte a le focus), Tab toujours consommé. L'état est celui de l'image
précédente : un panneau qui apparaît sous le pointeur peut laisser passer **un** clic vers la scène. Conséquence
acceptée (une sélection au pire) ; contrôle à l'écran au § 6.2.

### 2.9 Tests de l'interface

| Option | Pour | Contre | Sources |
|---|---|---|---|
| Modèles d'affichage purs seulement | Aucune dépendance | « ≤ 2 clics » et « bascule à chaud » non prouvés sur le vrai `Ui::frame` | — |
| **Modèles purs + `egui_kittest` 0.36.2 en dépendance de développement de `ui`** | Bibliothèque de test officielle du dépôt egui, même version qu'egui (0.36.2, 2026-09-08), MIT OR Apache-2.0 ; clics par libellé via AccessKit, sans fenêtre ni GPU (fonctionnalités par défaut coupées) | Dépendance de développement nouvelle (`kittest` 0.4, AccessKit) à inscrire au catalogue et à passer dans `cargo deny` ; licences transitives **NON VÉRIFIÉ** ; API exacte de la 0.36 **NON VÉRIFIÉ** | [crates.io egui_kittest](https://crates.io/crates/egui_kittest) (versions et dépendances consultées le 2026-11-14) |
| Événements egui synthétiques écrits à la main (`RawInput`) | Aucune dépendance | Positions des widgets à retrouver à la main : tests fragiles, composant maison sans raison | — |

**Décision : modèles purs + `egui_kittest`**, en dépendance de développement seulement (rien dans le produit). Repli
si `cargo deny` refuse : tests de bout en bout sur les modèles purs, et contrôle « ≤ 2 clics » par revue (CA-74
passerait alors en T + R ; à signaler à l'orchestrateur).

## 3. Écarts, décisions mineures, amendements

### 3.1 Écarts entre contrat, documents et code

| # | Constat | Résolution |
|---|---|---|
| E1 | Contrat : `HostHandle::state_of(id)` ; code : `state_of(id, t_present) -> Option<(SelectedState, bool)>`, `None` sous verrou | Contrat à aligner (§ 9) ; le booléen sert (`selected_state_exact`), le `None` est absorbé par le cache (§ 2.3) |
| E2 | `panels/credits.rs` annonce « lot U4 » ; la spec met EF-34 en U2 | U2 (spec § 6.1) ; en-tête corrigé |
| E3 | `dispatch.rs` : un `JumpUtc` refusé n'est que journalisé ; EF-07 exige un message | `Dispatched.notices` (A-7) |
| E4 | `UiView` ne porte ni début de l'historique, ni bornage, ni progression, ni conversion UTC, ni `G` ; `ui` ne peut dépendre ni de `world` ni de `sim` | A-5 (champs ajoutés, `utc_of` en pointeur de fonction fourni par `app`) |
| E5 | `HostCommand::JumpConfirmed` (D57) sans `UiCommand` | A-4 (variante nouvelle : décision d'orchestrateur, règle du workspace) |
| E6 | `format_quantity(q, unit: Unit, lang)` : `Unit` n'a ni km, ni au, ni km/s | A-6 : `DisplayUnit` propre à `ui` |
| E7 | `keys/world.rs` (2 clés, « lot P7 ») et `errors-world.ftl` ; 27 clés `world-*` et 3 `time-*` émises hors tests sans texte (relevé à `3fafec4`) | U2a les enregistre (W-3) ; test statique u2a-6 |
| E8 | Workspace § 3 : « les lots U ne modifient pas `app`, sauf U1 » | W-3 : `dispatch.rs`, `product.rs`, `product_ui.rs` (nouveau), une ligne de `lib.rs` attribués à U2 |
| E9 | Les 14 corps n'ont pas de propriété `mass` (GM et rayon seulement, `data/src/initial.rs`) ; EF-10 demande la masse | `GM / G` avec la provenance du GM (§ 2.3) |
| E10 | `budget-performance.md` § 2.1 parle de DOM rafraîchi à 10 Hz (ère web) | Budget repris pour egui : 1,5 ms par image (§ 6.1) ; ligne à réécrire (§ 9) |
| E11 | Rayon recalculé sans origine ni événement (ligne SUIVIS P5c) ; GM fusionné aux entrées auto-référentes | ADR-0024 (Q1) |
| E12 | Spec § 6.1 : U2 = 3 j | Plan : 3,5 j ui-dev + 0,5 j physics-dev (§ 4) ; à accepter par l'orchestrateur |
| E13 | Squelette : `#![allow(dead_code, unused_variables, …)]` dans `ui/src/lib.rs` et `i18n/src/lib.rs`, `#![expect(unused_variables)]` dans `format.rs`, `#![expect(unused_variables, dead_code)]` dans `catalog.rs` | Retirés par U2a (i18n) et U2c (ui) |

### 3.2 Décisions mineures prises

- Langue : anglais à chaque lancement (D09 à la lettre), bascule à chaud sans redémarrage ; mémorisation laissée à U4
  (fichier de réglages à créer, question ouverte § 8).
- Clic dans le vide : sélection gardée ; « Fermer » la retire. Clic pendant un vol : interrompt et sélectionne.
- Unités et chiffres significatifs du § 2.3 ; espace fine insécable U+202F en FR.
- Choix d'un résultat de recherche : `FlyTo` + `Select`.
- Raccourcis clavier : aucun nouveau en U2 (Échap reste à la caméra).
- `Catalog` : `concurrent::FluentBundle` dans un `Arc` (bascule par copie d'`Arc`), `use_isolating` coupé.
- Clés des noms de corps par nom anglais (`body-earth`) : les identifiants Horizons ne conviennent pas (« 4 » = Mars,
  « 4; » = Vesta).
- Aucune nouvelle dépendance de production si Q5 = B ; Q5 = A ajoute `egui_commonmark` à `ui`.

### 3.3 Amendements proposés (texte à insérer par l'orchestrateur après le lot)

**A-4, contrat, `pandora-ui`, `UiCommand`** : ajout `JumpUtcConfirmed(String)` (D57 : saut confirmé, journal et
objets ajoutés abandonnés). `dispatch` → `HostCommand::JumpConfirmed(t)`.

**A-5, contrat, `pandora-ui`, `UiView`** (ajouts) :

```rust
pub struct UtcView { pub year: i32, pub month: u8, pub day: u8, pub hour: u8, pub minute: u8, pub second: f64 }
// dans UiView :
pub earliest_tdb_s: f64,                     // HostHandle::earliest_tdb_s : plus ancien instant de Rewind
pub clamped: bool,                           // instant présenté borné par l'hôte (simulation en retard)
pub replay_fraction: Option<f64>,            // dernier Progress, None hors recalcul
pub selected_state_exact: bool,              // state_of : état à la date présentée (true) ou dernier publié
pub utc_of: fn(f64) -> Option<UtcView>,      // conversion TDB → UTC fournie par app (world::tdb_s_to_utc)
pub g_m3_per_kg_s2: f64,                     // sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 (masse = GM / G)
```

`warp_s_per_s` et `paused` : valeurs de `HostHandle::clock()`. Le texte « `EventApplied`, `Progress` … ignorées
jusqu'à U2/U3 » devient : « `EventApplied` → notice `ui-notice-event-applied` ; `Progress` → `replay_fraction` ;
`Imported`, `Exported` ignorées jusqu'à U4 ».

**A-6, contrat, `pandora-ui::format`** : `pub enum DisplayUnit { Kg, Km, Au, KmPerS }` ;
`format_value(value_si: f64, unit: DisplayUnit, lang: Lang) -> String` ; `badge(&Provenance) -> &'static str` (clé) ;
`badge_detail(&Provenance, &SourceTable, &Catalog, utc_of) -> String`. `format_quantity` supprimé (jamais appelé).

**A-7, contrat, `pandora-app`** : `dispatch(state, command, user_dir, time: &TimeContext) -> Dispatched` ;
`pub struct TimeContext { pub present_tdb_s: f64, pub earliest_tdb_s: f64 }` ; `Dispatched.notices: Vec<HostNoticeView>`
(refus locaux : `ui-date-format`, `ui-date-out-of-range`, `time-invalid-date`) ; routage `JumpUtc` du § 2.5.

**A-8, contrat, `pandora-navigation`** : module public `pick` (§ 2.4) ; `NavOutput::picked` : objet sous le clic dans
l'image précédente, `None` sinon. La phrase « `picked` reste `None` jusqu'à U2 » est retirée.

**A-9, contrat, `pandora-i18n`** : modules `keys::time` et `keys::bodies` ; ressources `errors-time.ftl`,
`bodies.ftl` ; `use_isolating` coupé ; `I18nError::message_key` → `ui-i18n-parse`.

**W-3, `workspace-e1.1.md` § 3** : ligne `app` : « … ; **U2, ui-dev (`dispatch.rs`, `product.rs`, `product_ui.rs`
nouveau, une ligne `pub mod` de `lib.rs`)** » ; règle de couture : « Les lots U ne modifient pas `app`, sauf U1 (entrées,
caméra) **et U2 (commandes du temps, vue de l'interface)** » ; ligne `i18n` : « U2 enregistre aussi les clés de `world`
(`keys/world.rs`, `errors-world.ftl`) et crée `keys/{time,bodies}.rs`, `locales/*/{errors-time,bodies}.ftl` » ;
`ui` : `panels/notices.rs`, `names.rs` nouveaux ; `Cargo.toml` racine et `Cargo.lock` : U2e (dépendances `ui`).

**W-4 (si Q1 = C)** : physics-dev, sous-lot U2p : `model/src/provenance.rs`, `content/src/events/modify.rs`,
`world/src/{world_events,world_massive,world_contacts}.rs` et les tests qui filtrent `Modified`.

## 4. Sous-lots

| # | Contenu | Fichiers possédés | Dépend de | Parallèle avec | Est. (j) |
|---|---|---|---|---|---|
| U2a | Catalogue Fluent, clés et textes FR / EN (noyau, corps, interface), parité, test statique | `i18n/src/**`, `i18n/locales/**`, `i18n/tests/**` | — | U2b | 0,6 |
| U2b | Sélection au clic, marqueurs | `navigation/src/{pick,rig,lib}.rs`, `navigation/tests/ca73_pick.rs` | — | U2a | 0,4 |
| U2c | Formats, badges, panneau, noms, recherche ; **premier commit** : champs A-5, variante A-4, `UtcView`, `DisplayUnit` | `ui/src/{lib,command,ui,format,names}.rs`, `ui/src/panels/{inspector,search}.rs`, `ui/tests/{support/mod.rs,ca53_badges.rs,ca73_inspector.rs,ca71_search.rs}` | U2a | U2d | 0,9 |
| U2d | `dispatch` (notices, routage, `JumpUtcConfirmed`), branchement `UiView`, cache, progression, bascule de langue | `app/src/{dispatch,product,product_ui,lib}.rs` | U2b, premier commit d'U2c, Q2 | U2c | 0,5 |
| U2e | Temps, vue, notices, crédits, assemblage `Ui::frame`, tests de bout en bout | `ui/src/panels/{time,view,notices,credits,mod}.rs`, `ui/src/ui.rs` (frame), `ui/Cargo.toml`, `Cargo.toml`, `Cargo.lock`, `ui/tests/{ca30_time.rs,ca74_credits.rs,ef33_switch.rs}` | U2c, U2d, Q3, Q5 | U2p | 0,8 |
| U2p | ADR-0024 (si Q1 = C) | W-4 | Q1 | U2e | 0,5 (physics-dev) |
| U2f | Mesures, manœuvre ENF-01, affichage de `rule` (si U2p livré) | `ui/tests/u2f_cost.rs`, `measurements/u2/`, `ui/src/format.rs` (détail `rule` seulement) | tous | — | 0,3 |

**Total : 3,5 j ui-dev + 0,5 j physics-dev (Q1 = C), + 0,15 j si Q5 = A, contre 3 j en spec (E12).** L'écart vient des
clés du noyau en retard (30, E7), de la sélection au clic reportée d'U1 (W-2) et du routage du temps (Q2, D57).

Règles communes : tests d'abord et **vus en échec** (sortie citée dans le compte rendu) ; fonctions < 50 lignes,
fichiers < 800 lignes ; aucun littéral affiché dans `ui` (test u2a-7) ; aucune valeur attendue d'un test existant
modifiée (seul l'appel de `dispatch` dans le `run` des tests de `dispatch.rs` change de signature) ;
`ui/tests/support/mod.rs` n'est écrit que par U2c ; agents : `cargo nextest run -p <crate> --locked`,
`cargo clippy -p <crate> --all-targets --locked -- -D warnings`, `cargo fmt --check`.

### U2a. Catalogue et clés

**Fichiers.** `catalog.rs` (§ 2.2), `lib.rs` (squelette retiré), `keys/{mod,ui,world}.rs`, `keys/{time,bodies}.rs`
nouveaux, `locales/{en,fr}/{main,errors-world}.ftl`, `locales/{en,fr}/{errors-time,bodies}.ftl` nouveaux,
`i18n/tests/ef33_catalog.rs`. Le test du bouchon U1g (`the_u1g_stub_catalog_builds_in_both_languages`) est remplacé.

| # | Test | Critère |
|---|---|---|
| u2a-1 | `ef33_every_key_exists_in_both_languages` | `missing_keys(En)` et `missing_keys(Fr)` vides |
| u2a-2 | `ef33_both_locales_define_the_same_messages_and_attributes` | Ensembles égaux, fichier par fichier |
| u2a-3 | `ef33_all_resources_parse` | `Catalog::new(En)` et `(Fr)` rendent `Ok` |
| u2a-4 | `ef33_default_language_is_english` ; `with_lang_switches_without_reloading` | `Lang::En` par défaut ; même `Arc` après bascule |
| u2a-5 | `ef33_a_missing_key_shows_brackets_and_never_panics` | `⟦absent⟧` |
| u2a-6 | `ef33_every_key_produced_by_world_and_app_is_registered` : lit `crates/{world,app}/src/**/*.rs` jusqu'à la première ligne `#[cfg(test)]` de chaque fichier, extrait les littéraux `"(world|time|ui)-[a-z0-9-]+"` (32 à `3fafec4`) | Tous dans `keys::ALL` |
| u2a-7 | `ef33_no_literal_text_in_ui_sources` : lit `crates/ui/src/**/*.rs`, refuse `.label("`, `.button("`, `.heading("`, `.checkbox(`…`"`, `.on_hover_text("`, `.selectable_label(`…`"`, `tr("` (clé littérale au lieu d'une constante) | Aucune occurrence hors `#[cfg(test)]` |
| u2a-8 | `the_fourteen_bodies_have_a_name_in_both_languages` : lit `data/bodies/bodies.json` | `body-<nom>` existe en EN et FR pour les 14 ; « Saturne », « Cérès » en FR |
| u2a-9 | `arguments_carry_no_bidi_isolation_marks` | Aucun U+2068 / U+2069 dans `tr` avec arguments |
| u2a-10 | `world_out_of_range_and_time_keys_take_their_arguments` | Les arguments documentés (`t_tdb_s`, `year`, `s_per_s`…) apparaissent dans le texte |
| u2a-11 | `i18n_error_has_a_registered_key` | `message_key()` ∈ `keys::ALL` |

**Fin.** `cargo nextest run -p pandora-i18n --locked` ; clippy ; fmt.

### U2b. Sélection au clic

**Fichiers.** `pick.rs` (§ 2.4), `rig.rs` (`shown_targets`, appel de `pick`), `lib.rs` (`pub mod pick;`),
`navigation/tests/ca73_pick.rs`. Aides de test dans le fichier (le `support/mod.rs` d'U1 n'est pas modifié).

| # | Test | Critère |
|---|---|---|
| pk1 | `ca73_click_on_a_body_disc_selects_it` : Terre à 36 000 km, clic au centre puis à 0,9 rayon apparent | `Some(terre)` |
| pk2 | `ca65_click_on_a_marker_selects_the_body` : Saturne à 9 au (< 2 px), clic à 7 px du centre projeté, puis à 9 px | `Some(saturne)` ; `None` |
| pk3 | `ca73_the_nearest_disc_wins_when_discs_overlap` : Lune devant la Terre | Lune |
| pk4 | `ca73_click_on_empty_space_picks_nothing` ; `bodies_behind_the_camera_are_never_picked` | `None` |
| pk5 | `ca73_the_click_uses_the_image_shown` : Terre en mode libre à 1 an/s, clic sur sa position de l'image précédente | `Some(terre)` (avec les cibles courantes : manqué) |
| pk6 | `a_click_during_a_flight_interrupts_it_and_selects` | Mode libre, `picked = Some` |
| pk7 | `invalid_click_or_viewport_never_panics` : NaN, ±∞, fenêtre 0 × 0 | `None`, aucune panique |

**Fin.** `cargo nextest run -p pandora-navigation --locked` ; clippy ; fmt.

### U2c. Formats, badges, panneau, recherche

**Premier commit (avant tout autre code, base d'U2d)** : `UtcView`, champs A-5 de `UiView`, variante
`JumpUtcConfirmed`, `DisplayUnit` et signatures A-6 (corps `unimplemented!`), sans autre changement.

**Fichiers.** `format.rs` (§ 2.3), `names.rs` (§ 2.6), `panels/inspector.rs`, `panels/search.rs`, `lib.rs` (squelette
retiré), `ui/tests/support/mod.rs` (scène de référence : `pandora_data::initial_conditions` sur `data/`, catalogues,
`utc_of` factice exact).

| # | Test | Critère |
|---|---|---|
| c1 | `ca53_every_panel_value_has_a_badge_in_both_languages` : les 14 corps de la scène de référence, EN puis FR | 5 lignes par corps, 100 % avec badge traduit, non vide, sans `⟦` |
| c2 | `ef44_earth_mass_at_launch_is_real_with_a_consultable_source` | Badge « réel » ; détail contient citation et URL de la source du GM |
| c3 | `ef44_after_modify_body_the_mass_is_modified_by_event_n_with_origin_and_source` (provenance `Modified` construite) | « modifié (événement 3) », valeur d'origine et source du GM d'origine |
| c4 | `ef44_badges_for_created_estimated_generated_and_speculative` | Spawn → « créé » ; débris → « estimé » ; généré → graine ; spéculatif → « hors domaine » et raison (Q4 A) |
| c5 | `ef44_each_region_shows_its_fidelity` | N-corps, analytique, figé en EN et FR |
| c6 | `adr0020_derived_test_mass_state_names_the_epoch_and_the_anchor` ; `adr0020_exact_test_mass_state_is_real` | Libellé § 3.2 avec E et ancre en UTC ; badge réel sinon |
| c7 | `ca73_panel_shows_name_mass_radius_speed_and_distance_with_units` : Terre | Unités kg, km, km/s, au ; masse = GM/G ± 1 ulp relatif |
| c8 | `numbers_follow_the_language` | `5,972 × 10²⁴ kg` / `5.972 × 10²⁴ kg` ; `6 371,0 km` / `6,371.0 km` ; non fini → « — » |
| c9 | `an_approximate_state_is_marked` | `selected_state_exact = false` → « ≈ » |
| c10 | `ca71_catalog_names_feed_the_search_index` (plan U1 § 7) | « Saturne » et « Saturn » → Saturne ; « ceres » → Cérès ; aucune masse-test indexée |
| c11 | `choosing_a_search_hit_flies_to_and_selects` (modèle du panneau) | `[FlyTo(id), Select(Some(Object(id)))]` |
| c12 | `the_index_is_rebuilt_only_when_the_store_changes` | Même `table_id` : index réutilisé |

**Fin.** `cargo nextest run -p pandora-ui --locked` ; clippy ; fmt.

### U2d. Branchement dans `app`

**Fichiers.** `dispatch.rs` (A-4, A-7), `product.rs` (`UiView`, `notice_view`, langue), `product_ui.rs` (nouveau),
`lib.rs` (une ligne).

| # | Test | Critère |
|---|---|---|
| d1 | `ef07_badly_formatted_date_gives_a_format_notice` | Aucun ordre ; notice `ui-date-format` |
| d2 | `ef07_date_outside_1976_2076_is_refused_with_the_utc_bounds` : 1971-06-01, 1975-12-31 23:59:59, 2077-01-01 | Aucun ordre ; `ui-date-out-of-range`, `min` = 1976-01-01, `max` = 2076-12-31 (depuis les constantes) |
| d3 | `ef07_a_date_before_1972_gives_the_range_not_the_leap_table` | Même notice que d2 |
| d4 | `ef08_a_past_date_inside_the_history_is_a_rewind` (Q2 A) ; `a_date_before_the_history_is_a_jump` | `Rewind(t)` ; `Jump(t)` |
| d5 | `ef08_no_rewind_ever_targets_after_the_presented_date` | t > présent → `Jump`, jamais `Rewind` |
| d6 | `d57_a_confirmed_jump_becomes_jump_confirmed` | `JumpUtcConfirmed` → `HostCommand::JumpConfirmed(t)` |
| d7 | `ef07_the_displayed_date_equals_the_jumped_date` : 20 dates de la plage, `utc_to_tdb_s` puis `utc_of` | Égalité à la seconde (EF-07) |
| d8 | `the_selected_state_survives_one_locked_frame` | `None` sous verrou → dernier état gardé ; sélection changée → vidé |
| d9 | `progress_and_event_applied_reach_the_ui` | `Progress 0,5` → `Some(0,5)`, `1,0` → `None` ; `EventApplied(4)` → notice `ui-notice-event-applied`, `event` = 4 |
| d10 | `pick_constants_equal_the_render_marker_constants` ; `pick_projection_matches_the_render_projection` (1 000 points, graine fixe) | Égalité des constantes ; écart ≤ 10⁻³ px |

**Fin.** `cargo nextest run -p pandora-app --locked` ; `cargo build --locked -p pandora-app --bin pandora` ; clippy ;
fmt ; lancement du produit : fenêtre, panneaux visibles (capture dans le compte rendu).

### U2e. Temps, vue, notices, crédits, assemblage

**Fichiers.** `panels/{time,view,notices,credits,mod}.rs`, `ui.rs` (`frame` assemble les panneaux ; état § 2.1),
`ui/Cargo.toml` (dev : `egui_kittest = { version = "=0.36.2", default-features = false }` ; Q5 A : `egui_commonmark`),
`Cargo.toml` et `Cargo.lock`. Avant le code : `cargo deny check` avec la dépendance (sortie dans le compte rendu) ;
entrée du catalogue de réutilisation demandée à l'orchestrateur.

| # | Test | Critère |
|---|---|---|
| e1 | `ca30_pause_button_sends_pause_and_follows_the_host` (kittest) | Clic → `Pause(true)` ; libellé « Reprendre » quand `paused` |
| e2 | `ca30_speed_presets_cover_one_second_to_one_year_per_second` | 7 crans ; extrêmes 1 et 31 557 600 s/s ; curseur borné à ces valeurs (Q3 A) |
| e3 | `ca30_the_date_field_sends_the_typed_text` (kittest) | Saisie + « Aller » → `JumpUtc(texte)` |
| e4 | `ef08_rewind_buttons_stay_inside_the_history` | `Rewind(max(présent − Δ, début))` ; désactivés si présent − début < 1 s |
| e5 | `d57_a_refused_jump_offers_a_confirmation` | Notice `world-jump-drops-runtime-objects` → bouton → `JumpUtcConfirmed(dernier texte)` |
| e6 | `notices_are_translated_and_tdb_arguments_shown_in_utc` | `world-out-of-range` avec `t_tdb_s` → date UTC dans le texte ; 64 notices au plus |
| e7 | `progress_shows_a_bar_and_the_clamp_shows_a_label` | `replay_fraction` → barre ; `clamped` → « simulation en retard » |
| e8 | `ca74_credits_are_reachable_in_at_most_two_clicks` (kittest, état initial) | 1 clic sur « Credits » → fenêtre ouverte |
| e9 | `ca74_credits_show_licenses_md_unchanged` | Chaîne passée au rendu identique au contenu lu de `assets/LICENSES.md` ; vide → `ui-credits-missing` |
| e10 | `ef33_language_switch_is_hot_and_keeps_the_panels` (kittest) | Clic « FR » → libellés FR à l'image suivante, `SetLang(Fr)` émis, texte de recherche gardé |
| e11 | `view_panel_sends_camera_and_scale_commands` | `SetCameraMode`, `SetScaleMode` |

**Fin.** `cargo nextest run -p pandora-ui --locked` ; `cargo deny check` ; clippy ; fmt.

### U2p. ADR-0024 (physics-dev, si Q1 = C)

Tests et sites : ADR-0024 « Preuves ». **Fin.** `cargo nextest run -p pandora-model -p pandora-content -p pandora-world
--locked` ; clippy déterministe (`-F clippy::disallowed_methods`) ; hachages attendus inchangés.

### U2f. Mesures et clôture

Protocoles § 6. Si U2p est livré : détail `rule` dans `badge_detail` et test
`ef44_a_radius_recomputed_after_a_mass_change_shows_the_event_the_law_and_the_original`. Sinon, test
`ef44_a_recomputed_radius_names_its_law_and_the_gm_event` (option A) et ligne SUIVIS maintenue.
**Fin.** Fichiers du § 6 présents, critères tenus ; barrière complète (orchestrateur).

## 5. Parallélisme et ordre

| Vague | Agent A (ui-dev) | Agent B (ui-dev, ou physics-dev pour U2p) | Barrière |
|---|---|---|---|
| 1 | U2a (`i18n`, petit crate) | U2b (`navigation`, petit crate) | Suite complète |
| 2 (Q2, Q4) | U2c (`ui`) | U2d (`app`, gros crate), depuis le premier commit d'U2c | Suite complète, revue courte |
| 3 (Q1, Q3, Q5) | U2e (`ui`) | U2p (physics-dev : `model`, `content`, `world`) | Suite complète |
| 4 | U2f | — | Suite complète, mesures, revue finale |

Aucun fichier commun dans une vague. Fichiers repris d'une vague à l'autre : `ui/src/ui.rs` (premier commit d'U2c,
puis U2e), `ui/src/format.rs` (U2c, puis U2f pour `rule`). Mémoire (16 Go) : au plus un gros crate par vague (`app` en
vague 2, `world` en vague 3) ; arrêter `rust-analyzer`, `CARGO_BUILD_JOBS=6` (SUIVIS, outillage). Une arborescence de
travail par agent, fusion à la barrière, worktrees supprimés ensuite. U2p et U2e ne partagent aucun fichier ; U2p ne
touche pas `Cargo.lock`.

## 6. Protocoles de mesure

Machine de référence au repos (D18), arbre propre, commit consigné, profil `release`, jeu complet des masses-tests.

### 6.1 Coût de l'interface par image (budget `ui` : 1,5 ms, `budget-performance.md` § 2.1)

`ui/tests/u2f_cost.rs` (`#[ignore]`) : `egui::Context` sans fenêtre, 1920 × 1080, scène de référence (14 corps), Terre
sélectionnée (panneau ouvert), recherche « sa » ouverte, 64 notices, crédits fermés puis ouverts ; 2 000 images de
`Ui::frame` + `tessellate`. Commande : `cargo nextest run -p pandora-ui --release --locked --run-ignored ignored-only
-E 'test(u2f_cost)' --no-capture`. Sorties `measurements/u2/ui-cost.{md,csv}` : médiane, p99, max par cas.
**Critère** : médiane ≤ 1,0 ms et p99 ≤ 1,5 ms par cas (crédits ouverts : consigné, non bloquant si ≤ 3 ms).

### 6.2 ENF-01 avec l'interface (rejoue le § 6.3 du plan U1)

1. `pandora --metrics measurements/u2/static` : 45 s sans geste, panneaux visibles, Terre sélectionnée ; comparé à
   `measurements/u1/static` (167 fps, p99 8,3 ms) pour chiffrer le coût de l'interface.
2. `pandora --metrics measurements/u2/manoeuvre` : vitesse **1 an/s réglée par le cran de l'interface**, Terre
   sélectionnée, manœuvre de 60 s à la main : zoom de 400 km au-dessus de la Terre jusqu'à 10⁵ au et retour, rotation,
   une recherche « Saturne » avec vol. Analyse par `tools/harness`. **Critère (ENF-01)** : fps médian ≥ 60, p99 ≤ 25 ms.
   Indicatif (manuel) ; la mesure officielle reste CA-80 (Q3).
3. Contrôle à l'écran de `consumed` (§ 2.8), consigné dans `measurements/u2/README.md` : glisser sur un panneau ne
   tourne pas la caméra ; molette sur le panneau ne zoome pas ; frappe dans la recherche ne déplace pas la caméra ; un
   glisser commencé dans la scène continue en passant sur un panneau ; clic sur un bouton ne sélectionne aucun corps.

## 7. Couverture

| Exigence | Sous-lot | Tests ou mesure |
|---|---|---|
| EF-05 (pause) | U2e | e1 (`ca30_pause_button_sends_pause_and_follows_the_host`) ; l'état figé pendant 10 s est prouvé par P4 (CA-30) |
| EF-06 (1 s/s à 1 an/s) | U2e | e2 (`ca30_speed_presets_cover_one_second_to_one_year_per_second`) ; ± 5 % mesuré par P4 ; § 6.2 à 1 an/s |
| EF-07 (saut UTC, refus avec message) | U2d, U2e | d1, d2 (`ef07_date_outside_1976_2076_is_refused_with_the_utc_bounds`), d3, d7 (`ef07_the_displayed_date_equals_the_jumped_date`), e3, e5, d6 |
| EF-08 (retour arrière) | U2d, U2e | d4 (`ef08_a_past_date_inside_the_history_is_a_rewind`), d5, e4 ; identité au bit prouvée par P4 |
| EF-10 (clic sur un corps ou son marqueur ; panneau avec valeurs et unités) | U2b, U2c | pk1 (`ca73_click_on_a_body_disc_selects_it`), pk2, pk3, pk4, pk5, c7 (`ca73_panel_shows_name_mass_radius_speed_and_distance_with_units`), d8, d10 |
| EF-11 (marqueur cliquable), CA-65 volet clic | U2b | pk2 (`ca65_click_on_a_marker_selects_the_body`), d10 |
| EF-44 (badges, fidélité, FR / EN) | U2c, U2f | c1 à c6, c9 ; `ef44_a_radius_recomputed_…` (U2f, si U2p) |
| ENF-24 volet UI (origine consultable) | U2c, U2p | c3 ; preuves d'ADR-0024 |
| EF-33 (100 % des chaînes avec clé FR / EN, défaut EN, bascule à chaud) | U2a, U2e | u2a-1 à u2a-11, e10 (`ef33_language_switch_is_hot_and_keeps_the_panels`) |
| EF-34 (crédits = `LICENSES.md`, ≤ 2 clics) | U2e | e8 (`ca74_credits_are_reachable_in_at_most_two_clicks`), e9 (`ca74_credits_show_licenses_md_unchanged`) |
| EF-10b (recherche FR / EN à l'écran) | U2c | c10 (`ca71_catalog_names_feed_the_search_index`), c11 |
| CA-30 volet UI | U2d, U2e | e1 à e5, d1 à d7 |
| CA-53 (T : 100 % des valeurs avec badge, FR / EN ; R : revue) | U2c | c1 (`ca53_every_panel_value_has_a_badge_in_both_languages`), c2 à c6 ; R : passe `reviewer` |
| CA-73 (EF-10, EF-33) | U2a, U2b, U2c, U2e | pk1 à pk7, c7, u2a-1 à u2a-11, e10 |
| CA-74 (EF-34) | U2e | e8, e9 |
| ENF-01 (60 fps, p99 ≤ 25 ms, avec interface) | U2f | § 6.1 (coût `ui` ≤ 1,5 ms p99), § 6.2 (manœuvre) |

## 8. Risques, points de revue, questions ouvertes

| Risque | Parade, point de revue |
|---|---|
| Marques d'isolement bidi de Fluent dessinées comme des carrés | `use_isolating(false)` ; u2a-9 ; capture d'U2d |
| `egui_kittest` refusé par `cargo deny` ou API différente en 0.36 | Repli § 2.9 (modèles purs, CA-74 en T + R) ; décidé dans U2e avant le code |
| Clic laissé passer d'une image vers la scène (`consumed` de l'image précédente) | Accepté (une sélection au pire) ; § 6.2 point 3 |
| Projection de `pick` différente de celle du rendu | d10 (constantes et projection comparées dans `app`) |
| Coût de l'interface avec 64 notices ou les crédits ouverts | § 6.1 ; notices bornées à 64 (existant) ; crédits en défilement virtuel si > 3 ms |
| Libellé de la masse des barycentres (Mars à Pluton : masse du système) | Question ouverte ci-dessous ; détail de source affiché |
| Clés du noyau ajoutées après U2 sans texte | u2a-6 (test statique, échoue à la barrière suivante) |
| Chemin local de l'owner affiché dans les crédits (`LICENSES.md`, section textures) | À signaler à W1 et à l'orchestrateur (seul rédacteur de `LICENSES.md`) avant toute diffusion |
| Q1 sans réponse avant la vague 3 | U2 livre l'option A ; écart ENF-24 gardé dans SUIVIS |
| `product.rs` qui grossit | Fonctions nouvelles dans `product_ui.rs` ; `product.rs` < 600 lignes |

**Questions ouvertes (non owner)** :
- astrophysicist : libellé de la masse affichée pour Mars à Pluton (GM du système, barycentre) : « masse du système » ?
- orchestrateur : variante `UiCommand::JumpUtcConfirmed` (A-4) et ouverture d'`app` à U2 (W-3), avant la vague 2 ;
  entrée `egui_kittest` (et `egui_commonmark` si Q5 = A) au catalogue de réutilisation.
- orchestrateur : mémorisation de la langue entre deux lancements (U4, fichier de réglages dans `user/`) ou jamais ?

## 9. Documents à aligner après le lot

- **`contrat-api-e1.1.md`** (solution-architect) : A-4 à A-9 ; `HostHandle::state_of` (E1).
- **`workspace-e1.1.md`** : W-3 (et W-4 si U2p) ; fichiers ajoutés (`ui/src/{names.rs, panels/notices.rs}`,
  `app/src/product_ui.rs`, `i18n/src/keys/{time,bodies}.rs`, `locales/*/{errors-time,bodies}.ftl`).
- **`budget-performance.md`** § 2.1 : ligne `ui` réécrite pour egui (E10) avec la mesure du § 6.1.
- **`catalogue-reutilisation.md`** : `egui_kittest` (et `egui_commonmark` si Q5 = A).
- **ADR-0024** : statut selon Q1 ; si accepté, contrat `pandora-model` (`Modified { rule }`) et `README.md` d'ADR-0012
  (« précisé par ADR-0020 et ADR-0024 »).
- **`STATUS.md`, `SUIVIS.md`** (orchestrateur) : charge 3,5 j + 0,5 j (E12) ; lignes absorbées retirées (§ 1) ;
  `non_gravitational` reformulé ; nouvelle ligne W1 (chemin local dans `LICENSES.md`).

## 10. Écarts à la livraison

_Constatés à la clôture (code `e00a001`, commits `366696a` à `e00a001`, lignes U2 de `docs/SUIVIS.md`) ; le code fait
foi. Amendements insérés le 2026-11-14 : A-4 à A-9 (corrigés d'après le code), `HostHandle::state_of` (E1),
`WorldError::JumpDropsChanges` et `Modified { rule }` dans `contrat-api-e1.1.md` (révision 5) ; W-3 et W-4 dans
`workspace-e1.1.md` §§ 2 à 4 ; notes de livraison dans ADR-0024._

| # | Prévu (§) | Livré |
|---|---|---|
| L1 | Barres et panneau latéral (§ 2.1) | Chaque panneau est un `egui::Area` ancré au bord (`ui.rs`, `framed`, ordre `Foreground`), et non un `SidePanel` ou un `TopBottomPanel` : la scène garde toute la fenêtre et reste visible sous les panneaux |
| L2 | Barre du bas sur une ligne (§ 2.1) | Barre du temps sur **deux lignes** (date, pause, vitesse ; puis saut, retours, progression) |
| L3 | `state_of` lu une fois par image, `None` sous verrou absorbé par le cache (§ 2.3) | Relecture pendant **4 ms au plus** (`product_ui::read_with_patience`, `STATE_PATIENCE`) avant le cache : 298/300 états exacts à 1 s/s contre 4/300 ; test temps réel `at_one_second_per_second_the_selected_state_is_exact` (`app/tests/host_state_exact.rs`) isolé dans `.config/nextest.toml`. Patience côté `world` (comme `latest_into`) laissée en suivi |
| L4 | Région affichée par son identifiant (§ 2.3) | Ligne « Région » traduite par la clé `ui-region-<nom>` ; une région nouvelle sans clé affiche l'identifiant brut |
| L5 | `shell.rs` non modifié (§ 2.8) | Fenêtre du produit à **80 %** du moniteur, centrée horizontalement, **marge haute de 3 %**, hauteur bornée par titre (31 px) + barre des tâches (48 px) × facteur d'échelle ; repli 1600 × 900 si moniteur inconnu ou < 640 × 480 (`shell.rs`, `product_window_size`, `product_window_origin`) |
| L6 | Confirmation D57 : `JumpUtcConfirmed(dernier texte saisi)`, état « dernier saut demandé » dans `Ui` (§ 2.1, § 2.5, e5) | La notice `world-jump-drops-runtime-objects` porte **`target_tdb_s`** ; son bouton confirme **cette** date, écrite avec des **secondes décimales** (microseconde) pour rester dans la plage ; bouton seulement sur un refus de sévérité **`Warning`** (la notice `Info` de même clé, émise après un saut confirmé, n'en a pas) ; toute commande `JumpUtc`, `JumpUtcConfirmed`, `Rewind`, `Load`, `Submit` ou `Cancel` retire les confirmations en attente. e5 remplacé par les tests `d57_*` de `ui/tests/u2e_panels.rs` et `u2e_d57_stale.rs` |
| L7 | `WorldError::JumpDropsChanges(JumpLoss)` (code à `3fafec4`) | `JumpDropsChanges { loss, target_tdb_s }` ; argument `target_tdb_s` ajouté (`world/src/{error,host,time_travel}.rs`, hors fichiers du plan) |
| L8 | Occultation des marqueurs hors lot | Faite dans `render` (`markers::is_occluded`, analytique en f64, exacte à 10⁵ au ; un corps ne masque jamais un point de sa sphère affichée, lunes en échelle ×20), hors plan ; `bridge::markers` et `navigation::pick` ne l'appliquent pas encore (marqueur derrière un limbe cliquable à < 8 px du disque) |
| L9 | Bornes de date affichées « 1976-01-01 » et « 2076-12-31 » (§ 2.5, d2) | UTC **exact** de la plage TDB, arrondi vers l'intérieur : « 1975-12-31 23:59:14 » à « 2076-12-30 23:58:50 » (chaque borne affichée est acceptée) ; gardé par l'orchestrateur |
| L10 | `UiCommand::Rewind(t)` → `HostCommand::Rewind(t)` (§ 2.5) | `Rewind(t)` suit la règle de `JumpUtc` (`Jump` hors de l'historique présenté, non fini ignoré) ; années hors 1 à 9999 refusées comme hors plage |
| L11 | Mesures § 6.1 et § 6.2 | `measurements/u2/README.md` (commit `94eea9a`) : interface 0,53 / 1,01 ms (médiane / p99, panneau), recherche 0,50 / 0,70 ms, crédits ouverts 1,28 / 2,05 ms (≤ 3 ms, consigné) ; ENF-01 statique 170 fps, p99 9,24 ms ; manœuvre 60 s à 1 an/s 171 fps, p99 11,62 ms : **tenus**. Une rotation sur deux jouée (script) ; horloge bridée sur 13 % des images à 1 an/s (CA-80, connu) |
| L12 | § 6.2 point 3, contrôle de `consumed` complet | **En partie** : clics sur FR, sur un cran et dans la recherche sans sélection ; frappe sans mouvement de caméra ; molette dans la scène. Non joués : glisser et molette sur un panneau, glisser commencé dans la scène et continué sur un panneau |
| L13 | Fichiers des sous-lots (§ 4), W-4 = `world_{events,massive,contacts}.rs` | En plus : `app/src/shell.rs`, `app/tests/host_state_exact.rs`, `render/src/markers/mod.rs`, `render/src/planet/r1_gpu_tests.rs`, `world/src/{error,host,time_travel}.rs` et cinq tests de `world`, `model/tests/store_and_provenance.rs`, `lab/tests/workspace_graph.rs`, `.config/nextest.toml`, `ui/tests/{kit/mod.rs,u2e_panels.rs,u2e_d57_stale.rs}`, `i18n/locales/*/errors-{data,scenario}.ftl` ; `world_contacts.rs` non modifié (il réécrit le `Change` avant les deux chemins) |
| L14 | ADR-0024, preuves dans `content` ; loi de fusion « merge » | Preuves dans `world` (et `model`) ; loi `impact-perfect-merge` ; `recorded_quantity` enveloppe toute provenance reçue autre que `Modified` (notes de livraison de l'ADR) |
| L15 | Clé absente et valeur non finie journalisées par `log::warn!` (§ 2.2, § 2.3) | Non journalisées (`log` absent d'`i18n` et d'`ui`) ; symboles d'unité en constantes de code, clés `ui-unit-*` inutilisées |
| L16 | Durée 3,5 j ui-dev + 0,5 j physics-dev (§ 4, E12) | Réalisé en une session, le 2026-11-14 |
