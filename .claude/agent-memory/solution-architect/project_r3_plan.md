---
name: r3-plan
description: Lot R3 (vrai ciel, 482 408 étoiles) livré 2026-11-15 ; D79 sous-budget stars 0,6 ms vérifié au harnais (D81) ; Hipparcos lu à l'ESA ; NVIDIA d'ADR-0026 non vérifié
metadata:
  type: project
---

Lot R3 livré le 2026-11-15 (code `4fd26e8`). Plan `docs/architecture/plan-r3.md`, § 10 rempli. A-3, A-4, W-a, W-b
insérés (contrat rév. 6, workspace rév. 4) ; A-5 dans `budget-performance.md` § 2.5 ; ADR-0025 amendé (source
Hipparcos) ; ADR-0026 avec notes de livraison. A-1 et A-2 sont dans `docs/physics/catalogue-etoiles.md`. A-6 (spec
003, colonne preuve de CA-63) n'est PAS inséré : hors `docs/architecture/`.

**Why:** faits non évidents :
- D79 : la passe coûte 0,44 à 0,52 ms ; catalogue complet gardé, sous-budget relevé à 0,6 ms sur la RX 6700 ;
- D81 : ce 0,6 ms se vérifie au harnais `r3_real_sky_cost` (GPU saturé, médiane 0,41 ms) ; dans le produit le GPU peu chargé baisse sa fréquence et mesure ≈ 1,0 ms, ce qui n'est pas un critère (seul ENF-01 compte) ;
- Hipparcos lu dans `public.hipparcos` de l'archive Gaia ESA, car TAPVizieR était injoignable ; fusion positionnelle seulement, sans `teff_gspphot` (couleur par Pecaut & Mamajek) ;
- `FLOAT32_BLENDABLE` n'est vérifié que sur la RX 6700 : la vérification NVIDIA reste obligatoire avant Q3 ;
- le surcoût de la cible HDR f32 n'a jamais été mesuré seul ;
- `docs/physics/catalogue-etoiles.md` § 9 cite un SHA-256 de `stars.bin` périmé (d196ab…) ; le fichier actuel est 50289ad….

**How to apply:** tout changement de la passe `stars` rejoue `r3_real_sky_cost` (ignoré, lancé à la main). Les mesures
ENF en 1080p demandent `PANDORA_MEASURE_SIZE`. Lié : [[u3-plan]].
