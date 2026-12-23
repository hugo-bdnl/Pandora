# Lecture de la campagne n° 1 (2026-12-21, commit `0ed72b7`)

Campagne jouée en entier, PC au repos (CPU 3 %), mais **non recevable pour la recette** : à rejouer.

- **Cran 1 an/s non actif** dans `ca150-scene` : `sim_t_tdb_s` avance de 1 s par seconde dans les 3 passes et
  `warmup.png` montre « 1 s/s ». Le geste (saut de date puis clic sur le cran) n'a pas pris effet ; cause à établir.
  Les PASS de CA-151 (volet produit) et de CA-154, et le fps de CA-150, sont donc mesurés presque sans charge physique :
  ils ne prouvent rien. `ca150-tracy` et `ca154-memory` jouent le même geste : à vérifier.
- **Valables** (bancs sans geste, PC au repos) :
  - CA-157 : débit maximal 0,505 an/s à 1 fil, 0,845 à 6 fils. ENF-05 (1 an/s) hors de portée du monde actuel, même sans rendu ;
  - CA-159 : FAIL réel, conséquence du même débit (le monde ne rattrape jamais l'horloge) ;
  - CA-156 : FAIL, rapports par ronde de 1,23 à 1,35 (1 fil) et de 1,21 à 1,35 (6 fils) pour 1,2.
- **Écart au banc B0-2** (`measurements/b0/runs/official/b0-2-throughput.md`, 1,205 et 3,180 an/s), en s/an :

| Part | Fils | B0-2 (prototype) | Produit (`CA156-DETAIL`) |
|---|---|---|---|
| Masses-tests E1.1 | 1 / 6 | 0,451 / 0,112 | 0,638 / 0,310 |
| Masses-tests E1.2 | 1 / 6 | 0,484 / 0,118 | 0,799 / 0,408 |
| Massifs et sous-systèmes E1.2 | 1 / 6 | 0,338 / 0,187 | 1,174 / 0,763 |

Suite : procédure D102 (optimisation sans perte de qualité, puis retour à l'owner si l'échec persiste).
