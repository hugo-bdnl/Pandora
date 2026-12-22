# Lot 4d d'E1.2 : cinq captures D106 (CA-123) et images E1.1 de CA-60 (CA-162)

Statut : **candidates, à valider par l'owner.** Rien de `measurements/r2/` n'est remplacé.

## Contenu

| Chemin | Rôle |
|---|---|
| `refs/{a_solar_eclipse,b_lunar_eclipse,c_io_shadow,d_saturn_rings,e_charon_shadow}.png` | les cinq captures, 1920x1080, qualité par défaut, sans interface |
| `refs/framing.txt` | instants TDB/UTC, caméra, cible, haut, champ, exposition, grandeurs calculées et MESURÉES sur l'image |
| `scenes/*.scene` | état publié par le monde du produit à chaque instant (positions, orientations, rayons, formes, temps de lumière) |
| `gen/` | générateur des scènes (crate hors workspace : ne touche ni `Cargo.toml` ni `Cargo.lock` du dépôt) |
| `ca60-head/` | les six images de CA-60 au `HEAD`, ancienne / nouvelle / différence x8, `stats.txt` |

Versionnement : `measurements/**/*.png` est ignoré ; comme pour CA-60 (`!measurements/r2/[1-6]_*.png`), les références sont forcées dans git
(`git add -f`). Une ligne d'exception dans `.gitignore` (`!measurements/4d/refs/*.png`) reste à ajouter par l'orchestrateur.

## Limites des images

- **(d) : angle de phase 60,22°, hors du domaine de la loi photométrique des anneaux** (alpha <= 6°, `rendu-photometrie.md` § 2.2).
  La luminosité des anneaux par rapport au globe n'est donc **pas validée** ; la géométrie (ombres, étendue) l'est.
- (d) : la matière s'arrête au bord extérieur de l'anneau A (136 780 km, NSSDC) : la bande de texture portait au-delà un résidu bleu
  (liseré corrigé). L'anneau F n'est pas dessiné. Un liseré bleu-violet reste au bord intérieur de C : couleur de la bande source, là
  où l'anneau C existe.
- (e) : caméra à 1,0e8 m, champ 6,2° ; rayon apparent Charon / Pluton 0,619 (physique : 0,510).

## Régénérer

1. Scènes (si la physique du produit change) : `cd measurements/4d/gen && CARGO_TARGET_DIR=../../../target-4d-gen cargo build --offline`, puis
   `../../../target-4d-gen/debug/pandora-4d-scenes <racine du dépôt> <racine>/measurements/4d/scenes` (7 scènes, 8 s). Le monde part de ses états initiaux
   (JPL, `data/`) au 1er janvier de l'année (2026 ; 1988 pour (e)) et avance par l'intégrateur du produit jusqu'à l'instant : aucune orbite de substitution.
2. Images : `PANDORA_4D_OUT=measurements/4d/refs cargo nextest run -p pandora-render --locked --run-ignored only --test e12_4d_captures` (11 s). Les cinq ensemble : avec
   `PANDORA_4D_ONLY`, `framing.txt` n'est pas écrit.
3. CA-60 : `PANDORA_4D_OUT=measurements/4d/ca60-head cargo nextest run -p pandora-render --locked --run-ignored only --test e12_4d_ca60_head`.

## Tests (`crates/render/tests/`)

`e12_4d_framing.rs` (géométrie, sans GPU), `e12_4d_image_diff.rs` (différence d'image, niveau courant : ~12 s), `e12_4d_captures.rs`,
`e12_4d_ca60_head.rs` (artefacts, `#[ignore]`), `e12_4d_common/` (scènes, cadrages, mesures). Placés dans `pandora-render` et non dans `pandora-lab` :
le lab n'a ni le décodeur PNG, ni le harnais de rendu hors écran, et ses dépendances ne peuvent pas changer dans ce lot.

## Variabilité et seuil proposé

Rendu identique au bit près sur 3 processus (MAE 0, max 0 sur les cinq images), et selon l'ordre ou le filtre des captures grâce à un graphe neuf par capture.
Sans cela, une capture rendue après d'autres diffère de 1 à 2 niveaux (indice d'image du tramage, historique d'exposition : MAE 0,28). Seuils proposés : ceux de
CA-60 (MAE <= 0,01 ; p99 <= 2 ; fraction > 8 niveaux <= 5e-6). Sensibilité : un décalage de visée de 0,5 pixel donne MAE 0,33, p99 8, fraction 9,6e-3 (33 fois le seuil).
Valable sur la machine de référence seule (R03) ; qa-engineer fixe les valeurs.

## Provisoire / à décider

- Constante `AEROSOL_TRANSMISSION` = 0,12 (commit séparé) : (b) n'est plus provisoire ; `T_aer` calé à un facteur ~1,5 près (§ 3).
- Les références sont des CANDIDATES : l'owner les valide avant que le test les protège.
- (e) : l'événement du 1988-01-07 est recoupé (§ 4), la variante 2026 (`scenes/e_variant_2026.scene`) n'est pas utilisée.

## CA-60 : les six images E1.1 au HEAD (`ca60-head/`, mêmes cadrages que `measurements/r2/`, corps du produit à T0)

Le test `ca60_image_diff` (anciennes scènes de test : sphères, axes codés en dur ; il ne protège pas la scène du produit) **échoue** sur
`3_saturn_rings` depuis l'arrêt des anneaux au bord de A : MAE 0,0924 (seuil 0,01), p99 1, fraction > 8 niveaux 5,1e-3 (seuil 5e-6),
max 123. La référence de `measurements/r2/` contient le liseré bleu ; son remplacement demande l'accord de l'owner.
Positions du monde à T0 identiques à `support/t0.rs` (0,000 m) sauf Saturne (281 km : le produit place la planète, plus le barycentre du système).

1. `1_earth_limb_400km` (MAE 1,78, p99 33) : Terre aplatie (rayon local 6 377 km contre 6 371 km, la caméra n'est plus à 400 km mais ~394 km), atmosphère ellipsoïdale du lot 4c, axe terrestre corrigé de 0,14° (3g) : terrain décalé et limbe plus fin.
2. `2_earth_moon_1e8m` (MAE 0,0035, max 37, 126 ppm de pixels) : seul le bord de la Lune change (axe de la Lune corrigé de ~1,6° au 3g).
3. `3_saturn_rings` (MAE 0,42, p99 15) : Saturne aplatie (pck00011) et déplacée de 281 km, ombres des anneaux et du globe recalculées (lot 2b), liseré bleu extérieur supprimé.
4. `4_sun_1e13m` : identique.
5. `5_sky_from_earth` (MAE 27, 99,8 % des pixels) : l'observateur à 2 m au-dessus de la sphère de 6 371 008 m se retrouve à plusieurs km de l'ellipsoïde ; l'horizon plat devient courbe et le ciel du crépuscule change (aplatissement et atmosphère ellipsoïdale). Cadrage à refaire par altitude au-dessus de l'ellipsoïde.
6. `6_solar_system_1e5au` : identique.
