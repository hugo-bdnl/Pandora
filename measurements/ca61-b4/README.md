# CA-61, banc B4 : perte de qualité des textures BC7 (D91)

Mesure faite le 2026-11-18 (Python 3.12.10, numpy 2.4.4, Pillow 12.2.0, 12 cœurs, une seule exécution), 15 KTX2 sur 15,
toutes contre leur **original** (aucune solution d'attente utilisée, le script la refuse). Résultats bruts : [b4.csv](b4.csv).
**Seuil proposé : à valider par l'owner avant Q3** (voir § 3).

## 1. Méthode

- **Référence** : l'image que reçoit l'encodeur, produite par `build_textures.load_pixels` (même original, même SHA-256 vérifié,
  même LANCZOS, mêmes teintes de Pluton/Cérès/Vesta, même roulement de longitude, même étirement au multiple de 4 px, même
  découpe en tuiles pour la Terre). **Mesuré** : niveau 0 du KTX2, relu par un lecteur KTX2 du projet et décodé par
  `bc7_mode6.decode` (décodeur du projet, mode 6 ; il vérifie que chaque bloc est en mode 6). Pas de code Rust.
- **SSIM** : Wang et al. 2004, fenêtre gaussienne 11 x 11, sigma 1,5, K1 = 0,01, K2 = 0,03, L = 255, mode « valide », float64,
  sur la **luma Rec. 709 des valeurs sRGB codées** (`tools/textures/ssim.py`, 11 tests dont identité = 1 et cas constant à
  forme close). PSNR : MSE sur les trois canaux RGB, L = 255.
- **Pire tuile** : moyenne de la carte SSIM sur des tuiles d'environ 512 x 512 (au moins 512 de côté ; pour `saturn_rings`,
  500 px de haut, la tuile fait toute la hauteur : 500 - 10 = 490 lignes de carte, 15 tuiles de large). Les coordonnées (x,y)
  sont celles de la **carte SSIM**, décalée de 5 px par rapport à l'image (fenêtre 11 x 11 en mode valide). Minimum sur la
  texture (la Terre : sur ses deux couches ; chaque couche est mesurée seule, la fenêtre ne franchit pas la couture).
- **SSIM par canal** (`ssim_chan_min`) : minimum des moyennes SSIM de R, G, B, à titre d'information.
- **Anneaux** : luma de la couleur prémultipliée par alpha sur fond noir ; alpha mesuré à part (SSIM, PSNR, écart max).
- **Hors périmètre** : la perte du rééchantillonnage de l'original vers la résolution livrée (ex. 8K -> 4 096 px pour Soleil,
  Jupiter, Saturne) n'est pas mesurée, la référence étant déjà réduite ; les mips non plus. B4 ne mesure donc que la compression
  BC7 (périmètre à confirmer par l'owner).
- Dépendances : numpy et Pillow, déjà prérequis de `build_textures.py` ; rien de nouveau. Les modules SSIM sont en numpy (SSIM
  en Python pur sur 600 Mpx n'est pas praticable) ; les tests sont ignorés sans numpy, comme `test_textures.py`.

## 2. Résultats (`--channels`, durée totale ~ 15 min)

| Texture | Résolution | SSIM luma | PSNR (dB) | Pire tuile (SSIM ; x,y) | SSIM min canal | Durée (s) |
|---|---|---|---|---|---|---|
| earth | 2 x 10 800 x 10 800 | 0,99842 | 48,42 | 0,97989 (couche 1 ; 7707,5651) | 0,9380 | 390 |
| earth_night | 13 500 x 6 752 | 0,99863 | 47,94 | 0,99299 (9858,518) | 0,9973 | 152 |
| moon | 8 192 x 4 096 | 0,99797 | 50,93 | 0,99787 | 0,9961 | 56 |
| pluto | 8 192 x 4 096 | 0,99873 | 49,60 | 0,99765 | 0,9979 | 58 |
| ceres | 7 384 x 3 692 | 0,99418 | 49,08 | **0,95663** (2633,3156) | 0,9937 | 45 |
| vesta | 8 192 x 4 096 | 0,99802 | 52,76 | 0,99342 (1636,0) | 0,9964 | 57 |
| sun | 4 096 x 2 048 | **0,98267** | **43,00** | 0,97654 (2334,679) | 0,9668 | 14 |
| mercury | 8 192 x 4 096 | 0,99807 | 46,69 | 0,99785 | 0,9978 | 55 |
| venus | 4 096 x 2 048 | 0,99773 | 54,28 | 0,99747 | 0,9966 | 14 |
| mars | 8 192 x 4 096 | 0,99611 | 45,22 | 0,99313 (4363,2918) | 0,9854 | 55 |
| jupiter | 4 096 x 2 048 | 0,99444 | 47,44 | 0,99226 (1167,679) | 0,9853 | 14 |
| saturn | 4 096 x 2 048 | 0,99753 | 52,24 | 0,99727 | 0,9957 | 14 |
| saturn_rings | 8 192 x 500 | 0,99860 | 50,43 | 0,99708 (3272,0) | 0,9946 | 8 |
| uranus | 2 048 x 1 024 | 0,99873 | 51,47 | 0,99870 | 0,9977 | 3 |
| neptune | 2 048 x 1 024 | 0,99742 | 52,47 | 0,99738 | 0,9958 | 3 |

- SSIM luma : min 0,98267 (sun), médiane 0,99797 (moon), max 0,99873. PSNR : min 43,00 (sun), médiane 49,60, max 54,28.
- Pire tuile : ceres 0,95663 (bas de la texture, y = 3156, région polaire), puis sun 0,97654 et earth 0,97989 (couche 1, y = 5651,
  vers 40 deg de latitude sud) ; toutes les autres >= 0,992.
- `saturn_rings`, alpha : SSIM 0,99750, PSNR 53,60 dB, écart maximal 13 niveaux sur 255 ; toutes les autres textures ont
  un alpha exactement conservé (écart 0).
- Soleil : texture bruitée (granulation) donc le moins bien servie par le mode 6 seul (PSNR de 43 dB, cohérent avec la fourchette
  « ~43 à 52 dB » de `tools/textures/README.md`).
- Terre : SSIM par canal minimal 0,938 (bleu, dégradés océaniques lisses : risque de bandes) alors que la luma est à 0,998.

## 3. Seuil proposé

| Critère | Seuil proposé | Marge mesurée (pire cas) |
|---|---|---|
| SSIM luma, texture entière | **>= 0,98** | sun 0,9827 (+0,0027) |
| Pire tuile 512 x 512 | **>= 0,95** | ceres 0,9566 (+0,0066) |
| Anneaux, alpha | SSIM alpha **>= 0,99**, écart max **<= 16/255** | 0,9975 ; 13 |
| PSNR RGB (information, non bloquant) | >= 42 dB | sun 43,0 |

Raisonnement :

- **Ces seuils sont calés a posteriori sur les 15 mesures** (marges : +0,0027 pour sun en global, +0,0066 pour ceres en tuile) :
  ils ne viennent d'aucune référence externe ni d'aucune inspection visuelle. La distribution est étroite pour 14 textures
  (0,994 à 0,9987) avec un point isolé (Soleil, 0,983). Cet encodeur n'utilise que le mode 6 ; c'est l'explication probable
  (non vérifiée) des valeurs plus basses sur les textures bruitées (Soleil, Cérès, Jupiter, Mars).
- Le seuil sert de garde-fou de non-régression de l'encodeur sur ces textures : il n'est pas établi qu'il sépare une dégradation
  visible d'une dégradation invisible.
- La pire tuile attrape ce que la moyenne cache (Cérès : 0,994 en global mais 0,957 localement, région polaire).
- Alpha traité à part : l'alpha des anneaux porte la forme (divisions de Cassini, Encke) ; 0,99 et 16 niveaux (6 %) sont calés
  de la même façon sur la mesure (0,9975 ; 13).
- Limites : SSIM sur luma seulement (la chrominance n'est pas seuillée, d'où le canal bleu de la Terre à 0,938 rapporté pour
  information) ; seuil fixé sur 15 points.
- **Validation conditionnée à un contrôle à l'œil en D1** (aucune inspection n'a été faite) : tuile ceres (2633,3156), Soleil,
  océans de la Terre (canal bleu 0,938, bandes possibles).

## 4. Résultat contre le seuil proposé

Les 15 textures passent. Aucune n'échoue ; les plus proches : sun (global), ceres (tuile), earth (tuile 0,9799 contre 0,95).

## 5. Reproduire

```
python -I tools/textures/measure_b4.py --channels        # depuis la racine ; ~15 min ; écrit measurements/ca61-b4/b4.csv
python -I tools/textures/measure_b4.py --keys sun,ceres  # sous-ensemble
python -m unittest discover -s tools -t tools            # 257 tests, dont tools/textures/test_ssim.py (11)
```

Prérequis : les originaux dans `.cache/textures/orig/` (tous présents ici, empreintes vérifiées) et les KTX2 dans
`assets/textures/` (non versionnés, D49).
