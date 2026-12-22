# Lot 4d d'E1.2 : cinq captures D106 (CA-123) et images E1.1 de CA-60 (CA-162)

Statut : **les cinq captures (a) à (e) sont validées par l'owner (D140, 2026-12-22).** Les références CA-60 n° 1 à 3 de
`measurements/r2/` sont remplacées ; la n° 5 recadrée attend d'être montrée à l'owner.

## Contenu

| Chemin | Rôle |
|---|---|
| `refs/{a_solar_eclipse,b_lunar_eclipse,c_io_shadow,d_saturn_rings,e_charon_shadow}.png` | les cinq captures, 1920x1080, qualité par défaut, sans interface |
| `refs/framing.txt` | instants TDB/UTC, caméra, cible, haut, champ, exposition, grandeurs calculées et MESURÉES sur l'image |
| `scenes/*.scene` | état publié par le monde du produit à chaque instant (positions, orientations, rayons, formes, temps de lumière) |
| `gen/` | générateur des scènes (crate hors workspace : ne touche ni `Cargo.toml` ni `Cargo.lock` du dépôt) |
| `ca60-head/` | les six images de CA-60 avant re-référencement, ancienne / nouvelle / différence x8, `stats.txt` ; candidate n° 5 |

Versionnement : `measurements/**/*.png` est ignoré, avec une exception dans `.gitignore` pour les références (`r2/[1-6]_*.png`,
`4d/refs/*.png`) ; les images de `ca60-head/` sont forcées (`git add -f`).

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
3. CA-60 : `PANDORA_R2_SHOTS=<dossier> cargo nextest run -p pandora-render --locked --run-ignored only --test ca60_shots` (`.rgba`), ou
   `PANDORA_4D_OUT=<dossier> ... --test e12_4d_ca60_head` (PNG et différences avec `r2/`). Ne pas viser `ca60-head/` : il garde les
   comparaisons montrées à l'owner.

## Tests (`crates/render/tests/`)

`e12_4d_framing.rs` (géométrie, sans GPU), `e12_4d_image_diff.rs` (différence d'image, niveau courant : ~12 s), `e12_4d_captures.rs`,
`e12_4d_ca60_head.rs` (artefacts, `#[ignore]`), `e12_4d_common/` (scènes, cadrages, mesures). Placés dans `pandora-render` et non dans `pandora-lab` :
le lab n'a ni le décodeur PNG, ni le harnais de rendu hors écran, et ses dépendances ne peuvent pas changer dans ce lot.

## Variabilité et seuils (CA-123)

Rendu identique au bit près sur 5 processus (MAE 0, max 0 sur les cinq images), et selon l'ordre ou le filtre des captures grâce à un graphe neuf par capture.
Sans cela, une capture rendue après d'autres diffère de 1 à 2 niveaux (indice d'image du tramage : MAE 0,25 à 0,40).

Seuils fixés (qa-engineer) : **MAE <= 0,01 ; p99 <= 2 ; fraction de pixels > 8 niveaux <= 5e-6** (10 pixels), ceux de CA-60.
Bruit mesuré : MAE 0, p99 0, max 0 sur les cinq images, 5 processus de suite. Sensibilité, par mutations temporaires du produit
(retirées ensuite, `git diff -- crates/*/src` vide) :

| Mutation | Capture | MAE | p99 | fraction > 8 | max | Test |
|---|---|---|---|---|---|---|
| Ombre d'Io absente (`shadows/mod.rs`, Io retiré des occultants) | c | 0,0223 | 1 | 1,54e-4 | 140 | rouge |
| `AEROSOL_TRANSMISSION` 0,12 -> 0,15 | b | 0,0098 | 1 | 3,52e-5 | 26 | rouge (fraction seule) |
| Ombre des anneaux sur Saturne coupée | d | 0,507 | 1 | 5,30e-3 | 176 | rouge |
| Ombre des anneaux sur Saturne coupée | CA-60 n° 3 | 0,111 | 1 | 1,00e-3 | 169 | rouge |
| Visée décalée de 0,5 px (test permanent) | d | 0,293 | 6 | 6,05e-3 | 173 | détecté |

Les autres captures restent à 0 sous chaque mutation. Limites : p99 ne voit aucun de ces changements locaux ; pour
`T_aer`, la MAE est juste sous son seuil et la fraction n'a qu'un facteur 7 de marge (un écart plus petit que 0,03 peut passer :
non mesuré). Valable sur la machine de référence seule (R03).

## Provisoire

- Constante `AEROSOL_TRANSMISSION` = 0,12 (commit séparé) : (b) n'est plus provisoire ; `T_aer` calé à un facteur ~1,5 près (§ 3).
- (e) : l'événement du 1988-01-07 est recoupé (§ 4), la variante 2026 (`scenes/e_variant_2026.scene`) n'est pas utilisée.

## CA-60 (D140)

`ca60_image_diff` rend la **scène du produit** (`scenes/ca60_t0.scene`, `e12_4d_common/ca60.rs`), un graphe neuf par capture.
L'indice d'image du graphe neuf vaut le rang de la capture (0 à 5) : les références ont été rendues en série et le tramage en
dépend. Mêmes seuils que CA-123. Les images 1, 2, 3, 4 et 6 sont identiques au bit près (MAE 0, max 0).

| N° | Référence dans `r2/` | SHA-256 (début) |
|---|---|---|
| 1 | remplacée (= `1_earth_limb_400km_head.png`) ; altitude réelle 394 km sur l'ellipsoïde | `4bc6595e0c0ee175` |
| 2 | remplacée (= `2_..._head.png`) | `3d1890ba08774b39` |
| 3 | remplacée (= `3_..._head.png`) | `0e2c65d8ebad4c93` |
| 4, 6 | inchangées | `b737b28fb0bfc7c3`, `04ed58ee061e415d` |
| 5 | **inchangée : le test échoue sur elle tant que l'owner n'a pas validé la candidate** (MAE 5,59, p99 15, fraction 5,2e-2) | `f9c5c8545ed539e9` |

### N° 5 : candidate `ca60-head/5_sky_from_earth_candidate.png`

Observateur à 2,000 m au-dessus de l'ellipsoïde (normale géodésique), 50,629° N, 108,850° O (lieu du cadrage d'origine) ;
Soleil à -5,854° (-6° à l'origine : l'axe terrestre corrigé) ; visée à 25° dans l'azimut du Soleil, champ 60° ; horizon de
niveau à la ligne 977 (abaissement 0,045°). Image proche de la référence d'origine. Défaut : 86 pixels de la ligne 977 prennent
la couleur du ciel, en pointillé, tous à moins de 200 px des bords latéraux (crénelage d'un pixel, horizon au ras des centres de
pixels ; cause exacte non vérifiée). Après accord : la copier sur `r2/5_sky_from_earth.png` et mettre `r2/framing.txt` à jour.

### Écarts constatés avant re-référencement (`ca60-head/`)

Positions du monde à T0 identiques à `support/t0.rs` (0,000 m) sauf Saturne (281 km : le produit place la planète, plus le barycentre du système).

1. `1_earth_limb_400km` (MAE 1,78, p99 33) : Terre aplatie (rayon local 6 377 km contre 6 371 km, la caméra n'est plus à 400 km mais ~394 km), atmosphère ellipsoïdale du lot 4c, axe terrestre corrigé de 0,14° (3g) : terrain décalé et limbe plus fin.
2. `2_earth_moon_1e8m` (MAE 0,0035, max 37, 126 ppm de pixels) : seul le bord de la Lune change (axe de la Lune corrigé de ~1,6° au 3g).
3. `3_saturn_rings` (MAE 0,42, p99 15) : Saturne aplatie (pck00011) et déplacée de 281 km, ombres des anneaux et du globe recalculées (lot 2b), liseré bleu extérieur supprimé.
4. `4_sun_1e13m` : identique.
5. `5_sky_from_earth` (MAE 27, 99,8 % des pixels) : l'observateur à 2 m au-dessus de la sphère de 6 371 008 m se retrouve à plusieurs km de l'ellipsoïde ; l'horizon plat devient courbe et le ciel du crépuscule change (aplatissement et atmosphère ellipsoïdale). Cadrage à refaire par altitude au-dessus de l'ellipsoïde.
6. `6_solar_system_1e5au` : identique.
