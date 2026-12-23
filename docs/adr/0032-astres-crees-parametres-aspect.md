# ADR-0032 : Astres créés : paramètres, valeurs liées, orbite, aspect et compatibilité (E2.1)

- Statut : Accepté (2026-12-23, D157)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, astrophysicist, render-dev, ui-dev
- Portée : met en œuvre D149, D154 et D155. Précise ADR-0011 (indice de rendu), ADR-0012 (usage de `Speculative` et
  `Generated`) et ADR-0027 (journal d'une partie). Aucun ADR n'est remplacé.

## Contexte
E2.1 crée des étoiles et des planètes par une liste fermée de paramètres (D154), les place par formulaire (D155) et leur
donne une surface générée (D149, lot détachable). Une partie d'E1.2 doit rester lisible.

Lu dans le code (`a34de98`) :

| Constat | Où |
|---|---|
| La clé d'aspect est le **nom** en minuscules : une planète créée « Earth » prend la texture de la Terre | `crates/content/src/categories/mod.rs:49`, test `:144` |
| Elle prend aussi son atmosphère ; « Saturn » prend les anneaux ; « Sun » brille et sort des ombres | `render/src/atmosphere/mod.rs:90`, `rings/mod.rs:170`, `planet/mod.rs:644`, `shadows/mod.rs:112` |
| Les corps réels ont un `horizons_id`, les corps créés n'en ont pas | `crates/data/src/initial.rs` (`object`), `spawn.rs` (`build_object`) |
| `spawn-body` v1 : masse, rayon, position ou tir visé ; L et T calculées pour une étoile ; champs inconnus refusés | `crates/content/src/events/spawn.rs:97`, `:115` |
| **Une partie est refusée si un événement de son journal n'a pas la version courante du schéma** ; seul le scénario migre | `crates/world/src/world_save.rs:428` ; `crates/scenario/src/events_check.rs:42` |
| Les grandeurs d'un objet sont une table ouverte : une clé de plus ne change pas le format | `crates/model/src/object.rs`, `category.rs` (`validate_against_specs`) |
| `Provenance::Generated { generator, version, seed }` existe, inutilisée par le produit | `crates/model/src/provenance.rs` |
| `modify-body` n'accepte que masse, rayon et GM | `crates/content/src/bounds.rs`, `check_property` |
| Un corps créé a l'orientation identité et ne tourne pas ; la règle est aussi écrite dans la doc physique | `crates/world/src/orientation.rs:9` ; `docs/physics/orientation-corps.md` § 1 règle 5 et § 7 |
| La conversion éléments ↔ état existe, orbites liées seulement (`0 ≤ e < 1`) | `crates/sim/src/kepler.rs:228` |

## Options considérées
Événement de création :

| Option | Pour | Contre |
|---|---|---|
| A. `spawn-body` en v2, avec migration | Un seul type | Toute partie d'E1.2 qui a créé un corps est refusée, sauf à ajouter la migration au chargement des parties |
| B. Champs facultatifs dans `spawn-body` v1 | Pas de migration | Une même version pour deux contenus ; un type qui mêle météore visé et création complète |
| **C. Nouveau type `create-body` v1 ; `spawn-body` intact** | Parties, scénarios et démo inchangés ; E1.2 lisible sans migration | Deux types à maintenir ; code commun à partager |

Marque « hors modèle » :

| Option | Pour | Contre |
|---|---|---|
| **A. `Speculative { model, reason }`, motif propre** | Existe, sérialisée, a déjà un badge | Badge partagé avec « hors domaine » (D27) ; le motif fait la différence |
| B. Nouvelle variante `Override` | Sens exact, badge propre | Change le noyau, l'interface et tous les `match` |
| C. `Created` | Rien à écrire | La marque exigée par D154 disparaît |

Aspect :

| Option | Pour | Contre |
|---|---|---|
| A. Interdire les noms réels | Une ligne | Limite l'utilisateur ; le lien nom-aspect demeure |
| B. Champ `appearance` dans `Object` | Explicite | Change le format de l'objet pour une donnée que les grandeurs portent déjà |
| **C. Aspect réel par `horizons_id`, aspect créé par une grandeur `Generated`** | Aucun champ nouveau ; graine et version déjà dans la provenance | L'indice de rendu gagne une variante |

## Décision
**Un nouvel événement `create-body`, des grandeurs ordinaires au magasin, un aspect qui ne dépend jamais du nom.**

1. **Liste fermée (D154).**

   | Astre | Saisi | Calculé par défaut, déverrouillable | Toujours calculé |
   |---|---|---|---|
   | Planète | masse, composition (fractions de glace et de gaz, le reste en roche), orbite ou position | rayon, albédo, période de rotation, inclinaison | GM, température d'équilibre |
   | Étoile | masse, orbite ou position | rayon, température, période de rotation | GM, luminosité (Stefan-Boltzmann) |

   Lois, valeurs par défaut, bornes et sources : astrophysicist. Une étoile garde Eker et al. 2018. Une clé hors liste est
   refusée. Atmosphère, anneaux et champ magnétique : étape 4.
2. **Valeurs liées.** La charge utile ne porte une valeur liée que si elle est déverrouillée. Absente : la loi la calcule à
   `apply`, provenance `Derived`. Présente : valeur saisie, `Speculative` avec le motif « valeur fixée par vous, hors
   modèle ». Après une modification ultérieure, c'est la `rule` de `Modified` (ADR-0024). Une valeur calculée depuis
   une entrée hors modèle reste `Derived`, et le panneau remonte ses entrées pour le signaler. La température
   d'équilibre varie avec l'orbite : elle est calculée à la lecture, jamais stockée.
3. **Trajectoire.** `barycentric` et `relative` comme aujourd'hui, plus `orbital { center, elements }`. `center` est un
   corps ou une **paire** (barycentre de deux corps, à `t_e`). `mu` = GM du centre + GM du corps créé. Conversion à `apply`
   par `sim::kepler`. Orbites liées ; les autres se saisissent par position et vitesse. Le plan de référence est écrit
   dans la charge utile ; son choix par défaut revient à l'astrophysicist. L'aperçu utilise **la même fonction** que
   `apply`, avec la mention de D155.
4. **Aspect.** La clé des corps réels dérive de `horizons_id`, avec les clés de texture actuelles. Sans
   `horizons_id`, aucune texture, atmosphère ni anneaux d'un corps réel. `RenderHint` (déjà `non_exhaustive`) gagne une
   variante « surface générée ». Avant le lot des surfaces, ou s'il est reporté : teinte unie selon composition et albédo.
5. **Surface générée (lot détachable).** Grandeur `surface`, `Generated { generator, version, seed }`. Le générateur est une
   fonction pure de (version, graine, composition, albédo, température figée à la création). La graine est dans la charge
   utile. Une version livrée reste disponible : changer l'algorithme crée une version, et les astres existants gardent la
   leur. Seules graine et version sont sauvegardées, jamais les pixels. L'image est identique sur la même machine ; entre
   GPU, elle n'est pas garantie au bit près. Badge « généré ».
6. **Orientation.** Période de rotation et pôle (ascension droite, déclinaison) sont au magasin. Le pôle est calculé une fois,
   à `t_e`, depuis l'inclinaison par rapport au plan de l'orbite ; sans orbite, au plan de référence. Orientation = fonction
   pure de (grandeurs, `t`), calculée par `IauPole`. Sans ces grandeurs (créé en E1.2) : identité, comme aujourd'hui.
7. **Compatibilité.** `SAVE_VERSION` et la version du scénario restent à **2**, sans migration : nouveau type d'événement,
   nouvelles clés de grandeurs, aucune section binaire touchée. `spawn-body` v1 reste lu et sert encore aux météores,
   astéroïdes et tirs visés. Contrepartie : E1.2 refuse une partie d'E2.1 qui contient `create-body`, par « type
   inconnu » et non « version trop récente ».
   **Règle pour la suite** : tant que `world_save.rs:428` refuse les anciennes versions, aucun type d'événement livré ne
   change de `schema_version` sans ajouter la migration au chargement des parties.
8. **Futur modeleur.** Il pourra ajouter des grandeurs, une version de générateur ou un nouveau type d'événement. Rien
   d'autre n'est réservé ni spécifié ici.

## Conséquences
- **Plus facile** : on nomme un astre comme on veut ; panneau, badges, annulation et sauvegarde fonctionnent sans code
  propre aux nouvelles grandeurs ; le lot des surfaces se détache sans défaire le reste.
- **Plus difficile** : deux événements de création ; `modify-body` doit accepter les nouvelles clés et recalculer les valeurs
  liées sans écraser une valeur déverrouillée.
- **Changement visible** : dans une partie d'E1.2, un corps créé et nommé « Earth » perd la texture de la Terre. C'est la
  correction voulue.
- **À aligner** : `orientation-corps.md` § 1 et § 7 impose l'identité à tout corps créé ; le point 6 la contredit.
  L'astrophysicist doit réviser ce texte avant le code.
- **Risque de coût** : un corps massif placé en orbite proche de Jupiter, Saturne, Uranus, Neptune ou Pluton est une
  intrusion, qui dissout leur système de lunes (ADR-0029 § 4) et multiplie le coût du calcul massif. Le formulaire
  l'annonce avant validation, comme D151 le demande pour les orbites serrées.
- **Risque** : une surface générée trop lente à la création dépasserait 0,5 s (D151) ; elle se calcule alors en fond, sur
  la teinte unie. Durée **NON VÉRIFIÉE**.

## Vérification
| Preuve | Attendu |
|---|---|
| Parties et scénarios d'E1.2 avec corps créés | Chargés sans migration, même hachage à la même date |
| Planètes créées « Earth », « Saturn », « Sun », « test:cube:x » | Ni texture, ni atmosphère, ni anneaux, ni émission, ni cube |
| Orbite autour d'un corps, puis d'une paire | Éléments relus à `t_e` égaux à la saisie, dans la tolérance fixée |
| Valeur déverrouillée, enregistrée, rechargée, annulée | Marque « hors modèle » conservée, puis valeur d'avant rétablie |
| Même graine et même version, deux exécutions | Même surface sur la même machine |
| Création, retour arrière, rejeu, 1 et 6 fils | Hachages égaux |

## Amendement 1 (2026-12-23, D162)
Précise le point 2. Une valeur déverrouillée porte `Speculative`, motif « hors modèle », seulement si une loi la prédit : rayon d'un astre,
température d'une étoile. L'albédo, la période de rotation et l'inclinaison, qu'aucune loi ne prédit, portent `Created` avec l'événement et
s'affichent « choisi par vous ». Tout le reste du point 2 est inchangé : valeur par défaut, recalcul, reverrouillage.

## Amendement 2 (2026-12-23, livraison du lot 1b-2)
Précise les points 1, 2 et 7, sans changer la décision.
- **GM** : provenance `Created`, comme pour `spawn-body`. La masse saisie n'est pas au magasin, un `Derived` n'aurait aucune entrée consultable.
- **`modify-body` reste en version 1** : il gagne trois champs facultatifs, `lock`, `orbit` et `tilt`, omis quand ils sont vides. Les parties
  d'E1.2 se lisent et se rejouent sans migration ; E1.2 refuse une partie qui les emploie.
- **Astre créé** : reconnu par l'absence de `horizons_id` et la présence de `rotation_period`. Une étoile ou une planète posée par `spawn-body`
  garde les seuls paramètres d'EF-16 : elle n'a ni composition ni rotation enregistrées, et les inventer changerait la partie.
- **Dissolution d'un système de lunes** : annoncée avant validation par le critère même du monde (`first_break`), y compris quand la saisie
  modifie la planète ou une lune.

## Amendement 3 (2026-12-23, livraison du lot 4)
Précise le point sur l'aspect, sans changer la décision.
- **La surface est la grandeur `surface`** : valeur = température figée à la création (K), provenance `Generated` (générateur
  `pandora-surface`, version, graine). La graine est le champ facultatif `surface_seed` de `create-body`. Une partie
  enregistrée sans surface se charge à l'identique ; rejouer un `create-body` sans graine (retour avant la création) lui donne une surface,
  ce qui change l'aspect et le hachage. Seules des parties de développement des lots 1 à 3, jamais livrées, sont concernées.
- **L'albédo n'entre pas dans le générateur** : la carte est un motif relatif de moyenne 1, mis à l'échelle à l'affichage. Changer
  l'albédo ne redessine pas la planète.
- **Version de générateur inconnue** : teinte unie, avec un message au journal.
- **Finesse et mémoire** : projection en cube, faces de 128 à 2 048 texels selon le diamètre apparent, 384 Mio au plus
  (`docs/architecture/budget-performance.md`).
