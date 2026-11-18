# Plan du lot U4 : partie instantanée et scénario depuis l'interface, démonstration EF-30, import robuste

**Statut : à exécuter dès qu'ADR-0027 est accepté.** La vague 0 en dépend : elle pose l'API de la partie. Aucune
question ouverte : l'owner a tranché D82 à D85 (§ 0.1). Le § 0.3 liste les points d'ADR-0027 que son acceptation
vaut décision.

_solution-architect, 2026-11-15, révision 2 (après D82 à D85 ; la révision 1 est le commit `fa40501`). État du code :
`main` `e8b2db6`, branche `feat/e1.1-suite` à `fa40501` (seule la documentation change). Exécutants : ui-dev et
physics-dev, deux agents au plus en même temps. Les tests sont écrits d'abord et vus en échec ; une passe `reviewer`
suit. **Un ADR nouveau :** [ADR-0027](../adr/0027-partie-instantanee-etat-complet.md) (partie instantanée, `Proposé`).
Les règles du scénario rejouable ne changent pas. Elles sont fixées par ADR-0014, par D64 (reprise à la date
enregistrée), par ADR-0019 point 5 (jeu de masses-tests sans repli) et par P8d (monde remplacé seulement si l'import
réussit). Les amendements de contrat et de workspace sont proposés au § 3.3 ; ce plan ne modifie aucun de ces
documents._

## 0. Décisions

### 0.1 Décisions de l'owner (`decisions-owner.md`)

| N° | Décision | Effet sur U4 |
|---|---|---|
| D82 | On garde **les deux modes** : (1) le scénario rejouable d'ADR-0014, inchangé ; (2) une **partie instantanée**, comme une sauvegarde de jeu. Elle contient l'univers à l'instant de la sauvegarde et se charge sans rejeu. Les événements passés restent visibles et ne sont plus annulables ; les suivants se créent en direct | ADR-0027 ; sous-lots physics-dev U4w, U4h, U4i, U4j, U4k ; menu à cinq entrées (§ 2.1) |
| D83 | La démo EF-30 charge une **partie de démo**. Le directeur tire ensuite le météore **en direct**, comme un joueur : on voit l'apparition, l'impact, puis le rapport | § 2.5 ; directeur revu (A-34) ; fichier de démo généré (U4k) |
| D84 | La vidéo CA-46 est jointe à une release GitHub, hors git. Son SHA-256 est versionné | § 2.6, § 6.1 |
| D85 | Boîte native Windows par `rfd` (MIT) | § 2.2 ; A-31, W-9 |

### 0.2 Exigences proposées (à reporter par le product-owner dans `exigences.md` et la spec 003)

**EF-31b (nouvelle, D82)**

| ID | Étape | Statut | Exigence | Critère d'acceptation | Vérif. |
|---|---|---|---|---|---|
| EF-31b | E1.1 | Nouvelle (D82) | Partie instantanée : enregistrer l'univers tel qu'il est (état de tous les corps et des masses-tests, objets créés ou modifiés, provenance, date, réglages du temps, caméra) dans un format versionné (ADR-0027), puis le recharger sans rejeu. Après le chargement, les événements passés restent visibles (journal, badges EF-44) mais ne sont plus annulables ; les suivants se créent en direct. | (1) Enregistrer à t, charger, avancer de Δ ≥ 1 an : hachage D7 égal à celui de la simulation non interrompue à chaque année, y compris avec des événements créés après le chargement (même binaire, 1 et 6 fils). (2) Enregistrer → charger → enregistrer : les deux fichiers sont identiques octet pour octet. (3) Avec le jeu complet de 10⁴ masses-tests : fichier ≤ 32 Mo, chargement ≤ 2 s sur la machine de référence (de la commande à la notice). (4) Fichier invalide, version inconnue ou > 32 Mo : refus avec message, état courant intact. (5) Annuler un événement antérieur au chargement : refus avec message ; un événement planifié reste annulable. | T |

Critère d'acceptation associé : un nouveau CA (numéro au choix du product-owner) reprend les points (1) à (5), en
T, lot U4. CA-72 s'étend au format de partie : fuzz ≥ 10 min, 0 plantage, 0 blocage > 1 s, état intact.

**Amendement d'EF-30 (D83)**

| ID | Exigence (nouveau texte) | Critère d'acceptation (nouveau texte) |
|---|---|---|
| EF-30 | Démo : météore sur la Lune. Une **partie de démo** livrée est chargée, puis le météore est tiré **en direct** par le directeur de démonstration, comme le ferait un joueur. | Après le seul clic « Démo », sans autre intervention : chargement de la partie → tir → apparition → impact → bilan (énergie, cratère, régime). Vidéo archivée : jointe à une release GitHub, hors git, SHA-256 versionné (D84). |

CA-46 ne change pas de libellé : « démo jouée sans intervention, vidéo archivée, validée par l'owner ».

### 0.3 Ce que vaut l'acceptation d'ADR-0027

Ce ne sont pas des questions nouvelles : ce sont des conséquences de D82, écrites dans l'ADR.
- **Limite propre de 32 Mo** pour une partie, au lieu des 5 Mo d'EF-32. L'état exact pèse environ 8 Mo avec 10⁴
  masses-tests ; les prédicteurs `b` et `b − e` font 3,4 Mo à eux seuls (ADR-0027 point 8).
- **Pas de retour arrière avant l'instant chargé** : cet instant devient l'ancre. L'export en scénario reste possible
  depuis une partie, par l'origine enregistrée (point 10).
- **Fichier de démo hors git**, généré au packaging comme le jeu complet (point 11). Aucun binaire de 8 Mo lié à la
  disposition de l'état n'est versionné.

## 1. Périmètre

**Dans U4**

| Élément | Référence | Sous-lot |
|---|---|---|
| Couture côté monde : `HostCommand::{SaveGame, LoadGame}`, `HostNotice::{GameSaved, GameLoaded}` (réponse `world-command-unavailable`), squelette `scenario::save`, clés `save-*`, `world-save-*` et `world-event-historical` avec leurs textes FR / EN | A-38, A-41 | U4w (physics-dev) |
| Couture côté interface : commandes du menu « Fichier », champs d'`UiView`, notices, `set_scenario_config` au démarrage, squelettes `ui::demo`, `app::product_file` | A-28 à A-30, A-35 | U4a |
| Codecs binaires des états de reprise de `sim` : IAS15, masses-tests, paramètres, champ, forces | ADR-0027 point 3, A-42 | U4h (physics-dev) |
| Conteneur de partie : en-tête strict, sections, bornes, écriture atomique | ADR-0027 points 1, 2, 7, A-41 | U4i (physics-dev) |
| Partie dans `world` : codecs des régions, `to_game` / `from_game`, enregistrement sans toucher au monde vivant, chargement par l'hôte, historique non annulable, origine pour l'export en scénario, tests de reprise | ADR-0027 points 4 à 10, EF-31b, A-38 à A-40, A-43 | U4j (physics-dev) |
| Générateur de la partie de démo (`pandora-sim-cli game demo`) et étape de `make_portable.py` | ADR-0027 point 11, D83, A-45 | U4k (physics-dev) |
| Fuzz du chargement par l'hôte, scénario et partie : un monde est construit pour les entrées mutées valides, l'état est vérifié intact après chaque refus, le présentateur n'est jamais bloqué plus de 1 s | CA-72, ENF-19, ligne SUIVIS « Revue P8 » | U4f (physics-dev) |
| Clés FR / EN `ui-file-*`, `ui-demo-*`, `ui-what-*`, `ui-event-historical` ; textes `scenario-io`, `-syntax`, `-invalid` sans le détail brut ; restauration de la caméra | EF-33, A-33, A-36 | U4b |
| Boîte `rfd`, chemin protégé, suffixes, enregistrement avec la vue, chargement, restauration de la vue, état « occupé », chemin de la démo | EF-31, EF-31b, EF-32, A-31, A-32 | U4c |
| Menu « Fichier » à cinq entrées, confirmation des modifications non enregistrées, notices, badge « historique » et bouton « Annuler » retiré dans le journal | EF-31b, EF-32, EF-33, A-36, A-44 | U4d |
| Directeur de démonstration (D83), surveillance de l'impact purgée, test de bout en bout | EF-30, CA-46 (T), A-34, A-37 | U4e |
| Vidéo CA-46 (D84), campagne de fuzz de 10 min, contrôle à l'écran, taille et durée de chargement d'une partie, mesures indicatives | CA-46 (D), CA-72, EF-31b (3) | U4g |

**Hors lot**

| Élément | Lot | Raison |
|---|---|---|
| Report d'EF-31b, d'EF-30 amendée et du nouveau CA dans `exigences.md` et la spec 003 | product-owner | § 0.2 ; ce plan ne fait que proposer |
| Entrée des fichiers de démo dans `assets/LICENSES.md`, écran de crédits | W1 | Ligne SUIVIS « W1 (P8) » ; seul l'orchestrateur écrit ce fichier |
| Recette sur clone propre, tableau CA complet, CA-86 (démo depuis le dossier portable) | Q2 | Spec § 6.1 |
| Validation finale de la vidéo par l'owner, captures EF-13 et vol EF-10b | D1 | Spec § 6.1 |
| Compression d'une partie (encodage c d'ADR-0027) | v2 du format | Seulement si la taille mesurée dépasse 16 Mo |
| Retour arrière avant l'instant chargé, rejeu de repli depuis l'origine | plus tard | ADR-0027 point 10 ; non demandé par D82 |
| Rapports d'impact antérieurs au chargement rouverts depuis le journal | plus tard | D82 exige le journal et les badges, pas les rapports |
| Réglages d'affichage (langue, échelle, exposition) et sélection dans la partie | — | Préférences de l'utilisateur, pas état de l'univers (§ 3.2, décision 12) |
| Cratère visible au sol | E4 | Aucune surface fine en E1.1 (D39) |
| Arrêt par l'utilisateur d'un chargement ou d'un enregistrement long | physics-dev, plus tard | L'hôte n'arrête que pour `Shutdown` ; la progression s'affiche |
| Fichiers récents, sauvegarde automatique, glisser-déposer, Ctrl+S / Ctrl+O, drapeau `--demo` | non demandé | Aucun critère ne les exige |
| `ObjectId` créés non contrôlés à l'export, fuzzer guidé par la couverture, `p8e_fuzz/ctx.rs` qui recopie `builtin()` | physics-dev | Lignes SUIVIS « Revue P8 » |
| Notice annoncée avant la vue (`host/events.rs:150`) | physics-dev | Ligne SUIVIS « U3 relecture 2 (5) » |

**Lignes de `docs/SUIVIS.md` traitées**

| Ligne | Traitement |
|---|---|
| « U4 (P8) : clés i18n `world-scenario-*`… `set_scenario_config`… `imported_view` » | Les clés existent (`keys/world.rs:48-50`, `errors-world.ftl:24-25`). Restent l'argument `what` à traduire et le détail de `serde_json` à afficher sur une ligne à part (A-36). Appel au démarrage (A-35), vue restaurée (A-32, A-33) |
| « U3 relecture 2 (3b) : surveillance purgée après 180 images » | U4e : purge sur `Rejected`, `Imported` ou `GameLoaded` (A-37) |
| « Revue P8 : le fuzz ne construit un monde que pour les entrées valides du corpus » | U4f : chaque entrée mutée passe par l'hôte (`Import` ou `LoadGame`) |
| « Revue P8 : reprise d'un fichier de 100 ans non mesurée » | U4g, mesure indicative (§ 6.4) ; la partie rend ce cas rapide, le scénario reste mesuré |
| « Docs après U2 : contrat : `HostHandle::{time_tdb_s, state_hash, set_scenario_config, imported_view}` absents » | A-35 |

## 2. Décisions d'architecture du lot

### 2.1 Deux modes, un menu « Fichier »

| Entrée | Commande `ui` | Boîte | Ordre à l'hôte | Notice de réussite |
|---|---|---|---|---|
| Enregistrer la partie… | `SaveGame` | « Enregistrer sous », filtre « Partie Pandora » `*.pandora-save`, dossier `user/saves/`, nom proposé `partie-AAAA-MM-JJ` | `SaveGame { path, view }` | `GameSaved` → `ui-notice-game-saved` |
| Charger une partie… | `LoadGame` (après confirmation, § 2.4) | « Ouvrir », `*.pandora-save` | `LoadGame(path)` | `GameLoaded(w)` → `ui-notice-game-loaded` |
| Exporter le scénario… | `ExportScenario` | « Enregistrer sous », « Scénario Pandora » `*.pandora.json`, `user/scenarios/`, `scenario-AAAA-MM-JJ` | `ExportWithView { path, view }` (existe) | `Exported` → `ui-notice-scenario-exported` |
| Importer un scénario… | `ImportScenario` (après confirmation) | « Ouvrir », `*.pandora.json` | `Import(path)` (existe) | `Imported(w)` → `ui-notice-scenario-imported` |
| Démo : météore sur la Lune | `PlayDemo` (après confirmation) | aucune | `LoadGame(<racine>/data/saves/demo-meteor-moon.pandora-save)` | `GameLoaded` ; le directeur démarre (§ 2.5) |

Les entrées sont désactivées pendant une boîte ou un travail de l'hôte (`busy`). « Démo » est aussi désactivée si son
fichier est absent, avec une infobulle. L'info-bulle de « Charger une partie » rappelle que les événements chargés ne
seront plus annulables (EF-31b).

### 2.2 Choix du fichier (D85) : `app::file_dialog`

Le contenu de la révision 1 est repris tel quel ; seul le type de fichier devient un paramètre.
- La boîte s'ouvre dans `app`, seul crate qui tient la fenêtre winit. `ui` émet la commande sans chemin.
- Appel **asynchrone** : `rfd::AsyncFileDialog::new().set_parent(&window)…` rend un futur. Sous Windows, `rfd` exécute
  la boîte sur un fil à lui (source lue). `app` sonde ce futur une fois par image avec `std::task::Waker::noop()`, sans
  exécuteur.
- Pendant le choix, le rendu et la simulation continuent. La fenêtre principale est désactivée par Windows, puisqu'elle
  est propriétaire de la boîte (**NON VÉRIFIÉ** entre deux fils, à voir à l'écran en U4g). Repli possible : appel
  synchrone `rfd::FileDialog` sur le fil de winit, consigné au § 10.
- Le temps **n'est pas mis en pause** pendant le choix. La date enregistrée est la date présentée au moment où l'hôte
  traite l'ordre, juste après la validation de la boîte. Qui veut une date exacte met en pause avant.
- Suffixe forcé selon le type : `.pandora-save` ou `.pandora.json` (`foo`, `foo.json` → `foo.pandora-save` pour une
  partie). Si la normalisation désigne un autre fichier existant, la notice `ui-file-overwrite` demande confirmation
  (E8).
- Chemin protégé : un enregistrement sous `<racine>/data/` ou `<racine>/assets/` est refusé localement
  (`ui-file-path-protected`, `workspace-e1.1.md` § 5).
- Charger : n'importe quel fichier lisible. Toute la validation est dans l'hôte (frontière unique, ENF-19).
- `rfd = { version = "0.18", default-features = false }`. MIT, autorisé par `deny.toml`. Une ligne s'ajoute au
  catalogue. La compilation Windows sans fonction est **NON VÉRIFIÉE** (U4c).

### 2.3 Emplacements par défaut

- Parties : `user/saves/`. Scénarios : `user/scenarios/` (déjà décidé). Les deux sont créés par
  `app::paths::ensure_user_dir`, avec le repli sur `%LOCALAPPDATA%\Pandora\user\…`.
- Le dernier dossier utilisé pour chaque type est gardé en mémoire pendant la session, sans être écrit sur le disque.
- Démo : `data/saves/demo-meteor-moon.pandora-save`, généré (U4k), en lecture seule, ouvert seulement par `PlayDemo`.
  Le scénario `data/scenarios/demo-meteor-moon.pandora.json` (P8f) reste un exemple et un témoin de test. Il n'est plus
  dans le menu, mais « Importer un scénario » peut l'ouvrir.

### 2.4 Chargement refusé : état intact, message traduit

L'hôte garantit l'intégrité :
- scénario : `failed_imports_leave_everything_intact` (P8d) ;
- partie : même schéma, monde neuf puis échange (ADR-0027 point 6, test j11).

Côté interface, les règles de la révision 1 restent :
1. Rien ne change dans `app` ni dans `ui` avant `Imported` ou `GameLoaded`. Le seul état local est `FileFlow::Working`,
   qui désactive le menu.
2. Sur `Imported(w)` ou `GameLoaded(w)`, et seulement là :
   - notice `Info` (argument `file`), puis une `Warning` par avertissement ;
   - vue restaurée (§ 2.6) ;
   - sélection vidée ;
   - surveillances d'impact retirées (A-37) ;
   - indicateur « non enregistré » remis à zéro.
3. Sur `Rejected { key, args }` pendant `Working` : notice `Warning` traduite. Nouvelles familles de clés : `save-*`
   (conteneur, `scenario`) et `world-save-*` (cohérence, `world`), en plus de celles de la révision 1. Le test b1 les
   couvre.
4. Le détail brut (`detail`) s'affiche sur une seconde ligne, tronqué à 200 caractères, sans caractères de contrôle.
   L'argument `what` est traduit par `ui-what-<valeur>` (A-36).
5. Un fichier refusé ne laisse aucune trace dans `user/`.

**Confirmation.** « Charger une partie », « Importer un scénario » et « Démo » demandent confirmation si des événements
de l'utilisateur ont changé depuis le dernier enregistrement, export, chargement, import ou lancement de la démo.
Texte `ui-file-confirm-discard` ; décision mineure, inchangée.

**Historique (EF-31b, ADR-0027 point 10).** Le journal (U3, `panels/events/journal.rs`) affiche un badge
`ui-event-historical` sur tout événement de clé ≤ `history_until`, et n'y propose pas « Annuler ». Le refus de l'hôte
(`world-event-historical`) reste la garde : l'interface ne fait que l'anticiper.

### 2.5 Démonstration EF-30 (D83)

**Partie de démo** (U4k) :
- monde construit depuis `data/` sur le jeu complet, à `DEMO_DATE`, aucun événement ;
- `paused: true`, `warp_s_per_s: 3 600`, `view: null`, `build_id: ""`.

`DEMO_DATE` est l'instant d'impact du scénario de démo P8f (T0 + 20 j, géométrie déjà validée en P6 et P8) moins 6 h.
Le fichier est produit par `pandora-sim-cli game demo` et vérifié par `make_portable.py`. Les tests génèrent la
variante sur l'échantillon dans un dossier temporaire.

**Directeur** (`ui::demo`, pur, piloté par la date affichée et les notices, A-34) :

| # | Condition d'entrée | Commandes émises | Ce que voit l'utilisateur |
|---|---|---|---|
| 0 | `PlayDemo` | (`app` : `LoadGame` du fichier de démo) | Barre de progression courte, puis le monde à `DEMO_DATE`, en pause |
| 1 | `GameLoaded` | `Select(None)`, `FlyTo(Lune)` | Vol vers la Lune (EF-10b), arrivée en suivi (D66) |
| 2 | Arrivée (`camera_arrived == Some(Lune)`) ou 8 s murales de garde | La commande que le formulaire de tir (U3) émet sur « Tirer » : `SpawnState::aimed_at(view, Lune)`, préréglage météore, `impact_days = DEMO_IMPACT_DAYS` (0,25), même constructeur de charge utile ; surveillance `ImpactWatch` enregistrée (comme le formulaire) ; puis `SetWarp(3 600)`, `Pause(false)` | Le tir part comme celui d'un joueur |
| 3 | `EventApplied` de l'événement tiré | `Select(Some(objet créé))` | Notice « événement appliqué », marqueur du météore, panneau : provenance « créé » (EF-44) |
| 4 | `t ≥ t_I − 10 min` (`t_I` lu dans la charge utile émise) | `SetWarp(60)` | Ralentissement ; le météore entre dans le champ |
| 5 | Pause par la surveillance (Q4 d'U3) | — | Pause au plus deux images après l'impact ; le rapport s'ouvre seul (énergie, TNT, cratère, régime, mentions « estimé ») |
| 6 | Rapport affiché | `Select(Some(Lune))` | Masse de la Lune « modifiée (événement n) » (EF-44) ; fin |

- Durée attendue, de l'ordre de 30 s : chargement, puis vol (8 s au plus), puis 5,8 s à 1 h/s, puis 10 s à 1 min/s,
  puis le rapport.
- Les constantes `DEMO_IMPACT_DAYS`, crans, seuil de 10 min et garde de 8 s sont nommées dans `ui::demo`. U4g les règle
  à l'écran et les consigne au § 10. Le tir visé à 6 h est **NON VÉRIFIÉ** avant e5 et e6 ; repli à 1 j si le solveur
  le refuse.
- **Interruption** : toute commande de temps, de monde ou de fichier émise par l'utilisateur arrête le directeur, sans
  notice. Les gestes de caméra et la sélection ne l'arrêtent pas.
- **Échec** : un `Rejected` à l'étape 0 (fichier absent ou périmé, jeu complet absent) arrête le directeur ; la notice
  suffit. Un refus du tir à l'étape 2 (`Rejected` après l'envoi) arrête aussi le directeur.
- Le tir passe par le formulaire et non par une charge utile écrite dans le directeur : le directeur ne peut pas
  produire un événement qu'un joueur ne pourrait pas produire.

### 2.6 Vue enregistrée et restaurée

Inchangé par rapport à la révision 1, pour les deux modes.
- Enregistrer construit `ViewState` depuis le rig : cible, position, orientation.
- Sur `Imported` ou `GameLoaded`, `app` lit la vue retenue par l'hôte (`imported_view()`, qui sert aux deux modes,
  A-35). Avec une vue : `CameraRig::restored` (A-33), en orbite autour de la cible si elle existe, sinon en mode libre.
  Sans vue (dont la démo) : la caméra ne bouge pas.
- Critère c1 : pose à moins de 1 mm, et à moins de 10⁻⁹ m relatifs, après la première image ; orientation à 10⁻¹² rad
  près.

### 2.7 Vidéo de CA-46 (D84)

Enregistrement par Xbox Game Bar (0 installation). Repli : OBS, avec l'accord de l'owner (D29), si la capture d'une
fenêtre Vulkan échoue (**NON VÉRIFIÉ**). Archive :
- fichier `ca46-demo-meteor-moon-<commit court>.mp4`, hors git (`.gitignore` : `measurements/**/*.mp4`) ;
- joint par l'orchestrateur à la release GitHub de la fusion ;
- SHA-256, durée, résolution, taille, commit et lien de la release versionnés dans `measurements/u4/README.md`.

### 2.8 Configuration des scénarios au démarrage (ligne SUIVIS)

Inchangé : A-35. `app` appelle `set_scenario_config` avant toute commande. `known_message_keys = i18n::keys::ALL` vaut
aussi pour la validation des parties (ADR-0027 point 7). Le générateur procédural est réexporté ou `procgen` est ajouté
à `app` (W-9).

### 2.9 Partie côté monde (ADR-0027), découpage pour physics-dev

| Couche | Crate | Rôle | Sous-lot |
|---|---|---|---|
| Codecs des états de reprise | `sim` | Encodage explicite, f64 en bits LE, lecteur borné, aucune valeur par défaut ; aucun `serde` ajouté | U4h |
| Conteneur | `scenario` | Signature, versions, en-tête JSON strict, sections et SHA-256, bornes de 32 et 16 Mo, écriture atomique, clés `save-*` | U4i |
| Monde | `world` | Codecs des trois snapshots de région ; `to_game` et `from_game` ; contrôles sémantiques ; historique ; origine ; hôte `SaveGame` et `LoadGame` (enregistrement hors verrou depuis le snapshot `S` ≤ `t_p`) | U4j |
| Démo | `sim-cli`, `tools/package` | `game demo`, étape de packaging | U4k |

`world` n'ouvre aucun chemin lu dans un fichier (ENF-19). `app` ne décode rien.

### 2.10 Coût par image

Les ajouts par image sont un sondage de futur (seulement pendant une boîte), un menu replié, `demo.step` et le condensé
« non enregistré », recalculé seulement quand le journal change. Le badge historique est une comparaison de clés par
ligne visible. C'est négligeable devant le budget `ui` de 1,5 ms ; le cas « menu ouvert » s'ajoute à `u3g_cost`.

## 3. Écarts, décisions mineures, amendements

### 3.1 Écarts entre contrat, documents et code

| # | Constat | Suite |
|---|---|---|
| E1 | `set_scenario_config` n'est jamais appelé par `app` | A-35, U4a |
| E2 | Le contrat ignore `HostHandle::{time_tdb_s, state_hash, set_scenario_config, imported_view}`, `ExportWithView`, `ScenarioConfig` | A-35 |
| E3 | `notice_view` ignore `Imported` et `Exported` (`product.rs:233`, testé à `:607`) | A-30 ; l'attendu de `:607` change (exception explicite) |
| E4 | `UiCommand::{Save, Load}(String)` ne sont émis par aucun panneau | A-28 ; `save_and_load_stay_inside_the_scenarios_folder` (`dispatch.rs:647`) est retiré avec `scenario_path` |
| E5 | La ligne SUIVIS « clés `world-scenario-*` à enregistrer » est périmée | A-36 |
| E6 | Le fichier de scénario de démo est en pause, à 1 s/s, sans vue | Remplacé par la partie de démo et le directeur (D83) |
| E7 | La surveillance d'impact survit à un chargement | A-37 |
| E8 | `rfd` prend l'extension par défaut de la première du filtre ; `FOS_OVERWRITEPROMPT` n'est pas posé explicitement | Normalisation et confirmation (§ 2.2) |
| E9 | Aucun état de reprise n'est sérialisable ; `sim` n'a pas `serde` | Codecs explicites (U4h, U4j) |
| E10 | `with_event_log` exige un monde à son ancre, sans événement ; une partie pose un journal avec un curseur | Constructeur propre à la partie dans `world_save.rs` (A-39), sans toucher `with_event_log` |
| E11 | `to_scenario` lit l'ancre ; après une partie, l'ancre n'est plus l'origine rejouable | Champ `origin` du monde (A-40) |
| E12 | `Cancel` d'un événement sans snapshot qui le précède n'a pas de refus propre | `world-event-historical` (A-40) |

### 3.2 Décisions mineures prises

1. Le temps n'est pas mis en pause pendant le choix d'un fichier.
2. Enregistrements sous `data/` et `assets/` refusés localement.
3. Suffixe forcé selon le type, avec confirmation si la normalisation tombe sur un fichier existant.
4. Confirmation avant de charger, d'importer ou de lancer la démo si des événements de l'utilisateur ne sont pas
   enregistrés.
5. Détail brut des erreurs sur une ligne à part, 200 caractères au plus ; `what` traduit.
6. Vue restaurée en orbite autour de sa cible, en mode libre sans cible ; un fichier sans vue ne bouge pas la caméra.
7. Directeur dans `ui`, déclenché par la date affichée ; le tir passe par le constructeur du formulaire ; une action de
   l'utilisateur l'interrompt.
8. Pas de drapeau `--demo`.
9. Vidéo par Game Bar, repli OBS sur accord de l'owner.
10. Fichier refusé : aucune écriture dans `user/`.
11. Partie de démo sans vue : le vol vers la Lune fait partie du spectacle et reste réglable dans `ui`, sans retoucher
    `sim-cli`.
12. Ni la langue, ni l'échelle, ni l'exposition, ni la sélection ne sont dans une partie. Ce sont des préférences ou un
    état de l'interface ; D82 cite les réglages, compris comme vitesse, pause et 1PN, et la caméra.
13. Dossier `user/saves/` distinct de `user/scenarios/` : les deux types ne se mélangent pas dans les boîtes.
14. Le scénario de démo P8f est gardé, mais retiré du menu.

### 3.3 Amendements proposés (texte à insérer par l'orchestrateur après le lot)

A-28 à A-37 et W-9 à W-11 ont été numérotés par la révision 1 sans être insérés : ils sont **révisés ici**. Les
amendements nouveaux commencent à A-38 et W-12.

**A-28 (`pandora-ui`, `command.rs`, révisé)**
```rust
pub enum UiCommand { /* … */
    SaveGame,        // EF-31b : app ouvre « Enregistrer sous » (*.pandora-save), puis HostCommand::SaveGame
    LoadGame,        // EF-31b : app ouvre « Ouvrir », puis HostCommand::LoadGame ; émis après confirmation (§ 2.4)
    ExportScenario,  // EF-31 : « Enregistrer sous » (*.pandora.json), puis HostCommand::ExportWithView
    ImportScenario,  // EF-32 : « Ouvrir », puis HostCommand::Import ; émis après confirmation
    PlayDemo,        // EF-30 : app charge data/saves/demo-meteor-moon.pandora-save ; ui démarre ui::demo
    /* Save(String), Load(String) retirés */ }
```
`notices::retired_by` : `LoadGame`, `ImportScenario` et `PlayDemo` remplacent `Load(_)`.

**A-29 (`pandora-ui`, `UiView`, révisé)**
```rust
pub file: FileView,                          // rempli par app::product_file
pub camera_arrived: Option<ObjectId>,        // NavOutput::arrived de l'image (directeur)
pub struct FileView { pub busy: bool, pub demo_available: bool }
```

**A-30 (`pandora-app`, `product.rs` / `product_file.rs`, révisé)** : `file_notice_views(&HostNotice, file:
Option<&str>) -> Vec<HostNoticeView>`.
- `Imported(w)` et `GameLoaded(w)` donnent une `Info` (`ui-notice-scenario-imported`, `ui-notice-game-loaded`, argument
  `file`), puis une `Warning` par avertissement.
- `Exported(p)` et `GameSaved(p)` donnent une `Info` (`ui-notice-scenario-exported`, `ui-notice-game-saved`).
- `notice_view` rend `None` pour ces quatre variantes.

**A-31 (`pandora-app`, `file_dialog.rs`, nouveau)**
```rust
pub enum FileKind { Game, Scenario }
pub enum DialogKind { Save { kind: FileKind, suggested: String }, Open { kind: FileKind } }
pub struct PendingDialog { /* kind, futur rfd épinglé */ }
pub fn open(kind: DialogKind, start_dir: &Path, window: &winit::window::Window, title: &str, filter: &str) -> PendingDialog;
pub fn poll(self) -> Result<Option<PathBuf>, PendingDialog>;
pub fn normalized_save_path(p: &Path, kind: FileKind) -> PathBuf;  // .pandora-save ou .pandora.json
pub fn is_protected(p: &Path, root: &Path) -> bool;
```

**A-32 (`pandora-app`, `product_file.rs`, nouveau, révisé)** :
- état `FileFlow` : `Idle`, `Dialog(PendingDialog)`, `Working { file }` ;
- routage des cinq commandes d'A-28 ;
- sur `Imported` ou `GameLoaded` : vue restaurée et notices ;
- `DEMO_GAME_PATH = "data/saves/demo-meteor-moon.pandora-save"`, `fn scenario_config() -> ScenarioConfig` (A-35).

**A-33 (`pandora-navigation`, `rig.rs`)** : `pub fn restored(view: CameraView, target: Option<ObjectId>) -> Self`.
Inchangé.

**A-34 (`pandora-ui`, `demo.rs`, nouveau, révisé D83)**
```rust
pub struct DemoDirector { /* étape, événement tiré, objet, t_I, garde murale */ }
pub struct DemoInput<'a> { pub t_tdb_s: f64, pub view: &'a UiView<'a>, pub notices: &'a [HostNoticeView],
                           pub index: &'a EventIndex, pub camera_arrived: Option<ObjectId>, pub wall_dt_s: f64 }
impl DemoDirector { pub fn started() -> Self;
    pub fn step(self, input: &DemoInput<'_>) -> (Option<Self>, Vec<UiCommand>, Option<ImpactWatch>);
    pub fn interrupted_by(commands: &[UiCommand]) -> bool; }
```
Le tir de l'étape 2 est construit par `event_form::spawn` (fonction `pub(crate)` exposée par U4e, A-37). Constantes :
`DEMO_IMPACT_DAYS = 0.25`, `CRUISE_WARP_S_PER_S = 3_600`, `FINAL_WARP_S_PER_S = 60`, `FINAL_LEAD_S = 600`,
`ARRIVAL_GUARD_S = 8`.

**A-35 (contrat, `pandora-world`, rattrapage)** : `HostCommand::ExportWithView { path, view }` ;
`HostHandle::{set_scenario_config, imported_view, time_tdb_s, state_hash}` ; `ScenarioConfig`. `imported_view()`
rend la vue du dernier `Import` **ou** `LoadGame` réussi. Règle : `app` appelle `set_scenario_config` au démarrage.

**A-36 (`pandora-ui`, `panels/notices.rs` ; `pandora-i18n`)** : textes `scenario-io`, `-syntax` et `-invalid` sans
`{ $detail }` ; ligne secondaire `ui-notice-detail` ; `what` traduit par `ui-what-<valeur>`. Inchangé.

**A-37 (`pandora-ui`, `panels/event_form/mod.rs`, révisé)** :
- surveillance retirée au `Rejected` qui suit l'envoi de son tir ;
- toutes les surveillances retirées sur `Imported` et `GameLoaded` ;
- `pub(crate) fn add_watch(&mut self, w: ImpactWatch)` ;
- `pub(crate) fn aimed_shot(view, target, impact_days) -> Result<(UiCommand, ImpactWatch), FormRefusal>`, même
  chemin que le bouton « Tirer ».

**A-38 (`pandora-world`, `host.rs`, nouveau)**
```rust
pub enum HostCommand { /* … */ SaveGame { path: PathBuf, view: Option<ViewState> }, LoadGame(PathBuf) }
pub enum HostNotice  { /* … */ GameSaved(PathBuf), GameLoaded(Vec<ImportWarning>) }
```
`Progress` est émis pendant l'avance du monde temporaire (enregistrement) et pendant le chargement. Les refus passent
par `Rejected { key, args }`.

**A-39 (`pandora-world`, `world_save.rs`, nouveau)**
```rust
pub struct GameMeta { pub app_version: String, pub build_id: String, pub settings: Settings, pub view: Option<ViewState> }
impl World {
    /// Partie de l'état courant ; le monde doit être à l'instant voulu (l'hôte l'appelle sur le monde temporaire).
    pub fn to_game(&self, meta: &GameMeta) -> Result<SaveFile, WorldError>;
    /// Monde neuf à `header.present_tdb_s`, qui est son ancre ; `build.test_masses` = jeu nommé, chargé sans repli.
    pub fn from_game(reg: Arc<Registries>, build: &SolarBuild<'_>, file: &SaveFile, known_message_keys: &[&str])
        -> Result<(World, Vec<ImportWarning>), WorldError>;
}
```
`from_game` est aussi le chemin du monde temporaire à l'enregistrement : une seule construction.

**A-40 (`pandora-world`, historique et origine, nouveau)**
- `World::origin() -> &Origin` ; `pub struct Origin { pub t0_tdb_s: f64, pub regions: Arc<Vec<Region>> }`. C'est
  l'ancre à la construction, conservée par une partie et renouvelée par `Jump`. `to_scenario` l'utilise à la place de
  l'ancre.
- `World::history_until() -> Option<EventKey>` : le `applied` de l'ancre. `EventsView::history_until`.
- `WorldError::EventHistorical { event }`, clé `world-event-historical` : `cancel` d'une clé ≤ `history_until`.
- Clés `world-save-*` : `world-save-mismatch` (`what` : `locals`, `counters`, `regions`, `test-mass-set`),
  `world-save-provenance`, `world-save-simulation-event`, `world-save-halted`.

**A-41 (`pandora-scenario`, `save/`, nouveau)**
```rust
pub const SAVE_FORMAT_ID: &str = "pandora-save"; pub const SAVE_VERSION: u32 = 1;
pub const MAX_SAVE_BYTES: u64 = 32_000_000; pub const MAX_SAVE_HEADER_BYTES: u64 = 16_000_000;
pub struct SaveHeader { /* ADR-0027 point 2, deny_unknown_fields */ }
pub struct SaveFile { pub header: SaveHeader, pub sections: Vec<Vec<u8>> }
pub fn read_save(path: &Path) -> Result<SaveFile, SaveError>;
pub fn parse_save(bytes: &[u8]) -> Result<SaveFile, SaveError>;
pub fn write_save(path: &Path, file: &SaveFile) -> Result<(), SaveError>;  // atomique, NaN refusé
impl SaveError { pub fn message_key(&self) -> &'static str; pub fn message_args(&self) -> Vec<(String, String)>; }
```
Clés `save-io`, `save-too-large`, `save-signature`, `save-version-unsupported`, `save-state-obsolete`,
`save-syntax`, `save-invalid`, `save-section` (`what` : `length`, `digest`, `codec`).

**A-42 (`pandora-sim`, `codec.rs`, nouveau)**
```rust
pub struct ByteReader<'a> { /* tranche, position ; lecture bornée, jamais de panique */ }
pub trait StateCodec: Sized { const CODEC: &'static str; const VERSION: u32;
    fn encode(&self, out: &mut Vec<u8>);
    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError>; }
// impl pour Ias15Snapshot, Ias15Config, TestMassSnapshot, StepParams, TestMassField, ForceModel
```

**A-43 (`pandora-world`, `region/mod.rs` et `region/codec.rs`, nouveau)** :
`PropagatorSnapshot::{codec(&self) -> (&'static str, u32), encode(&self, out: &mut Vec<u8>)}` ;
`pub(crate) fn decode_snapshot(codec: &str, version: u32, bytes: &[u8]) -> Result<Box<dyn PropagatorSnapshot>,
WorldError>` pour `NBodySnapshot<Ias15>`, `AnalyticSnapshot` et `FrozenSnapshot`.

**A-44 (`pandora-ui`, `events_view.rs`, journal, nouveau)** : `EventStatusesView::history_until: Option<EventKey>`,
rempli par `app` depuis `EventsView`. Le journal ne propose pas « Annuler » à une clé ≤ `history_until` et affiche
`ui-event-historical`.

**A-45 (`pandora-sim-cli`, `game_cmd.rs`, nouveau)** : `pandora-sim game demo --set full|sample --out <chemin>`. La
sortie est déterministe à binaire égal, avec `build_id` vide. Code de sortie non nul si la partie ne se recharge pas à
l'identique : la commande relit le fichier et compare les hachages D7.

**W-9 (dépendances, révisé)** :
- `rfd = { version = "0.18", default-features = false }` dans `[workspace.dependencies]`, utilisé par `app` seul ;
- `pandora-procgen` dans `app` si nécessaire ;
- aucune dépendance nouvelle pour la partie (`serde_json` et `sha2` sont déjà là).

**W-10 (fichiers et propriétaires, ui-dev, révisé)** :
- fichiers : `app/src/{file_dialog,product_file}.rs`, `ui/src/demo.rs`, `ui/src/panels/file_menu.rs` ;
- tests : `app/tests/{u4_file_host,u4_demo}.rs`, `ui/tests/{u4_file_kit,u4_notices,u4_demo,u4_history}.rs`,
  `i18n/tests/u4_file_keys.rs`, `navigation/tests/u4_restored.rs`.

**W-11 (§ 5, dossier portable, révisé)** :
- `user/saves/` et `user/scenarios/` sont les dossiers de départ des boîtes ;
- écriture refusée sous `data/` et `assets/` ;
- la démo exige `data/saves/demo-meteor-moon.pandora-save` et `data/testmasses/full/`.

**W-12 (fichiers et propriétaires, physics-dev, nouveau)** :
- `sim/src/codec.rs`, `sim/src/testmass/propagator_codec.rs`, `sim/src/ias15_codec.rs` ;
- `scenario/src/save/{mod,header,container,read,write}.rs` ;
- `world/src/world_save.rs`, `world/src/region/codec.rs`, `world/src/host/save.rs` ;
- `sim-cli/src/game_cmd.rs` ;
- `i18n/src/keys/save.rs`, `i18n/locales/{fr,en}/errors-save.ftl` ;
- tests : `sim/tests/u4_codec.rs`, `scenario/tests/u4_save_container.rs`, `world/tests/{u4_game_resume,u4_game_refusals,
  u4_host_load_fuzz}.rs`, `sim-cli/tests/u4_game_demo.rs`.

**W-13 (packaging et git, nouveau)** :
- `.gitignore` : `/data/saves/` et `measurements/**/*.mp4` ;
- `tools/package/make_portable.py`, étape 2c : génère la partie de démo par `pandora-sim game demo --set full`, puis
  vérifie son rechargement (code de sortie) ;
- `tools/README.md` : commande de développement équivalente.

**W-14 (règles statiques, nouveau)** : `codec.rs` et `*_codec.rs` de `sim` sont soumis aux règles D1 à D7 comme le reste
du crate. Ils n'utilisent que `to_le_bytes` et `from_le_bytes`, sans `unsafe` ni transmutation (CA-03).

## 4. Sous-lots

| # | Contenu | Fichiers possédés | Agent | Dépend de | Est. (j) |
|---|---|---|---|---|---|
| U4w | Couture monde : A-38 (variantes, réponse `world-command-unavailable`), types d'A-41 (squelette), clés `save-*`, `world-save-*`, `world-event-historical` avec leurs textes | `world/src/host.rs` (variantes et routage seuls), `scenario/src/{lib.rs,save/mod.rs}`, `i18n/src/keys/{mod,save,world}.rs`, `i18n/src/lib.rs` (ressource), `i18n/locales/{fr,en}/{errors-save,errors-world}.ftl` | physics-dev | ADR-0027 accepté | 0,15 |
| U4a | Couture interface : A-28 à A-30, A-35 (appel), squelettes `ui::demo` et `product_file`, crochets dans `Ui::frame` et `product.rs` | `ui/src/{command,ui,lib}.rs`, `ui/src/demo.rs`, `ui/src/panels/{mod,notices}.rs` (`retired_by` seul), `ui/tests/support/mod.rs`, `app/src/{product,dispatch,lib}.rs`, `app/src/product_file.rs`, `app/Cargo.toml` | ui-dev | U4w | 0,3 |
| U4b | Clés et textes `ui-*` FR / EN ; A-36 côté textes ; A-33 | `i18n/src/keys/ui.rs`, `i18n/locales/{fr,en}/{main,errors-scenario}.ftl`, `i18n/tests/u4_file_keys.rs`, `navigation/src/rig.rs`, `navigation/tests/u4_restored.rs` | ui-dev | U4a | 0,35 |
| U4h | Codecs de `sim` (A-42) | `sim/src/{codec,ias15_codec,lib}.rs`, `sim/src/testmass/{propagator_codec,mod}.rs`, `sim/tests/u4_codec.rs` | physics-dev | U4w | 0,5 |
| U4i | Conteneur (A-41) | `scenario/src/save/*`, `scenario/tests/u4_save_container.rs` | physics-dev | U4w | 0,4 |
| U4j | Partie dans `world` : A-39, A-40, A-43, hôte (A-38 complet) ; tests de reprise et de refus | `world/src/{world_save,world_scenario,world_events,world}.rs` (champs `origin`, refus historique), `world/src/region/{mod,codec}.rs`, `world/src/host/save.rs`, `world/src/host.rs` (routage), `world/tests/{u4_game_resume,u4_game_refusals}.rs` | physics-dev | U4h, U4i | 1,0 |
| U4d | Menu « Fichier », confirmation, notices, badge historique (A-36 côté affichage, A-44) ; seul éditeur de `keys/ui.rs` et de `main.ftl` de la vague 2 | `ui/src/panels/{file_menu,notices}.rs`, `ui/src/panels/events/journal.rs`, `ui/src/events_view.rs`, `ui/tests/{u4_file_kit,u4_notices,u4_history}.rs` ; `i18n/src/keys/ui.rs`, `main.ftl` si besoin | ui-dev | U4a, U4b | 0,6 |
| U4c | Boîte, flux de fichiers, vue, chemin de la démo, A-31, A-32 | `app/src/{file_dialog,product_file,product_camera,product_events,shell}.rs`, `app/Cargo.toml`, `Cargo.toml` (W-9), `Cargo.lock`, `app/tests/u4_file_host.rs` | ui-dev | U4j, U4d | 0,8 |
| U4k | `game demo` (A-45), étape de packaging (W-13) | `sim-cli/src/{main,args,game_cmd}.rs`, `sim-cli/tests/u4_game_demo.rs`, `tools/package/{make_portable,test_make_portable}.py`, `tools/README.md`, `.gitignore` | physics-dev | U4j | 0,25 |
| U4f | Fuzz du chargement par l'hôte, scénario et partie (§ 6.2), sans code de production | `world/tests/u4_host_load_fuzz.rs` (réutilise `p8e_fuzz/*` par `#[path]`, sans le modifier) | physics-dev | U4j | 0,6 |
| U4e | Directeur (A-34), A-37, démo de bout en bout | `ui/src/demo.rs`, `ui/src/panels/event_form/{mod,spawn}.rs`, `ui/tests/u4_demo.rs`, `app/tests/u4_demo.rs`, `.config/nextest.toml` | ui-dev | U4c, U4k | 0,5 |
| U4g | Mesures, vidéo, contrôle à l'écran, réglage des constantes, § 10 | `measurements/u4/`, `ui/tests/u3g_cost.rs` (un cas), `ui/src/demo.rs` (constantes seules) | ui-dev, puis orchestrateur (vidéo, release) | tous | 0,35 |

**Total : 2,9 j ui-dev + 2,9 j physics-dev = 5,8 j-agent, contre 1 j en spec.** Chemin critique, vagues du § 5 :
0,45 + 0,9 + 1,0 + 0,85 + 0,5 + 0,35 = **4,05 j**.

L'écart a deux sources :
- **D82 (partie instantanée), 2,9 j physics-dev**, sans équivalent dans la spec :
  - les codecs (0,5 j) ;
  - le conteneur (0,4 j) ;
  - le monde et l'hôte (1,0 j) ;
  - la démo générée (0,25 j) ;
  - le fuzz étendu au nouveau format (0,6 j, dont 0,4 j déjà prévus par la révision 1) ;
  - la couture (0,15 j).
- **La révision 1, 2,65 j ui-dev, portée à 2,9 j** : cinq commandes au lieu de trois et le badge historique (+ 0,2 j),
  un directeur plus simple (− 0,1 j), deux types de fichier dans la boîte (+ 0,1 j), le contrôle à l'écran de la partie
  (+ 0,05 j).

Repère : U2, estimé à 4 j, a été livré en une session (L16 d'U2).

**Règles communes** (celles d'U3) :
- Tests d'abord et **vus en échec**, avec la sortie citée. Pour une garde qui ne peut échouer sur un code juste,
  l'échec est montré sur un témoin.
- Fonctions de moins de 50 lignes, fichiers de moins de 800 lignes. `host.rs` (810 lignes) ne reçoit que le routage ;
  le corps est dans `host/save.rs`.
- Aucun littéral affiché dans `ui` (u2a-7).
- Aucune valeur attendue d'un test existant n'est modifiée, sauf E3 et E4.
- Les hachages attendus de `world` (`pandora-world/1`) ne changent pas : la partie n'ajoute aucun état au hachage D7.
- Commandes de chaque agent : `cargo nextest run -p <crate> --locked`, `cargo clippy -p <crate> --all-targets --locked
  -- -D warnings` (plus `-F clippy::disallowed_methods` pour `sim`, `scenario` et `world`), puis `cargo fmt --check`.
- En fin de lot, contrôle du débordement : `git diff --stat fa40501..` comparé à ce tableau.

### U4w. Couture monde (physics-dev)

Premier commit d'U4. Il pose les variantes d'A-38, qui répondent `Rejected { world-command-unavailable }`, les types
publics d'A-41 (corps `unimplemented!` interdits : les fonctions rendent `SaveError::Invalid`), puis les clés et leurs
textes.

| # | Test | Critère |
|---|---|---|
| w1 | `save_and_load_game_are_routed_and_refused_until_u4j` | `SaveGame` et `LoadGame` donnent `Rejected` avec une clé connue ; état intact |
| w2 | `every_save_key_has_fr_and_en_texts` | Toute clé d'A-40 et d'A-41 est dans `keys::ALL`, avec ses textes FR et EN |

### U4a. Couture interface (ui-dev)

Elle pose les types d'A-28 à A-30, les champs d'`UiView`, `Ui::demo` (corps vide), le menu « Fichier » vide dans
`top_bar`, ainsi que `file_notice_views` et `set_scenario_config` dans `product.rs`.

| # | Test | Critère |
|---|---|---|
| a1 | `play_demo_loads_the_shipped_game` (`dispatch.rs`) | `PlayDemo` donne `HostCommand::LoadGame(<racine>/data/saves/demo-meteor-moon.pandora-save)` |
| a2 | `the_scenario_config_matches_the_cli_limits` | `build_id == GIT_COMMIT`, `known_message_keys == i18n::keys::ALL`, générateur procédural présent |
| a3 | `file_notices_become_info_and_warnings` | `Imported` et `GameLoaded([DataDigestMismatch])` : une `Info` et une `Warning` ; `Exported(p)` et `GameSaved(p)` : une `Info`, avec `file` = nom de `p` (E3) |
| a4 | `load_import_and_demo_retire_pending_confirmations` | `LoadGame`, `ImportScenario` et `PlayDemo` ferment une confirmation D57 en attente |

Critère de fin : suite complète verte. `ui.rs`, `product.rs`, `lib.rs` et `command.rs` ne sont plus modifiés après
U4a.

### U4b. Clés, textes, caméra restaurée (ui-dev)

Clés `ui-file-*` (menu, cinq entrées, titres, deux filtres, confirmation, `overwrite`, `path-protected`), notices
`ui-notice-{game-saved,game-loaded,scenario-exported,scenario-imported}`, `ui-notice-detail`, `ui-demo-*`,
`ui-what-*` (15 valeurs : celles de la révision 1, plus `locals`, `counters`, `length`, `digest`, `codec`) et
`ui-event-historical`.

| # | Test | Critère |
|---|---|---|
| b1 | `every_load_rejection_key_has_fr_and_en_texts` | Toute clé de refus `scenario-*`, `save-*`, `world-scenario-*`, `world-save-*`, `world-event-historical`, `world-replay-stopped`, jeu absent, `time-invalid-warp` : texte non vide en FR et en EN |
| b2 | `scenario_sentences_no_longer_embed_the_detail` | `scenario-io`, `-syntax` et `-invalid` sans `$detail` |
| b3 | `every_what_value_has_a_text` | Les 15 valeurs, en FR et en EN |
| b4 | `a_restored_rig_keeps_the_saved_pose_and_orbits_the_target` | Pose à moins de 1 mm, orientation à 10⁻¹² rad près, mode `Orbit { target }` |
| b5 | `a_restored_rig_without_a_known_target_is_free_at_the_pose` | Mode `Free`, pose inchangée ; vue non finie assainie |

### U4h. Codecs de `sim` (physics-dev)

| # | Test | Critère |
|---|---|---|
| h1 | `every_resume_state_round_trips_bit_for_bit` | `Ias15Snapshot`, `TestMassSnapshot` (avec événements de bloc, examen armé, particule en contact, entrée de Roche), `StepParams`, champ, forces, config : `decode(encode(x)) == x` ; −0,0 et sous-normaux conservés |
| h2 | `a_decoded_snapshot_continues_like_the_original` | Restaurer le snapshot décodé puis avancer d'un an : mêmes bits que le propagateur non interrompu |
| h3 | `every_truncation_and_every_byte_flip_is_refused_or_decoded_without_panic` | Chaque préfixe d'un encodage valide est refusé ; 10⁴ octets inversés (graine fixe) : erreur ou valeur décodée, jamais de panique ni d'allocation de plus de 64 Mo (effectifs bornés par la longueur restante) |
| h4 | `the_layout_is_pinned` | Encodage d'un petit snapshot comparé à des octets de référence : tout changement de disposition échoue tant que `VERSION` n'est pas augmentée |
| h5 | `non_finite_values_are_refused_at_decode` | NaN ou infini dans un champ d'état → `SimError::Invalid` |

### U4i. Conteneur (physics-dev)

| # | Test | Critère |
|---|---|---|
| i1 | `size_bounds_are_exact` | `MAX_SAVE_BYTES` accepté, `+ 1` refusé (`save-too-large`), par `read_save` et `parse_save` ; en-tête de 16 × 10⁶ + 1 refusé |
| i2 | `sections_must_match_the_header` | Longueur, ordre, octet de reste, SHA-256 faux, codec inconnu : `save-section` avec le bon `what` |
| i3 | `unknown_fields_signature_and_versions_are_refused` | Champ inconnu, signature fausse, version 2 refusées ; version de conteneur 0 refusée |
| i4 | `writing_is_atomic_and_refuses_non_finite` | Écriture interrompue (dossier en lecture seule) : cible intacte ; NaN dans l'en-tête → refus |
| i5 | `every_prefix_of_a_valid_file_is_refused_without_panic` | Tous les préfixes d'un petit fichier valide |

### U4j. Partie dans `world` (physics-dev)

Scène de test : un monde échantillon, des événements de l'utilisateur (masse de la Terre modifiée, apparition visée,
d'où un impact), et une date d'enregistrement qui ne tombe pas sur une frontière de bloc.

| # | Test | Critère |
|---|---|---|
| j1 | `a_loaded_game_continues_like_the_uninterrupted_world` | W avance de 3 ans sans arrêt. L : enregistré à 1 an (6 fils), chargé (1 fil), avancé à 3 ans. Hachage D7 égal à chaque année, puis à 3 ans avec 6 fils |
| j2 | `live_events_after_loading_get_the_same_ids_and_states` | Même `Submit` dans W et L après `t_p` : mêmes `EventId`, `seq`, `ObjectId`, et même hachage un an plus tard |
| j3 | `save_load_save_is_byte_identical` | Deux fichiers égaux octet pour octet |
| j4 | `saving_does_not_touch_the_live_world_and_captures_the_presented_date` | Hôte en marche, monde en avance sur `t_p` : hachage, journal et `SnapshotStats` du monde vivant inchangés ; partie à `t_p`, de hachage égal à celui d'un retour de W à `t_p` |
| j5 | `historical_events_cannot_be_cancelled_planned_ones_can` | Clé ≤ `history_until` : `world-event-historical`, état intact ; événement planifié annulé, hachage égal à la référence d'ADR-0021 |
| j6 | `rewind_stops_at_the_loaded_instant_and_jump_matches_the_single_constructor` | `Rewind(t_p − 1 s)` refusé (`world-rewind-before-anchor`) ; `Rewind(t_p + x)` juste ; `Jump` confirmé : même hachage que `new_solar` à la cible |
| j7 | `the_scenario_exported_from_a_loaded_game_replays_to_the_same_state` | `to_scenario` sur L : `t0` = origine ; import puis rejeu jusqu'à la même date : hachage égal à celui de L |
| j8 | `every_object_keeps_its_serialized_provenance` | Valeurs sérialisées de chaque objet égales avant et après (CA-53) ; badge `Modified { event }` présent ; `state_anchor_tdb_s` inchangé (ADR-0020) |
| j9 | `analytic_and_frozen_regions_round_trip` | Après `set-fidelity` analytique, puis figé : enregistrer, charger, avancer ; hachage égal à W |
| j10 | `the_full_resume_state_survives` | Enregistrement pendant un bloc qui porte un `Add` en attente, avec un examen de Roche armé et une particule en contact : j1 tenu |
| j11 | `refusals_leave_the_host_intact` (hôte réel) | Fichier tronqué, version 99, SHA-256 faux, compteur sous un identifiant, événement de simulation après `applied`, `Modified` qui cite un événement absent, objet hors `locals`, NaN dans une section (SHA recalculé), plus de 32 Mo : clé attendue ; `state_hash`, date présentée, pause, vitesse, journal et `imported_view` inchangés |
| j12 | `full_set_game_size_and_load_time` (`#[ignore]`) | Mesure d'U4g (§ 6.5) |

Critère de fin : `world` vert, hachages attendus inchangés, aucun fichier de `world/tests/p8*` modifié.

### U4k. Partie de démo (physics-dev)

| # | Test | Critère |
|---|---|---|
| k1 | `game_demo_is_deterministic` | Deux exécutions sur l'échantillon : fichiers identiques octet pour octet |
| k2 | `the_demo_game_reloads_and_accepts_the_aimed_shot` | Rechargement : hachage égal ; un `spawn-body` visé sur la Lune à `DEMO_DATE`, impact à + 6 h, est accepté et produit un impact (repli à 1 j consigné sinon) |
| k3 | `make_portable_generates_and_checks_the_demo_game` (Python) | Étape 2c appelée ; absence ou échec de rechargement → arrêt du packaging |

### U4f. Fuzz du chargement par l'hôte (physics-dev)

Le contenu est au § 6.2.

| # | Test | Critère |
|---|---|---|
| f1 | `u4_host_load_fuzz_smoke` (suite par défaut, environ 60 s, exécuté seul) | 300 scénarios mutés, dont au moins 5 valides qui construisent un monde, puis 300 parties mutées, dont au moins 5 valides : aucun `Fatal`, état intact après chaque refus, présentateur jamais bloqué plus de 1 s |
| f2 | `u4_host_load_fuzz_ten_minutes` (`#[ignore]`) | Campagne CA-72 du § 6.2 |
| f3 | `a_mutated_but_valid_file_replaces_the_world_completely` | Scénario muté accepté : `state_hash` égal à `World::from_scenario` direct, rejoué à la même date ; partie mutée acceptée : égal à `World::from_game` direct |

### U4c. Boîte, flux, vue (ui-dev)

| # | Test | Critère |
|---|---|---|
| c1 | `save_game_then_load_restores_the_world_and_the_view` (`app/tests/u4_file_host.rs`, échantillon) | `SaveGame` puis `LoadGame` : `state_hash` égal, date égale, pose restaurée (§ 2.6), aucun rejeu (`Progress` hors chargement ≤ 2 notices) |
| c1b | `export_then_import_scenario_restores_the_world_and_the_view` | Comme la révision 1 (EF-31) |
| c2 | `a_refused_load_or_import_leaves_everything_intact` | Pour les deux modes : fichier tronqué, version 99, jeu absent. `state_hash`, date, pause, vitesse, condensé du journal, sélection, pose du rig, surveillances et indicateur inchangés ; une `Warning` traduite par fichier |
| c3 | `saving_under_data_or_assets_is_refused_locally` | Partie et scénario ; aucun ordre à l'hôte |
| c4 | `save_paths_get_the_suffix_of_their_kind` | `a` → `a.pandora-save` (partie), `a.pandora.json` (scénario) ; `a.json` → `a.pandora-save` (partie) |
| c5 | `no_second_dialog_or_load_while_busy` | Pendant `Dialog` ou `Working`, les cinq commandes sont ignorées |
| c6 | `a_file_without_a_view_keeps_the_camera` | Démo et scénario sans vue : rig inchangé |
| c7 | `the_history_bound_reaches_the_ui` | Après `GameLoaded`, `EventStatusesView::history_until` égal à `World::history_until` |

Critère de fin : `app` vert ; `cargo deny check` vert avec `rfd` ; aucune dépendance Linux dans le graphe Windows.

### U4d. Menu, confirmation, notices, historique (ui-dev)

| # | Test | Critère |
|---|---|---|
| d1 | `the_file_menu_offers_five_entries` (kittest, FR puis EN) | Cinq entrées traduites ; « Démo » désactivée si le fichier est absent, avec infobulle |
| d2 | `load_import_and_demo_ask_confirmation_when_user_events_are_unsaved` | Événement de l'utilisateur ajouté depuis le dernier enregistrement, export, chargement ou import : confirmation, puis la commande ; sinon, la commande directement ; un événement de simulation seul ne compte pas |
| d3 | `the_menu_is_disabled_while_busy` | Aucune commande de fichier émise |
| d4 | `every_rejection_renders_without_panic_or_raw_key` | Chaque clé de b1, arguments hostiles : pas de panique, aucun `⟦`, hauteur bornée |
| d5 | `the_what_argument_is_translated` | `world-save-mismatch` avec `what = counters`, en FR : libellé traduit |
| d6 | `historical_events_show_a_badge_and_no_cancel` (`u4_history`) | Clé ≤ `history_until` : badge, pas de bouton « Annuler » ; événement planifié : bouton présent |

### U4e. Directeur de démo et surveillance (ui-dev)

| # | Test | Critère |
|---|---|---|
| e1 | `the_director_plays_load_shot_appearance_impact_report` (entrées synthétiques) | Suite exacte du § 2.5 ; étape 4 au premier `t` qui franchit le seuil, à 30, 60 et 165 i/s simulées |
| e2 | `the_demo_shot_is_the_form_shot` | La commande de l'étape 2 est égale à celle du bouton « Tirer » pour les mêmes entrées (`aimed_shot`) |
| e3 | `user_time_world_or_file_commands_interrupt_the_demo` | `SetWarp`, `Pause`, `JumpUtc`, `Submit*`, `LoadGame`, `ImportScenario` de l'utilisateur : directeur arrêté ; `Select` ne l'arrête pas |
| e4 | `a_refused_demo_load_or_shot_stops_the_director` | `Rejected` à l'étape 0 ou après le tir : arrêt, aucune commande de temps |
| e5b | `watches_are_cleared_on_load_and_purged_on_rejection` | A-37 ; le rejeu de plus de 180 images ne fait plus perdre la pause à l'impact |
| e5 | `u4_demo_plays_without_intervention` (`app/tests/u4_demo.rs`, hôte réel, partie de démo générée sur l'échantillon, présentation simulée à 60 Hz, arrivée simulée après 2 s) | `GameLoaded`, puis le tir, puis `EventApplied`, puis la pause à moins de deux images de l'impact, puis le rapport traduit, puis la masse de la Lune `Modified` ; aucune commande autre que celles du directeur ; ≤ 60 s murales |
| e6 | `u4_demo_plays_on_the_full_set` (`#[ignore]`) | Comme e5, avec le fichier livré ; lancé en U4g |

Critère de fin : `ui` et `app` verts ; e5 vert trois fois de suite (exécuté seul).

### U4g. Mesures et clôture

Protocoles au § 6. Sorties : `measurements/u4/README.md`, `fuzz-host-load.{md,csv}`, `game-size-and-load.md`,
`import-times.md`, captures, empreinte de la vidéo. Le § 10 est rempli.

Critère de fin :
- barrière complète verte ;
- f2 tenu en release ;
- e6 et j12 verts ;
- critère EF-31b (3) mesuré ;
- vidéo jointe à la release et empreinte versionnée ;
- contrôle à l'écran consigné ;
- passe `reviewer`.

## 5. Parallélisme et ordre

| Vague | Agent A (ui-dev) | Agent B (physics-dev) | Barrière |
|---|---|---|---|
| 0 | — puis U4a (après U4w) | U4w | Suite complète |
| 1 | U4b (`i18n` : `keys/ui.rs`, `main.ftl`, `errors-scenario.ftl` ; `navigation`) | U4h puis U4i (`sim`, `scenario`) | Suite complète |
| 2 | U4d (`ui` seul) | U4j (`world` : gros crate) | Suite complète, revue courte |
| 3 | U4c (`app` : compile l'application) | U4k puis U4f (`sim-cli`, `world/tests`) | Suite complète |
| 4 | U4e | — (relecture des refus côté monde, si demandée) | Suite complète |
| 5 | U4g | — | Mesures, revue finale |

- Aucun fichier commun dans une vague. Dans `i18n`, physics-dev possède `keys/{mod,save,world}.rs`, `lib.rs`,
  `errors-save.ftl` et `errors-world.ftl` (vague 0 seulement) ; ui-dev possède `keys/ui.rs`, `main.ftl` et
  `errors-scenario.ftl` (vagues 1 et 2).
- Fichiers repris d'une vague à l'autre :
  - `ui/src/demo.rs` : U4a, puis U4e, puis U4g ;
  - `app/src/product_file.rs` : U4a, puis U4c ;
  - `world/src/host.rs` : U4w, puis U4j ;
  - `scenario/src/save/mod.rs` : U4w, puis U4i ;
  - `ui/src/panels/notices.rs` : U4a, puis U4d.
- **Mémoire (16 Go).** Vague 3 : deux compilations de `world` (via `app` et via `sim-cli`). Exception à la règle « un
  seul gros crate par vague » de la révision 1, avec `CARGO_BUILD_JOBS=4` par agent et `rust-analyzer` arrêté. En cas
  de manque de mémoire, U4f passe après U4c (+ 0,6 j au chemin critique).

## 6. Protocoles de mesure et de preuve

Machine de référence au repos (D18), arbre propre, commit consigné, profil `release`, `PANDORA_MACHINE` posé.

### 6.1 CA-46 : démo jouée sans intervention, vidéo archivée (D83, D84)

**Volet T** : e5 et e6, sorties citées dans `measurements/u4/README.md`.

**Volet D** :
1. Préparation :
   - `python tools/package/make_portable.py` (génère la partie de démo) ;
   - ou, dans l'arbre de développement, `cargo run --release --locked -p pandora-sim-cli -- game demo --set full --out
     data/saves/demo-meteor-moon.pandora-save` ;
   - puis `cargo build --release --locked -p pandora-app --bin pandora`, client en 1920 × 1080
     (`PANDORA_MEASURE_SIZE`), interface en français.
2. Game Bar à 60 i/s, qualité élevée, audio coupé, curseur non capturé si le réglage existe (**NON VÉRIFIÉ**).
3. Attendre la vue de lancement, démarrer l'enregistrement, puis cliquer sur « Fichier » → « Démo : météore sur la
   Lune ». Ne plus rien toucher jusqu'à 5 s après l'ouverture du rapport.
4. Grille de contrôle, avec l'horodatage de chaque point :
   - (1) progression, puis le monde à `DEMO_DATE` ;
   - (2) vol vers la Lune ;
   - (3) tir en direct, notice d'application, panneau « créé » ;
   - (4) ralentissement et météore visible ;
   - (5) pause à l'impact ;
   - (6) rapport : énergie, TNT, cratère, régime, mentions « estimé, non simulé » ;
   - (7) Lune « modifiée (événement n) » ;
   - (8) aucune notice d'avertissement de données ni d'autre build.
5. Archive (D84) : `ca46-demo-meteor-moon-<commit>.mp4`, hors git. L'orchestrateur le joint à la release GitHub de la
   fusion. SHA-256 (`certutil -hashfile <f> SHA256` ou `sha256sum`), durée, résolution, taille, commit et lien versionnés.
6. Validation par l'owner, consignée dans `decisions-owner.md` (en U4g ou en D1). CA-46 reste « en attente D » jusque-là.

### 6.2 CA-72 (volet interface) et ENF-19 : fuzz de 10 min par l'hôte, deux formats

**Montage** (`world/tests/u4_host_load_fuzz.rs`) :
- hôte réel, monde échantillon avec un événement de l'utilisateur, `ScenarioConfig` du produit ;
- deux générateurs, à parts égales :
  - **scénario** : le générateur de P8e (`#[path]`) ;
  - **partie** : mutations d'une partie valide. Côté en-tête : JSON, nombres, identifiants, compteurs, longueurs.
    Côté sections : inversions, troncatures, effectifs. Côté structure : en-tête fixe et ordre. Dans une mutation sur
    deux, le SHA-256 des sections est **recalculé** après mutation, pour atteindre les décodeurs au lieu de buter sur
    l'empreinte ;
- chaque entrée est écrite dans un fichier temporaire, puis envoyée (`Import` ou `LoadGame`) ; le test attend la notice
  de fin ;
- un fil présentateur appelle `latest_into` à 60 Hz et mesure chaque appel ;
- après chaque refus : `state_hash`, date présentée, pause, vitesse, condensé du journal et `imported_view` égaux à ceux
  d'avant ;
- après chaque acceptation, le monde de référence est rechargé.

**Critères** :
- 0 `Fatal` ni panique ;
- 0 refus qui modifie l'état ;
- attente du présentateur ≤ 1 s ;
- aucune entrée de plus de 10 s : chien de garde, entrée écrite dans `measurements/u4/fuzz-failure-*` ;
- toutes les clés de refus dans `i18n::keys::ALL`.

**Commande** :
```
PANDORA_FUZZ_SEED=3 PANDORA_FUZZ_SECONDS=600 cargo nextest run -p pandora-world --release --locked \
  --run-ignored ignored-only -E 'test(u4_host_load_fuzz_ten_minutes)' --no-capture
```

**Sorties** : `measurements/u4/fuzz-host-load.{md,csv}`. Par format : entrées par minute, acceptées, refusées par clé,
attente maximale du présentateur, durée maximale d'un chargement.

### 6.3 Contrôle à l'écran (`measurements/u4/README.md`, captures)

1. « Enregistrer la partie… » : boîte au premier plan, dossier `user/saves/`, nom proposé. Saisir `essai` → fichier
   `essai.pandora-save`. Réenregistrer : demande d'écrasement (E8). Le rendu continue, la fenêtre principale ne prend
   aucun clic.
2. Modifier la masse de la Terre, tirer un météore sur la Lune, enregistrer la partie avant l'impact, faire un saut
   confirmé, puis charger. Attendus : même date, badge « modifié », même cadrage, aucun rejeu visible ; l'impact arrive
   ensuite comme prévu ; l'événement de masse porte le badge « historique » sans « Annuler » ; le tir planifié reste
   annulable avant l'impact.
3. Même chose avec « Exporter le scénario… » puis « Importer un scénario… » : barre de rejeu, événements annulables.
4. Enregistrer dans `data/` : refus traduit, aucun fichier.
5. Charger une partie tronquée, une partie de 33 Mo, un scénario de version 99 : notice traduite, ligne de détail s'il
   y en a une, rien ne bouge.
6. Avec un événement non enregistré : « Charger une partie… » demande confirmation ; « Annuler » ne fait rien.
7. Démo en FR, puis en EN ; interruption par la barre d'espace à l'étape 2 : le directeur s'arrête.
8. Rapport et bandeau pendant la démo : noter tout recouvrement (ligne SUIVIS « U3 écran »).

### 6.4 Indicatives

- Durée d'import d'un scénario de 100 ans (ligne SUIVIS) et du scénario de démo P8f : de l'envoi à `Imported`, avec la
  courbe de `Progress`.
- Durée d'export d'un scénario.

Elles vont dans `measurements/u4/import-times.md`.

### 6.5 Partie : taille, durées, reprise (EF-31b, ADR-0027)

- **Taille** (j12) : partie du jeu complet à trois dates (2000, 2026, 2070), sans événement puis avec 100 événements.
  Taille totale, taille de l'en-tête et des sections. Critère : ≤ 32 Mo. Si elle dépasse 16 Mo, une ligne SUIVIS
  « compression v2 » est ouverte.
- **Chargement** (j12) : de `LoadGame` à `GameLoaded`, médiane de 5, jeu complet. Critère EF-31b (3) : ≤ 2 s. Le
  détail est relevé : lecture, analyse, décodage, `instantiate`, index des masses-tests.
- **Enregistrement** : de `SaveGame` à `GameSaved`, en pause puis en marche à 1 j/s. Le rejeu depuis `S` est relevé.
  Indicatif.
- **Reprise** : j1, j2, j9 et j10, sorties citées.

Les résultats vont dans `measurements/u4/game-size-and-load.md`.

## 7. Couverture

| Exigence | Critère | Preuve d'U4 |
|---|---|---|
| EF-30 (amendée, D83) | Partie chargée, tir en direct, apparition, impact, bilan ; vidéo | e1 à e6 ; § 6.1 |
| EF-31 | Export, import, même état | c1b ; P8 |
| EF-31b (proposée) | (1) reprise identique | j1, j2, j9, j10 |
| | (2) idempotence | j3, k1 |
| | (3) taille et durée de chargement | j12, § 6.5 |
| | (4) refus avec état intact | j11, c2, f1, f2 |
| | (5) historique non annulable | j5, d6 |
| EF-32 | Scénario invalide, version inconnue ou > 5 Mo : refus, état intact | c2, d4, f1, f2 |
| ENF-19 | Fuzz, deux formats | f2, h3, i5 |
| EF-33 | FR / EN | b1, b3, d1, d5 |
| EF-44 | Badges pendant la démo et après un chargement | e5, j8, § 6.3 point 2 |
| CA-46 | Démo, vidéo, test | e5, e6, § 6.1 |
| CA-72 (UI) | ≥ 10 min, 0 plantage, 0 blocage > 1 s, état intact | § 6.2 |

## 8. Risques et points de revue

| Risque | Effet | Parade |
|---|---|---|
| Un champ d'état de reprise oublié dans un codec | Reprise non identique, sans erreur visible | j1, j9, j10 sur hachage D7 ; h4 fige la disposition ; revue de chaque `*Snapshot` contre son codec |
| Taille réelle d'une partie supérieure à l'estimation (magasin JSON) | Fichier lourd | Mesure au § 6.5 ; compression v2 au-delà de 16 Mo ; limite de 32 Mo justifiée (ADR-0027 point 8) |
| Enregistrement long si le cache a été vidé (repli sur l'ancre) | Attente à l'enregistrement | `Progress` ; mesure au § 6.5 ; cas rare (ADR-0021 § Chiffrage) |
| Partie illisible après une évolution de l'état de reprise | Parties perdues | Version de codec et migration obligatoires (ADR-0027 point 7) ; `save-state-obsolete` traduit ; l'export en scénario reste la voie durable |
| Tir visé à 6 h refusé par le solveur à `DEMO_DATE` (**NON VÉRIFIÉ**) | Démo bloquée | k2 avant U4e ; repli à 1 j ; constantes réglées en U4g |
| Partie de démo absente dans l'arbre de développement | « Démo » grisée | Infobulle ; commande documentée (W-13) ; `make_portable.py` l'exige |
| Game Bar ne capte pas une fenêtre Vulkan (**NON VÉRIFIÉ**) | Pas de vidéo | Essai au début d'U4g ; repli OBS avec l'accord de l'owner |
| Boîte `rfd` asynchrone entre deux fils (**NON VÉRIFIÉ**) | Comportement déroutant | Repli synchrone |
| Deux compilations de `world` en vague 3 | Manque de mémoire | `CARGO_BUILD_JOBS=4` ; repli séquentiel |
| Charge : 5,8 j-agent contre 1 j en spec | Glissement | Écart expliqué au § 4 : D82 ajoute 2,9 j |

Points de revue demandés au `reviewer` :
- chaque champ de `NBodySnapshot`, `TestMassSnapshot` et `Ias15Snapshot` présent dans son codec ;
- monde vivant non touché par l'enregistrement (j4) ;
- état intact côté monde et côté interface (j11, c2) ;
- aucune écriture hors de `user/` ;
- arguments non fiables affichés sans risque (d4) ;
- directeur sans horloge murale hormis la garde ;
- débordement du diff par rapport au § 4.

## 9. Documents à aligner après le lot

- `exigences.md` et spec 003 : EF-31b, EF-30 amendée, nouveau CA (product-owner, § 0.2).
- `contrat-api-e1.1.md`, révision 7 : A-28 à A-45.
- `workspace-e1.1.md`, révision 5 : W-9 à W-14.
- `catalogue-reutilisation.md` : ligne `rfd` (D85).
- `sequences.md` : séquences « Enregistrer / charger une partie » (snapshot `S`, monde temporaire, échange) et
  « Exporter / importer un scénario ».
- `docs/SUIVIS.md` : lignes absorbées retirées (§ 1), lignes nouvelles du § 10.
- `STATUS.md` ; ADR-0014 : note « voir ADR-0027 » ; ADR-0027 : statut après la décision de l'owner.

## 10. Écarts à la livraison

Mesures : `measurements/u4/README.md` (non officielles : poste de dev, `PANDORA_MACHINE` non posée ; à refaire au repos
pour la release).

- **Constantes du directeur** : inchangées. e5 vert trois fois (28,3 à 28,5 s pour 60 s), e6 vert (pause 1,35 s après
  l'impact) ; le tir visé à + 6 h est accepté à `DEMO_DATE`, y compris sur le fichier livré.
- **Boîte** : asynchrone (`rfd`, U4c), sans repli synchrone.
- **Partie** (j12, jeu complet, 2000, 2026, 2070, 0 et 100 événements) : 7,90 à 7,94 Mo, chargement 0,083 à 0,086 s
  (médiane de 5), enregistrement 0,084 à 0,091 s. Pas de « compression v2 » (seuil de 16 Mo non atteint).
- **CA-72 / ENF-19** : campagne de 10 min verte (0 violation, présentateur 0,273 ms au plus, chargement 1,43 s au plus),
  après correction de la fermeture de la dernière minute (`seal_minutes`).
- **Défauts trouvés et corrigés pendant le lot** : chargement sans fin d'une partie corrompue (eps 1e-100, `gm`
  corrompu), corrigé par un budget de rejeu (`RESTORE_REPLAY_MAX_STEPS = 25 000`) et l'égalité des GM restaurés au
  gabarit ; décodeur d'eps sans plage, voulu (une partie issue d'un scénario légitime reste lisible) ; événement appliqué
  à la date enregistrée resté annulable (U4c(7)) ; région analytique toujours refusée au chargement (borne d'effectif de
  `analytic::decode_from` : 80 au lieu de 64 octets par emplacement, trouvé par j9).
- **Écart j10** : l'examen de Roche armé et la particule en contact ne sont pas capturables au niveau du monde (coupe
  exacte avant de rendre la main, snapshot de début de bloc). Couverts au niveau du propagateur (`sim/tests/u4_codec.rs`
  h1, h2) ; accepté par l'orchestrateur.
- **Indicatives** : import 1976 à 2074 en 19,7 s (1 134 notices `Progress`), scénario de démo 0,28 s, export 2 à 9 ms.
- **Revue (trois passes) : chargement d'une partie hostile borné.** Paramètres de bloc et eps des masses-tests égaux
  au produit au bit près (`check_production_limits`) ; un budget de rejeu unique par fichier (`ReplayBudget`,
  17 × 10⁶ unités d'évaluation de paire : pas massif paires + 15 N, sous-pas de masse-test 12 + 1,5 N, examen armé,
  retraits et événements rétroactifs prélevés) ; bornes de décodage : 50 000 masses-tests ajouts compris,
  65 536 examens armés à l'instant commun, 170 000 événements de bloc (`MAX_SAVE_EVENTS`), journal utilisateur
  `MAX_EVENTS`. Refus mesurés de 0,5 à 5 s ; démo complète à 783 400 unités ; marge 2,56 sur le pire bloc légitime
  (14 corps). Limites acceptées en SUIVIS (≈ 28 masses-tests en orbite basse, marge à plus de 14 corps).
- **Suivis nouveaux** : sous-durées de chargement non exposées par l'hôte ; 3,0 Mo hors section dans une partie (journal,
  magasin JSON), à regarder si la taille devient un enjeu.
