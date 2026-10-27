# T-E1 : passe planètes découpée par corps, CPU attribué (CA-10, CA-11), mesures INDICATIVES

Machine partagée (l'owner s'en sert pendant le lot) : GPU AMD Radeon RX 6700, Vulkan, pilote 26.8.1, 1920 x 1080, release,
présentation `immediate`, sans validation, sans profilage. Toutes les valeurs ci-dessous sont bruitées (deux passages « avant »
consécutifs diffèrent de 10 à 40 %) : aucun PASS / FAIL officiel. Comparaison en alternance avant / après (a, b, a, b).
- AVANT = HEAD 5b9e5b0 (passe de R0 : cube englobant par corps, `bodies.rs` en cercles), binaire compilé dans un worktree séparé.
- APRÈS = arbre de travail de T-E1 (passe `planet/`, `bodies.rs` sur `sim::runner`, zones Tracy).

## Ce qui a changé

1. **Passe planètes** (`crates/render/src/planet/`, shader `shaders/planet/sphere.wgsl`). Le prototype et R0 dessinaient chaque
   sphère dans un cube englobant de côté 2,04 x rayon, faces avant ET arrière, avec `frag_depth` (pas de test de profondeur
   précoce) : coût indépendant de la taille réelle à l'écran. Maintenant :
   - empreinte écran de chaque corps calculée en f64 (`footprint.rs`, tangentes exactes, sans trigonométrie, sûre jusqu'à
     10^26 m) : rectangle de pixels contenant tous les pixels dont le centre est dans la silhouette ;
   - un corps sans pixel couvert (derrière la caméra, hors champ, plus petit qu'un pixel) n'enregistre rien ;
   - un corps visible = un quadrilatère aligné sur son rectangle + un `set_scissor_rect` + un appel de dessin (une instance
     par corps, attributs d'instance, un seul groupe de liaison) ;
   - si rien n'est visible, la passe de rendu n'est pas ouverte (coût GPU : les deux horodatages seulement, 0,004 ms).
   Cubes et quadrilatères de test (`test:cube`, `test:quad`) : même test d'empreinte (sphère englobante), puis rendu de
   `geometry.rs` inchangé ; au-delà de 256 corps dans la frame (scénario `drawcalls`, 10^4 cubes) ils sont tous dessinés sans
   test, pour ne pas ajouter de CPU à la mesure de soumission (CA-14, CA-28).
2. **`frame_graph.rs`** : l'emplacement `planets` reçoit `PlanetsPass` ; zones Tracy (voir plus bas).
3. **`bodies.rs`** (W-6) : `sim::runner::start` (IAS15, noyau par paires, 1PN solaire) + `set_target_tdb_s` + `sample_into`.
   Cible = t + cadence mesurée x `LEAD_S`. L'API de `Scene` est conservée (`path.rs` et `jitter.rs` inchangés).
   Un saut en avant ou le démarrage attendent (10 s maximum) que le fil physique ait produit l'instant demandé, au lieu de
   servir une position bornée ; en régime la cible a 0,25 s d'avance et l'attente ne joue pas.
4. **`static_rules.rs`** : exemption D5 pour `crates/sim-cli/src/bench_cmd.rs` (même forme que `host.rs`).

Preuves de correction visuelle : 9 tests GPU (`planet/gpu_tests.rs`) comparent pixel à pixel la passe découpée et la passe de R0
sur des poses variées (sphère centrée, recouvrements et ordre de profondeur, bord d'écran, Terre à 10^7 m, sphère plus grande
que l'écran, caméra dans la sphère, sphères + cubes, caméra inclinée hors de l'origine) : écart de couverture <= 0,1 % + 4 px,
écart de couleur <= 2/255. 5 tests de l'empreinte (comparaison à la force brute sur 1920 x 1080). Captures `path` :
`shots/*-t9.png` (Terre à 3e5 m), `shots/*-t11.png` (Terre à 6e7 m ; silhouette identique, rayon 131 px). La phase d'éclairement
diffère entre avant et après : c'est la physique (cercles de R0 contre N-corps), pas le rendu ; la Lune est maintenant près de
la Terre.

## Passe planètes par décade d'altitude (ms, médiane, scénario `path`, 60 s dont 10 s de chauffe)

Fichiers : `before/path-{a,b}`, `after/path-{a,b}` (`frames.csv`, `run.json`). Décades 10^0 à 10^6 : consignées, sans seuil.

| décade (m) | avant a | avant b | après a | après b |
|---|---|---|---|---|
| 1e0 | 0.2290 | 0.2050 | 0.2600 | 0.1970 |
| 1e1 | 0.2200 | 0.1960 | 0.4150 | 0.1990 |
| 1e2 | 0.2350 | 0.1990 | 0.3420 | 0.2100 |
| 1e3 | 0.2380 | 0.1890 | 0.3030 | 0.2010 |
| 1e4 | 0.2140 | 0.1780 | 0.2610 | 0.1870 |
| 1e5 | 0.2040 | 0.1600 | 0.2000 | 0.1570 |
| 1e6 | 0.2350 | 0.2050 | 0.1530 | 0.1320 |
| 1e7 | 0.0531 | 0.0469 | 0.0404 | 0.0358 |
| 1e8 | 0.0248 | 0.0266 | 0.0330 | 0.0226 |
| 1e9 | 0.0244 | 0.0251 | 0.0266 | 0.0218 |
| 1e10 | 0.0235 | 0.0255 | 0.0206 | 0.0194 |
| 1e11 | 0.0242 | 0.0258 | 0.0277 | 0.0216 |
| 1e12 | 0.0224 | 0.0255 | 0.0056 | 0.0040 |
| 1e13 | 0.0237 | 0.0234 | 0.0056 | 0.0040 |
| 1e14 | 0.0234 | 0.0237 | 0.0058 | 0.0039 |
| 1e15 | 0.0249 | 0.0233 | 0.0051 | 0.0042 |
| 1e16 | 0.0282 | 0.0229 | 0.0049 | 0.0041 |
| 1e17 | 0.0332 | 0.0235 | 0.0039 | 0.0042 |
| 1e18 | 0.0364 | 0.0232 | 0.0034 | 0.0038 |
| 1e19 | 0.0367 | 0.0233 | 0.0037 | 0.0038 |
| 1e20 | 0.0350 | 0.0228 | 0.0038 | 0.0038 |
| 1e21 | 0.0259 | 0.0225 | 0.0038 | 0.0037 |
| 1e22 | 0.0245 | 0.0215 | 0.0038 | 0.0036 |
| 1e23 | 0.0309 | 0.0222 | 0.0037 | 0.0037 |
| 1e24 | 0.0292 | 0.0211 | 0.0036 | 0.0035 |
| 1e25 | 0.0357 | 0.0211 | 0.0043 | 0.0038 |

Lecture :
- **Avant, déjà sous le seuil de 0,05 ms au-delà de 10^8 m dans ce binaire release** (0,021 à 0,037) : les 0,61-0,77 ms du
  prototype ne se reproduisent pas avec la passe portée en R0 (cube englobant, release). Le défaut résiduel avant T-E1 était
  la décade 10^7 (0,047-0,053 : la Terre couvre ~24 % de l'écran) et un coût fixe de 0,02-0,037 ms par passe ouverte, à toutes
  les altitudes. Un premier passage « avant » (non conservé) donnait 0,072 à 10^7 et 0,035-0,040 ailleurs.
- **Après** : décade 10^7 : 0,036-0,040 ms (marge ~20 %, la plus faible du tableau) ; 10^8 à 10^11 : 0,019-0,033 (passe ouverte
  car le Soleil ou une planète couvre des pixels) ; 10^12 à 10^25 : 0,0035-0,0058 (aucun corps ne couvre un centre de pixel, la
  passe n'est pas ouverte). Le coût fixe d'une passe ouverte (~0,02 ms) reste ; le levier suivant serait de fusionner
  l'effacement de la cible dans cette passe (`LoadOp::Clear`), non fait (hors fichiers du lot, voir questions).
- Décade 10^26 : le scénario atteint 10^26 m en un seul instant (t = 30 s) ; la décade [10^26 ; 10^27[ n'est pas parcourue et le
  harnais la signale « FAIL non parcourue ». Voir questions ouvertes.
- Sous 10^6 m (Terre plein écran, ~2 M pixels écrits avec `frag_depth`, donc sans test précoce) : 0,13-0,26 ms, inchangé (bruit).

## CPU (temps actif du fil de rendu, `path`, build release)

| Run | médiane (ms) | p99 (ms) |
|---|---|---|
| avant a / b | 0,321 / 0,243 | 1,485 / 0,519 |
| après a / b | 0,309 / 0,248 | 1,629 / 0,572 |
| premier passage avant (non conservé) | 0,155 | 0,222 |
| après, build `profiling` avec client Tracy connecté | 0,264 | 0,809 |

- Le CPU n'a pas bougé : la passe portée en R0 est déjà à 0,25-0,32 ms médiane (proche des 0,31 ms de cpp), loin des 1,65 ms du
  prototype (qui comptait les attentes, Q4 § 5 point 2). Le p99 dépend surtout de l'activité de la machine (1,5-1,6 ms quand
  l'owner travaille, 0,5-0,6 ms sinon) : **CA-11 (médiane <= 1,0 ms, p99 <= 2,0 ms) est tenu avec marge dans ces mesures ; la
  base B indicative est ~0,25-0,30 ms**, à consigner officiellement.
- `drawcalls` (10^4 cubes, 20 s) : `cpu_submit_ms` médiane avant 4,21 / 4,12, après 4,09 / 4,28 : parité (le test d'empreinte
  des cubes est désactivé au-delà de 256 corps). Une première version testant les 10^4 cubes donnait 4,6 / 4,8 (+0,5 ms).
  Fichiers : `before/drawcalls2-{a,b}`, `after/drawcalls2-{a,b}`.

## Attribution Tracy (CA-11), méthode corrigée (frame par frame)

Outil : le client gratuit **Tracy 0.14.1** est déjà installé (winget `wolfpld.tracy`) ; il se connecte au `tracy-client` 0.19 du
projet (vérifié). Rien à installer ; `tracy-capture` (ligne de commande) produit le fichier, `tracy-profiler.exe` sert à le parcourir.

Ancienne méthode (abandonnée) : somme des temps propres sur toute la capture / `cpu_active_ms` moyen = 104 %, valeur qui tendait vers
100 % par construction (l'attente des timestamps était dans « notre code » ; `frame_state`, `create_view` n'étaient dans aucune zone).

Zones (toutes sur le fil de rendu) :
- « notre code » : préparation et empreintes de `planets` (dont `prepare_meshes`), `CameraInput`, `prepare_capture`, `frame_state` et
  `update` de `path` ; « wgpu » : chaque appel wgpu (encodeur, horodatages, passes, `finish`, `write_buffer`, `create_view`,
  `queue.submit`, relecture des timestamps, tout `record_ui` = egui-wgpu) ;
- « pilote » : `queue.present`, attente exclue de l'actif (§ 5.2), utilisée comme MARQUE DE FRAME ;
- **attente des timestamps (`FrameGraph::begin_frame`) et acquisition : hors de toute zone** (`begin_frame` est appelé avant la zone
  « notre code » de `submit.rs`) : ni attribuées, ni comptées dans l'actif.

Calcul (`tracy_share.py`, `tracy-csvexport -u`) : temps propre de chaque zone (durée moins celle des zones filles), regroupé par frame
(de la fin de la zone « pilote » précédente à la fin de la courante), comparé à `cpu_active_ms` de la même ligne de `frames.csv`.
Une frame sautée fait échouer la comparaison (nombres différents). Tout travail actif hors zone abaisse la part.

Capture indicative (`tracy/path.tracy`, 30 s, 25 871 frames, 791 530 zones, machine peu chargée) :
`python -X utf8 measurements/t-e1/tracy_share.py measurements/t-e1/tracy/path.tracy measurements/t-e1/tracy/run --warmup-s 5`
- 21 977 frames comparées ; actif 0,170 ms en moyenne (médiane 0,165) ; attribué (notre code + wgpu) 0,165 ms par frame ;
- **part globale 97,1 %** ; part par frame : médiane 97,1 %, p10 96,7 %, min 70,7 % ; 6 frames sur 21 977 sous 90 %.
- Trou connu restant (~3 %) : le pont `bridged -> RenderFrame` et le bilan de frame de `app` (`shell.rs`, hors de ce lot) ne sont
  dans aucune zone ; leur zone « notre code » est à ajouter par le lot propriétaire de `app`.

Limites :
- « wgpu » et « pilote » ne sont pas séparables dans `queue.submit` (`vkQueueSubmit` est appelé dans wgpu) ; décision orchestrateur :
  CA-11 accepte « pilote » = `present` seul.
- Toutes les zones pointent `profiling.rs:42` ; elles se distinguent par leur nom.
- `GeometryRenderer::prepare` (code de `geometry.rs`) mélange calcul et `write_buffer` : classé « notre code » en bloc.

## Vérifications du lot (après corrections)

- `cargo nextest run --workspace --locked` : 517 passés, 1 ignoré.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` : propre ; idem `-p pandora-lab -p pandora-render --features
  pandora-app/profiling,pandora-render/profiling`.
- `cargo fmt --check` : propre.
- Validation Vulkan (`--validation`, `path` 60 s, première version du lot) : 0 erreur, 0 avertissement.
- `path` release 25 s après corrections : 0 frame bornée (`sim_clamped` = 0), CPU actif médiane 0,158 / p99 0,265 ms, planètes 0,033 ms
  (dans la fenêtre 5-25 s, soit les décades 10^7 à 10^8 de la première moitié de la montée).

## Protocole officiel à lancer (machine au repos : aucun navigateur, jeu, build ni mise à jour en cours)

Prérequis : arbre propre et commité (le harnais refuse « -dirty »), `cargo build --release -p pandora-lab --locked`.

**CA-10 et CA-11 chiffrés** (3 exécutions, médiane des 3) :

```
for i in 1 2 3; do
  target/release/pandora-lab.exe --scenario path --out measurements/t-e1/official/path-$i
  python tools/harness/cli.py analyze measurements/t-e1/official/path-$i --criteria ca10,ca11 --base-b-ms <B de la 1re exécution>
done
```

(défauts : 60 s dont 10 s de chauffe, `immediate`, 1920 x 1080, sans validation, sans profilage.) Reporter : tableau par décade
(`gpu_planets_ms`), décades 10^0 à 10^6 consignées, CPU actif médiane et p99, B = médiane CPU de la 1re exécution.

**CA-11, capture Tracy** (build `profiling`, un seul run, ~40 s ; la part est calculée frame par frame) :

```
cargo build --release -p pandora-lab --features pandora-app/profiling --locked     # cible dédiée recommandée
TRACY="$LOCALAPPDATA/Microsoft/WinGet/Packages/wolfpld.tracy_Microsoft.Winget.Source_8wekyb3d8bbwe"
"$TRACY/tracy-capture.exe" -o measurements/t-e1/official/path.tracy -f -s 40 &      # attend la connexion du client
target/release/pandora-lab.exe --scenario path --warmup-s 5 --duration-s 25 --out measurements/t-e1/official/tracy-run
python -X utf8 measurements/t-e1/tracy_share.py measurements/t-e1/official/path.tracy measurements/t-e1/official/tracy-run --warmup-s 5
```

Attendu : part globale >= 90 % (la sortie donne aussi la médiane, le p10 et le nombre de frames sous 90 %). Ouvrir `path.tracy` dans `tracy-profiler.exe` pour la revue visuelle (non requis pour le
chiffre). `analyze ... --profiling` accepte ce run (build `profiling`) ; ses valeurs de CPU ne sont pas celles de CA-11 (le build
de CA-11 est sans profilage, ADR-0017 point 6).

## Décisions de l'orchestrateur et points à surveiller

- CA-10 couvre [10^7 ; 10^26[ : 10^26 est la borne haute (le harnais n'est pas changé). CA-11 accepte « pilote » = `present` seul.
  `LoadOp::Clear` dans la passe planètes : décidé avant R1. `frames.csv` et PNG de `measurements/t-e1` restent ignorés par git.
- `sim_clamped` est branché (`Scene::take_clamped` dans `path.rs` et `jitter.rs`) ; un échantillon borné n'est plus mis en cache.
- **À surveiller en R1 (revue, point 8)** : précision f32 près de la surface. Le centre est envoyé au shader en repère vue en f32 et
  `hit - c` y est calculé en f32 : à quelques mètres d'une surface de 6,4e6 m de rayon, `perp = c - along * ray` perd ~7 chiffres
  (annulation sur des valeurs de l'ordre de 6e6 m) ; correct à l'échelle du pixel aujourd'hui (aucune texture), mais l'ombrage fin,
  les normales et un éventuel relief devront être calculés relativement à la surface (centre soustrait en f64 côté CPU ou
  coordonnées locales au corps).

## Limites connues (revue ciblée, 2026-10-27)

- `tracy_share.py` : une frame sautée reporte ses zones sur la suivante ; la part par frame est plafonnée à 100 % et le nombre de frames plafonnées est affiché (0 sur la capture indicative).
- `bodies.rs` : `earth_at` recalcule `epoch + (t - epoch)`, parfois différent de `t` au bit près : second `sample_into` sans effet physique (≈ 3 mm). Un `t` resté borné au-delà du produit peut faire attendre 10 s par lecture, mutex tenu : acceptable pour un outil de mesure.

## CA-10 décade 10^7 : analyse du coût et essais (2026-10-27, machine au repos, INDICATIF, aucun changement livré)

Contexte : mesure officielle 10^7 = 0,0556-0,0558 ms (FAIL, seuil 0,05). Essais faits avec des variantes TEMPORAIRES du code
(toutes retirées, arbre revenu à HEAD 660e21e), `path` 70 s, médiane par décade de `gpu_planets_ms`. Les sessions diffèrent de ~5 %
(base 10^7 : 0,0511 à 0,0531 ici, contre 0,0557 le jour de la mesure officielle) : comparer à l'intérieur d'une même ligne de tableau
seulement. Les colonnes sont 10^7 / 10^8 (ms).

Ce que mesure `gpu_planets_ms` (spec § 5.1, `frame_graph.rs`) : écart entre deux `write_timestamp` d'encodeur
(`BOTTOM_OF_PIPE`) posés avant et après `pass.record` de l'emplacement. Avec une passe non ouverte, l'intervalle vaut 0,0065 ms
(deux horodatages consécutifs, décades >= 10^12).

| Variante | 10^7 | 10^8 | Lecture |
|---|---|---|---|
| base (HEAD) | 0,0511-0,0531 | 0,0357-0,0360 | |
| passe ouverte, AUCUN dessin | 0,0269 | 0,0268 | coût fixe d'une passe ouverte = 0,0204 ms au-dessus de 0,0065 |
| idem, sans attachement de profondeur / store `Discard` profondeur / store `Discard` HDR | 0,0268 / 0,0269 / 0,0268 | idem | le coût fixe ne dépend ni des attachements ni des opérations |
| 2 passes vides l'une après l'autre / 4 passes | 0,0378 / 0,0586 | 0,0377 / 0,0586 | chaque passe supplémentaire coûte 0,0105 ; la première en coûte 0,0204 |
| dessin de corps minuscules (10^9) | | 0,0342-0,0350 | un dessin minimal ajoute ~0,0075 (latence du pipeline graphique) |
| fragment trivial (couleur et profondeur constantes, sans calcul) | 0,0526 | 0,0347 | = base : le calcul du shader n'est PAS le coût par pixel |
| sans `frag_depth` (profondeur fausse, pour mesure seulement) | 0,0489 | 0,0354 | l'export de profondeur coûte ~0,004 |
| format HDR RGBA8 au lieu de RGBA16F (pour mesure seulement) | 0,0502 | 0,0360 | la bande passante couleur coûte ~0,0025 |
| effacement HDR + profondeur dans la passe planètes (`LoadOp::Clear`), passe d'effacement réduite à la swapchain | 0,0637 | 0,0516 | PIRE : +0,008 à 0,013 |
| idem, effacement de la swapchain reporté après les planètes (aucune passe avant) | 0,0647 | 0,0538 | PIRE : +0,012 à 0,018 |
| effacement déplacé dans l'intervalle de l'emplacement 0 | 0,0523 | 0,0358 | = base : le coût fixe n'est pas une dépendance avec la passe d'effacement |

Conclusions :
1. Décomposition à 10^7 (base ~0,052) : 0,0065 horodatages + 0,0140 coût fixe de passe + 0,0075 latence d'un dessin + ~0,018 travail
   par pixel (~0,5 M pixels de la Terre, ~0,63 M avec les coins du rectangle). Le travail par pixel est limité par le rastériseur et
   l'export de profondeur, pas par l'ALU ni par la bande passante couleur (fragment trivial identique, RGBA8 : -0,0025).
2. Le levier « fusionner l'effacement dans la passe planètes » (piste de T-E1) AGGRAVE la mesure : l'effacement entre dans
   l'intervalle chronométré (+0,008 à +0,018 ms) et ne retire aucun coût fixe (la passe vide coûte 0,0204 que l'effacement la précède
   ou non). Il réduirait peut-être le temps GPU total de la frame, mais pas `gpu_planets_ms`. Non retenu.
3. Les leviers restants sont de 0,002 à 0,004 ms chacun (rectangle -> polygone serré, profondeur par fragment impossible à retirer
   sans fausser l'ordre des corps) : 0,045 n'est pas atteignable à 10^7 m dans les fichiers du lot sans changer le contenu rendu ou
   la mesure. Le coût fixe (~0,02 ms pour une passe ouverte) est celui du pilote AMD, indépendant de ce que la passe fait.
4. La spec le prévoit déjà (§ 5.1 précision 1 et 2) : sous 10^7 m le coût dépend de la Terre, et à la clôture d'E1.1 le seuil
   passe aux décades >= 10^8 (CA-85), où toutes les mesures passent (0,0368 max).
