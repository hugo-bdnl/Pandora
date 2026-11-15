# Plan du lot U4 : sauvegarde et chargement depuis l'interface, démonstration EF-30, import robuste

**Statut : à exécuter.** Deux décisions sont à remonter à l'owner (§ 0). Q1 est attendue avant la vague 2 et Q2 avant
la vague 4. Sans réponse, une valeur par défaut est indiquée pour chacune.

_solution-architect, 2026-11-15. État du code : `main` `e8b2db6`, branche `feat/e1.1-suite` à `e448cd3` (seule la
documentation change). Exécutant principal : ui-dev, deux agents au plus. Les tests sont écrits d'abord et vus en échec,
puis une passe `reviewer`. Un sous-lot de physics-dev (U4f) ne touche que `world/tests/`. Les amendements de contrat et de
workspace sont proposés au § 3.3 ; ce plan ne modifie aucun de ces documents. **Aucun ADR nouveau** : le format
(ADR-0014), la reprise à la date enregistrée (D64), le jeu de masses-tests sans repli (ADR-0019 point 5) et le monde
remplacé seulement si l'import réussit (P8d) sont déjà décidés. U4 ajoute le chemin de l'interface vers ces règles
sans en changer aucune. La dépendance `rfd` (Q1) ne touche que `app` et ne change aucune règle d'ADR-0010 (§ 2.1)._

## 0. Décisions à remonter à l'owner

Vérifié : ni `docs/adr/` (0001 à 0026) ni `decisions-owner.md` (D1 à D81) ne fixent ces deux points.
Décisions liées :
- D37 : dossier portable ;
- D57 : un saut sur un système modifié demande confirmation ;
- D64 : charger reprend à la date enregistrée ;
- D76 : pause pendant la saisie ;
- D29 : outils dont l'installation est autorisée ;
- D78 : un binaire de 28 Mo versionné dans git.

### Q1. Comment l'utilisateur choisit-il le fichier ?

`UiCommand::{Save, Load}(String)` existent depuis U2. Ces commandes n'acceptent qu'un nom simple (lettres, chiffres,
`-`, `_`), placé dans `user/scenarios/` (`dispatch::scenario_path`). Aucun panneau ne les émet encore.

| Option | Ce que voit l'utilisateur | Coût | Compromis | Sources |
|---|---|---|---|---|
| **A. Boîte de dialogue native Windows par `rfd` 0.18** (recommandé) | La fenêtre « Enregistrer sous » / « Ouvrir » de Windows (Explorateur, favoris, glisser, renommer) ; filtre `*.pandora.json` ; dossier de départ `user/scenarios/` | + 0,2 j (U4c) ; une dépendance de plus, MIT, dans `app` seul | Rien à maintenir côté FFI. `windows-sys` 0.61 et `raw-window-handle` 0.6 sont déjà dans `Cargo.lock` : aucun nouveau crate Windows. Le texte de la fenêtre suit la langue de Windows, pas celle du produit | crates.io (relevé du 2026-11-15) : 0.18.0 publiée le 2026-11-07, MIT, MSRV 1.92, dépendances Windows `windows-sys ^0.61`, `raw-window-handle ^0.6`, `log`. Source `win_cid/file_dialog/dialog_ffi.rs` lue : `IFileOpenDialog`, `IFileSaveDialog` créés par `CoCreateInstance`, propriétaire passé à `Show`. L'appel asynchrone est un fil dédié (`file_dialog.rs`, `async_thread`) |
| B. Explorateur dessiné dans egui (`egui-file-dialog` 0.15) | Une fenêtre de l'application, traduite FR / EN, testable avec `egui_kittest` | + 0,3 j ; dépendances `sysinfo` 0.39, `directories` 6, `dunce`, toutes absentes du `Cargo.lock` | Aspect non natif ; `sysinfo` énumère disques et processus. La 0.16 exige egui 0.37 : le crate est lié à la montée de version d'egui | crates.io (2026-11-15) : 0.15.0 exige `egui ^0.36`, 0.16.0 (2026-11-09) exige `^0.37`, MIT |
| C. Champ « nom » dans le produit, fichiers de `user/scenarios/` seulement | Un champ texte, puis une liste des sauvegardes de ce dossier | 0 (code existant) + liste 0,1 j | Pas d'autre emplacement, pas d'import d'un fichier reçu ailleurs sans le copier à la main | `dispatch.rs:171` |

Une quatrième voie, `GetOpenFileNameW` ajoutée à `win-dialog`, est écartée. C'est l'ancienne API de Windows, et elle
ajouterait de l'`unsafe` à notre code (CA-03) pour un résultat inférieur à A.

**Recommandation : A.** C'est la brique la plus répandue pour ce besoin en Rust natif, et la plus légère pour notre
graphe de dépendances. Elle est réversible : seuls `app/src/file_dialog.rs` et `Cargo.toml` changent. Sans réponse
avant la vague 2 : C, qui ne demande aucune dépendance.

### Q2. Où archiver la vidéo de CA-46 ?

La vidéo d'environ 45 s en 1080p à 60 i/s pèse de 20 à 45 Mo en H.264 (estimation, **NON VÉRIFIÉ** avant
l'enregistrement). Elle est refaite si la démo change.

| Option | Conséquence | Compromis |
|---|---|---|
| A. Versionnée dans git | Voyage avec le dépôt, comme `stars.bin` (D78) | Chaque nouvel enregistrement alourdit l'historique pour toujours ; irréversible sans réécrire l'historique |
| **B. Hors git : fichier local `measurements/u4/ca46/`, ignoré par git, joint à la release GitHub de la fusion (D1), avec son SHA-256, sa durée et le commit versionnés dans `measurements/u4/README.md`** (recommandé) | Archivée hors de la machine sans alourdir l'historique ; la preuve est vérifiable par son empreinte | Une étape de plus à la fusion (l'orchestrateur joint le fichier) |
| C. Hors git, sur la machine de l'owner seulement | Rien à faire | Perdue si le disque l'est ; la preuve n'est plus vérifiable |

**Recommandation : B.** Sans réponse avant la vague 4 : B jusqu'à la fusion. L'owner tranche au plus tard en D1.

## 1. Périmètre

**Dans U4**

| Élément | Référence | Sous-lot |
|---|---|---|
| Couture : commandes `SaveScenario`, `OpenScenario`, `PlayDemo` à la place de `Save`, `Load` ; champs d'`UiView` ; notices `Imported` et `Exported` ; `set_scenario_config` au démarrage ; squelettes `ui::demo`, `app::product_scenario` | A-28 à A-30, A-35 | U4a |
| Clés FR / EN `ui-scenario-*`, `ui-demo-*`, `ui-what-*` ; textes `scenario-io`, `scenario-syntax`, `scenario-invalid` sans le détail brut ; restauration de la caméra (`CameraRig::restored`) | EF-33, A-33, A-36 | U4b |
| Fuzz de l'import par l'hôte, comme depuis l'interface : un monde est construit aussi pour les entrées mutées valides, l'état courant est vérifié intact après chaque refus, et le présentateur ne doit jamais être bloqué plus de 1 s | CA-72, ENF-19, ligne SUIVIS « Revue P8 » | U4f (physics-dev) |
| Boîte de dialogue (Q1), chemin protégé, suffixe `.pandora.json`, enregistrement avec la vue, chargement, restauration de la vue, état « occupé », chemin de la démo | EF-31, EF-32, A-31, A-32 | U4c |
| Menu « Scénario » (Enregistrer…, Charger…, Démo), confirmation des modifications non enregistrées, notices de chargement, d'enregistrement et de refus (détail à part, argument `what` traduit) | EF-31, EF-32, EF-33, A-36 | U4d |
| Directeur de démonstration EF-30, surveillance de l'impact purgée sur un refus ou un chargement, test de bout en bout | EF-30, CA-46 (T), A-34, A-37 | U4e |
| Vidéo CA-46, campagne de fuzz de 10 min, contrôle à l'écran, mesures indicatives (import de la démo, reprise d'un fichier de 100 ans) | CA-46 (D), CA-72 | U4g |

**Hors lot**

| Élément | Lot | Raison |
|---|---|---|
| Entrée du fichier de démo dans `assets/LICENSES.md`, contenu de l'écran de crédits | W1 | Ligne SUIVIS « W1 (P8) » ; seul l'orchestrateur écrit ce fichier |
| Recette sur clone propre, tableau CA complet, CA-86 (démo depuis le dossier portable) | Q2 | Spec § 6.1 ; U4 fournit la démo jouable |
| Validation finale de la vidéo par l'owner et démonstrations captures EF-13 et vol EF-10b | D1 | Spec § 6.1 ; U4 produit la vidéo et la fait valider si l'owner est disponible, sinon D1 |
| Cratère visible au sol | E4 | Le bilan d'EF-30 est le rapport (énergie, cratère, régime) ; aucune surface fine en E1.1 (D39) |
| Arrêt par l'utilisateur d'un chargement long | physics-dev, plus tard | L'hôte ne sait arrêter que pour `Shutdown` ; la progression s'affiche (§ 2.3) |
| Liste des fichiers récents, sauvegarde automatique, glisser-déposer d'un fichier sur la fenêtre, raccourcis Ctrl+S / Ctrl+O, drapeau `--demo` | non demandé | Hors EF-31, EF-32 ; aucun critère ne les exige |
| `ObjectId` créés non contrôlés à l'export, fuzzer guidé par la couverture, `p8e_fuzz/ctx.rs` qui recopie `builtin()` | physics-dev | Lignes SUIVIS « Revue P8 », sans effet sur l'interface |
| Notice annoncée avant la vue (`host/events.rs:150`) | physics-dev | Ligne SUIVIS « U3 relecture 2 (5) » ; `world/src` hors de ce lot |

**Lignes de `docs/SUIVIS.md` traitées**

| Ligne | Traitement |
|---|---|
| « U4 (P8) : clés i18n `world-scenario-*`… `set_scenario_config`… `imported_view` » | Les deux clés et leurs textes FR / EN existent déjà (`keys/world.rs:48-50`, `errors-world.ftl:24-25`), il reste à traduire l'argument `what` (A-36). Le détail de `serde_json` passe sur une ligne à part (A-36). `set_scenario_config` est appelé au démarrage (A-35), la vue est restaurée (A-32, A-33) |
| « U3 relecture 2 (3b) : surveillance purgée après 180 images » | U4e : purge sur la notice `Rejected` de l'envoi, ou sur `Imported` (A-37) ; le délai de 180 images ne sert plus que de garde |
| « Revue P8 : le fuzz ne construit un monde que pour les entrées valides du corpus » | U4f : chaque entrée mutée passe par `HostCommand::Import`, qui construit le monde si l'analyse réussit |
| « Revue P8 : reprise d'un fichier de 100 ans non mesurée » | U4g, mesure indicative (§ 6.4) |
| « Docs après U2 : contrat : `HostHandle::{time_tdb_s, state_hash, set_scenario_config, imported_view}` absents » | A-35 |

Laissées : W1 (entrée de `LICENSES.md`), lignes physiques, R3, Q3.

## 2. Décisions d'architecture du lot

### 2.1 Choix du fichier (Q1 = A) : `app::file_dialog`

- La boîte s'ouvre dans `app`, seul crate qui tient la fenêtre winit. `ui` émet `SaveScenario` ou `OpenScenario`, sans
  chemin.
- Appel **asynchrone** : `rfd::AsyncFileDialog::new().set_parent(&window)…save_file()` rend un futur. Sous Windows,
  `rfd` exécute la boîte sur un fil à lui (source lue). `app` garde ce futur et le **sonde une fois par image** avec
  `std::task::Waker::noop()` (stable depuis Rust 1.85, chaîne figée 1.99). Aucun exécuteur n'est ajouté : `pollster`
  est présent dans `Cargo.lock`, mais il n'est pas nécessaire.
- Pendant que la boîte est ouverte, la boucle de rendu continue et la simulation aussi. La fenêtre principale est
  désactivée par Windows, puisqu'elle est le propriétaire de la boîte (**NON VÉRIFIÉ** entre deux fils : à voir à
  l'écran en U4g).
- Repli si la boîte asynchrone se comporte mal à l'écran (focus, boîte derrière la fenêtre) : appel synchrone
  `rfd::FileDialog` sur le fil de winit. L'image reste alors figée pendant le choix, ce qui est acceptable pour une
  fenêtre modale. La décision est consignée au § 10.
- Le temps **n'est pas mis en pause** pendant le choix. Le fichier enregistre l'état « en marche » ou « en pause » tel que
  l'utilisateur l'a laissé (`Settings::paused`). Une pause automatique serait enregistrée dans le fichier, ce qui
  fausserait le réglage. Qui veut une date exacte met en pause avant. Ce n'est pas une saisie au sens de D76.
- Enregistrer :
  - filtre « Scénario Pandora » `pandora.json` ;
  - nom proposé `scenario-AAAA-MM-JJ` (date affichée, UTC) ;
  - dossier de départ `user/scenarios/` ;
  - le chemin rendu est normalisé : un nom sans le suffixe `.pandora.json` le reçoit (`foo` et `foo.json` deviennent
    `foo.pandora.json`). Si cette normalisation désigne un fichier existant autre que celui choisi, une notice de
    confirmation `ui-scenario-overwrite` est affichée avant tout écrasement (la demande d'écrasement de Windows a
    porté sur l'autre nom ; comportement par défaut de `IFileSaveDialog` **NON VÉRIFIÉ**, à voir à l'écran).
- Chemin protégé : un enregistrement sous `<racine>/data/` ou `<racine>/assets/` est refusé localement (notice
  `ui-scenario-path-protected`). `workspace-e1.1.md` § 5 interdit toute écriture dans ces dossiers, et une écriture
  dans `data/` changerait les empreintes (`data_digests`).
- Charger : n'importe quel fichier lisible. Aucun contrôle côté `app` : toute la validation est celle de
  `scenario::parse` dans l'hôte (frontière unique, ENF-19).
- Licence : MIT, autorisée par `deny.toml`. Une ligne est à ajouter au catalogue (§ 9). `rfd` est déclaré avec
  `default-features = false` : les fonctions par défaut `xdg-portal` et `wayland` ne servent que sous Linux. La
  compilation Windows sans aucune fonction est **NON VÉRIFIÉE** et sera vue par U4c. La règle 5 d'ADR-0010 (D33) vise
  nos crates d'enveloppe FFI vers du C ou du C++ ; `rfd` est un crate Rust, et CA-03 ne recherche `unsafe` que dans nos
  fichiers.

Si Q1 = C : pas de `file_dialog.rs`. `ui` affiche un champ de nom et la liste de `user/scenarios/` (lue par `app`,
champ `UiView::scenario.saved_names`), et les commandes `Save(String)` / `Load(String)` actuelles restent.

### 2.2 Emplacement par défaut

Déjà décidé (`workspace-e1.1.md` § 5, `app::paths::ensure_user_dir`, testé) : `user/scenarios/` à côté de
l'exécutable, sinon `%LOCALAPPDATA%\Pandora\user\scenarios`, avec un message. U4 l'utilise comme dossier de départ des
deux boîtes. Il le reste tant que l'utilisateur n'a pas choisi un autre dossier pendant la session : le dernier dossier
utilisé est gardé en mémoire, sans être écrit sur le disque. Le fichier de démo reste sous `data/scenarios/`, en
lecture seule, et n'est ouvert que par `PlayDemo`.

### 2.3 Import refusé : état courant intact, message traduit

L'hôte garantit déjà l'intégrité. Le monde neuf est construit et rejoué hors du verrou ; il ne remplace l'ancien qu'en
cas de réussite (`host/scenario.rs`, testé par `failed_imports_leave_everything_intact`). U4 ajoute l'intégrité **côté
interface** et le message :

1. **Rien ne change dans `app` ni dans `ui` avant `Imported`**, ni la caméra, ni la sélection, ni les surveillances
   d'impact, ni l'indicateur « non enregistré ». Le seul état local est `ScenarioFlow::Importing`, qui désactive les
   boutons du menu jusqu'à `Imported` ou `Rejected`, puis revient à `Idle`.
2. Sur `Imported(warnings)`, et seulement là :
   - une notice `Info` `ui-notice-scenario-loaded` (argument `file` : nom du fichier, sans dossier) ;
   - une notice `Warning` par avertissement (`scenario-warning-*`, avec ses arguments) ;
   - la caméra est restaurée par `imported_view()` (§ 2.4) ;
   - la sélection est vidée ;
   - les surveillances d'impact sont retirées (A-37 : un `EventId` du monde précédent peut désigner un autre événement
     dans le nouveau) ;
   - l'indicateur « non enregistré » est remis à zéro.
3. Sur `Rejected { key, args }` reçu pendant `Importing` : notice `Warning` traduite par la clé. Le refus est une
   erreur de `scenario` (`scenario-*`), de `world` (`world-scenario-*`, `world-replay-stopped`), de `data` (jeu de
   masses-tests absent, ENF-23) ou de `time` (`time-invalid-warp`). Chaque clé a ses textes FR / EN, contrôlés par le
   test b1.
4. **Détail brut** (A-36) :
   - `scenario-io`, `scenario-syntax` et `scenario-invalid` portent un argument `detail` en anglais (texte de `serde_json`
     ou de l'OS) ;
   - la phrase traduite ne l'inclut plus ;
   - la notice l'affiche sur une seconde ligne, plus petite : « Détail technique : … », tronqué à 200 caractères et
     dépouillé des caractères de contrôle.
5. **Argument `what`** (A-36) : ses valeurs fermées sont traduites par `ui-what-<valeur>` si la clé existe, sinon
   affichées telles quelles :
   - `world-scenario-mismatch` : `regions`, `solar-1pn`, `test-mass-set` ;
   - `scenario-limit-exceeded` : `events`, `data-digests`, `generators`, `regions`, `text`, `event-id`, `event-seq`,
     `object-id`.
6. Un fichier refusé ne laisse aucune trace dans `user/` : rien n'est écrit au chargement.

Un chargement **remplace** la simulation en cours. Par analogie avec D57 (saut sur un système modifié), « Charger… »
et « Démo » demandent confirmation **si des événements de l'utilisateur ont changé depuis le dernier enregistrement,
chargement ou lancement** (condensé des événements d'origine `User` du journal, calculé dans `ui` à partir de
`event_index::log_digest` restreint aux événements de l'utilisateur). Texte : `ui-scenario-confirm-discard` ; boutons
`ui-scenario-continue` et `ui-cancel`. C'est une décision mineure de l'architecte, tranchée ici (+ 0,1 j, U4d) ; elle
reste réversible.

### 2.4 Vue enregistrée et restaurée

- Enregistrer envoie `HostCommand::ExportWithView { path, view }`, où `view` est construite par `app` depuis le rig :
  - `target` : cible de l'orbite ou du suivi, en `Selection::Object`, sinon `None` ;
  - `camera` : position `UniversePos` de la pose ;
  - `orientation_xyzw` : quaternion de la pose.
- Charger : sur `Imported`, `app` lit `HostHandle::imported_view()`.
  - `Some(v)` : le rig devient `CameraRig::restored(view, target)` (A-33), à la pose enregistrée, en **orbite** autour
    de la cible si elle existe dans le monde chargé (orbite = étoiles fixes, D66), sinon en mode libre.
  - `None` (fichier sans vue, dont la démo) : la caméra ne bouge pas.
- La date chargée est la date enregistrée (D64), les positions sont identiques au bit près (EF-31) : le décalage
  caméra-cible se retrouve donc exactement.
- Critère du test c1 : la pose après la première image est à moins de 1 mm de la pose enregistrée (et à moins de
  10⁻⁹ m relatifs), avec la même orientation à 10⁻¹² rad près.

### 2.5 Démonstration EF-30 « sans intervention »

Le fichier `data/scenarios/demo-meteor-moon.pandora.json` (P8f) est neutre :
- T0 = 2026-01-01 TDB ;
- un seul événement, `spawn-body` visé, apparition à T0 + 10 j, impact visé à T0 + 20 j sur la Lune (cible 4) ;
- `paused: true`, `warp_s_per_s: 1`, `view: null`, `build_id: ""` (aucun avertissement `OtherBuild`).

Joué tel quel, il resterait en pause, et l'impact arriverait au bout de 20 jours réels. Il faut donc un **directeur** :
une machine à états pure dans `ui` (`ui::demo`, A-34). Le fichier ne change pas : il ne peut pas porter de mise en
scène (ADR-0014), il est régénéré au bit près par la CLI (test f3 de P8), et ses `data_digests` suivent la règle
STATUS.

**Déclenchement.** Le menu « Scénario » propose « Démo : météore sur la Lune », désactivé si le fichier est absent
(`UiView::scenario.demo_available`, contrôlé par `app` au démarrage). Le clic émet `PlayDemo`, après la confirmation
du § 2.3 si nécessaire. `app` envoie `HostCommand::Import(<racine>/data/scenarios/demo-meteor-moon.pandora.json)` et
`ui` démarre son directeur. Ce clic est l'action de « lancement » d'EF-30 ; ensuite, plus aucune action n'est
nécessaire.

**Déroulé.** Chaque étape se déclenche sur la **date affichée** (`UiView::t_tdb_s`) ou sur une notice, jamais sur
l'horloge murale : la suite est la même à 30 i/s comme à 165 i/s. Les dates viennent de l'événement du journal après
`Imported` : premier `spawn-body` d'origine `User` dont la charge porte `trajectory.frame = "aimed"`, avec son
`object`, sa `trajectory.target` et sa date `impact_epoch_tdb_s` (notée `t_I`).

| # | Condition d'entrée | Commandes émises | Ce que voit l'utilisateur |
|---|---|---|---|
| 0 | `PlayDemo` | (import par `app`) | Barre de progression, puis le monde du 2026-01-01 |
| 1 | `Imported` | `Select(None)`, `FlyTo(cible)` ; surveillance d'impact enregistrée (`ImpactWatch::new(nom, époque, Some(t_I))`, reliée par le mécanisme d'U3) | Vol vers la Lune (EF-10b), arrivée en suivi (D66) |
| 2 | Arrivée (`UiView::camera_arrived == Some(cible)`) ou 8 s murales de garde | `SetWarp(86 400)` (cran 1 j/s, D73), `Pause(false)` | Le temps défile, la Lune reste cadrée |
| 3 | `EventApplied` de l'événement (apparition, T0 + 10 j) | `Select(Some(objet créé))` | Notice « événement appliqué », marqueur du météore, panneau : provenance « créé » (EF-44) |
| 4 | `t ≥ t_I − 6 h` | `SetWarp(3 600)` (1 h/s) | Ralentissement |
| 5 | `t ≥ t_I − 10 min` | `SetWarp(60)` (1 min/s) | Le météore entre dans le champ environ 4 min avant l'impact, soit environ 4 s à l'écran |
| 6 | Pause par la surveillance (Q4 d'U3) | — | Pause au plus deux images après l'impact (2 s simulées à 1 min/s) ; le rapport s'ouvre seul (§ 2.6 d'U3) : énergie, TNT, cratère, régime, mentions « estimé » |
| 7 | Rapport affiché | `Select(Some(cible))` | Panneau de la Lune : masse « modifiée (événement n) » (EF-44) ; fin du directeur |

- Durée attendue : 10 s (étape 2 à l'apparition) + 9,75 s + 6 s + 10 s, plus le chargement et le vol, soit environ
  45 s.
- Les valeurs (crans, seuils de 6 h et 10 min, garde de 8 s) sont des constantes nommées de `ui::demo`. U4g les règle à
  l'écran dans ces bornes ; les valeurs finales sont consignées au § 10.
- **Interruption** : toute commande de temps ou de monde émise par l'utilisateur pendant la démo arrête le directeur,
  sans notice. Sont concernés `SetWarp`, `Pause`, `JumpUtc*`, `Rewind`, `Submit*`, `Cancel`, `OpenScenario`, `PlayDemo`,
  et l'ouverture d'un formulaire, qui met en pause (D76). Les gestes de caméra et la sélection ne l'arrêtent pas.
- **Échec** : si un `Rejected` arrive à l'étape 0 (par exemple jeu complet absent, ENF-23), le directeur s'arrête et
  la notice de refus suffit. Aucun repli sur l'échantillon (ADR-0019 point 5).
- **Avertissements** : une notice `scenario-warning-data-digest`, possible si `data/` a changé sans mise à jour du
  fichier, ne bloque pas la démo. La règle STATUS l'empêche dans le produit livré.
- Pourquoi dans `ui` et pas dans `app` : la surveillance d'impact, l'index du journal et les notices sont dans `ui` ; le
  directeur n'émet que des `UiCommand` existantes. `app` lui fournit un seul fait nouveau, l'arrivée du vol (A-29). Il
  est pur (`step(self, &DemoInput) -> (Self, Vec<UiCommand>)`), donc testable sans fenêtre.

### 2.6 Vidéo archivée de CA-46

| Option | Pour | Contre |
|---|---|---|
| **Xbox Game Bar (Windows 11, Win + Alt + R)** (retenu) | Intégrée à Windows, 0 installation, 0 € ; enregistre la fenêtre active en MP4 H.264 par l'encodeur matériel ; hors du binaire | Capture d'une fenêtre Vulkan **NON VÉRIFIÉE** ; démarrage manuel |
| Images PNG écrites par le produit (`--record`), assemblées par ffmpeg | Images exactes à cadence fixe, indépendantes de la machine | Code de plus dans `app` ; ffmpeg n'est pas dans la liste D29 ; plusieurs Go de PNG |
| OBS Studio | Capture Vulkan éprouvée | Installation hors D29 (accord de l'owner) ; outil GPL, sans effet sur le binaire |

**Retenu : Game Bar.** Si elle ne capte pas la fenêtre, U4g s'arrête sur ce point, et l'orchestrateur demande à
l'owner d'autoriser OBS (outil, hors binaire, D29). Protocole au § 6.1.

### 2.7 Configuration des scénarios au démarrage (ligne SUIVIS)

Aujourd'hui, `app` n'appelle pas `HostHandle::set_scenario_config`. L'hôte garde donc `ScenarioConfig::default()` :
- `build_id = "unknown"` : un fichier enregistré par le produit porterait `"unknown"`, et l'avertissement `OtherBuild`
  serait faux ;
- `known_message_keys = []` : tout fichier contenant une clé de message serait refusé ;
- `known_generators = []` : tout fichier citant le générateur procédural serait refusé.

A-35 : au démarrage, avant la première commande, `app` appelle
`set_scenario_config(ScenarioConfig { app_version: CARGO_PKG_VERSION, build_id: metrics::GIT_COMMIT, known_message_keys:
i18n::keys::ALL, known_generators: vec![(procgen::GENERATOR_ID, procgen::GENERATOR_VERSION)] })`. Ce sont les limites
de `sim-cli` (`scenario_cmd.rs:157`), et le test a2 les fige. `app` dépend déjà de `pandora-sim`, mais pas de
`pandora-procgen` : soit la constante est réexportée par une dépendance existante, soit `procgen` est ajouté à `app`
(W-9, à vérifier par U4a).

### 2.8 Coût par image

Les ajouts par image sont les suivants :
- le sondage d'un futur (une fois par image, quand une boîte est ouverte) ;
- un menu replié ;
- `demo.step` : comparaisons sur la date et la liste des notices de l'image ;
- le condensé « non enregistré », recalculé seulement quand `event_index` change, déjà détecté en O(n) par
  `log_digest` à chaque image.

Ces coûts restent négligeables devant le budget `ui` de 1,5 ms. Pas de mesure dédiée : le cas « menu ouvert » s'ajoute
à `u3g_cost` en U4g (critère inchangé).

## 3. Écarts, décisions mineures, amendements

### 3.1 Écarts entre contrat, documents et code

| # | Constat | Suite |
|---|---|---|
| E1 | `set_scenario_config` n'est jamais appelé par `app` (§ 2.7) | A-35, U4a |
| E2 | Le contrat ignore `HostHandle::{time_tdb_s, state_hash, set_scenario_config, imported_view}`, `HostCommand::ExportWithView` et `ScenarioConfig` (ligne SUIVIS « Docs après U2 ») | A-35 |
| E3 | `notice_view` ignore `Imported` et `Exported` (`product.rs:233`, testé à `:607`) | A-30 ; le test `:607` change d'attendu, c'est l'exception explicite de ce lot |
| E4 | `UiCommand::{Save, Load}(String)` : aucun panneau ne les émet ; `notices::retired_by` cite `Load` | A-28 ; le test `save_and_load_stay_inside_the_scenarios_folder` (`dispatch.rs:647`) est retiré avec `scenario_path` (si Q1 = A) |
| E5 | La ligne SUIVIS « clés `world-scenario-*` à enregistrer » est périmée : les clés et les textes existent ; seul l'argument `what` reste brut | A-36 |
| E6 | Le fichier de démo est en pause, à 1 s/s, sans vue : il ne se joue pas seul | § 2.5, directeur |
| E7 | La surveillance d'impact survit à un chargement et peut se relier à un `EventId` du monde précédent | A-37 |
| E8 | `rfd` crée l'extension par défaut à partir de la première extension du filtre (`set_default_extension`), et `dialog_ffi.rs` ne pose pas `FOS_OVERWRITEPROMPT` explicitement | Normalisation et confirmation (§ 2.1) ; vérification à l'écran |

### 3.2 Décisions mineures prises

1. Le temps n'est pas mis en pause pendant le choix d'un fichier (§ 2.1).
2. Les enregistrements dans `data/` et `assets/` sont refusés localement (§ 2.1).
3. Le suffixe `.pandora.json` est forcé, avec confirmation si la normalisation tombe sur un fichier existant (§ 2.1).
4. Une confirmation est demandée avant de charger ou de lancer la démo si des événements de l'utilisateur ne sont pas
   enregistrés (§ 2.3, analogie D57).
5. Le détail brut des erreurs est affiché sur une ligne à part, tronqué à 200 caractères ; `what` est traduit (§ 2.3).
6. Une vue restaurée est mise en orbite autour de sa cible, en mode libre sans cible ; un fichier sans vue ne bouge pas
   la caméra (§ 2.4).
7. Le directeur est placé dans `ui`, déclenché par la date affichée ; les crans de D73 sont utilisés ; une action de
   l'utilisateur sur le temps l'interrompt (§ 2.5).
8. Pas de drapeau `--demo` : le clic sur le menu est l'action de lancement, il apparaît dans la vidéo, et le test e5
   pilote le directeur sans fenêtre.
9. La vidéo est enregistrée avec Game Bar, OBS servant de repli sur accord de l'owner (§ 2.6).
10. Fichier refusé : aucune écriture dans `user/`.
11. Fichier de démo inchangé.

### 3.3 Amendements proposés (texte à insérer par l'orchestrateur après le lot)

Les numéros suivent les derniers en service : A-27 (contrat, U3) et W-8 / W-b (workspace).

**A-28 (`pandora-ui`, `command.rs`)**
```rust
pub enum UiCommand { /* … */
    SaveScenario,   // EF-31 : app ouvre « Enregistrer sous », puis HostCommand::ExportWithView
    OpenScenario,   // EF-32 : app ouvre « Ouvrir », puis HostCommand::Import ; émis après la confirmation du § 2.3
    PlayDemo,       // EF-30 : app importe data/scenarios/demo-meteor-moon.pandora.json ; ui démarre ui::demo
    /* Save(String), Load(String) retirés (si Q1 = C : gardés, les trois ci-dessus sans SaveScenario/OpenScenario) */ }
```
`notices::retired_by` : `OpenScenario` et `PlayDemo` remplacent `Load(_)`.

**A-29 (`pandora-ui`, `UiView`)**
```rust
pub scenario: ScenarioView,                  // rempli par app::product_scenario
pub camera_arrived: Option<ObjectId>,        // NavOutput::arrived de l'image (directeur de démo)
pub struct ScenarioView { pub busy: bool,    // boîte ouverte ou import en cours : menu désactivé
                          pub demo_available: bool }  // fichier de démo présent sous la racine
```

**A-30 (`pandora-app`, `product.rs` / `product_scenario.rs`)** : `scenario_notice_views(&HostNotice, file: Option<&str>)
-> Vec<HostNoticeView>`.
- `Imported(w)` donne une `Info` `ui-notice-scenario-loaded` (argument `file`), puis une `Warning` par avertissement
  (`ImportWarning::{message_key, message_args}`).
- `Exported(path)` donne une `Info` `ui-notice-scenario-saved` (argument `file` : nom du fichier).
- `notice_view` rend toujours `None` pour ces deux variantes ; `product.rs` concatène les deux sorties.

**A-31 (`pandora-app`, `file_dialog.rs`, nouveau, si Q1 = A)**
```rust
pub enum DialogKind { Save { suggested: String }, Open }
pub struct PendingDialog { /* kind, futur rfd épinglé */ }
pub fn open(kind: DialogKind, start_dir: &Path, window: &winit::window::Window, title: &str, filter: &str) -> PendingDialog;
pub fn poll(self) -> Result<Option<PathBuf>, PendingDialog>;  // Ok(Some) choisi, Ok(None) annulé, Err(self) encore ouvert
pub fn normalized_save_path(p: &Path) -> PathBuf;             // suffixe .pandora.json
pub fn is_protected(p: &Path, root: &Path) -> bool;           // sous root/data ou root/assets (chemins canonisés)
```

**A-32 (`pandora-app`, `product_scenario.rs`, nouveau)** :
- état `ScenarioFlow` : `Idle`, `Dialog(PendingDialog)`, `Importing { file }`, valeur remplacée à chaque image ;
- routage de `SaveScenario`, `OpenScenario`, `PlayDemo` ;
- sur `Imported` : restauration de la vue (§ 2.4) et notices A-30 ;
- constantes `DEMO_SCENARIO_PATH = "data/scenarios/demo-meteor-moon.pandora.json"` et `fn scenario_config() -> ScenarioConfig` (A-35).

**A-33 (`pandora-navigation`, `rig.rs`)** : `pub fn restored(view: CameraView, target: Option<ObjectId>) -> Self`.
- Rig à la pose de `view` (positions et orientation assainies comme dans `new`), `last_target = target`, demande
  d'orbite en attente si `target` est `Some`.
- À la première `update` où la cible existe : orbite au décalage courant. Sinon : mode libre à la pose.

**A-34 (`pandora-ui`, `demo.rs`, nouveau)**
```rust
pub struct DemoDirector { /* étape, événement, objet, cible, t_I, garde murale */ }
pub struct DemoInput<'a> { pub t_tdb_s: f64, pub paused: bool, pub notices: &'a [HostNoticeView],
                           pub index: &'a EventIndex, pub event_log: &'a EventLog,
                           pub camera_arrived: Option<ObjectId>, pub wall_dt_s: f64 }
impl DemoDirector { pub fn started() -> Self;
    pub fn step(self, input: &DemoInput<'_>) -> (Option<Self>, Vec<UiCommand>, Option<ImpactWatch>);  // None : fini ou arrêté
    pub fn interrupted_by(commands: &[UiCommand]) -> bool; }
```
Constantes : `CRUISE_WARP_S_PER_S = 86_400`, `APPROACH_WARP_S_PER_S = 3_600`, `FINAL_WARP_S_PER_S = 60`,
`APPROACH_LEAD_S = 21_600`, `FINAL_LEAD_S = 600`, `ARRIVAL_GUARD_S = 8`.

**A-35 (contrat, `pandora-world`, rattrapage de documentation)** : `HostCommand::ExportWithView { path, view }` ;
`HostHandle::{set_scenario_config(ScenarioConfig), imported_view() -> Option<ViewState>, time_tdb_s(), state_hash()}` ;
`pub struct ScenarioConfig { app_version, build_id, known_message_keys, known_generators }`. Règle : `app` appelle
`set_scenario_config` au démarrage avec les valeurs du § 2.7.

**A-36 (`pandora-ui`, `panels/notices.rs` ; `pandora-i18n`)** :
- les textes `scenario-io`, `scenario-syntax`, `scenario-invalid` n'incluent plus `{ $detail }` ;
- une notice qui porte un argument `detail` l'affiche sur une ligne secondaire `ui-notice-detail`, tronquée à 200
  caractères, sans caractères de contrôle ;
- un argument `what` est affiché par `ui-what-<valeur>` si la clé existe.

**A-37 (`pandora-ui`, `panels/event_form/mod.rs`)** :
- une surveillance en attente est retirée à la notice `Rejected` qui suit l'envoi de son tir ;
- toutes les surveillances sont retirées sur `Imported` ;
- `PENDING_GRACE_FRAMES` ne sert plus que de garde ;
- ajout de `pub(crate) fn add_watch(&mut self, w: ImpactWatch)` pour le directeur.

**W-9 (dépendances)** :
- `rfd = { version = "0.18", default-features = false }` dans `[workspace.dependencies]`, utilisé par `app` seul
  (Q1 = A ; licence MIT) ;
- `app` reçoit `pandora-procgen` si la constante de générateur n'est accessible par aucune dépendance existante (§ 2.7).

**W-10 (fichiers et propriétaires)** :
- ui-dev : `app/src/{file_dialog,product_scenario}.rs`, `ui/src/demo.rs`, `ui/src/panels/scenario.rs` ;
- tests : `app/tests/{u4_scenario_host,u4_demo}.rs`, `ui/tests/{u4_scenario_kit,u4_notices,u4_demo}.rs`,
  `i18n/tests/u4_scenario_keys.rs`, `navigation/tests/u4_restored.rs` ;
- physics-dev : `world/tests/u4_host_import_fuzz.rs` ;
- `.config/nextest.toml` : `u4_demo_plays_without_intervention` et `u4_host_import_fuzz_smoke` exécutés seuls ;
- `.gitignore` : `measurements/**/*.mp4`.

**W-11 (§ 5, dossier portable)** :
- `user/scenarios/` est le dossier de départ des boîtes ;
- un enregistrement sous `data/` ou `assets/` est refusé ;
- la démo est lue dans `data/scenarios/` et exige `data/testmasses/full/` (déjà contrôlé par
  `tools/package/make_portable.py`, étape 2b).

## 4. Sous-lots

| # | Contenu | Fichiers possédés | Agent | Dépend de | Est. (j) |
|---|---|---|---|---|---|
| U4a | Couture : A-28 à A-30, A-35 (appel), squelettes `ui::demo`, `product_scenario` (corps vides), crochets dans `Ui::frame` et `product.rs` | `ui/src/{command,ui,lib}.rs`, `ui/src/demo.rs` (squelette), `ui/src/panels/{mod,notices}.rs` (`retired_by` seul), `ui/tests/support/mod.rs`, `app/src/{product,dispatch,lib}.rs`, `app/src/product_scenario.rs` (squelette), `app/Cargo.toml` (si `procgen`) | ui-dev | Q1 | 0,25 |
| U4b | Clés et textes FR / EN ; A-36 côté textes ; A-33 | `i18n/src/keys/ui.rs`, `i18n/locales/{fr,en}/{main,errors-scenario}.ftl`, `i18n/tests/u4_scenario_keys.rs`, `navigation/src/rig.rs`, `navigation/tests/u4_restored.rs` | ui-dev | U4a | 0,3 |
| U4f | Fuzz de l'import par l'hôte (§ 6.2), sans code de production | `world/tests/u4_host_import_fuzz.rs` (réutilise `p8e_fuzz/*` et `p8b_common` par `#[path]`, sans les modifier) | physics-dev | — | 0,4 |
| U4c | Boîte de dialogue, flux de scénario, vue, chemin de la démo, A-31, A-32 | `app/src/{file_dialog,product_scenario,product_camera,shell}.rs` (`shell.rs` : passage de la fenêtre seul), `app/Cargo.toml`, `Cargo.toml` (W-9), `Cargo.lock`, `app/tests/u4_scenario_host.rs` | ui-dev | U4a, U4b, Q1 | 0,7 (C : 0,5) |
| U4d | Menu « Scénario », confirmation, notices (A-36 côté affichage) ; seul éditeur d'`i18n` de la vague 2 pour les clés oubliées | `ui/src/panels/scenario.rs`, `ui/src/panels/notices.rs`, `ui/tests/{u4_scenario_kit,u4_notices}.rs` ; `i18n/src/keys/ui.rs`, `main.ftl` si besoin | ui-dev | U4a, U4b | 0,5 |
| U4e | Directeur (A-34), A-37, démo de bout en bout | `ui/src/demo.rs`, `ui/src/panels/event_form/mod.rs`, `ui/tests/u4_demo.rs`, `app/tests/u4_demo.rs`, `.config/nextest.toml` | ui-dev | U4c, U4d | 0,6 |
| U4g | Mesures, vidéo, contrôle à l'écran, réglage des constantes du directeur, § 10 | `measurements/u4/`, `ui/tests/u3g_cost.rs` (un cas ajouté), `ui/src/demo.rs` (constantes seules), `.gitignore` | ui-dev, puis orchestrateur pour la vidéo | tous | 0,3 |

**Total : 2,65 j ui-dev + 0,4 j physics-dev (Q1 = C : 2,45 j + 0,4 j), contre 1 j en spec.**

L'écart a six sources :
- le directeur de démo (0,6 j) : la spec supposait un fichier qui se joue seul, alors qu'il est en pause, à 1 s/s ;
- la boîte native asynchrone (0,2 j) ;
- la restauration de la vue, qui demande une API caméra (0,15 j) ;
- le fuzz depuis le chemin de l'hôte (0,4 j) ;
- la confirmation « non enregistré » (0,1 j) ;
- les clés, avec la ligne de détail et `what` (0,3 j).

Repère : U2, estimé à 4 j, a été livré en une session (L16 d'U2).

**Règles communes** (celles d'U3) :
- tests d'abord et **vus en échec**, sortie citée dans le compte rendu. Pour un fuzz ou une garde qui ne peut échouer sur
  un code juste, on montre l'échec sur un témoin : une assertion volontairement fausse sur l'état d'avant, retirée
  ensuite ;
- fonctions de moins de 50 lignes, fichiers de moins de 800 lignes ;
- aucun littéral affiché dans `ui` (test u2a-7) ;
- aucune valeur attendue d'un test existant n'est modifiée, sauf E3 et E4 (listés au § 3.1) ;
- commandes de chaque agent : `cargo nextest run -p <crate> --locked`, `cargo clippy -p <crate> --all-targets --locked
  -- -D warnings`, `cargo fmt --check` ;
- U4f vérifie que les hachages attendus de `world` ne changent pas ;
- en fin de lot, contrôle du débordement : `git diff --stat e448cd3..` comparé à ce tableau.

### U4a. Couture

Premier commit, avant tout autre code d'U4. Il pose :
- les types A-28 à A-30 ;
- les champs d'`UiView` (`scenario` par défaut, `camera_arrived: None`) ;
- `Ui::demo: Option<DemoDirector>` (corps vide), appelé dans `Ui::frame` après `track_watches` ;
- le bouton « Scénario » (menu vide) dans `top_bar` ;
- dans `product.rs` : l'appel de `scenario_notice_views` et de `set_scenario_config` au démarrage.

| # | Test | Critère |
|---|---|---|
| a1 | `play_demo_imports_the_shipped_file` (`dispatch.rs`) | `PlayDemo` donne `HostCommand::Import(<racine>/data/scenarios/demo-meteor-moon.pandora.json)` |
| a2 | `the_scenario_config_matches_the_cli_limits` (`product_scenario.rs`) | `build_id == GIT_COMMIT`, `known_message_keys == i18n::keys::ALL`, générateur procédural et sa version présents |
| a3 | `imported_and_exported_become_notices` | `Imported([DataDigestMismatch])` donne une `Info` et une `Warning` ; `Exported(p)` donne une `Info` avec `file` = nom de `p` (remplace l'attendu de `product.rs:607`, E3) |
| a4 | `open_and_play_demo_retire_pending_confirmations` (`notices.rs`) | `OpenScenario` et `PlayDemo` ferment une confirmation D57 en attente |

Critère de fin : suite complète verte. Les fichiers `ui.rs`, `product.rs`, `lib.rs` (des deux crates) et `command.rs`
ne sont plus modifiés après U4a.

### U4b. Clés, textes, caméra restaurée

- Clés `ui-scenario-*` : menu, entrées, titres des boîtes, filtre, confirmation, `overwrite`, `path-protected`,
  `continue`.
- Clés `ui-notice-scenario-{loaded,saved}`, `ui-notice-detail`, `ui-demo-*` (libellé du menu et infobulle « fichier
  absent ») et `ui-what-*` (11 valeurs).
- `errors-scenario.ftl` : phrases sans `{ $detail }`.

| # | Test | Critère |
|---|---|---|
| b1 | `every_import_rejection_key_has_fr_and_en_texts` | Toute clé de `ImportError::message_key`, d'`ImportWarning`, des erreurs d'import de `world` (`world-scenario-*`, `world-replay-stopped`, `world-events-unavailable`), du jeu absent (`data`) et de `time-invalid-warp` a un texte non vide FR et EN |
| b2 | `scenario_sentences_no_longer_embed_the_detail` | `scenario-io`, `-syntax`, `-invalid` sans `$detail` |
| b3 | `every_what_value_has_a_text` | Les 11 valeurs `ui-what-*` existent en FR et EN |
| b4 | `a_restored_rig_keeps_the_saved_pose_and_orbits_the_target` | Après une `update` : pose à moins de 1 mm, orientation à 10⁻¹² rad près, `mode() == Orbit { target }` |
| b5 | `a_restored_rig_without_a_known_target_is_free_at_the_pose` | Cible absente des `NavTarget` ou `None` : `Free`, pose inchangée ; une vue non finie est assainie comme dans `new` |

Critère de fin : `i18n` et `navigation` verts ; aucune clé existante modifiée hors `errors-scenario.ftl`.

### U4f. Fuzz de l'import par l'hôte (physics-dev)

Le contenu est décrit au § 6.2.

| # | Test | Critère |
|---|---|---|
| f1 | `u4_host_import_fuzz_smoke` (suite par défaut, environ 60 s, exécuté seul) | 300 entrées mutées (graine fixe), dont au moins 5 entrées valides qui construisent un monde : aucun `Fatal`, état intact après chaque refus, présentateur jamais bloqué plus de 1 s |
| f2 | `u4_host_import_fuzz_ten_minutes` (`#[ignore]`) | Campagne CA-72 du § 6.2 |
| f3 | `a_mutated_but_valid_file_replaces_the_world_completely` | Une entrée mutée acceptée donne un monde dont `state_hash` égale celui d'un `World::from_scenario` direct sur le même fichier, rejoué à la même date (ligne SUIVIS « Revue P8 ») |

Critère de fin : f1 et f3 verts, f2 lancé une fois en profil `test` (durée réduite à 60 s) ; aucun fichier de
`world/src` ni de `world/tests/p8*` modifié.

### U4c. Boîte de dialogue, flux, vue

| # | Test | Critère |
|---|---|---|
| c1 | `save_then_open_restores_the_world_and_the_view` (`app/tests/u4_scenario_host.rs`, échantillon) | `ExportWithView` puis `Import` du même fichier : `state_hash` égal, date égale, pose du rig restaurée selon le critère du § 2.4 |
| c2 | `a_refused_open_leaves_world_clock_journal_selection_and_camera_intact` | Fichier tronqué, puis version 99, puis jeu complet absent : `state_hash`, `present_tdb_s`, pause et vitesse, condensé du journal, sélection, pose du rig, surveillances et indicateur « non enregistré » inchangés ; une notice `Warning` traduite par fichier |
| c3 | `saving_under_data_or_assets_is_refused_locally` | `is_protected` vrai pour `root/data/x`, `root/assets/x`, `root/data/../data/x` ; aucun ordre à l'hôte ; notice `ui-scenario-path-protected` |
| c4 | `save_paths_get_the_pandora_json_suffix` | `a` donne `a.pandora.json`, `a.json` donne `a.pandora.json`, `a.pandora.json` reste inchangé |
| c5 | `no_second_dialog_or_import_while_busy` | Pendant `Dialog` ou `Importing`, `SaveScenario`, `OpenScenario` et `PlayDemo` sont ignorés ; `busy` est vrai, puis faux après `Imported` ou `Rejected` |
| c6 | `a_file_without_a_view_keeps_the_camera` | `view: null` : pose et mode du rig inchangés après `Imported` |

Le test de la boîte elle-même se fait à l'écran (U4g) : `rfd` n'est pas pilotable sans bureau. `file_dialog::poll` est
testé avec un futur prêt construit par le test.

Critère de fin : `app` vert ; `cargo deny check` vert avec `rfd` ; `cargo tree -p pandora-app` sans dépendance Linux
dans le graphe Windows.

### U4d. Menu, confirmation, notices

| # | Test | Critère |
|---|---|---|
| d1 | `the_scenario_menu_offers_save_open_and_demo` (kittest, FR puis EN) | Trois entrées traduites ; « Démo » désactivée si `demo_available` est faux, avec son infobulle |
| d2 | `open_and_demo_ask_confirmation_when_user_events_are_unsaved` | Événement de l'utilisateur ajouté depuis le dernier `Imported` ou `Exported` : confirmation, puis la commande n'est émise qu'après « Continuer » ; sans changement, la commande est émise directement ; un événement de simulation seul ne compte pas |
| d3 | `the_menu_is_disabled_while_busy` | `busy` : aucune commande de scénario émise |
| d4 | `every_rejection_renders_without_panic_or_raw_key` | Chaque clé de b1, avec des arguments hostiles (`detail` de 10 ko, caractères de contrôle, NUL, texte bidirectionnel, `what` inconnu) : pas de panique, aucun `⟦`, hauteur de notice bornée (ligne de détail tronquée à 200 caractères) |
| d5 | `the_what_argument_is_translated` | `world-scenario-mismatch` avec `what = test-mass-set`, en FR : libellé traduit, pas `test-mass-set` |

Critère de fin : `ui` vert, u2a-7 vert.

### U4e. Directeur de démo et surveillance

| # | Test | Critère |
|---|---|---|
| e1 | `the_director_plays_launch_appearance_impact_report` (`ui/tests/u4_demo.rs`, entrées synthétiques) | Suite exacte des commandes du § 2.5 ; les étapes 4 et 5 se déclenchent au premier `t` qui franchit le seuil, quelle que soit la cadence (essais à 30, 60 et 165 i/s simulées) |
| e2 | `user_time_commands_interrupt_the_demo` | `SetWarp`, `Pause`, `JumpUtc`, `Submit*`, `OpenScenario` de l'utilisateur : directeur `None`, plus aucune commande ; un `Select` de l'utilisateur ne l'interrompt pas |
| e3 | `a_refused_demo_import_stops_the_director` | `Rejected` à l'étape 0 : `None`, aucune commande de temps |
| e4 | `watches_are_cleared_on_import_and_purged_on_rejection` | A-37 ; reprend le cas de la ligne SUIVIS : un rejeu de plus de 180 images ne fait plus perdre la pause à l'impact |
| e5 | `u4_demo_plays_without_intervention` (`app/tests/u4_demo.rs`, hôte réel, copie du fichier de démo avec `test_mass_set: "sample"` comme `p8f`, présentation simulée à 60 Hz, arrivée du vol simulée par `camera_arrived` après 2 s) | `Imported`, puis `EventApplied` de l'événement 0, puis pause à moins de deux images de l'impact, rapport avec énergie, cratère et régime traduits, puis masse de la Lune `Modified` ; aucune commande autre que celles du directeur ; durée murale ≤ 90 s |
| e6 | `u4_demo_plays_on_the_full_set` (`#[ignore]`, jeu complet) | Comme e5, avec le fichier livré tel quel ; lancé en U4g |

Critère de fin : `ui` et `app` verts ; e5 vert trois fois de suite (exécuté seul).

### U4g. Mesures et clôture

Protocoles au § 6. Sorties : `measurements/u4/README.md`, `fuzz-host-import.{md,csv}`, `import-times.md`, captures,
vidéo (Q2). Le § 10 de ce plan est rempli : écarts, constantes finales du directeur, repli éventuel de la boîte.

Critère de fin :
- barrière complète verte (orchestrateur) ;
- f2 tenu en profil release ;
- e6 vert ;
- vidéo enregistrée avec son empreinte ;
- contrôle à l'écran consigné ;
- passe `reviewer`.

## 5. Parallélisme et ordre

| Vague | Agent A (ui-dev) | Agent B | Barrière |
|---|---|---|---|
| 0 | U4a (`app`, `ui` ; compile l'application) | — | Suite complète |
| 1 | U4b (`i18n`, `navigation` : petits crates) | U4f (physics-dev : `world/tests` seulement) | Suite complète |
| 2 (Q1) | U4c (`app` ; **seul à compiler l'application**) | U4d (`ui` : `panels/scenario.rs`, `notices.rs` ; ne compile que `ui`) | Suite complète, revue courte |
| 3 | U4e (`ui/demo.rs`, `event_form/mod.rs`, `app/tests/u4_demo.rs` ; compile l'application) | — | Suite complète |
| 4 (Q2) | U4g | — | Suite complète, mesures, revue finale |

Il n'y a aucun fichier commun dans une vague, et un seul éditeur d'`i18n` par vague (U4b, puis U4d). Fichiers repris
d'une vague à l'autre :
- `ui/src/demo.rs` : U4a, puis U4e, puis U4g (constantes) ;
- `app/src/product_scenario.rs` : U4a, puis U4c ;
- `ui/src/panels/notices.rs` : U4a (`retired_by`), puis U4d ;
- `keys/ui.rs` et `main.ftl` : U4b, puis U4d.

Mémoire (16 Go) : un seul gros crate par vague (`app` en vagues 0, 2, 3 ; `world` en vague 1, tests seulement). Arrêter
`rust-analyzer`, `CARGO_BUILD_JOBS=6`. Une arborescence de travail par agent, supprimée après la fusion.

## 6. Protocoles de mesure et de preuve

Machine de référence au repos (D18), arbre propre, commit consigné, profil `release`, `PANDORA_MACHINE` posé.

### 6.1 CA-46 : démo jouée sans intervention, vidéo archivée

**Volet T** : e5 (suite par défaut) et e6 (jeu complet, lancé en U4g), sorties citées dans `measurements/u4/README.md`.

**Volet D**, la vidéo :
1. Build : `cargo build --release --locked -p pandora-app --bin pandora`, puis lancement avec la taille de client fixée
   à 1920 × 1080 (`PANDORA_MEASURE_SIZE`, `shell.rs:37`) et l'interface en français.
2. Game Bar :
   - 60 i/s, qualité « élevée », audio coupé ;
   - curseur de la souris non capturé, si le réglage existe (**NON VÉRIFIÉ**).
3. Attendre la vue de lancement (D67), démarrer l'enregistrement (Win + Alt + R), cliquer sur « Scénario », puis
   « Démo : météore sur la Lune ». Ne plus toucher ni la souris ni le clavier jusqu'à 5 s après l'ouverture du rapport.
   Arrêter l'enregistrement.
4. Grille de contrôle, chaque point avec l'horodatage de la vidéo dans le README :
   - (1) progression puis monde du 2026-01-01 ;
   - (2) vol vers la Lune ;
   - (3) apparition : notice et panneau « créé » ;
   - (4) ralentissement et météore visible ;
   - (5) pause à l'impact ;
   - (6) rapport : énergie, TNT, cratère, régime, mentions « estimé, non simulé » ;
   - (7) masse de la Lune « modifiée (événement n) » ;
   - (8) aucune notice d'avertissement de données.
5. Archive (Q2) :
   - nom `ca46-demo-meteor-moon-<commit court>.mp4` ;
   - SHA-256, durée, résolution, taille et commit versionnés ;
   - fichier hors git.
6. Validation par l'owner : consignée comme décision dans `decisions-owner.md`, en U4g si l'owner est disponible,
   sinon en D1. CA-46 reste « en attente D » jusque-là.

Si Game Bar ne capte pas la fenêtre (image noire), voir le § 2.6 : l'orchestrateur demande l'autorisation d'OBS.

### 6.2 CA-72 (volet interface) / ENF-19 : fuzz de 10 min par le chemin de l'hôte

**Pertinence.** Le fuzz de P8 tient CA-72 pour `parse` : 40 et 45 millions d'entrées, 0 panique, maximum 34 ms
(`measurements/p8/README.md`). Il ne couvre ni la construction d'un monde pour une entrée mutée valide, ni l'intégrité
de l'état d'un hôte vivant après un refus, ni le blocage de la présentation. Ces trois points sont ceux de CA-72 vus
depuis l'interface (« 0 blocage > 1 s, état courant intact »). Le passage par une vraie boîte de dialogue n'apporte
rien : elle ne transmet qu'un chemin.

**Montage** (`world/tests/u4_host_import_fuzz.rs`) :
- hôte réel, monde échantillon portant un événement de l'utilisateur, `ScenarioConfig` identique à celle du produit
  (A-35, recopiée en constante de test et comparée à la liste de clés passée) ;
- générateur de P8e (`#[path]`), graine écrite dans la sortie ;
- chaque entrée est écrite dans un fichier temporaire, puis `HostCommand::Import` ; le test attend `Imported` ou
  `Rejected`, puis `Progress(1.0)` si une progression a été annoncée ;
- un fil « présentateur » appelle `latest_into` à 60 Hz et mesure chaque appel ;
- après chaque refus : `state_hash`, `present_tdb_s`, pause, vitesse, condensé du journal et `imported_view` égaux à
  ceux d'avant ;
- après chaque acceptation : le monde de référence est réimporté, pour que la suite reparte du même état ;
- chaque clé de refus doit appartenir à `i18n::keys::ALL`.

**Critères** (CA-72, ENF-19) :
- 0 `Fatal` ni panique ;
- 0 refus qui modifie l'état ;
- attente maximale du présentateur ≤ 1 s ;
- aucune entrée unique de plus de 10 s : chien de garde, entrée écrite dans `measurements/u4/fuzz-failure-*` ;
- 100 % des clés connues.

**Commande** : `PANDORA_FUZZ_SEED=3 PANDORA_FUZZ_SECONDS=600 cargo nextest run -p pandora-world --release --locked
--run-ignored ignored-only -E 'test(u4_host_import_fuzz_ten_minutes)' --no-capture`.

**Sorties** : `measurements/u4/fuzz-host-import.{md,csv}` (entrées par minute, acceptées, refusées par clé, attente
maximale du présentateur, durée maximale d'un import).

Débit attendu : quelques milliers d'entrées en 10 min, faute d'ordre de grandeur mesuré. La construction d'un monde
échantillon domine ; c'est la profondeur qui compte ici, pas le volume.

Complément interface : le test d4 (toutes les clés, arguments hostiles) vérifie que l'affichage d'un refus ne peut ni
paniquer ni déborder.

### 6.3 Contrôle à l'écran (`measurements/u4/README.md`, captures)

1. « Enregistrer… » : boîte Windows au premier plan, dossier `user/scenarios/`, nom proposé ; saisir `essai`, vérifier
   que le fichier créé s'appelle `essai.pandora.json`. Réenregistrer : vérifier la demande d'écrasement (E8). Pendant
   que la boîte est ouverte, l'image continue d'être rendue et la fenêtre principale ne prend aucun clic.
2. Modifier la masse de la Terre, déplacer la caméra, enregistrer, faire un saut confirmé, puis charger : même date,
   même badge « modifié », même cadrage.
3. « Enregistrer… » dans `data/` : refus traduit, aucun fichier écrit.
4. Charger un fichier tronqué, puis un fichier de 6 Mo, puis un fichier de version 99 : notice traduite, avec la ligne
   de détail si elle existe ; la simulation, la caméra et la sélection ne bougent pas.
5. Avec un événement non enregistré : « Charger… » demande confirmation ; « Annuler » ne fait rien.
6. Démo en FR, puis en EN : déroulé du § 2.5 ; interruption par la barre d'espace (pause) à l'étape 2 : le directeur
   s'arrête, le temps reste à l'utilisateur.
7. Fenêtre du rapport et bandeau de notices pendant la démo : noter tout recouvrement (ligne SUIVIS « U3 écran »).

### 6.4 Indicatives

- Durée d'import de la démo, jeu complet : de `PlayDemo` à `Imported`. Attendu de l'ordre du démarrage (1,43 s, R3e).
  **NON VÉRIFIÉ.**
- Durée d'enregistrement : de `SaveScenario` validé à `Exported`.
- Reprise d'un fichier de 100 ans (ligne SUIVIS « Revue P8 », ordre de grandeur 30 s **NON VÉRIFIÉ**) : de
  l'envoi à `Imported`, avec la courbe de `Progress`.

Ces trois mesures vont dans `measurements/u4/import-times.md`. Elles servent de base à une future commande
d'arrêt du chargement (hors lot).

## 7. Couverture

| Exigence | Critère | Preuve d'U4 |
|---|---|---|
| EF-30 | Joué sans intervention : lancement, apparition, impact, bilan ; vidéo | e1, e5, e6 ; vidéo § 6.1 |
| EF-31 | Export, puis import, puis même état (même machine, même binaire) | c1 (depuis l'interface) ; P8 pour le volet CLI |
| EF-32 | Invalide, version inconnue ou > 5 Mo : refus avec message, état intact | c2, d4, f1, f2, § 6.3 point 4 |
| ENF-19 | Malformé, géant, NaN : refus propre (fuzz) | f2 (10 min), P8e |
| EF-33 | FR / EN | b1, b3, d1, d5 |
| EF-44 | « créé », « modifié (événement n) » pendant la démo | e5, vidéo points 3 et 7 |
| CA-46 | Démo + vidéo + test | e5, e6, § 6.1 ; validation par l'owner (U4g ou D1) |
| CA-72 (UI) | Fuzz ≥ 10 min, 0 plantage, 0 blocage > 1 s, état intact | § 6.2 |

## 8. Risques et points de revue

| Risque | Effet | Parade |
|---|---|---|
| Game Bar ne capte pas une fenêtre Vulkan (**NON VÉRIFIÉ**) | Pas de vidéo | Essai dès le début d'U4g ; repli OBS avec l'accord de l'owner (D29) |
| Boîte `rfd` asynchrone entre deux fils : focus, boîte derrière la fenêtre, fenêtre principale non désactivée (**NON VÉRIFIÉ**) | Comportement déroutant | Repli synchrone (§ 2.1), décidé à l'écran, consigné au § 10 |
| Extension par défaut et demande d'écrasement de `IFileSaveDialog` (E8, **NON VÉRIFIÉ**) | Écrasement silencieux de `foo.pandora.json` | Normalisation et confirmation (§ 2.1), point 1 du § 6.3 |
| Jeu complet absent (hors git, ADR-0019) | Démo refusée | Message traduit (b1) ; `make_portable.py` exige le jeu ; e5 utilise l'échantillon |
| `data/` modifié sans mise à jour des `data_digests` du fichier de démo | Avertissement visible dans la vidéo ; `p8f_demo_file_roundtrips_on_the_sample` échoue | Règle STATUS ; point 8 de la grille du § 6.1 |
| Marqueur d'un objet créé de 10 m peu visible pendant l'approche (**NON VÉRIFIÉ**) | Apparition peu lisible | Sélection de l'objet à l'étape 3 (panneau) ; constantes réglées en U4g |
| État d'interface périmé après chargement (surveillances, sélection, confirmations) | Pause intempestive, mauvais lien | A-37, c2, e4 ; `retired_by` (a4) |
| Chargement long (100 ans, environ 30 s) sans arrêt possible | Attente | Barre de progression ; mesure § 6.4 ; arrêt hors lot |
| Charge : 3,05 j contre 1 j en spec | Glissement | Écart expliqué au § 4 ; Q1 = C retire 0,2 j |

Points de revue demandés au `reviewer` :
- état intact côté interface (c2) ;
- aucune écriture hors de `user/` ;
- arguments non fiables affichés sans risque (d4) ;
- directeur sans dépendance à l'horloge murale, hormis la garde d'arrivée ;
- débordement du diff par rapport au § 4.

## 9. Documents à aligner après le lot

- `contrat-api-e1.1.md`, révision 7 : A-28 à A-37.
- `workspace-e1.1.md`, révision 5 : W-9 à W-11, renvois du § 3.
- `catalogue-reutilisation.md` : ligne `rfd` (version, licence, date du relevé, rôle ; Q0, outillage de l'interface),
  si Q1 = A.
- `sequences.md` : séquence « Enregistrer / Charger » (`ui`, `app::product_scenario`, boîte, hôte, `Imported` ou
  `Rejected`, vue).
- `docs/SUIVIS.md` : lignes absorbées retirées (§ 1), lignes nouvelles du § 10.
- `STATUS.md` ; ADR-0014 : note « chemin de l'interface livré en U4 » ; README des ADR si besoin.
- Spec 003 : aucune modification. CA-46 garde « U4, D1 ».

## 10. Écarts à la livraison

_À remplir en U4g : écarts au plan, constantes finales du directeur, choix synchrone ou asynchrone de la boîte, mesures
indicatives, suivis nouveaux._
