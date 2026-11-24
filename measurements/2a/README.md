# Lot 2a : ombres et éclipses Terre-Lune (CA-127)

Machine de référence : AMD Radeon RX 6700 (Vulkan), profil `release`, 1920 x 1080. Un seul agent GPU à la fois pendant les
mesures (la ligne de base absolue d'une même scène a pourtant varié d'un facteur 2 entre deux sessions, voir « Dispersion » :
seuls les surcoûts appariés, mesurés dans la même exécution, sont comparés).

## Sous-budget GPU « ombres » (CA-127)

**Surcoût final mesuré, pire cas : 2,22 ms** (scène oblique, caméra au sol au centre de l'ombre, regard à l'horizon, médiane
des 3 passes) ; 2,09 ms sur la scène plein écran dans la pénombre (2,082 à 2,089). Au-dessus de 1,5 ms, donc retour owner
(D102) : surcoût accepté par l'owner, sous-budget **2,6 ms** (D117, 2026-11-24). Chaque scène dans la pénombre (plein écran et
oblique) est vérifiée par l'assertion en release de `crates/render/tests/shadows_cost.rs`
(`SUB_BUDGET_MS`), rejouée active : `test result: ok. 1 passed` (voir `shadows_cost_apres_final.txt`). Dans le produit seul ENF-01
s'applique (D81).

Une première version (pas de 12 pas d'intégration entre deux évaluations de `F`) donnait 1,40 ms mais **n'était pas sans perte** :
sur des rayons obliques elle s'écartait de 0,66 % (limbe) et 0,87 % (sol, horizon) de la luminance sans ombres, soit 60 à 90 fois
le seuil de 1e-4. Elle a été remplacée (voir « Méthode livrée »), au prix du surcoût ci-dessus.

### Méthode de mesure

`PANDORA_2A_PERF=<dossier absolu> [PANDORA_2A_LABEL=_suffixe] cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture shadows_pass_cost`.
Coût = médiane de (temps GPU `planets` + `atmosphere`) ombres actives moins coupées (`PostSettings::set_shadows_enabled`), même
scène, GPU saturé. Blocs de 40 images alternés actifs / coupés, 4 s par état, **3 passes** par scène ; les 6 premières images de
chaque bloc et la première seconde sont écartées. Chaque résultat GPU est rattaché à sa propre image (`GpuSample::frame`).

Scène « verdict » : caméra à 400 km au-dessus du point de la Terre sur l'axe de l'ombre de la Lune au maximum de l'éclipse de
Soleil du 2026-08-12 17:47:05 TDB, regard au nadir, champ 60 degrés. **Couverture calculée et assertée avant la mesure** : 100,0 %
des pixels (1 sur 4 en x et en y) ont un rayon qui traverse la coquille d'atmosphère, et 100,0 % d'entre eux ont `F < 1` au milieu de
leur segment dans la coquille (`cpu_sun_fraction`).

### Méthode livrée (sans perte, mesurée sur rayons obliques)

1. **Rejet exact par cône** : avant toute trigonométrie, un occultant dont le disque ne recouvre pas celui du Soleil rend `F = 1`
   (`sin(theta) > sin(alpha_s + alpha_o)`, marge de 0,1 %) ; côté CPU `ShadowPlan` ne garde que les occultants dont le cône de
   pénombre touche le récepteur.
2. **Points de contrôle espacés en distance** : dans la passe `atmosphere`, `F` est évaluée en des points de contrôle espacés d'au
   moins `0,015 x D_occ x alpha_s` mètres le long du rayon (`shadows::march_spacing_m`, 27 km pour la Lune vue de la Terre), puis
   interpolée linéairement **en distance**. Un trajet court (nadir, 100 km) n'a que quelques points ; un trajet rasant (1 000 km)
   en garde un par pas d'intégration (pas d'économie, pas d'erreur). L'erreur d'interpolation est bornée par l'échelle de la
   pénombre dans les deux cas.
3. **6 nœuds** de Gauss-Legendre au lieu de 8 : écart de 9,4e-6 à la quadrature à 64 nœuds ; points de `TOL-70` (a) inchangés ;
   GPU contre CPU 2,2e-7 (points) et ~1e-6 (balayage de 20 000 configurations).

Écart de l'espacement livré à l'évaluation à chaque pas, tous pixels, en fraction de la luminance sans ombres du pixel (seuil
asserté : **1e-4**, tests `m1_spacing_on_*`) :

| Scène (atmosphère à albédo nul, 960 x 540) | Pixels ombrés (> 1 %) | Écart maximal |
|---|---|---|
| Limbe depuis l'orbite, axe d'ombre à 80 degrés du regard | 9 989 | 2,7e-5 |
| idem à 88 degrés | 6 174 | 2,0e-5 |
| idem à 95 degrés (axe derrière le limbe) | 3 711 | 1,2e-5 |
| Sol au centre de l'ombre, regard à l'horizon (est) | 518 400 | 5,0e-5 |
| Sol, horizon (nord) | 518 400 | 5,4e-5 |
| Sol, 5 degrés au-dessus (ouest) | 518 400 | 5,1e-5 |
| Sol, 15 degrés au-dessus (sud) | 518 400 | 5,4e-5 |
| Terre à 1,5e6 km (rayons presque verticaux) | 22 320 | 2,1e-7 |

### Surcoût mesuré (médiane des 3 passes ; min, max), jeux de la méthode successive

| Scène (1080p) | Avant (rien) | Cône + pas 6 + 8 nœuds (non sans perte) | **Livré (cône, espacement 0,015, 6 nœuds)** |
|---|---|---|---|
| Plein écran, orbite 400 km, dans la pénombre | +11,865 (11,853 ; 11,888) | +2,626 | **+2,087 ms (2,082 ; 2,089)** |
| Oblique : sol au centre de l'ombre, regard à l'horizon | non mesuré | non mesuré | +2,219 ms (2,218 ; 2,220) |
| Plein écran, 400 km, hors pénombre (80 degrés de l'axe) | +3,746 | +0,564 | +0,851 ms (0,850 ; 0,852) |
| Éclipse de Soleil, Terre à 1,5e6 km (36 % des pixels) | +1,232 | +0,371 | +0,146 ms (0,137 ; 0,190) |
| Éclipse de Lune, Lune pleine image | +0,024 | +0,031 | +0,037 ms |

Fichiers : `shadows_cost_avant.*`, `shadows_cost_apres_cone_pas6_8noeuds.*` (étape intermédiaire rejetée),
`shadows_cost_apres.*` (pas 12, rejeté : 1,40 ms mais 0,9 % d'erreur oblique), `shadows_cost_apres_final.*` (livré).

### Dispersion et p99

- Rejeu final (même code) : la scène à 36 % donne +0,146 ms contre +0,616 ms à la session précédente, alors que les autres scènes bougent de moins de 0,5 % : écart de session non expliqué (base absolue variable, voir ci-dessous), sans effet sur le verdict.
- Dispersion des 3 passes de la scène verdict : 0,007 ms (la mesure précédente : 0,6 %). La scène à 36 % varie de 0,17 ms entre
  passes (images lentes isolées).
- Le p99 de 13,2 ms du premier rapport (scène à 36 %) n'est pas imputable aux ombres : le p99 d'une même exécution était de 7,2 à
  7,4 ms **ombres coupées**. Sur la scène verdict, p99 actives 5,99 à 6,01 ms pour une médiane de 5,97 à 6,00 ms : pas de queue.
- La ligne de base absolue de la scène à 36 % varie d'une session à l'autre (2,1 puis 4,1 ms, ombres coupées) : seuls les surcoûts
  appariés sont comparés ; le verdict n'utilise que la scène plein écran (3,9 ms coupées, stable).

## Coût CPU par frame (M2, plus de plafond de corps)

`crates/render/tests/shadows_cpu_cost.rs`, `FrameReport::cpu_record_ms` (préparation des passes et enregistrement), tous les
corps visibles et récepteurs (pire cas), médiane de 270 images, ombres actives contre coupées :

| Corps | Ombres actives | Coupées | Surcoût des ombres |
|---|---|---|---|
| 128 | 2,921 ms | 2,611 ms | +0,310 ms |
| 300 | 3,768 ms | 3,434 ms | +0,334 ms |
| 1 000 | 10,382 ms | 5,949 ms | +4,434 ms |

Données : `shadows_cpu_cost.{csv,txt}` (mesuré sur le plan de candidats ; l'optimisation du pas de contrôle est côté GPU). Le plafond de 128 corps est supprimé. Le travail est `récepteurs visibles x candidats`
(quelques flottants par paire, 4,4 ns mesurés) : négligeable aux tailles réelles (E1.2 : 26 corps), quadratique au-delà. **Cette
campagne dépasse CA-84 (2,0 ms) même ombres coupées** (2,6 ms à 128 corps : 128 sphères dessinées, textures, anneaux) ; elle ne mesure
pas CA-84 tel que défini (temps CPU actif du fil, scène de référence), seulement le surcoût des ombres. Pas de plafond nécessaire
à 300 corps (+0,33 ms) ; à 1 000 corps tous visibles (+4,4 ms) un plafond ou un pré-filtrage spatial resterait à décider : je ne
l'ai pas posé, voir le rapport.

## Captures indicatives (`captures/`)

Éclipse de Lune du 2026-03-03, maximum 11:34:52 TDB (états Horizons DE441 interpolés, Hermite cubique) : caméra à 7 000 km du
centre de la Terre, vers la Lune, champ vertical 1,2 degré (large : 3 degrés), compensation d'exposition de -3 EV (l'exposition
automatique moyenne un cadre en grande partie noir et surexpose le disque). Lune à 2 405 km de l'axe de l'ombre, magnitude
d'ombre recalculée 1,1511 (NASA 1,1507). Fichiers `eclipse_lune_2026-03-03_{max,max_cadrage_large,partielle_-45min,penombre_-90min,partielle_+45min}.png`.
Surface lunaire : texture `moon.ktx2` locale (hors git). Captures produites avant les optimisations ci-dessus (rendu identique dans
`TOL-70`).

## Limites et erreurs

Renvoi du code (`shadows/*`, shaders, `umbra.rs`, `disc.rs`). Points numérotés comme dans le rapport du lot.

1. **Profil de la Lune cuivrée** (`ombres-eclipses.md` § 3, modèle M2 `[proposition astrophysicist]`) :
   - déviation par la forme fermée `nu sqrt(2 pi (R + h) / H)` ; elle redonne la réfraction horizontale usuelle (34 arcmin par
     côté, test `the_ground_grazing_ray_is_deflected_by_about_one_degree`) ; l'intégration numérique du rayon dans l'atmosphère
     exponentielle exacte donne +13 % au sol (courbure, 2 % à 10 km), non retenu ;
   - indice d'Edlén à 550 nm pour les trois canaux (pas de dispersion de la réfraction) ; atténuation par un trajet rasant en
     ligne droite avec les coefficients de `atmosphere::EARTH` ; distance de la Lune fixée à 384 400 km ; atmosphère sphérique ;
   - **le profil n'est validé contre aucune mesure** (sources de la physique non relues) : `TOL-76` n'est vérifié que contre un profil
     de référence du même modèle (quatre fois plus de hauteurs, deux fois plus de nœuds), écart maximal 1,46 %.
2. **Nuages et aérosols (`AEROSOL_TRANSMISSION` = 1,0)** : non calé sur un degré de Danjon (m5). Les sources
   (García-Muñoz et Pallé 2011, JQSRT 112:1609) ne sont pas relues ; la luminosité absolue de la Lune cuivrée (R 8e-4 de
   l'éclairement non occulté au centre de l'ombre) est donc celle d'une atmosphère claire. **Confié à l'astrophysicist.**
3. **Domaine de la Lune cuivrée** : de 0,25 à 2 distances lunaires derrière la Terre, hors du cône d'ombre (`radius > 0`) : rien
   au-delà. **Mode d'affichage agrandi : aucune ombre ni éclipse, Lune cuivrée comprise (D116)** ; les corps agrandis restent
   pleinement éclairés (image identique, au bit près, à un rendu sans ombres : test `d116_...`).
4. **Occultants** : au plus 4 par récepteur (les plus proches de l'axe de pénombre ; le surplus est compté et journalisé). La somme
   `max(0, 1 - somme(1 - F_i))` sous-estime `F` si deux occultants masquent la même zone du disque solaire. Plus de plafond global
   de corps (M2). Les clés `test:*` et le Soleil ne participent pas aux ombres (bancs d'image sans ombre).
5. **Diffusion multiple dans l'ombre** (EF-04b (6)) : seule la diffusion simple de la passe `atmosphere` est pondérée par `F` au
   point de diffusion ; la diffusion multiple garde l'approximation de Hillaire (lumière de l'air éclairé hors de l'ombre, non
   ombrée). Erreur chiffrée par la pondération d'essai (`PostSettings::set_shadow_multi_weighted`, test
   `m4_multiple_scattering_error_bounds`) sur les 296 pixels d'atmosphère de l'ombre profonde de l'éclipse du
   2026-08-12 (vue à 1,5e6 km) : luminance sans ombres 4,21e-2 ; ombre sur la diffusion simple seule (défaut) 1,63e-2 ;
   diffusion multiple aussi pondérée 6,97e-3. **La vérité est dans cet intervalle** : la diffusion multiple non ombrée est donc
   au plus **57 %** de la luminance du défaut dans le cœur de l'ombre (borne haute de l'erreur ; l'erreur réelle est plus petite
   puisque l'ombre de la Lune, de ~300 km de large, est étroite devant le libre parcours de la lumière diffusée). Pondérer
   systématiquement par `F` surestimerait l'assombrissement (borne basse, pas une valeur) : **laissé non pondéré par défaut**.
6. **Temps de lumière** : positions prises telles quelles (lot 2e) ; `shadows::ShadowSources` est le point d'injection des positions
   retardées de la vue de publication (lot 1e).
7. **Précision** : fonction d'ombre en f32 dans les shaders, positions relatives construites en f64 sur le CPU. Disque solaire gris
   (même assombrissement centre-bord pour R, G, B ; Neckel et Labs non utilisé). Pas de pénombre colorée. Sources de la loi centre-bord :
   `photometry::SUN_LIMB_DARKENING` (source secondaire, primaire à vérifier).
8. **Tolérances** : `TOL-70 (b)` est vérifiée côté test à **1e-4** (écart mesuré ~1e-6 sur 20 000 configurations et 3e-6 de bout
   en bout), au lieu du 5e-3 de `tolerances.md` : valeur proposée à l'astrophysicist pour `tolerances.md`. `TOL-76` mesuré à 1,46 %
   (seuil 10 %).
9. **Exposition des captures** : l'exposition automatique moyenne le cadre ; les captures indicatives utilisent -3 EV. Les captures
   officielles (lot 4) devront fixer l'exposition.
