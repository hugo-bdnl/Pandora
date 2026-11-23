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
