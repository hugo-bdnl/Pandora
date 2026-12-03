# ADR-0027 : Partie instantanée : état complet du monde à l'instant de la sauvegarde, reprise bit-identique (EF-31b, D82)

- Statut : Accepté (orchestrateur, 2026-11-15 ; conséquences directes de D82 à D85 : limite propre de 32 Mo pour les parties, la limite de 5 Mo d’EF-32 restant celle des scénarios ; pas de retour arrière avant la date de sauvegarde ; partie de démo générée au packaging)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, qa-engineer, ui-dev
- Portée : complète ADR-0014, dont le scénario rejouable reste inchangé. S'appuie sur ADR-0015 et ADR-0021 (snapshots,
  journal), ADR-0019 (jeu de masses-tests sans repli), ADR-0012, ADR-0020 et ADR-0024 (provenance). Précise ADR-0021
  règle 5 : refus explicite d'annuler un événement historique.

## Contexte
D82 garde le scénario rejouable (ADR-0014) et ajoute une **partie instantanée**. Le fichier contient l'univers tel qu'il
est à l'instant de la sauvegarde. Le chargement est immédiat, sans rejeu. Les événements passés restent visibles mais ne
sont plus annulables. D83 : la démo EF-30 charge une partie. Exigence proposée : EF-31b (plan-u4.md § 0.2).

Constats sur le code (branche `feat/e1.1-suite`, `fa40501`) :
- **Capture.** `World::capture()` (`time_travel.rs`) prend un `WorldSnapshot` à l'instant du monde. Il contient l'instant,
  le curseur `applied`, le magasin, `locals`, les régions et un snapshot par propagateur. La propriété « restaurer puis
  avancer = avancer sans interruption » est testée par hachage D7 (ADR-0015 § 1). Le snapshot ne porte ni le journal, ni
  les statuts, ni `creations`, ni les compteurs (ADR-0021 règles 1 et 7).
- **Instanciation.** P5d fournit `PropagatorSnapshot::instantiate` : un propagateur neuf, construit depuis le snapshot,
  sans valeur par défaut. `NBodySnapshot` porte l'état de reprise IAS15 du massif, l'état des masses-tests, `StepParams`,
  le champ, les forces, le gabarit, la configuration de l'intégrateur, `shared_level_max`, `retained_spans` et les entrées
  de Roche. `World::from_parts` assemble un monde à un instant, qui devient son ancre, et en contrôle la cohérence.
- **Saut.** `Jump` reconstruit le monde depuis `data/` par `test_mass_index`, avec le constructeur unique (ADR-0020, P5d).
- **Aucune sérialisation de ces états n'existe.** `pandora-sim` ne dépend pas de `serde`.
- **Taille.** `ParticleState` compte environ 59 f64 : x, v, leurs résidus, `b` (21), `b − e` (21), deux pas et les
  propriétés. Cela fait environ 470 o par masse-test, soit environ 4,7 Mo pour 10⁴ en binaire, et environ 13 Mo en JSON
  décimal (environ 22 caractères par f64). Le magasin de 10⁴ objets pèse environ 3 Mo en JSON (environ 300 o par objet).
  Ces deux chiffres sont **NON VÉRIFIÉS**. La limite de 5 Mo d'EF-32 n'est donc pas tenable avec l'état exact.
- **Hôte.** Le monde court devant la date présentée, de min(vitesse × 0,25 s, 32 j) au plus (`host.rs`, `MAX_LEAD_S`).
  L'anneau de polynômes n'est pas sauvegardé (ADR-0015 § 1).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. État de reprise complet (le snapshot de P4, sérialisé)** | Continuation bit-identique ; réutilise `restore`, `instantiate` et `from_parts`, déjà testés | Environ 8 Mo ; codecs à écrire dans `sim` et `world` | ADR-0015 § 1 ; `nbody_snapshot.rs` |
| B. État réduit (x, v, propriétés), prédicteurs remis à zéro | Environ 1 Mo, sous 5 Mo | Les pas diffèrent dès le premier ; continuation seulement à une tolérance qu'aucune mesure ne fixe ; enregistrer → charger → enregistrer non idempotent | `particle.rs` (`reset_predictor`) |
| C. Scénario et rejeu (ADR-0014) | Existe | Contraire à D82 : rejeu de 33 s au pire (ADR-0021) | ADR-0021 § Chiffrage |

| Encodage | Pour | Contre |
|---|---|---|
| a. Tout en JSON (`float_roundtrip`) | Un seul outil, lisible | Environ 16 Mo ; `serde` dans `sim` ; analyse plus lente (**NON VÉRIFIÉ**) |
| **b. Conteneur : en-tête JSON strict, puis sections binaires (f64 LE) avec SHA-256 ; codecs explicites dans le crate qui possède chaque type** | Précédent ADR-0019 (`.bin` f64 LE) ; environ 8 Mo ; pas de `serde` dans `sim` ; disposition figée par version | Environ 300 lignes de codec (**NON VÉRIFIÉ**) |
| c. b, puis deflate (`miniz_oxide`, déjà dans `Cargo.lock`) | Peut-être sous 5 Mo | Taux sur des f64 **NON VÉRIFIÉ** ; garde contre les bombes de décompression ; ajoutable en v2 sans casser v1 |
| d. `postcard` ou `bincode` | Compact | Dépendance de plus ; format lié aux structures internes |

## Décision
**Option A, encodage b.** Une partie est un snapshot du monde pris à la date présentée. Il est complété par ce que le
monde garde hors snapshot, puis restauré dans un monde neuf.

1. **Fichier.** `*.pandora-save`, rangé dans `user/saves/`. Structure :
   - en-tête fixe : 8 o `PNDRSAVE`, `u32` LE pour la version du conteneur, `u32` LE pour la longueur `H` de l'en-tête ;
   - `H` octets de JSON UTF-8 ;
   - les sections binaires, dans l'ordre de l'en-tête, sans trou ni octet de reste.
2. **En-tête** (`pandora_scenario::save::SaveHeader`, `deny_unknown_fields`) :
   - `format = "pandora-save"`, `version` ;
   - `app_version` et `build_id` (vide : fichier non lié à un build) ;
   - `present_tdb_s`, l'instant de l'état ;
   - `origin { t0_tdb_s, regions }` : ancre rejouable, qui permet l'export en scénario (point 10) ;
   - `data_digests` et `test_mass_set` ;
   - `settings` (1PN, vitesse, pause) et `view` (`ViewState`, optionnelle) ;
   - `grid_epoch_tdb_s`, `applied` et les compteurs `next_event_id`, `next_seq`, `next_runtime_object_id`,
     `next_simulation_seq` ;
   - les régions, les `locals` de chaque région, et le magasin (`Vec<Object>`, provenances comprises) ;
   - le journal complet : événements de l'utilisateur passés et futurs, événements de simulation de clé ≤ `applied` ;
   - les statuts (`Skipped` et motif) et `creations` ;
   - `sections : [{ region, codec, codec_version, len, sha256 }]`.

   L'en-tête ne contient aucune heure murale : enregistrer → charger → enregistrer produit le même fichier, octet pour
   octet.
3. **Sections.** Une section par région : le `PropagatorSnapshot` encodé par le crate qui possède chaque type.
   - `sim` encode `Ias15Snapshot`, `TestMassSnapshot` (`ParticleState` complet, `t_g`, instant commun, `dt_max`, ε,
     événements de bloc, examens armés), `StepParams`, `TestMassField`, `ForceModel` et `Ias15Config`.
   - `world` encode `NBodySnapshot`, ainsi que les snapshots analytique et figé.
   - Règles d'écriture : les f64 en bits LE (`to_le_bytes`), les entiers en `u64` LE, les booléens en `u8` 0 ou 1.
   - Aucune valeur par défaut : un champ manquant est un refus.
4. **Enregistrer, sans toucher au monde vivant.** L'hôte procède ainsi :
   - Sous le verrou, il clone, par `Arc`, le snapshot `S` le plus récent d'instant ≤ `t_p`, la date présentée. Si le
     monde est exactement à `t_p`, `S` est une capture du monde vivant. Il clone aussi le journal, les statuts,
     `creations` et les compteurs.
   - Hors du verrou, il construit un monde temporaire depuis `S`, par le chemin du chargement (point 6). Il l'avance
     jusqu'à `t_p` : moins d'environ 1 s de calcul avec la cadence d'ADR-0015, au pire depuis l'ancre, avec `Progress`.
   - Il capture ce monde, l'encode, puis écrit le fichier de manière atomique (fichier temporaire, puis renommage).
   - Les événements de simulation de clé > `applied` sont retirés (ADR-0021 règle 8).
   - Si l'hôte est arrêté sur une erreur `Fatal`, l'enregistrement est refusé.
5. **Reprise garantie.** On note L le monde chargé à `t_p` et W la simulation non interrompue. Pour toute suite identique
   de commandes ultérieures, hachage D7(L, t) = hachage D7(W, t) pour tout t ≥ `t_p`. La garantie vaut pour le même
   binaire, quel que soit le nombre de fils (ENF-08). Elle repose sur quatre points :
   - (i) les bits restaurés sont exacts ;
   - (ii) restaurer puis avancer donne la même suite (ADR-0015 § 1, `instantiate` de P5d) : le massif repart du début du
     pas qui contient `t_p`, les masses-tests de l'état commun du bloc avec ses événements ;
   - (iii) les compteurs sont restaurés, donc les `EventId`, `seq` et `ObjectId` suivants sont les mêmes ;
   - (iv) ni l'anneau de polynômes ni le cache de snapshots ne sont de l'état (ADR-0015 § 2).

   Pour le même binaire, **aucune tolérance** : le bit-identique est tenable et exigé. Avec un autre build, l'état est
   restauré au bit près, mais la suite n'est pas garantie : avertissement `OtherBuild` (ADR-0014 point 3). Aucune
   tolérance chiffrée n'est promise, comme pour EF-31.
6. **Charger** (sur le fil de l'hôte, monde neuf, échange seulement en cas de réussite, comme P8d) :
   - lecture bornée, conteneur, en-tête, contrôles du point 7 ;
   - décodage des sections, `instantiate` par région, `World::from_parts` à `t_p` (l'ancre devient `t_p`) ;
   - pose du journal, des statuts, des compteurs, de l'origine, de `grid_epoch_tdb_s` et des empreintes ;
   - horloge à `t_p`, avec la vitesse et la pause du fichier.

   Le jeu de masses-tests nommé est chargé sans repli (ADR-0019 point 5) : `Jump` en a besoin. Une empreinte différente
   produit un avertissement. Aucun rejeu depuis l'origine.
7. **Validation** (ENF-19 ; l'état courant reste intact en cas de refus). Chaque contrôle qui échoue refuse le fichier
   avec une clé `save-*` ou `world-save-*` :
   - taille ≤ `MAX_SAVE_BYTES` = 32 × 10⁶ o, lue par `take(MAX + 1)` ; en-tête ≤ 16 × 10⁶ o ;
   - signature et versions : une version supérieure est refusée, une version inférieure passe par les migrations
     successives ; une migration qui ne peut pas produire un état exact refuse avec `save-state-obsolete` ;
   - `serde` strict, nombres finis, dates dans la plage et `origin.t0_tdb_s` ≤ `t_p` ;
   - somme des longueurs exacte, SHA-256 de chaque section, codec et version de codec connus ;
   - identifiants uniques ; magasin valide pour le registre ; chaque objet dans exactement un `locals`, et
     réciproquement ; chaque compteur supérieur à tous les identifiants présents ;
   - journal : types connus, charges utiles validées par leur type, `MessageKey` connues ; événements de simulation de
     clé ≤ `applied` seulement ; statuts et `creations` qui renvoient à des événements traités ;
   - provenance complète (`is_complete`) ; `Modified` et `Created` qui citent un événement du journal ;
   - sections : effectifs égaux à `locals`, valeurs finies, indicateurs 0 ou 1 ;
   - puis les contrôles d'`instantiate` et de `from_parts`.
8. **Taille.** Environ 8 Mo attendus avec 10⁴ masses-tests : environ 4,7 Mo de sections et environ 3 Mo de magasin
   (**NON VÉRIFIÉ**, mesuré en U4). La limite propre est de **32 Mo**, et non les 5 Mo d'EF-32 : les coefficients `b` et
   `b − e`, nécessaires à l'exactitude, pèsent déjà 3,4 Mo à eux seuls. Pire cas : un journal plein (≤ 5 Mo, borne
   d'ADR-0014) et 10⁴ objets créés (environ 0,8 ko chacun, objet et particule), soit environ 21 Mo, plus une marge de 1,5.
   Une compression (encodage c) n'est ajoutée en v2 que si la taille mesurée dépasse 16 Mo.
9. **Provenance.** Elle est restaurée telle quelle : provenances, valeurs d'origine des `Modified`, entrées
   `SourceState`. Un fichier est un transport, pas une source : il n'existe aucune provenance « restauré ». Sinon,
   l'origine réelle serait masquée, et les badges d'EF-44 que D82 garde visibles disparaîtraient. Un fichier modifié à la
   main n'est détecté que par les contrôles de cohérence. Les SHA-256 détectent la corruption, pas l'intention, comme pour
   les scénarios.
10. **Historique.**
    - Est historique tout événement de clé ≤ `applied` de l'ancre chargée. Il reste visible : journal, statuts, badges
      d'EF-44.
    - `Cancel` d'un événement historique est refusé avec `world-event-historical`. Aucun snapshot ne le précède, donc la
      règle 5 d'ADR-0021 ne pourrait que reconstruire en vain ; le refus devient explicite.
    - Les événements planifiés (clé > `applied`) restent annulables, et les nouveaux se créent en direct.
    - `EventsView` expose la borne `history_until`.
    - `Rewind` ne descend pas sous `t_p`, qui est l'ancre.
    - `Jump` vide tout, avec la confirmation de D57.
    - « Exporter le scénario » reste possible : `to_scenario` prend `origin` au lieu de l'ancre et y joint le journal de
      l'utilisateur. Réimporté, ce scénario rejoue depuis l'origine, et les événements redeviennent annulables (mode
      scénario de D82).
11. **Démo (D83).** `data/saves/demo-meteor-moon.pandora-save` est produit par `pandora-sim-cli game demo` sur le jeu
    complet, avec `build_id` vide et `view: null`. Comme le jeu complet, il est hors de git (ADR-0019) et généré par
    `tools/package/make_portable.py`. Les tests génèrent la variante sur l'échantillon dans un dossier temporaire.

## Conséquences
- **Plus facile :**
  - chargement immédiat, environ 8 Mo lus au lieu de 33 s de rejeu ;
  - un seul chemin de construction pour l'enregistrement et le chargement, si bien que chaque enregistrement exerce
    aussi le chargement ;
  - le scénario reste exportable depuis une partie.
- **Plus difficile :**
  - tout champ ajouté à un état de reprise exige un codec et une migration. Les tests de reprise (U4j) le font échouer
    tant que ce n'est pas fait ;
  - une partie ne se recharge pas sous une autre disposition d'état sans migration.
- **Risques suivis :**
  - taille réelle (mesurée en U4g) ;
  - durée du chargement (critère EF-31b, mesuré en U4g) ;
  - enregistrement long si le cache a été vidé (repli sur l'ancre, `Progress`) ;
  - fuzz du conteneur et du chargement par l'hôte, 10 min (CA-72).
- **Documents à aligner après acceptation**, par leurs propriétaires :
  - `exigences.md` (EF-31b, EF-30) et la spec 003 (product-owner) ;
  - `contrat-api-e1.1.md` (A-38 à A-45 de plan-u4.md) et `workspace-e1.1.md` (W-12 à W-14) ;
  - ADR-0014 : une note « voir ADR-0027 ».

## Amendement (2026-11-23, ADR-0029, D109)

Changement de version seulement ([ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) point 6) : nouvelle version du conteneur `pandora-save` et nouvelle `codec_version` de la section `NBodySnapshot` (sous-systèmes). Décision D108 : l'étape de migration « E1.1 → E1.2 » refuse toujours (point 7, cas « une migration qui ne peut pas produire un état exact »), avec la clé dédiée `save-pre-moons` (« fichier antérieur aux lunes »), état courant intact. La démo du météore est régénérée.

## Amendement (2026-12-03, lot 1g d'E1.2) : conteneur v2, codec `nbody-ias15` v2, champ zonal stocké, budget de rejeu

Le statut de l'ADR est inchangé. Implémentation : `fa949b6` (versions), `730209e` (codecs), `5fad80f` (budget),
`69eddf1` et `090328a` (fuzz).

**Versions et refus (points 2 et 7).**
- Le conteneur `pandora-save` passe en **version 2**. La version 1 (E1.1) est refusée par `save-pre-moons` (argument
  `version`), contrôle joué sur l'en-tête fixe, **avant la lecture de l'en-tête JSON**, dont les champs ont pu changer.
- **Règle des versions de codec**, que le point 7 ne tranchait pas : toute paire (codec, `codec_version`) absente de
  `KNOWN_CODECS` est refusée par `save-section` (`what = codec`). **Aucune migration de codec** : une nouvelle version de
  codec n'existe qu'avec une nouvelle version du conteneur, dont l'étape de migration décide. La v1 de `nbody-ias15`
  (E1.1 et lots 1a à 1f) n'est pas lue.

**Codec `nbody-ias15` v2** (`crates/world/src/region/nbody_codec.rs`, en-tête). Plus aucune section facultative : chaque
champ est écrit à chaque fois, une section tronquée ou allongée est refusée.
- Présence du champ zonal, puis présence des sous-systèmes : deux booléens (`u8` 0 ou 1, point 3).
- Rangs d'origine des membres : écrits pour **tous** les systèmes vivants, identité comprise.
- Primaire d'une entrée de Roche : un indice local typé (étiquette puis indice, comme les `locals`). Le bit 62 n'existe
  plus ; une masse-test primaire (R-1) est refusée.
- Hachage D7 inchangé : il ne prend les rangs que système par système, et seulement hors identité. Le codec écrit tout,
  donc la lecture rend les mêmes rangs et le même hachage (tests `e12_1g_game_formats`, `nbody_codec_v2_tests`).

**Codec `zonal-field` v1** (`crates/sim/src/forces_zonal/codec.rs`), encodé dans la section `nbody-ias15` (il n'a pas
d'entrée propre dans `sections`). Le champ zonal **courant** est stocké et relu au bit près : J2 et J4 courants et leurs
écarts, `R_ref`, GM, membres, pôle IAU. Le rayon d'application n'est pas écrit : il est recalculé par la fonction de
construction, au même bit. La recomposition depuis `data/` au chargement (`recompose_zonal`) est supprimée.

**Budget de rejeu (R29) : 25 × 10⁶ unités** (17 × 10⁶ en E1.1), `nbody_replay.rs`.
- Les pas des sous-systèmes sont prélevés sur le budget. Corrige un blocage de plus de 10 s au chargement d'un `eps` de
  sous-système à 10⁻¹⁰⁰.
- Mesures : une partie réelle consomme au plus 1,78 × 10⁶ unités ; le refus d'un fichier hostile prend de 4,8 à 5,9 s
  (poste de test peu chargé), sous la borne de 10 s du chien de garde de U4f.
- Marge sur le pire bloc légitime : 3,0 à 15 corps, 1,6 à 26 corps, environ 1,0 à 36 corps.
- **Compromis retenu par l'orchestrateur** : tenir la borne de 10 s plutôt que la marge de 2,5 d'E1.1. Refusée à tort :
  une partie qui cumule 26 corps au global, un corps ajouté en orbite rasante de la Terre et une sauvegarde en fin de
  bloc de 32 j. Piste pour lever la limite : enregistrer à une frontière de bloc (aucun rejeu).

**Preuves.**
- CA-142 : partie typique (jeu complet, 10 corps ajoutés, une édition, une dissolution) de 7,95 Mo, chargée en 0,12 s
  (limite 32 Mo et 2 s, point 8 et EF-31b (3)).
- CA-143 : fuzz de 600 s par format, 0 violation (`measurements/e12-1g/`). Scénario : 3 283 entrées, attente maximale du
  présentateur 1,6 ms. Partie : 14 071 entrées, attente
  maximale 23 ms ; chargement le plus long 6,72 s (refus hostile par épuisement du
  budget). Le fuzz tourne au profil `test` (`opt-level = 3`, sans LTO), pas en `release`.
