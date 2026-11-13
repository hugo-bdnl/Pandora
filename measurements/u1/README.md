# Lot U1f : mesures de la caméra produit (plan U1 § 6.1, § 6.2, § 6.3)

Date : 2026-11-13. Machine : AMD Ryzen 5 5500 (6 coeurs, 12 fils), AMD Radeon RX 6700, Windows 11 Pro 10.0.26300, rustc 1.99.0.
Commit des mesures : `4f70a4e` **plus l'arbre de travail** : `crates/navigation/tests/u1f_cost.rs` (nouveau) et
l'ajout conditionnel de `crates/navigation/tests/ca71_search_then_fly.rs` ne sont pas encore commités ; aucun fichier de
`crates/navigation/src/` n'est modifié. (`docs/STATUS.md` apparaît modifié dans l'arbre : pas par ce lot.) Machine au
repos : une seule commande cargo à la fois, rien d'autre en parallèle. Profil `release`, `CARGO_BUILD_JOBS=6`.

## Verdicts

| Critère | Mesure | Seuil | Verdict |
|---|---|---|---|
| p99 de `update`, orbite | 5,6 us | <= 300 us | PASS |
| p99 de `update`, suivi | 3,8 us | <= 300 us | PASS |
| p99 de `update`, libre avec entrées | 6,5 us | <= 300 us | PASS |
| p99 de `update`, vol (pire cas) | 66,2 us (max 143,6 us), après correctifs D-U1f-1 et B1 | <= 300 us | PASS (marge 4,5) |
| Médiane de `query`, 10 014 entrées | 302,4 us (`u1f_cost`, troisième passage ; 360,3 et 432,9 us avant) ; 409,2 us (`ten_thousand_entries_answer_quickly`) | < 1 000 us | PASS |
| Durée du vol Terre -> Saturne (400 km) | 5,090 s (1 ms) ; 5,100 s (60 Hz, e1) | [2 ; 6] s | PASS |
| Centrage à l'arrivée | 0,0001 px | <= 1 px | PASS |
| Fraction de la hauteur d'écran à l'arrivée | 0,3333 | 1/3 +- 5 % | PASS |
| max abs(Δq) <= 0,02 max q (éphémérides mobiles, 1 an/s) | 0,0012 (0,0436 avant correctif) | <= 0,02 | PASS après correctif D-U1f-1 |

Le premier passage a donné 0,0436 (FAIL) : discontinuité réelle de la caméra (défaut D-U1f-1, ci-dessous), corrigée
puis profil regénéré. Le test `ca71_flight_is_continuous_with_moving_ephemerides` couvre désormais ce cas.

## Fichiers

| Fichier | Contenu |
|---|---|
| `cost.md`, `cost.csv` | § 6.1 : médiane, p99, max, moyenne par cas (`orbit`, `follow`, `free`, `flight`, `query`) |
| `ca71-profile.csv` | § 6.2 : `t_s, dist_earth_m, dist_saturn_m, q_per_s, mode` à 1 ms, 5 090 lignes (premier vol seulement) |
| `ca71-summary.md` | § 6.2 : durée, centrage, fraction d'écran, max abs(Δq) |

## Commandes (depuis la racine, `export CARGO_BUILD_JOBS=6`, une commande cargo à la fois)

```text
cargo nextest run -p pandora-navigation --release --locked --run-ignored ignored-only -E 'test(u1f_cost) | test(ten_thousand_entries)' --no-capture
PANDORA_U1_PROFILE_DIR=measurements/u1 cargo nextest run -p pandora-navigation --release --locked --no-capture -E 'test(ca71_typing_saturne)'
```

Sans `PANDORA_U1_PROFILE_DIR`, `ca71_typing_saturne_…` se comporte comme avant (aucune écriture, aucune assertion
modifiée). Un chemin relatif de la variable s'entend depuis la racine du dépôt.

## § 6.1 Coût par image

Scène de 14 cibles : Soleil, Terre, Lune, Saturne (orbites circulaires de `tests/support`, 1 an par seconde murale,
600 images d'éphémérides rejouées en boucle) et 10 corps fixes. 1 000 `update` de chauffe puis 10 000 mesurés par cas,
`Instant` autour de l'appel seul. p99 = rang `ceil(0,99 n)`.

| Cas | Médiane (us) | p99 (us) | Max (us) |
|---|---|---|---|
| orbite (glisser, panoramique, molette) | 4,0 | 6,2 | 126,8 |
| suivi | 2,4 | 2,7 | 91,0 |
| libre (touches, glisser, molette, roulis, clics) | 4,0 | 5,1 | 89,4 |
| vol (Terre <-> Saturne enchaînés, 37 vols) | 45,8 | 66,2 | 143,6 |
| `query` (1 000 requêtes, 10 014 entrées) | 302,4 | 601,7 | 762,7 |

Sortie brute du test existant `ten_thousand_entries_answer_quickly` : `s6 : médiane = 409.2 us, p99 = 724.2 us, max = 1188.0 us`
(p99 pris au rang 990 sur 1 000 par ce test, `ceil(0,99 n)` ailleurs).

## § 6.2 Profil du vol Terre -> Saturne

| Grandeur | Valeur |
|---|---|
| Durée | 5,090 s (1 ms), 5,100 s (60 Hz) |
| Centrage à l'arrivée | 0,0001 px |
| Fraction d'écran à l'arrivée | 0,3333 |
| max q | 1,2022e5 /s (premier échantillon) |
| max abs(Δq) | 1,4076e2 /s (5,2442e3 /s avant correctif, à t = 0,502 s) |
| max abs(Δq) / max q | 0,0012 (0,0436 avant correctif ; seuil 0,02) |
| q au dernier échantillon | 8,593e2 /s (0,7 % de max q) |

`q` est celui de `tests/flight_support::perceptual_speeds` (déplacement inertiel de la caméra / (dt x largeur de vue
au point visé)), calculé avec les cibles de l'image. Les cibles bougent ici de 1 an/s, donc `q` contient le
mouvement d'entraînement de la Terre (c'est la raison de q = 1,2e5 /s dès le départ).

### Défaut D-U1f-1 (corrigé)

À t = 0,502 s, la distance caméra - Terre passe de 8 097 011 m à 8 393 695 m en 1 ms (+297 km, 3,4 % de la distance,
contre ~8 km par pas avant et après) : la caméra saute. Avec les cibles **figées**, la même mesure donne 3,5e-5
(seconde différence relative maximale, sur 1,5 s) : pas de saut. À 60 Hz (images réelles) le saut relatif atteint 5,0e-2
(t = 0,733 s), contre 8,8e-3 en cibles figées. Hypothèse (non vérifiée) : `fly_to.rs::clear_of_bodies` teste le segment
`pose précédente -> nouvelle pose` contre les positions de l'image **courante** des corps ; or la Terre se déplace de
~940 km par ms à 1 an/s, donc le segment (calculé dans le repère de l'image précédente) coupe la sphère d'exclusion de
la Terre à tort et déclenche `deflect_chord` ou `push_out_hard`. Reproduction : lancer la commande `PANDORA_U1_PROFILE_DIR`
ci-dessus et lire `ca71-profile.csv` lignes t = 0,501 et 0,502 (colonne `dist_earth_m`). Le test e1 ne le voit pas : il
ne contrôle que l'arrivée (durée, centrage, fraction, suivi).

**Cause confirmée et correctif** : l'hypothèse était juste (la Terre avance de 9,4e8 m par ms à 1 an/s, et non 940 km).
`clear_of_bodies` teste maintenant le segment dans le repère de chaque corps (positions de l'image précédente mémorisées
dans `Flight`). Après correctif : pas de distance à t = 0,502 s de 8,23 km (pas normal), second écart relatif de distance
1,5e-5 à 1 ms et 4,2e-3 à 60 Hz, égal au cas à cibles figées. Non-traversée (F1, F2, f5) inchangée.

## Écarts au protocole

1. Le profil à 1 ms est un **rejeu** du premier vol à `dt` = 1 ms (le test e1 avance à 1/60 s) ; la colonne « 60 Hz » du
   résumé reprend les mesures de e1.
2. `u1f_cost` mesure aussi `query` (10 014 entrées, 1 000 requêtes) pour que `cost.md` soit complet ; le test existant
   `ten_thousand_entries_answer_quickly` est lancé aussi, comme le demande le § 6.1, et ses valeurs sont citées ci-dessus.
3. Le cas « vol » enchaîne des vols Terre -> Saturne -> Terre -> ... (37 vols en 11 000 images) plutôt qu'un vol unique,
   pour avoir 10 000 `update` de vol.
4. Arbre de travail non propre (fichiers de test non commités) ; commit de référence `4f70a4e`. Coût et profil remesurés par
   l'orchestrateur après les correctifs D-U1f-1 puis B1 (première image d'un vol, revue), même commande ; `cost.md`,
   `cost.csv` et le profil sont ceux du dernier passage.
5. L'ajout de `PANDORA_U1_PROFILE_DIR` ne porte que sur le premier vol (« Saturne » depuis 400 km).

## § 6.3 ENF-01 pendant une manoeuvre : à jouer par l'owner

Non joué par ce lot (geste manuel). Option réelle de `crates/app/src/cli.rs` : `--metrics DIR`.

1. Machine au repos, jeu complet de masses-tests (`data/testmasses/full/`, requis par `ca80`), depuis la racine :

```text
cargo run --locked --release -p pandora-app --bin pandora -- --metrics measurements/u1/manoeuvre
```

2. Régler le temps à 1 an par seconde, puis, pendant 60 s : zoom (molette) de 400 km au-dessus de la Terre jusqu'à
   10^5 au, retour à 400 km, puis rotation (glisser). Fermer la fenêtre : `frames.csv` et `run.json` sont écrits dans
   `measurements/u1/manoeuvre`.
3. Analyse :

```text
python tools/harness/cli.py analyze measurements/u1/manoeuvre --criteria ca80
```

Critère (ENF-01) : fps médian >= 60, p99 <= 25 ms. Mesure indicative ; la mesure officielle d'ENF-01 reste celle de Q3.

Points de vigilance relevés en préparant la commande (non vérifiés au lancement) : (a) je n'ai trouvé dans
`crates/app/src/` aucun contrôle de vitesse du temps (touche ou option de ligne de commande) ; `UiCommand::Pause` existe
dans `dispatch.rs` mais le bouchon U1g n'émet aucune commande ; le « 1 an/s » du protocole n'est peut-être pas réglable
avant U2 ; (b) la fenêtre mesurée retire `warmupS` de `run.json` : une manoeuvre de 60 s doit tenir après la chauffe ;
(c) le produit (`product.rs`) doit écrire `frames.csv` avec `--metrics` ; non vérifié ici.
