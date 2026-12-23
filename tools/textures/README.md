# Textures des corps (D48, D49)

Les textures ne sont pas dans git : les originaux sont téléchargés, les KTX2 (BC7 sRGB, mips complets) sont générés.

```
python -m pip install pillow numpy                         # une fois (gratuit)
python -I tools/textures/build_textures.py status          # état de chaque texture
python -I tools/textures/build_textures.py download --record   # originaux -> .cache/textures/orig/ (séquentiel, 5 s entre deux requêtes)
python -I tools/textures/build_textures.py build           # KTX2 -> assets/textures/<clé>.ktx2
python -I tools/textures/test_textures.py                  # encodeur et format (ignorés sans numpy)
python -I tools/textures/measure_b4.py [--keys k] [--channels]  # banc B4 (CA-61) : SSIM, PSNR, pire tuile, KTX2 contre original -> measurements/ca61-b4/b4.csv
```

- `manifest.json` (versionné) : URL, taille, SHA-256 de chaque original, licence, crédit, paramètres. Les empreintes sont
  vérifiées à chaque exécution ; `--record` les consigne.
- Sources `manual` : le site refuse le téléchargement automatique (Solar System Scope : contrôle anti-robot, non contourné)
  ou l'URL directe est introuvable (Cérès, USGS). Télécharger depuis la page indiquée dans un navigateur, déposer le fichier
  sous le nom `source.file` dans `.cache/textures/orig/`, puis relancer `build`. En attendant, une solution d'attente
  (`stopgap`, copie WebP de la bibliothèque locale, même licence CC BY 4.0) est utilisée quand elle existe ; le résumé de
  `build` la signale.
- Terre : deux tuiles de 10 800 x 10 800 (longitudes -180..0 puis 0..180) dans un seul KTX2 à deux couches : le GPU de
  référence refuse 21 600 px de large (limite de 16 384 px).
- Encodeur : `bc7_mode6.py` (numpy, sans binaire externe). BC7 mode 6 seulement : PSNR ~43 à 52 dB mesuré sur des
  recadrages de Blue Marble ; sous celui d'un encodeur à recherche de modes. Banc B4 (D91) : SSIM luma 0,983 à 0,999, mesuré par
  `measure_b4.py` (`ssim.py`), résultats et seuil proposé dans `measurements/ca61-b4/README.md`.
- Mips : boîte 2 x 2 en lumière linéaire, par tuile. Format : KTX2 sans supercompression (décodeur zstd non choisi),
  niveaux du plus petit au plus grand dans le fichier, alignés sur 16 octets, DFD de BC7 sRGB.

## Cartes partielles (D105, CA-136, lot 2d)

Une carte dont une partie n'a jamais été imagée (Pluton, Charon, Triton, Europe, Ganymède, Callisto, Titan, les cinq lunes d'Uranus,
la rangée polaire d'Io) déclare `process.coverage` dans le manifeste. La chaîne (`coverage.py`) :

1. masque à la résolution native : pixel cartographié si une bande diffère de `nodata` (0 : tag GDAL_NODATA des GeoTIFF USGS, convention
   pour les PNG et les TIFF JPL), hors des `extra_mask` éventuels (bornes `{"lat": [min, max], "lon_east": [de, a], "max_level": n}`
   dans le repère de l'original, ou critère sur les pixels) ;
1 bis. `coverage.zero_rule = "largest_gap"` (lunes d'Uranus, TIFF sans tag nodata) : seuls les 0 reliés à la plus grande lacune (connexité 8,
   bords gauche et droit raccordés) sont non cartographiés ; les autres 0 sont de la donnée sombre écrêtée à 0 (4 à 7 de médiane
   alentour), gardée telle quelle (ni neutre ni interpolation). Règle fausse pour une carte à plusieurs lacunes réelles (pôles nord
   et sud de Ganymède et Callisto, rangée polaire de Charon) : elle n'y est pas déclarée ;
2. réduction par moyenne de boîte pondérée par le masque, bornes de bande FRACTIONNAIRES (pas de décalage) (pas de liséré sombre) ; texel cartographié si couverture >= `min_coverage` (0,5) ;
3. teinte provisoire (`grayscale_tint`) sur les seuls texels cartographiés ;
4. texels non cartographiés : R = G = B = N, N = moyenne de la zone cartographiée de la texture FINALE (teinte comprise), pondérée par la
   surface (cos de la latitude), EN LUMIÈRE LINÉAIRE : valeurs sRGB décodées, luminance Rec. 709, moyenne, réencodée en sRGB, arrondie.
   Elle conserve le flux moyen de la carte (décision de l'owner, lot 2d) ;
5. masque de couverture dans l'alpha (255 cartographié, 0 non cartographié) ; roulement de longitude ensuite ;
6. `verify_neutral` contrôle la texture finale RGBA8 avant encodage (R = G = B, N à ± 1 de la moyenne recalculée, alpha binaire) : refus
   de générer sinon. Le résultat par carte (niveau N, part non cartographiée) est affiché et consigné dans `.cache/textures/BUILD.json`.

BC7 mode 6 et le bord : les blocs 4 x 4 entièrement hors masque sont restitués à ± 1 niveau de N ; les blocs à cheval sur le bord n'ont
qu'une paire de points d'extrémité et leurs texels neutres dérivent (frange d'au plus un bloc, artefact de compression et non
comblement : accepté pour les cartes de 8 192 px, l'écart maximal mesuré est consigné par carte dans `BUILD.json`, `coverage.decoded`).
Les cartes de 1 440 px (lunes d'Uranus, `process.encoding = "rgba8"`) sont livrées en RGBA8 sRGB non compressé avec mips (~5,5 Mo) : aucune
frange. L'alpha est informatif (le shader l'ignore) ; un usage futur du masque au texel doit prendre le masque avant encodage.

Longitude : chaque carte consigne dans le manifeste le repère IAU (gazetteer USGS, Est positif) sur lequel son roulement a été vérifié.
