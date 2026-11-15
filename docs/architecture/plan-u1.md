# Plan du lot U1 : caméra produit (orbite et suivi, navigation libre, recherche et vol)

**Statut : livré le 2026-11-13, écarts au § 10** (le § 8 existant porte les risques ; numéro décalé pour ne pas
renuméroter le plan).

_solution-architect, 2026-11-13, état du code `a37a307` (barrière 1293/1293). Exécutant : ui-dev (tous les sous-lots,
deux agents au plus, test d'abord), puis une passe `reviewer`. Aucun ADR nouveau : la précision et les repères
viennent d'ADR-0003 et d'ADR-0010 (règles 2 et 3), les noms FR / EN d'ADR-0016 (point 5). Trois amendements de
texte sont proposés au § 3.3 (contrat d'API et `workspace-e1.1.md`), sans modifier ces documents._

Statut initial : à exécuter. Cinq décisions sont à remonter à l'owner (§ 0). Aucune ne bloque le démarrage : Q1 est
attendue avant la vague 2 (le mode « suivi » est codé en dernier dans U1a, derrière un seul point d'entrée), Q2 et
Q3 avant la vague 3 (branchement dans `app`), Q4 et Q5 avant la vague 4.

## 0. Décisions à remonter à l'owner

Vérifié : ni `docs/adr/` (0001 à 0023) ni `docs/00-cadrage/decisions-owner.md` (D01 à D65) ne fixent ces points.
D17 fixe l'intention (navigation libre, recherche, vol « dézoom, traversée, zoom »), D39 les altitudes minimales, D26
la fluidité ; rien ne décrit les gestes, la vue de départ ni la différence entre « orbite » et « suivi ».

### Q1. Différence entre « orbite » et « suivi » autour d'un corps

Dans les deux modes, la caméra accompagne le corps et garde sa distance (EF-09). La question est ce qui reste
immobile à l'écran quand le temps défile vite (1 an/s).

| Option | Ce que voit l'utilisateur | Compromis |
|---|---|---|
| **A. Orbite = étoiles fixes, suivi = Soleil fixe** (recommandé) | En orbite, le fond d'étoiles ne bouge pas ; à 1 an/s, le Soleil tourne autour de la Terre en une seconde et la face éclairée défile. En suivi, la caméra tourne avec le corps autour du Soleil : la face éclairée reste la même, ce sont les étoiles qui défilent | Deux comportements à expliquer dans l'interface (U2). C'est le choix du parcours de mesure du prototype (« la phase éclairée reste constante à 1 an/s ») |
| B. Un seul comportement (étoiles fixes) sous deux noms | Pas de différence visible entre les deux boutons | Plus simple, mais le bouton « suivi » ne sert à rien ; à 1 an/s la face éclairée d'un corps suivi tourne de 6° par image |

**Recommandation : A.** À l'arrivée d'un vol, la caméra passe en suivi (EF-10b « puis suivi »), donc l'objet garde
sa face éclairée tournée vers l'utilisateur même à grande vitesse du temps. Coût : un champ de plus dans le contrat
(A-1, § 3.3), 0,1 j.

### Q2. Gestes de la souris et du clavier

Proposition (touches désignées par leur position : W sur un clavier QWERTY = Z sur un clavier AZERTY) :

| Geste | Autour d'un corps (orbite, suivi) | Navigation libre | Pendant un vol |
|---|---|---|---|
| Glisser, bouton gauche | Tourner autour du corps ; l'axe vertical est le nord de l'écliptique (plan des planètes horizontal), inclinaison bornée à ± 89° | Regarder autour de soi | Interrompt le vol |
| Glisser, bouton droit ou du milieu | Déplacement latéral : quitte le corps, passe en navigation libre | Déplacement latéral | Interrompt |
| Molette | Zoom (× 1,25 par cran, environ 100 crans de 400 km à 10⁵ au) | Avance ou recule, d'autant plus vite qu'on est loin de tout corps | Interrompt |
| W / S, A / D, R / F (Z / S, Q / D, R / F en AZERTY) | Passe en navigation libre et avance / recule, gauche / droite, monte / descend | idem | Interrompt |
| Q / E (A / E en AZERTY) | Roulis | Roulis | Interrompt |
| Maj maintenue | Vitesse × 10 | Vitesse × 10 | — |
| Échap | — | — | Interrompt (seul effet) |
| Clic bref, bouton gauche | Réservé à la sélection d'un objet (lot U2) | idem | Interrompt |

| Option | Compromis |
|---|---|
| **A. Accepter ce tableau** (recommandé) | Conventions des logiciels de planétarium et des jeux ; réglable plus tard (une table de constantes dans un seul fichier) |
| B. Le modifier maintenant | Indiquer les lignes à changer |

**Recommandation : A**, ajustable après la démonstration D1 sans toucher à la logique de la caméra.

### Q3. Vue au lancement

| Option | Ce que voit l'utilisateur | Compromis |
|---|---|---|
| **A. La Terre de près, côté jour** (recommandé) | La Terre occupe environ un tiers de la hauteur d'écran, vue du côté éclairé, caméra en orbite autour d'elle | Point de départ de la démonstration « taper Saturne depuis la Terre » (CA-71) ; le reste du système se découvre au zoom arrière |
| B. Vue d'ensemble du système solaire intérieur (comportement provisoire actuel) | Le Soleil au centre vu de 2,7 au, planètes en marqueurs | Aucun corps détaillé à l'écran au démarrage |

**Recommandation : A.**

### Q4. Quels objets peut-on chercher et rejoindre en vol en E1.1 ?

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| **A. Les 14 corps et les objets créés par l'utilisateur** (recommandé) | « Saturne », « Cérès », une planète créée par un événement : trouvés et rejoints. Les 10 000 astéroïdes et comètes restent des points lumineux, sans recherche par nom | Dans le lot | Couvre D17 et CA-71 ; la position des astéroïdes n'est pas publiée objet par objet aujourd'hui |
| B. Aussi les 10 000 astéroïdes et comètes | « Éros », « Halley » trouvés et rejoints | + 0,5 j hors U1 : la publication de l'état du monde doit nommer chaque point (lot du moteur physique), puis U2 | Retarde la fenêtre lançable ; le suivi d'un astéroïde à grande vitesse du temps n'est pas encore mesuré |

**Recommandation : A pour E1.1**, B notée pour un lot ultérieur. La logique de recherche de U1 accepte déjà
10 000 noms (test s6) : seul le moteur doit publier leurs positions.

### Q5. Ouvrir la fenêtre du produit dès la fin de U1 ?

À la fin de U1, le produit **ne démarre toujours pas** (§ 2.5 bis) : il s'arrête sur le catalogue de traductions et sur
l'interface, qui sont du lot U2.

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| A. Attendre U2 | Rien avant la fin de U2 | 0 | Navigation et vol prouvés par tests seulement jusque-là ; la fluidité pendant une manœuvre (EF-09b, ENF-01) se mesure après U2 |
| **B. Bouchon minimal de U2 en fin de U1** (recommandé) | Fenêtre ouverte : système solaire rendu, Terre au départ (Q3), navigation à la souris et au clavier. Pas de panneau, pas de champ de recherche (le vol n'est déclenchable que par les tests) | 0,1 j (3 fonctions à corps minimal dans `i18n` et `ui`, remplacées par U2) | Premier essai réel de la navigation par l'owner ; mesure de fluidité possible tout de suite. Code jetable, mais du même agent (ui-dev) que U2 |

**Recommandation : B**, comme sous-lot U1g, seulement si l'owner l'accepte.

## 1. Périmètre

**Dans U1**

| Élément | Référence | Sous-lot |
|---|---|---|
| État de la caméra, machine des modes, validation des entrées, altitudes D39, borne 10⁵ au | EF-09b, D39, ADR-0003, ADR-0010 règle 2 | U1a |
| Orbite et suivi d'un corps en mouvement, zoom logarithmique continu | EF-09, EF-09b | U1a |
| Navigation libre (rotation, déplacement latéral, avance), non-traversée des corps | EF-09b | U1b |
| Vol animé (dézoom, traversée, zoom à ⅓ de l'écran, durée 2 à 6 s, vitesse continue, interruption, contournement) | EF-10b | U1c |
| Recherche : normalisation casse et accents, autocomplétion, classement, index sans interface | EF-10b | U1d |
| Traduction souris / clavier / molette → `NavInput`, priorité à egui | EF-09b, Q2 | U1e1 |
| Caméra produit branchée dans `app` (remplace la caméra fixe provisoire), vue de départ, altitude dans `frames.csv` | CA-70, Q3 | U1e2 |
| Mesures : coût par image contre 0,3 ms, profil du vol | `budget-performance.md` § 2.1, CA-71 | U1f |
| Option : bouchon minimal de `Catalog` et `Ui` (Q5 = B) | — | U1g |

**Hors lot**

| Élément | Lot | Raison |
|---|---|---|
| Champ de recherche à l'écran (panneau, liste de suggestions, envoi de `UiCommand::FlyTo`) | U2 | `ui/src/panels/search.rs`, fichier de U2 ; U1 livre l'index (`navigation::search`) |
| Noms FR des corps (`main.ftl`), construction de l'index depuis `ObjectStore` + `Catalog` | U2 | ADR-0016 point 5 : les noms sont des messages Fluent ; `Catalog` est U2 |
| Sélection au clic, `pick.rs`, `NavOutput::picked`, clic sur marqueur (CA-65) | U2 | Spec § 6.1 (EF-10 en U2) ; U1 fournit seulement `NavInput::click_px` |
| Sélection d'une étoile (`StarTarget`) | U2 après R3 | Catalogue d'étoiles `unimplemented!` (R3) ; `update` reçoit `&[]` |
| Restauration de la vue d'un scénario (`imported_view`) | U4 | SUIVIS « U4 (P8) » ; U1 la rend possible (`CameraRig::new` depuis une `CameraView`) |
| Vidéo « Saturne » puis « Saturn » | D1 | Spec (CA-71 volet D) ; U1 fournit le profil échantillonné (§ 6.2) |
| Astéroïdes et comètes atteignables en vol | Q4 = B, lot ultérieur | `FrameState::test_mass_positions` sans identifiant (contrat figé L0) |
| Mesure d'ENF-01 pendant la manœuvre | après U2 (ou U1g) | Produit non lançable avant (§ 5 bis, § 6.3) |

**Lignes de `docs/SUIVIS.md` concernées**

| Ligne | Traitement |
|---|---|
| « U2 (ui-dev) : … clic sur marqueur (CA-65) … » | **Laissée à U2.** U1 remplit `click_px` (clic bref sans glissement, test i4) ; le choix de l'objet reste à `pick.rs` (U2, amendement W-2) |
| « CA-80 : … `time.rs:377` borne l'instant présenté » | **Sans effet sur U1, laissée à CA-80.** La caméra lit les positions de l'image publiée (`FrameState`) et anime en temps réel : un instant borné ne crée ni saut ni écart de distance (test t1, cas « instant figé ») |
| « Avant E3 : ADR chargement / niveau de détail selon la caméra » | Hors lot (E3) |
| « U4 (P8) : … restaurer la vue par `imported_view` » | Hors lot (U4) ; aucune contrainte nouvelle |

## 2. Décisions d'architecture du lot

### 2.1 Modèle de la caméra (question 1)

**État** (privé, `rig.rs`) — valeur immuable, chaque `update` rend un nouvel état (règle d'immuabilité, contrat) :

```rust
pub struct CameraRig { pose: Pose, fov_y_rad: f64, mode: ModeState, last_target: Option<ObjectId> }
pub(crate) struct Pose { pub position: UniversePos, pub orientation: DQuat }      // orientation normée à chaque pas
pub(crate) enum ModeState {
    Tracking(Tracking),            // Orbit ou Follow
    Free(FreeState),
    Pending(Pending),              // demande reçue par fly_to / with_mode, résolue au prochain update (§ 3.1, E5)
    Flight(Flight),                // fly_to.rs
}
pub(crate) struct Tracking {
    pub target: ObjectId, pub follow: bool,
    pub offset_m: DVec3,           // caméra − cible, axes ICRF, f64
    pub log_distance_goal: f64,    // ln(|offset| visé), consigne de zoom lissée
    pub light_dir: Option<DVec3>,  // suivi (Q1 A) : direction cible → source de lumière à l'image précédente
}
pub(crate) struct FreeState { pub travel_goal_m: f64 }  // avance restante demandée à la molette
pub(crate) enum Pending { FlyTo(ObjectId), Mode(CameraModeRequest) }
```

**Repère de suivi d'un corps en mouvement.** La position de la caméra n'est jamais intégrée : à chaque image elle
est **recalculée** depuis la position de la cible **de la même image** (`NavTarget::position`, issue du `FrameState`
publié) : `position = target.position.try_add(offset_m)`. La distance caméra–cible vaut donc `|offset_m|` à
l'arrondi près, quelle que soit la vitesse de la cible (1 an/s : la Terre parcourt 1,6 × 10⁷ m par image à 60 Hz ;
un retard d'une image ferait 44 % d'erreur à 36 000 km, d'où la règle). L'orientation regarde la cible
(`forward = −offset/|offset|`, haut de référence = haut précédent). En **suivi** (Q1 A), `offset_m` et
l'orientation sont tournés à chaque image par la rotation d'arc minimal qui porte `light_dir` précédente sur la
nouvelle direction cible → source de lumière (`NavTarget::is_light_source`, A-1) : rotation, donc norme conservée.
Sans source de lumière, ou si la cible est la source, le suivi se comporte comme l'orbite. **Cible absente** de
l'image (fusionnée, retirée) : passage en libre à la dernière pose, sans saut.

**Précision (ADR-0003, ADR-0010 règle 2).** Toutes les grandeurs sont en f64 relatives à la cible ou à la caméra ;
`UniversePos` n'est manipulée que par `try_add` et `delta_m` (soustraction entière des cellules, puis f64). À
10⁵ au = 1,5 × 10¹⁶ m, l'ulp d'un `offset_m` vaut 2 m, soit 1,3 × 10⁻¹⁶ en relatif ; à 400 km de la Terre, l'ulp
de la position de la cible (décalage ≤ 2³⁹ m) vaut 6 × 10⁻⁵ m. Le rendu reçoit `CameraView` (inchangé) et fait
lui-même la soustraction relative caméra (R0). Le tremblement attendu est donc ≪ 0,5 px (ENF-21), vérifié par t2.
Erreur de `try_add` (`CellOverflow`, `NonFinite`) : la pose précédente est gardée, rien ne panique.

**Zoom logarithmique continu.** En orbite / suivi, la molette déplace la consigne : `log_distance_goal -=
notches × ln(ZOOM_STEP)` avec `ZOOM_STEP = 1.25`. La distance suit la consigne par un filtre exponentiel en temps
réel : `ln d ← ln d + (goal − ln d)·(1 − exp(−dt/ZOOM_TAU_S))`, `ZOOM_TAU_S = 0.12`. La consigne est bornée **avant**
filtrage : `ln(ρ) ≤ goal ≤ ln(d_max)`, d'où une approche douce des bornes, sans arrêt sec.
- `ρ = exclusion_radius_m(target) = radius_m + min_altitude_m` (D39 : Terre 400 km, autres 0,1 rayon) ;
- `d_max = MAX_DISTANCE_FROM_SUN_M − |delta_m(origine, cible)|`, origine = `pandora_model::galactic::solar_system_origin()`
  (barycentre, E7), plancher `2ρ`.
- Après chaque pas, dans tous les modes, `clamp_outer` ramène radialement toute position au-delà de 10⁵ au de
  l'origine sur la sphère de 10⁵ au.

**Non-traversée des corps.** `exclusion_radius_m` est la frontière dure. Trois mécanismes, dans `limits.rs` :
1. orbite / suivi : consigne bornée par `ρ` (ci-dessus) ;
2. libre : la vitesse est proportionnelle à l'altitude `h` au-dessus de la sphère d'exclusion la plus proche
   (`FREE_SPEED_PER_S = 1.0`, × 10 avec Maj), `dt` borné à 0,1 s, puis **test segment–sphère** entre la position
   précédente et la nouvelle pour chaque cible (`first_contact`) : un contact arrête le déplacement sur la sphère
   (aucun passage « à travers » entre deux images) ; enfin `push_out_hard` (projection radiale sur `ρ`) ;
3. vol : remappage radial doux, de classe C1, dans la zone `[0 ; 2ρ]` de chaque corps autre que le départ et la
   cible : `d' = ρ + d²/(4ρ)` (donc `d' ≥ ρ`, `d'(2ρ) = 2ρ`, dérivée 1 à `2ρ`, vitesse continue) ; pour le corps de
   départ et la cible, `push_out_hard` seul (le chemin s'en écarte naturellement, § 2.3). Direction indéfinie
   (`d = 0`) : direction `back(τ)` du vol.

Une cible de rayon non fini ou ≤ 0 est ignorée (ni collision, ni vol). `navigation` n'a pas `log` : elle la
filtre sans bruit ; `app` la journalise une fois par `ObjectId` (U1e2).

**Horloge de l'animation.** `dt_s` de `update` = **secondes murales** écoulées depuis l'image précédente (déjà
calculé par `product.rs` avec `Instant`). Validé à la frontière : non fini ou < 0 → 0 ; > `MAX_FRAME_DT_S = 0.1` →
0,1 (un arrêt de l'image pendant un import ou un saut ne provoque pas de bond). Pause et facteur de temps n'ont
aucun effet sur la caméra : seules les positions des cibles bougent avec le temps simulé.

**Axe vertical** : nord de l'écliptique, `ECLIPTIC_NORTH_ICRF = (0, −sin ε, cos ε)`, ε = 84 381,406″ (obliquité
moyenne J2000, IAU 2006, Capitaine, Wallace et Chapront 2003, A&A 412, 567 ; valeur du parcours du prototype
`src/navigation/camera-path.ts`). Constante d'affichage seulement ; **à inscrire dans
`docs/physics/constantes.md` et à relire par l'astrophysicist** (E13). Orbite : rotation autour de cet axe
(azimut) et inclinaison bornée à ± `MAX_ELEVATION_RAD` (89°), `π` rad par hauteur d'écran glissée. Libre : lacet,
tangage, roulis autour des axes de la caméra (`ROLL_RATE_RAD_PER_S = 1.0`).

### 2.2 Recherche (question 2)

**Source des noms.** ADR-0016 point 5 : les noms propres FR et EN sont des messages Fluent (`main.ftl`, U2).
`Object::name` (données) est le nom anglais. U1 ne lit **aucune** source de noms : l'index reçoit des entrées toutes
faites. U2 les construit : pour chaque objet du `ObjectStore` qui a une `NavTarget` (Q4 A), `Object::name` + les
deux traductions du `Catalog`. U1 n'empiète donc ni sur `i18n` ni sur `ui`.

```rust
// navigation/src/search.rs (U1d ; signatures posées par U1a)
pub const MAX_QUERY_CHARS: usize = 64;
pub const MAX_HITS: usize = 8;
pub struct SearchEntry { pub id: ObjectId, pub names: Vec<String> }          // ex. ["Saturn", "Saturne"]
pub enum MatchKind { Exact, Prefix, WordPrefix, Substring }                   // ordre de classement
pub struct SearchHit { pub id: ObjectId, pub matched_name: String, pub kind: MatchKind }
pub struct SearchIndex { /* noms normalisés précalculés */ }
impl SearchIndex {
    pub fn new(entries: Vec<SearchEntry>) -> Self;
    /// Au plus MAX_HITS, un résultat par objet (meilleur nom), ordre total : kind, longueur du nom, ObjectId.
    pub fn query(&self, text: &str) -> Vec<SearchHit>;
}
/// Minuscules (char::to_lowercase), lettres latines accentuées → base (table), ponctuation → espace, espaces réduits.
pub fn fold(text: &str) -> String;
```

**Normalisation.** `fold` : retrait des caractères de contrôle, troncature à `MAX_QUERY_CHARS` caractères (entrée
utilisateur validée à la frontière), `to_lowercase`, puis **table écrite à la main** : à á â ã ä å ā ă ą → a ; ç ć č
→ c ; ď đ → d ; è é ê ë ē ė ę ě → e ; ğ → g ; ì í î ï ī į ı → i ; ł → l ; ñ ń ň → n ; ò ó ô õ ö ø ō ő → o ; ŕ ř → r ;
ś š ş ß(→ ss) → s ; ť ţ → t ; ù ú û ü ū ů ű ų → u ; ý ÿ → y ; ź ż ž → z ; œ → oe ; æ → ae ; lettres modificatrices
(ʻ U+02BB, ʼ) et apostrophes ’ ' retirées ; `-`, `_`, `.`, `/`, `(`, `)` → espace. Chiffres et autres caractères
gardés.

| Option | Pour | Contre | Sources |
|---|---|---|---|
| `unicode-normalization` (NFD puis retrait des diacritiques) | Couvre tout Unicode | Dépendance nouvelle (catalogue D30, `cargo deny`) ; **ne décompose pas** ø, ł, đ, œ, æ, ß (lettres de base distinctes, pas des diacritiques) : une table resterait nécessaire | [UAX #15](https://unicode.org/reports/tr15/) ; [docs.rs unicode-normalization](https://docs.rs/unicode-normalization) |
| `nucleo` / `fuzzy-matcher` (recherche approchée) | Tolère les fautes | Dépendance ; ne plie pas les accents ; classement non déterministe à égalité **NON VÉRIFIÉ** ; au-delà d'EF-10b | docs.rs |
| **Table maison (≈ 70 caractères) + `to_lowercase` de std** | Aucune dépendance, déterministe, testée caractère par caractère ; couvre les noms latins des corps et des petits corps (Cérès, Šteins, ʻOumuamua) | Écriture non latine non pliée (sans objet en E1.1) | — |

**Décision : table maison** (raison écrite du composant maison : la seule alternative standard ne suffit pas seule).

**Autocomplétion et classement.** Requête pliée vide → aucun résultat. Pour chaque nom plié : `Exact` (égal),
`Prefix` (commence par la requête), `WordPrefix` (un mot commence par la requête : « eros » dans « 433 eros »),
`Substring`. Un objet n'apparaît qu'une fois, avec son meilleur nom. Ordre total déterministe : `kind`, puis
longueur du nom en caractères, puis `ObjectId`. Dès 1 caractère. 10 000 entrées : < 1 ms par requête en release
(s6, indicatif).

### 2.3 Vol animé (question 3)

**Profil : chemin optimal zoom + déplacement de van Wijk et Nuij** (« Smooth and efficient zooming and panning »,
IEEE InfoVis 2003, p. 15–23 ; implémentation de référence `interpolateZoom` de d3-interpolate, licence ISC, **lue,
pas reprise** : ≈ 60 lignes Rust). Ce chemin réalise exactement D17 : il dézoome d'autant plus que la distance est
grande, traverse, puis zoome ; sa longueur `S` croît comme le logarithme de la distance rapportée à la taille de la
vue, ce qui donne la « durée logarithmique » d'EF-10b sans formule ad hoc. Alternative écartée : trois phases
enchaînées (montée, translation, descente) avec raccords à régler à la main ; plus de paramètres et vitesse continue
à démontrer raccord par raccord.

Paramètres (`fly_to.rs`, calcul pur dans le nouveau `zoom_pan.rs`) :
- `ρ = √2` (`ZOOM_PAN_RHO`, valeur par défaut de d3 et recommandée par l'article) ;
- `w` = hauteur vue au point visé = `2·distance·tan(fov_y/2)` (la grandeur de l'article, pas la distance brute) ;
- départ : point visé `S` = la cible courante en orbite / suivi (mobile), sinon le point fixe `P0 + forward·w0`
  avec `w0` = distance au centre de la cible la plus proche (repli 10⁷ m sans cible) ; `back0` = −`forward` ;
- arrivée : distance `R / tan(fov_y / 6)` (le disque occupe ⅓ de la hauteur : 2·atan(R/d) = fov/3 ; 5,67 R à 60°),
  plancher `2ρ_cible` ; `back1` = −(T − S)/|T − S| (la caméra arrive du côté d'où elle vient) ;
- formules stables : `r0 = −asinh(b0)`, `r1 = −asinh(b1)` (la forme `ln(√(b²+1) − b)` de d3 perd tous ses chiffres
  pour b ≈ 10⁹, cas 10⁵ au → Terre) ; branche `d1 < 10⁻⁹·max(w0, w1)` : zoom pur, `S = |ln(w1/w0)|/ρ`.

**Cible mobile.** Le chemin est calculé une fois au départ (`d1 = |T0 − S0|`). À chaque image : `u(τ) ∈ [0 ; 1]`
(fraction de traversée du chemin) et `w(τ)`, puis point visé `c = S(t) + u·(T(t) − S(t))` avec les positions **de
l'image courante**, caméra `= c + back(τ)·w(τ)/(2 tan(fov/2))`, regard vers `c`. À `τ = 1` la caméra est exactement
à `T(t) + back1·d_arrivée` : passage en **suivi** (Q1) sans saut, `NavOutput::arrived = Some(cible)`. Près du départ
la caméra accompagne `S`, près de l'arrivée `T` : aucune dérive à 1 an/s (test f6).

**Temps.** `τ = ease(elapsed/T)`, `ease` = smootherstep `6τ⁵ − 15τ⁴ + 10τ³` (vitesse et accélération nulles aux deux
bouts, donc continuité avec la caméra au repos au départ et avec le suivi à l'arrivée). Durée
`T = clamp(FLIGHT_BASE_S + FLIGHT_S_PER_UNIT·S, 2 s, 6 s)` avec `FLIGHT_BASE_S = 2.0`, `FLIGHT_S_PER_UNIT = 0.2`.
Ordres de grandeur calculés pour ce plan (à vérifier par f2) : Terre → Lune `S ≈ 5` (3,0 s) ; Terre → Saturne
`S ≈ 14` (4,8 s) ; 400 km au-dessus de la Terre → Pluton `S ≈ 20` (6 s) ; zoom sur place `S < 1` (2 s).
Horloge murale (§ 2.1).

**Orientation.** Regard vers `c`, haut de référence = `ECLIPTIC_NORTH_ICRF` mélangé au haut de départ
(`slerp(haut0, nord, ease)`), `back(τ) = slerp(back0, back1, ease(τ))` ; `back0` et `back1` opposés : axe de rotation
`nord × back0` (repli X). Au départ depuis la navigation libre, l'orientation est déjà « regard vers `S` » par
construction : aucune rotation brusque.

**Interruption.** Toute action de l'utilisateur dans l'image (glisser, molette, clic, touche enfoncée, Échap, ou
`with_mode`) arrête le vol : mode libre à la pose courante, l'entrée de l'image s'applique ensuite. Un second
`fly_to` pendant un vol repart de la pose courante (nouveau chemin, `S` = point fixe devant la caméra).

**Contournement.** Remappage doux du § 2.1 point 3 sur chaque échantillon. Au milieu du vol `w` vaut une fraction
de `d1` (≫ `2ρ` de tout corps traversé par la droite `S`–`T`), et `back(τ)` est alors perpendiculaire à la droite
quand `back0` et `back1` sont opposés : la caméra passe loin du Soleil dans le cas « Terre et Saturne de part et
d'autre du Soleil » (test f5).

**Cible inconnue** au moment de résoudre la demande, ou rayon invalide : demande abandonnée, mode inchangé,
`arrived = None`. Cible disparue pendant le vol : libre à la pose courante.

### 2.4 Entrées (question 4)

`navigation` ne dépend ni de `winit` ni d'`egui` (`workspace-e1.1.md` § 1, règle vérifiée par le test de graphe) :
la traduction vit dans `app` (nouveau `app/src/nav_input.rs`, U1e1), l'interprétation dans `navigation`.

```rust
// app/src/nav_input.rs
pub enum RawInput { CursorMoved([f64; 2]), Button { button: Button, pressed: bool }, WheelLines(f32), WheelPixels(f32),
                    Key { key: NavKey, pressed: bool }, FocusLost }
pub enum Button { Left, Right, Middle }
pub enum NavKey { Forward, Back, Left, Right, Up, Down, RollLeft, RollRight, Fast, Escape }
/// Seule fonction qui lit winit (non testée unitairement : `DeviceId` n'est constructible qu'en `unsafe` en 0.30).
pub fn from_winit(event: &WindowEvent) -> Option<RawInput>;
/// Table des touches par position physique (KeyCode::KeyW = Z en AZERTY), Q2.
pub fn nav_key(code: KeyCode) -> Option<NavKey>;
pub struct InputAccumulator { /* boutons et touches tenus, déplacements cumulés, départ d'un clic */ }
impl InputAccumulator {
    pub fn apply(&self, raw: RawInput, consumed_by_ui: bool) -> Self;
    /// NavInput de l'image, et accumulateur remis à zéro pour les deltas (touches tenues gardées).
    pub fn take_frame(&self, viewport_px: [u32; 2]) -> (NavInput, Self);
}
pub const CLICK_MAX_TRAVEL_PX: f32 = 4.0;  pub const PIXELS_PER_WHEEL_LINE: f32 = 40.0; // NON VÉRIFIÉ : à régler en D1
```

Règles : glisser gauche → `drag_px` ; glisser droit ou milieu → `pan_px` ; molette → `scroll` en crans (`+` = vers
l'avant = rapprocher) ; appui puis relâche du bouton gauche avec un trajet ≤ 4 px → `click_px` (position du relâché) ;
Échap → `NavInput::cancel` (champ ajouté, A-2 : le contrat n'a aucun champ pour une interruption sans
mouvement). **Priorité à egui** : un événement
consommé par egui (`egui_winit::State::on_window_event(..).consumed`) n'atteint pas la navigation, **sauf** les
relâchés (bouton, touche) et `FocusLost`, toujours transmis pour qu'aucun bouton ni touche ne reste « tenu ». Perte
du focus : tout est relâché. Sémantique exacte de `consumed` dans egui-winit 0.36 : **NON VÉRIFIÉ** (test i6 sur
`InputAccumulator` avec le booléen ; contrôle visuel en U1g ou U2).

Testable sans fenêtre : tout sauf `from_winit` (≈ 40 lignes de correspondance, relues en revue).

### 2.5 Branchement dans `app` (question 5)

`product.rs` (U1e2) :
1. champ `input: InputAccumulator` ; `on_window_event` : la réponse d'egui est lue, puis
   `from_winit(event)` → `input.apply(raw, response.consumed)` ;
2. `next` : `let (nav_input, input) = self.input.take_frame(ctx.viewport_px)` remplace l'entrée neutre ;
3. `nav_targets` : `is_light_source` = catégorie étoile (même règle que `bridge.rs`, constante `STAR_CATEGORY`
   réutilisée), cibles de rayon invalide filtrées et journalisées (`log::warn!` une fois) ;
4. vue de départ (Q3 A) : `rig: Option<CameraRig>` créé à la première image qui contient la Terre (`horizons_id`
   `"399"`) par une fonction pure `initial_rig(&FrameState) -> Option<CameraRig>` : caméra à `R⊕ / tan(fov/6)` du
   centre, du côté du Soleil tourné de 30° autour de `ECLIPTIC_NORTH_ICRF`, puis `with_mode(Orbit)` ; avant cette
   image, la vue fixe provisoire actuelle (`INITIAL_CAMERA_DISTANCE_M`) ; Q3 B : la vue provisoire est gardée ;
5. `SourceFrame::cam_altitude_m` = `NavOutput::altitude_m` (A-1), colonne `cam_altitude_m` de `frames.csv` ;
6. `DispatchState::camera_mode` recopié depuis `rig.mode()` à chaque image (A-1) : l'interface d'U2 montre le mode
   réel après une arrivée ou une interruption ; `FlyTo` → mode demandé précédent conservé.

`shell.rs` (835 lignes) **n'est pas modifié**. `product.rs` passe de 466 à ≈ 530 lignes. `lib.rs` gagne une ligne
(`pub mod nav_input;`, U1e1). `dispatch.rs` inchangé (il traite déjà `FlyTo` et `SetCameraMode`).

### 2.5 bis Jusqu'où le produit démarre à la fin de U1 (réponse factuelle)

Lu dans le code à `a37a307` (non exécuté, consigne du lot) :

- **Aujourd'hui** : `shell::run_with` trouve les données, sonde l'adaptateur, **crée la fenêtre (1600 × 900) et le
  `Renderer`**, puis `ProductSource::new` appelle en **première** instruction `Catalog::new(Lang::En)`
  (`product.rs:64`) → panique `lot U2` (`i18n/src/catalog.rs:67`). Le crochet de panique de `main.rs` affiche la boîte
  « Pandora : erreur interne » avec le message et l'emplacement ; la fenêtre disparaît, code de sortie non nul
  (propagation d'une panique hors de la boucle winit sous Windows : **NON VÉRIFIÉ**, constaté par aucun test).
  `CameraRig::new` (`product.rs:136`) n'est **pas atteint** (écart E1).
- **Fin de U1 sans U1g** : **identique**. U1 retire les `unimplemented!` de la navigation (`CameraRig::*`,
  `min_altitude_m`), mais le chemin passe d'abord par trois bouchons de U2, dans l'ordre : `Catalog::new`
  (`product.rs:64`), `Ui::new` (`product.rs:137`), `Ui::frame` (`product.rs:286`, à chaque image). Aucune image du
  produit n'est rendue.
- **Fin de U1 avec U1g (Q5 = B)** : `Catalog::new` rend un catalogue vide (langue seule), `Ui::new` le garde,
  `Ui::frame` ne dessine rien et rend `Vec::new()`. Le produit charge les données, construit le monde (quelques
  secondes), ouvre la fenêtre sur la Terre (Q3), répond à la souris et au clavier (Q2), sans panneau ni recherche.
  Plus aucun `unimplemented!` sur le chemin d'une session sans commande d'interface (`ui::format` et
  `I18nError::message_key` ne sont appelés que par du code d'U2). Fermeture par la croix de la fenêtre.

### 2.6 Preuves (question 6)

- CA-70 (EF-09, EF-09b) : tests t1 à t9 sur des éphémérides synthétiques (orbites circulaires de période réelle,
  rayons de `data/bodies.json` recopiés avec la source en commentaire), images à 60 Hz avec `dt` irréguliers
  (graine fixe), projection identique à celle du rendu (`to_camera_relative_f32`, f32, 1920 × 1080).
- CA-71 (EF-10b) : tests f1 à f8 et s1 à s6 ; démonstration owner en D1 avec le profil du § 6.2.
- Coût par image : banc § 6.1 contre la ligne « Navigation, vol animé, picking : 0,3 ms » de
  `budget-performance.md` § 2.1.
- ENF-01 pendant la manœuvre (critère M d'EF-09b) : § 6.3, après U2 ou U1g.

## 3. Écarts constatés et décisions mineures

### 3.1 Écarts entre contrat d'API, ADR, documents et code

| # | Constat | Résolution |
|---|---|---|
| E1 | Le brief et l'en-tête de `product.rs` situent le premier arrêt du produit sur `CameraRig::new` ; dans le code, `Catalog::new` (U2) est appelé avant, à la ligne 64 | § 2.5 bis ; en-tête de `product.rs` corrigé par U1e2 |
| E2 | `workspace-e1.1.md` § 3 : « Les lots U ne modifient pas `app` ». Or `navigation` ne peut pas dépendre de `winit` (§ 1) : la traduction des entrées doit être dans `app`, et `product.rs` passe aujourd'hui une entrée neutre | Amendement W-1 (§ 3.3) : `app/src/{nav_input.rs, product.rs, lib.rs}` attribués à U1 (décision d'orchestrateur, pas d'owner) |
| E3 | `pick.rs` et `NavOutput::picked` sont dans `navigation` (fichiers de U1), mais la sélection au clic est d'U2 (spec § 6.1, SUIVIS CA-65) | W-2 : `navigation/src/pick.rs` et l'appel dans `rig.rs` attribués à U2. U1 laisse `picked = None` |
| E4 | Contrat : `NavTarget` ne dit pas où est la lumière (suivi, Q1 A) ; `NavOutput` ne rend pas l'altitude (`cam_altitude_m` vaut 0 dans le produit) ; aucun accesseur du mode (l'interface montrerait un mode périmé après une arrivée) ; `NavInput` n'a pas d'« Échap » | A-1 et A-2 (§ 3.3), ajouts seulement |
| E5 | `fly_to(&self, target) -> Self` et `with_mode` ne reçoivent pas les cibles : impossible de calculer le chemin à l'appel | Demande en attente (`ModeState::Pending`), résolue au prochain `update` ; signature inchangée |
| E6 | Aucune API de recherche au contrat ; noms FR seulement dans `i18n` (ADR-0016 point 5), qui est U2 | `navigation::search` (A-3), index sans source de noms ; le test bout en bout avec `Catalog` est dans U2 (§ 7) |
| E7 | `MAX_DISTANCE_FROM_SUN_M` dit « du Soleil » ; le Soleil peut être retiré (P5b) | Mesurée depuis `solar_system_origin()` (barycentre ; écart ≤ 2 × 10⁹ m, 10⁻⁷ en relatif) ; docstring précisée |
| E8 | Spec § 3 : « `app::camera` … réécrit » ; le prototype Rust n'a qu'une caméra de rendu (déjà portée dans `coords::CameraView` et `render`), pas de navigation interactive | Rien à porter ; deux idées reprises du parcours de mesure TS (`camera-path.ts`) : repère lié au Soleil pour le suivi, nord de l'écliptique |
| E9 | EF-09b exige « ENF-01 tenue pendant la manœuvre » (M) ; le produit ne démarre pas en fin de U1 | U1 prouve le coût CPU (§ 6.1) ; ENF-01 mesuré après U2 ou U1g (§ 6.3) |
| E10 | `product.rs` transmet un `dt_s` mural non borné | Borné dans `navigation` (§ 2.1) |
| E11 | `FrameState::test_mass_positions` : positions sans identifiant ; les astéroïdes ne sont pas des `NavTarget` | Q4 |
| E12 | Spec § 6.1 : U1 = 3 j | Plan : 3,5 j (§ 4) ; + 0,1 j si U1g. À accepter par l'orchestrateur |
| E13 | Obliquité de l'écliptique absente de `docs/physics/constantes.md` (règle « toute constante cite sa source ») | Constante d'affichage citée au § 2.1 ; entrée à ajouter par l'orchestrateur, relue par l'astrophysicist, avant la fin de U1a |
| E14 | Squelette : `#![expect(unused_variables)]` dans `rig.rs` et `limits.rs`, `#![allow(dead_code, …)]` dans `lib.rs` | Retirés par U1a (un `expect` non rempli fait échouer clippy `-D warnings`) |

### 3.2 Décisions mineures prises

`ZOOM_STEP` 1,25, `ZOOM_TAU_S` 0,12 s, `MAX_FRAME_DT_S` 0,1 s, `FREE_SPEED_PER_S` 1,0 (× 10 avec Maj),
`MAX_ELEVATION_RAD` 89°, `ROLL_RATE_RAD_PER_S` 1,0, `ρ` = √2, durée `2 + 0,2·S` bornée à [2 ; 6] s, arrivée à ⅓ de
la hauteur d'écran, `CLICK_MAX_TRAVEL_PX` 4, `PIXELS_PER_WHEEL_LINE` 40, `MAX_QUERY_CHARS` 64, `MAX_HITS` 8 : toutes
constantes nommées d'un seul fichier, réglables après D1. Bibliothèque de caméra écartée : `dolly` (assemblage de
« rigs » de caméra, licence MIT / Apache) travaille en `glam` f32 sans coordonnées hiérarchiques (**NON VÉRIFIÉ**
pour la dernière version), incompatible avec ADR-0010 règle 2 ; aucune autre trouvée hors moteurs complets (Bevy).
**Aucune dépendance nouvelle** : `Cargo.toml` et `Cargo.lock` inchangés (`navigation` garde `coords`, `model`,
`glam`). `navigation` reste hors du chemin déterministe (`#![allow(clippy::disallowed_methods)]` gardé) : la
caméra n'entre ni dans l'état simulé ni dans le hachage D7.

### 3.3 Amendements proposés (texte à insérer par l'orchestrateur, après le lot)

**A-1, contrat, section `pandora-navigation` :**

> ```rust
> pub struct NavTarget { pub id: ObjectId, pub position: UniversePos, pub radius_m: f64, pub min_altitude_m: f64,
>                        pub is_light_source: bool }   // ajout U1 : repère du suivi (étoile, même règle que bridge.rs)
> pub struct NavOutput { pub picked: Option<Selection>, pub arrived: Option<ObjectId>,
>                        pub altitude_m: Option<f64> }  // ajout U1 : altitude au-dessus de la sphère d'exclusion la plus proche
> impl CameraRig { pub fn mode(&self) -> CameraMode; }   // ajout U1 ; Pending résolu → mode demandé, sinon mode courant
> ```
> `update` : `dt_s` en secondes **murales**, borné à [0 ; 0,1]. `fly_to` et `with_mode` enregistrent une demande
> résolue au `update` suivant (cible inconnue : abandon). `MAX_DISTANCE_FROM_SUN_M` est mesurée depuis
> `solar_system_origin()`. `picked` reste `None` jusqu'à U2 (`pick.rs`).

**A-2, contrat, `NavInput` :** ajout `pub cancel: bool` (Échap : interrompt un vol, sans autre effet).

**A-3, contrat, nouveau module `navigation::search`** : signatures du § 2.2.

**W-1 et W-2, `workspace-e1.1.md` § 3, ligne `app` :** « … ; R1 (`bridge.rs`) ; **U1 (`nav_input.rs` nouveau,
`product.rs`, une ligne de `lib.rs`)** » ; ligne `navigation` : « ui-dev | U1 ; **U2 (`pick.rs`, appel dans
`rig.rs`)** » ; règle de couture : « Les lots U ne modifient pas `app`, **sauf U1 pour la traduction des entrées et
le branchement de la caméra** ».

## 4. Sous-lots

| # | Contenu | Fichiers possédés (ui-dev) | Dépend de | Parallèle avec | Est. (j) |
|---|---|---|---|---|---|
| U1a | État, modes, validation, limites, orbite et suivi, zoom ; signatures et bouchons de `free`, `fly_to`, `zoom_pan`, `search` ; champs A-1 / A-2 | `navigation/src/{lib,rig,input,limits,orbit}.rs`, `navigation/src/{free,fly_to,zoom_pan,search}.rs` (bouchons seulement), `navigation/tests/support/mod.rs`, `navigation/tests/{u1a_rig,ca70_tracking}.rs` ; `app/src/product.rs` (**premier commit seulement** : deux champs ajoutés aux littéraux `NavInput` et `NavTarget`) | — | U1e1 | 1,0 |
| U1e1 | Traduction des entrées | `app/src/nav_input.rs` (nouveau), `app/src/lib.rs` (1 ligne) | — | U1a | 0,35 |
| U1b | Navigation libre, non-traversée | `navigation/src/free.rs`, `navigation/tests/ca70_free.rs` | U1a | U1c | 0,5 |
| U1c | Vol | `navigation/src/{fly_to,zoom_pan}.rs`, `navigation/tests/ca71_flight.rs` | U1a | U1b | 0,75 |
| U1d | Recherche, CA-71 bout en bout | `navigation/src/search.rs`, `navigation/tests/ca71_search_then_fly.rs` | U1a, U1c | U1e2 | 0,4 |
| U1e2 | Branchement dans le produit | `app/src/product.rs` | U1a à U1c, U1e1, Q2, Q3 | U1d | 0,35 |
| U1f | Mesures | `navigation/tests/u1f_cost.rs`, `measurements/u1/` | tous | U1g | 0,15 |
| U1g | Option Q5 = B : bouchon minimal d'U2 | `i18n/src/catalog.rs`, `ui/src/ui.rs` | U1e2, Q5 | U1f | 0,1 |

Total 3,5 j (3,6 j avec U1g) contre 3 j en spec (E12).

Règles communes : tests écrits d'abord et **vus en échec** (sortie d'échec citée dans le compte rendu) ; fonctions
< 50 lignes, fichiers < 800 lignes (`shell.rs` non touché) ; unités dans les noms (`_m`, `_s`, `_rad`, `_px`) ;
aucune nouvelle dépendance ; aucune valeur attendue d'un test existant modifiée ; `navigation/tests/support/mod.rs`
n'est écrit que par U1a (U1b, U1c, U1d ajoutent leurs aides dans leur propre fichier de test) ; agents :
`cargo nextest run -p <crate> --locked`, `cargo clippy -p <crate> --all-targets --locked -- -D warnings`,
`cargo fmt --check`.

### U1a. État, modes, orbite et suivi, limites

**Fichiers.** `lib.rs` (retrait du squelette, `pub mod input; pub mod search; pub(crate) mod zoom_pan;`, exports),
`rig.rs` (état § 2.1, `update` qui valide l'entrée puis délègue au mode, résolution de `Pending`, sortie),
`input.rs` (nouveau : `SafeInput::from(&NavInput)` : non fini → 0, `drag`/`pan` bornés à 10 × la fenêtre, `scroll`
borné à ± 50 crans, fenêtre nulle → rotation et déplacement ignorés, `is_user_action()`), `limits.rs`
(`min_altitude_m`, `exclusion_radius_m`, `clamp_outer`, `first_contact`, `push_out_hard`, `push_out_soft`,
`nearest_altitude_m`), `orbit.rs` (`step_tracking`, zoom, azimut / inclinaison, rotation de suivi). Bouchons à
signature fixe, qui rendent l'état inchangé : `free.rs` (`step_free`), `fly_to.rs` (`start_flight` → `None`,
`step_flight`), `zoom_pan.rs` (`ZoomPanPath::new`, `at`), `search.rs` (§ 2.2, corps `unimplemented!("U1d")`).

Signatures internes fixées ici (U1b et U1c ne touchent pas `rig.rs`) :

```rust
pub(crate) struct Scene<'a> { pub targets: &'a [NavTarget] }          // cibles de rayon valide seulement
pub(crate) struct Step { pub pose: Pose, pub mode: ModeState, pub arrived: Option<ObjectId> }
pub(crate) fn step_tracking(t: &Tracking, pose: &Pose, fov_y_rad: f64, input: &SafeInput, scene: &Scene<'_>, dt_s: f64) -> Step;
pub(crate) fn step_free(f: &FreeState, pose: &Pose, input: &SafeInput, scene: &Scene<'_>, dt_s: f64) -> Step;
pub(crate) fn start_flight(target: ObjectId, from: &CameraRig, scene: &Scene<'_>) -> Option<Flight>;
pub(crate) fn step_flight(f: &Flight, pose: &Pose, fov_y_rad: f64, input: &SafeInput, scene: &Scene<'_>, dt_s: f64) -> Step;
```

`with_mode(Orbit | Follow)` sans cible courante : cible = `last_target`, sinon la cible dont la sphère d'exclusion
est la plus proche, résolue au prochain `update`. `with_mode(Free)` : libre à la pose courante.

**Tests d'abord.**

| # | Test (fichier) | Critère |
|---|---|---|
| t1 | `ca70_follow_keeps_distance_within_one_percent_for_60_simulated_s_at_one_year_per_s` (`ca70_tracking`) : Terre (1 au, 1 an), Lune autour de la Terre (27,3 j), Saturne ; facteur 1 an/s ; 3 600 images de `dt` irréguliers (8 à 33 ms, graine 1) ; orbite et suivi ; Terre à 400 km d'altitude et à 36 000 km, Lune à 0,1 rayon ; cas « instant figé » (positions inchangées pendant 30 images) | max \|d/d0 − 1\| ≤ 0,01 (attendu < 10⁻⁹) (EF-09) |
| t2 | `ca70_tracked_target_stays_centred_within_half_a_pixel` : mêmes runs, projection f32 en 1920 × 1080 | Écart du centre projeté de la cible ≤ 0,5 px à chaque image (ENF-21) |
| t3 | `ca70_zoom_from_400_km_above_earth_to_1e5_au_and_back` : un cran toutes les 3 images vers l'arrière jusqu'à la borne, puis vers l'avant | Altitude ≥ 400 km − 1 mm à chaque image ; distance à l'origine atteint ≥ 0,999 × 10⁵ au et jamais > 10⁵ au × (1 + 10⁻¹²) ; retour à 400 km ± 1 % ; \|Δ ln d\| ≤ 0,15 et \|Δ² ln d\| ≤ 0,05 par image (sans saut) ; tremblement ≤ 0,5 px tout du long (EF-09b) |
| t4 | `ca70_zoom_range_on_other_bodies_stops_at_a_tenth_of_the_radius` : Lune, Saturne, Soleil | Altitude minimale = 0,1 R ± 1 % atteinte, jamais dépassée (D39) |
| t5 | `ca70_drag_rotates_around_the_target` : glisser horizontal d'une hauteur d'écran | Azimut + π ± 10⁻⁹ autour du nord de l'écliptique, distance inchangée ; inclinaison bornée à 89° |
| t6 | `ca70_follow_keeps_the_light_side_and_orbit_keeps_the_stars` (Q1 A) : Terre sur un quart d'orbite | Suivi : angle (cible→Soleil, cible→caméra) constant à 10⁻⁹ rad ; orbite : direction de la caméra en ICRF constante |
| t7 | `min_altitude_follows_d39` (`limits.rs`) : `"399"` ; `"301"` ; `None` ; `"10"` | 400 000 m ; 0,1 r ; 0,1 r ; 0,1 r |
| t8 | `invalid_inputs_never_panic_nor_jump` (`u1a_rig`) : NaN et ±∞ dans chaque champ de `NavInput`, fenêtre 0 × 0, `dt` NaN, −1, 10 s ; cible de rayon 0, NaN ; cellule voisine de `i64::MAX` | Aucune panique ; pose finie ; déplacement d'une image ≤ celui de `dt` = 0,1 s ; cible invalide ignorée ; `CellOverflow` → pose gardée |
| t9 | `target_removed_switches_to_free_without_jump` ; `pending_mode_resolves_on_next_update` ; `with_mode_orbit_from_free_picks_the_nearest_body` ; `mode_reports_pending_requests` | Libre, pose égale ; Orbit sur la cible attendue ; `mode()` conforme à A-1 |
| t10 | `zoom_is_logarithmic` : n crans puis repos 2 s | d = d0 × 1,25⁻ⁿ ± 10⁻⁶ en relatif |

**Fin.** `cargo nextest run -p pandora-navigation --locked` ; clippy `-p pandora-navigation -- -D warnings` ;
`cargo fmt --check`.

### U1e1. Traduction des entrées

**Fichiers.** `app/src/nav_input.rs` (§ 2.4), `app/src/lib.rs` (`pub mod nav_input;`).

| # | Test (`nav_input.rs`) | Critère |
|---|---|---|
| i1 | `left_drag_accumulates_drag_px` | Somme exacte des déplacements bouton gauche tenu ; rien sans bouton |
| i2 | `right_or_middle_drag_accumulates_pan_px` | idem dans `pan_px` |
| i3 | `wheel_lines_and_pixels_become_notches` | 1 ligne = 1 cran ; 40 px = 1 cran ; signe conservé |
| i4 | `short_left_click_becomes_click_px_and_a_drag_does_not` | Trajet 3 px → `click_px` = position du relâché ; 5 px → `None` |
| i5 | `keys_map_by_physical_position` | `KeyW` → `forward`, `KeyA` → `left`, `KeyR` → `up`, `KeyF` → `down`, `KeyQ`/`KeyE` → roulis, `ShiftLeft`/`ShiftRight` → `fast`, `Escape` → `cancel` (A-2) ; autres → `None` |
| i6 | `events_consumed_by_the_ui_do_not_reach_navigation_but_releases_do` | Appui consommé ignoré ; relâché consommé appliqué ; aucun bouton ni touche bloqué |
| i7 | `focus_lost_releases_everything` | Touches et boutons relâchés, glisser en cours annulé |
| i8 | `take_frame_resets_deltas_and_keeps_held_keys` | Deltas à 0, touches tenues gardées, `viewport_px` recopié |

**Fin.** `cargo nextest run -p pandora-app --locked -E 'test(nav_input)'`, puis `-p pandora-app` complet ; clippy
`-p pandora-app` ; fmt.

### U1b. Navigation libre

**Fichiers.** `navigation/src/free.rs` (`step_free` : rotation, déplacement latéral et clavier, avance à la molette,
vitesse ∝ altitude, `first_contact`, `push_out_hard`, `clamp_outer`) ; `navigation/tests/ca70_free.rs`.

| # | Test (`ca70_free`) | Critère |
|---|---|---|
| b1 | `ca70_camera_never_enters_a_body_in_free_flight` : avance à fond (Maj) vers le centre de la Terre, de Jupiter, du Soleil, 20 s chacun ; puis 10 000 images d'entrées aléatoires (graine 2) près de la Terre et de la Lune | À chaque image, distance au centre ≥ ρ × (1 − 10⁻¹²) ; aucun segment entre deux images ne coupe une sphère de rayon R (EF-09b) |
| b2 | `free_speed_scales_with_altitude` : altitude 10³, 10⁶, 10⁹, 10¹² m | Vitesse / altitude = 1,0 s⁻¹ ± 1 % ; × 10 avec Maj |
| b3 | `lateral_pan_moves_sideways_without_turning` | Orientation inchangée, déplacement ⟂ au regard |
| b4 | `look_and_roll_keep_an_orthonormal_basis` : 10⁵ images de rotations | Base orthonormée à 10⁻¹² ; quaternion normé |
| b5 | `free_flight_stays_inside_1e5_au` | Jamais au-delà de la borne |
| b6 | `wheel_in_free_mode_is_smooth` | \|Δ ln h\| ≤ 0,15 par image |

**Fin.** `cargo nextest run -p pandora-navigation --locked` ; clippy ; fmt.

### U1c. Vol

**Fichiers.** `navigation/src/zoom_pan.rs` (chemin de van Wijk et Nuij, pur, sans `UniversePos`),
`navigation/src/fly_to.rs` (`start_flight`, `step_flight`, durée, orientation, remappage, interruption),
`navigation/tests/ca71_flight.rs`.

| # | Test | Critère |
|---|---|---|
| f1 | `zoom_pan_path_matches_the_reference_and_is_stable` (`zoom_pan.rs`) : 3 cas recalculés à la main depuis l'article (valeurs et calcul en commentaire) ; b = 10⁹ ; d1 = 0 | Écart relatif ≤ 10⁻¹² ; `S` fini ; branche zoom pur |
| f2 | `ca71_flight_duration_is_logarithmic_and_bounded` (`ca71_flight`) : Terre → Lune, Mars, Saturne, Pluton ; 10⁵ au → Terre ; Terre de loin → Terre de près | Durée ∈ [2 ; 6] s ; égale à `clamp(2 + 0,2 S)` ; croissante avec la distance à rapport d'échelle égal |
| f3 | `ca71_speed_profile_is_continuous` : échantillons à 1 ms, corps immobiles, vitesse perceptive `q = |Δx|/(Δt · w)` | \|q₍ᵢ₊₁₎ − qᵢ\| ≤ 0,02 × max q ; q au premier et au dernier échantillon ≤ 0,02 × max q |
| f4 | `ca71_mouse_input_interrupts_the_flight` : à mi-vol, glisser ; molette ; clic ; touche ; `cancel` ; `with_mode(Free)` | Mode libre ; position = position de vol de l'image ± le déplacement de l'entrée ; `arrived` jamais émis |
| f5 | `ca71_flight_goes_around_bodies` : Terre et Saturne de part et d'autre du Soleil, Vénus sur la droite | Distance à chaque corps ≥ ρ à chaque échantillon ; f3 tenu |
| f6 | `ca71_flight_reaches_a_moving_target_at_one_year_per_s` | Arrivée : cible centrée ≤ 1 px, diamètre apparent = ⅓ de la hauteur ± 5 % ; puis 600 images de suivi à ± 1 % |
| f7 | `ca71_flight_to_an_unknown_or_vanished_target_is_dropped` | Mode inchangé (inconnue) ; libre sans saut (disparue en vol) |
| f8 | `ca71_flight_ends_in_follow_mode_without_jump` | Dernière image du vol et première du suivi : écart de position ≤ 10⁻⁹ × d |

**Fin.** `cargo nextest run -p pandora-navigation --locked` ; clippy ; fmt.

### U1d. Recherche, CA-71 de bout en bout

**Fichiers.** `navigation/src/search.rs` (§ 2.2, tests unitaires s1 à s5) ;
`navigation/tests/ca71_search_then_fly.rs` (noms des 14 corps en anglais tels que `data/bodies.json`, et quatre
noms français écrits dans le test : Terre, Saturne, Vénus, Cérès ; les noms définitifs viennent de `main.ftl` en U2).

| # | Test | Critère |
|---|---|---|
| s1 | `fold_removes_case_and_accents` : « Cérès », « VÉNUS », « Šteins », « ʻOumuamua », « Weiß », « Œdipe », « 433 Eros », chaîne de 200 caractères, caractères de contrôle | « ceres », « venus », « steins », « oumuamua », « weiss », « oedipe », « 433 eros », 64 caractères, contrôles retirés |
| s2 | `ranking_is_exact_then_prefix_then_word_then_substring` | Ordre total attendu, ex æquo par longueur puis `ObjectId` |
| s3 | `autocomplete_from_the_first_letters` : « sa », « sat », « ce », « cé » | Saturne / Saturn en tête ; Cérès trouvée avec et sans accent |
| s4 | `french_and_english_names_give_one_hit_per_object` | Un seul résultat pour Saturne, avec le nom qui correspond |
| s5 | `empty_or_blank_queries_return_nothing` ; `at_most_eight_hits` | `[]` ; 8 |
| s6 | `ten_thousand_entries_answer_quickly` (`#[ignore]`, release, § 6.1) | Médiane < 1 ms |
| e1 | `ca71_typing_saturne_then_saturn_from_an_earth_zoom_centres_and_follows_saturn` : caméra en orbite à 400 km au-dessus de la Terre (puis à 36 000 km) ; `query("Saturne")[0]` → `fly_to` → images jusqu'à `arrived` ; retour sur la Terre ; même chose avec « Saturn », « SATURNE », « saturné » | Premier résultat = Saturne ; durée ∈ [2 ; 6] s ; à l'arrivée Saturne centrée ≤ 1 px, ⅓ de la hauteur ± 5 %, mode `Follow { saturne }` ; 600 images de suivi à ± 1 % (EF-10b, CA-71 volet T) |
| e2 | `ca71_a_mouse_drag_during_the_flight_to_saturn_interrupts_it` | Comme f4, dans le scénario d'e1 |

**Fin.** `cargo nextest run -p pandora-navigation --locked` ; clippy ; fmt.

### U1e2. Branchement dans le produit

**Fichiers.** `app/src/product.rs` (§ 2.5 ; en-tête corrigé, E1).

| # | Test (`product.rs`) | Critère |
|---|---|---|
| p1 | `nav_targets_mark_the_star_as_light_source_and_apply_d39` | Soleil seul `is_light_source` ; Terre 400 km ; Lune 0,1 r ; rayon invalide filtré |
| p2 | `initial_rig_orbits_earth_from_the_day_side` (Q3 A) : `FrameState` avec Soleil et Terre | Mode `Orbit { terre }` après un `update` ; distance R⊕/tan(10°) ± 10⁻⁹ ; angle Soleil–Terre–caméra 30° ± 10⁻⁹ ; `None` sans Terre |
| p3 | `camera_mode_shown_follows_the_rig` | `Follow` après arrivée, `Free` après interruption, mode précédent pendant `FlyTo` |

**Fin.** `cargo nextest run -p pandora-app --locked` ; `cargo build --locked -p pandora-app --bin pandora` ;
clippy `-p pandora-app` ; fmt. Le lancement du produit n'est **pas** un critère de fin de U1e2 (§ 2.5 bis).

### U1f. Mesures

**Fichiers.** `navigation/tests/u1f_cost.rs` (`#[ignore]`), `measurements/u1/`. Protocoles § 6.1 et § 6.2.
**Fin.** Fichiers du § 6 présents, critères tenus ; barrière complète (orchestrateur).

### U1g. Option Q5 = B : bouchon minimal d'U2

**Fichiers.** `i18n/src/catalog.rs` (`Catalog::new` → `Ok(Self { lang })`, `lang`, `with_lang` ; `tr` rend
`⟦clé⟧`), `ui/src/ui.rs` (`Ui::new` garde le catalogue, `Ui::frame` rend `Vec::new()`). Chaque corps porte le
commentaire `// bouchon U1g, remplacé par U2`. Test : `the_u1g_stub_catalog_builds_in_both_languages` (`catalog.rs`).
**Fin.** `cargo nextest run -p pandora-i18n -p pandora-ui --locked` ; protocole § 6.3 joué une fois.

## 5. Parallélisme et ordre

| Vague | Agent A | Agent B | Barrière |
|---|---|---|---|
| 1 | U1a (`navigation`, petit crate) | U1e1 (`app`, gros crate) | Suite complète, revue courte des signatures internes de U1a |
| 2 (Q1 requise) | U1b | U1c | Suite complète |
| 3 (Q2, Q3 requises) | U1d (`navigation`) | U1e2 (`app`) | Suite complète, revue |
| 4 (Q5) | U1f | U1g si Q5 = B | Suite complète, mesures, revue finale |

**Premier commit de U1a (vague 1, avant tout autre code)** : champs `NavTarget::is_light_source`,
`NavInput::cancel`, `NavOutput::altitude_m`, accesseur `CameraRig::mode` (corps `unimplemented!`), et les deux
littéraux de `product.rs` complétés (`is_light_source: false`, `cancel: false`) pour que `app` compile. U1e1 crée
son arborescence de travail **depuis ce commit** (il construit `NavInput` avec `cancel`). Ensuite `product.rs` n'est
plus touché avant U1e2.

Dans une vague, les deux agents n'ont **aucun fichier commun**. Fichiers repris d'une vague à l'autre : `free.rs`,
`fly_to.rs`, `zoom_pan.rs`, `search.rs` (bouchons de U1a, remplis en vagues 2 et 3). Mémoire (16 Go) : chaque vague
compile au plus **un** gros crate (`app`) ; les vagues 2 ne compilent que `navigation`. Une arborescence de travail
(`git worktree`) par agent dès qu'ils compilent le même crate (vague 2), fusion à la barrière, comme en P8. Ordre
strict : U1a → U1b, U1c → U1d ; U1a, U1e1 → U1e2 ; tout → U1f.

## 6. Protocoles de mesure

Machine de référence au repos (D18), arbre propre, commit consigné, **après** la fin des bancs Q4 en cours.

### 6.1 Coût par image

`cargo nextest run -p pandora-navigation --release --locked --run-ignored ignored-only -E 'test(u1f_cost) |
test(ten_thousand_entries)' --no-capture`. Le test exécute 10 000 `update` par cas avec 14 cibles (orbite, suivi,
libre avec entrées, vol), puis 1 000 requêtes de recherche sur 10 014 entrées. Sorties
`measurements/u1/cost.{md,csv}` : médiane, p99, max par cas. **Critère** : p99 de `update` ≤ 0,3 ms
(`budget-performance.md` § 2.1, ligne « Navigation, vol animé, picking »), médiane de `query` < 1 ms (une requête
par frappe, pas par image).

### 6.2 Profil du vol Terre → Saturne

Variable `PANDORA_U1_PROFILE_DIR=measurements/u1` lue par `ca71_typing_saturne_…` : écrit `ca71-profile.csv`
(temps, distance à la Terre, distance à Saturne, vitesse perceptive `q`, mode) à 1 ms et `ca71-summary.md`
(durée, écart de centrage, fraction d'écran à l'arrivée, max \|Δq\|). Support de la vidéo D1.

### 6.3 ENF-01 pendant une manœuvre (après U2, ou dès U1g)

`pandora --metrics measurements/u1/manoeuvre` (release, jeu complet, 1 an/s), manœuvre à la main de 60 s : zoom de
400 km au-dessus de la Terre jusqu'à 10⁵ au et retour, puis rotation. Sortie `frames.csv`, `run.json` ; analyse par
`tools/harness`. Critère (ENF-01) : fps médian ≥ 60, p99 ≤ 25 ms. Mesure manuelle donc indicative : la mesure
officielle d'ENF-01 reste celle de Q3.

## 7. Couverture

| Exigence | Sous-lot | Tests |
|---|---|---|
| EF-09 (orbite + suivi ; distance ± 1 % pendant 60 s simulées à 1 an/s) | U1a, U1c, U1d | t1 (`ca70_follow_keeps_distance_within_one_percent_for_60_simulated_s_at_one_year_per_s`), t5, t6, t9, f6, e1 |
| EF-09b (rotation, déplacement latéral, zoom logarithmique de l'altitude D39 à 10⁵ au et retour, sans saut, sans traversée, tremblement ≤ 0,5 px ; ENF-01) | U1a, U1b, U1e2 | t3 (`ca70_zoom_from_400_km_above_earth_to_1e5_au_and_back`), t2, t4, t7, t10, b1 (`ca70_camera_never_enters_a_body_in_free_flight`), b2 à b6, i1 à i8 ; ENF-01 : § 6.3 |
| EF-10b (FR et EN, autocomplétion, casse et accents ; vol 2 à 6 s logarithmique, vitesse continue, interruptible, contourne, ⅓ d'écran, puis suivi) | U1c, U1d | e1 (`ca71_typing_saturne_then_saturn_from_an_earth_zoom_centres_and_follows_saturn`), e2, s1 à s6, f1 à f8 |
| CA-70 | U1a, U1b | t1 à t10, b1 à b6 |
| CA-71 volet T | U1c, U1d | e1, e2, f2 (`ca71_flight_duration_is_logarithmic_and_bounded`), f3 (`ca71_speed_profile_is_continuous`), f4 (`ca71_mouse_input_interrupts_the_flight`), f5 ; volet D : D1 avec § 6.2 |
| D39 | U1a | t4, t7 (`min_altitude_follows_d39`) |
| ENF-21 (tremblement) | U1a | t2 (`ca70_tracked_target_stays_centred_within_half_a_pixel`), t3 |
| Budget CPU 0,3 ms | U1f | § 6.1 |

**À ajouter par U2** (hors U1, noté pour son plan) : `ca71_catalog_names_feed_the_search_index` (« Saturne » et
« Saturn » trouvés depuis l'index construit par `Catalog` FR et EN, `ui/src/panels/search.rs`).

## 8. Risques et points de revue

| Risque | Parade, point de revue |
|---|---|
| Caméra en retard d'une image sur la cible (distance fausse à 1 an/s) | Position recalculée depuis la cible de la même image (§ 2.1) ; t1 à 1 an/s ; revue de `product.rs` : `nav_targets(&frame_state)` de l'image affichée |
| Annulation numérique dans le chemin de vol (b ≈ 10⁹) | `asinh` (§ 2.3) ; f1 |
| Bonds après un arrêt de l'image (import, saut de date) | `dt` borné à 0,1 s ; t8 |
| Gestes mal ressentis (vitesses, sens de la molette) | Constantes nommées d'un seul fichier ; Q2 ; réglage après D1 |
| egui laisse passer un clic destiné à un panneau (ou l'inverse) | Règle « relâchés toujours transmis » ; i6 ; contrôle visuel en U1g ou U2 (**NON VÉRIFIÉ** : sémantique de `consumed`) |
| `app` modifié par un lot U (règle du workspace) | W-1, décision d'orchestrateur avant la vague 1 |
| Coût de `nav_targets` (allocation par image) | Mesuré dans § 6.1 avec 14 cibles ; 10⁴ cibles (Q4 B) à remesurer |
| Contournement qui casse la continuité de vitesse | Remappage C1 (§ 2.1) ; f5 vérifie aussi f3 |

## 9. Documents à aligner après le lot

- **`contrat-api-e1.1.md`** (solution-architect) : A-1, A-2, A-3 (§ 3.3).
- **`workspace-e1.1.md`** : W-1, W-2 ; fichiers ajoutés (`navigation/src/{input,zoom_pan,search}.rs`,
  `app/src/nav_input.rs`).
- **`docs/physics/constantes.md`** : obliquité IAU 2006 (E13), relue par l'astrophysicist.
- **`sequences.md`** : séquence « entrée → `NavInput` → `CameraRig::update` → `CameraView` → rendu », et vol.
- **`STATUS.md`, `SUIVIS.md`** (orchestrateur) : charge 3,5 j (E12) ; ligne U2 « noms FR dans l'index, test
  `ca71_catalog_names_feed_the_search_index`, `pick.rs` » ; ligne Q4 = B si retenue.

## 10. Écarts à la livraison

_Constatés à la clôture (code `297fda3`) ; le code fait foi. Amendements insérés : A-1 à A-3 dans
`contrat-api-e1.1.md`, W-1 et W-2 dans `workspace-e1.1.md` § 3._

| # | Prévu (§) | Livré |
|---|---|---|
| L1 | Vitesse libre ∝ altitude au-dessus de la sphère d'exclusion (§ 2.1, point 2) | ∝ altitude de **surface** (distance − rayon) du corps dont la sphère d'exclusion est la plus proche, la même que `NavOutput::altitude_m` (décision orchestrateur U1e2) |
| L2 | Distance d'arrivée `R / tan(fov/6)` (§ 2.3) | `R·√(1 + 9/tan²(fov/2))` : diamètre **projeté** du disque = ⅓ de la hauteur (5,29 R à 60°) ; la vue de départ D67 garde `R / tan(fov/6)`, à harmoniser après D1 |
| L3 | Remappage radial C1 `d' = ρ + d²/(4ρ)` dans `[0 ; 2ρ]` (§ 2.1, point 3 ; § 2.3) | Détours latéraux continus (`zoom_pan::detour_offset_m`, corps de départ compris quand la cible est derrière lui), contrôle de chaque segment entre deux poses dans le repère de chaque corps (déviation, puis `first_contact`), `push_out_hard` en dernier recours. Amendement (revue B1, 2026-11-14) : un corps apparu, ou déplacé de plus de 10 ρ en une image relativement à la cible du vol, n'a pas de contrôle de segment pour cette image ; seuls les détours et `push_out_hard` le protègent alors (ex. Phobos dès ~1 jour/s) |
| L4 | f3 : continuité mesurée sur corps immobiles (§ 4, U1c) | Ajout d'un critère avec éphémérides mobiles (1 an/s) : position relative à chaque corps proche égale, aux instants communs, à celle du même vol au pas `dt/4` (écart ≤ 10⁻⁹) ; saut de q ≤ 2 % dans le repère de la cible (D-U1f-1) |
| L5 | `push_out_soft` (projection douce) prévue dans `limits.rs` | Supprimé : remplacé par les détours de L3 |
| L6 | `with_mode` toujours en attente jusqu'au `update` suivant (§ 3.1, E5) | `with_mode(Free)` immédiat ; `with_mode(Orbit \| Follow)` pendant un vol : libre à la pose courante, sans pivot ; interruption par l'utilisateur : libre depuis la dernière pose de vol rendue |
| L7 | Roulis en libre seulement (§ 2.1, axe vertical) | Roulis disponible aussi en orbite et en suivi |
| L8 | Rayon des cibles = rayon réel | Mode agrandi : rayon **affiché** (`radius_m × radius_scale`), `min_altitude_m` sur le rayon réel |
| L9 | Toute étoile est source de lumière (`is_light_source`, A-1) | Seule la **première** étoile (ordre de `bridge.rs`) est marquée par `app` ; `navigation` prend la source la plus proche parmi les marquées |
| L10 | Durée 3,5 j + 0,1 j pour U1g = 3,6 j (§ 4, E12) | Réalisé en une session, le 2026-11-13 |
