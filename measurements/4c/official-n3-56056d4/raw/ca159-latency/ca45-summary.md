# CA-45 : latence d'un événement immédiat à 1 an/s

- Machine : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1).
- État de la machine : non renseigné.
- Commit : `56056d48df0f75c64f73a877bef8d82c656d3ee0`, 1 fichier(s) modifié(s) ou non suivi(s) dans l'arbre (fichiers de P6f non commités).
- Commande : `PANDORA_CA45_TICK_US=16667 PANDORA_CA45_T0_YEAR=1976 PANDORA_CA45_SUFFIX='' cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`.
- Scène : monde du produit (26 corps massifs dont 12 lunes) et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976 (plage du monde : voir l'en-tête du test), `SetWarp(31557600)`, 3 s de chauffe, présentation toutes les 16667 us, 1,5 s entre essais.

## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
| MasseTest | image EXACTE (protocole § 6.1) | 0.1005 | 0.0506 | 0.1006 | <= 0.5 : TENU |
| MasseTest | image quelconque | 0.1005 | 0.0506 | 0.1006 | indicatif |
| Massif | image EXACTE (protocole § 6.1) | 0.1674 | 0.1340 | 0.2006 | <= 0.5 : TENU |
| Massif | image quelconque | 0.1507 | 0.1340 | 0.1841 | indicatif |
| Lune | image EXACTE (protocole § 6.1) | 0.1671 | 0.1337 | 0.2005 | <= 0.5 : TENU |
| Lune | image quelconque | 0.1504 | 0.1337 | 0.1671 | indicatif |

## Les 60 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice | Avance du monde à l'envoi (j) | Saut d'horloge (j) |
|---|---|---|---|---|---|---|---|
| 0 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0166 | 31.89 | 0.00 |
| 1 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0167 | 31.99 | 0.00 |
| 2 | MasseTest | spawn-body | 0.0838 s | 0.0838 s | 0.0667 | 29.57 | 0.00 |
| 3 | MasseTest | spawn-body | 0.0673 s | 0.0673 s | 0.0333 | 22.25 | 0.00 |
| 4 | MasseTest | spawn-body | 0.0506 s | 0.0506 s | 0.0167 | 14.99 | 0.00 |
| 5 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0167 | 31.94 | 0.00 |
| 6 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.93 | 0.00 |
| 7 | MasseTest | spawn-body | 0.0840 s | 0.0840 s | 0.0500 | 25.16 | 0.00 |
| 8 | MasseTest | spawn-body | 0.0506 s | 0.0506 s | 0.0333 | 17.79 | 0.00 |
| 9 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.95 | 0.00 |
| 10 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0167 | 31.98 | 0.00 |
| 11 | MasseTest | spawn-body | 0.0839 s | 0.0839 s | 0.0500 | 27.97 | 0.00 |
| 12 | MasseTest | spawn-body | 0.0673 s | 0.0673 s | 0.0333 | 20.68 | 0.00 |
| 13 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.90 | 0.00 |
| 14 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0167 | 31.97 | 0.00 |
| 15 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0500 | 30.73 | 0.00 |
| 16 | MasseTest | spawn-body | 0.0672 s | 0.0672 s | 0.0333 | 23.41 | 0.00 |
| 17 | MasseTest | spawn-body | 0.0506 s | 0.0506 s | 0.0167 | 16.04 | 0.00 |
| 18 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.99 | 0.00 |
| 19 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.98 | 0.00 |
| 20 | Massif | spawn-body | 0.1507 s | 0.1507 s | 0.1500 | 20.05 | 26.95 |
| 21 | Massif | remove-body | 0.1341 s | 0.1341 s | 0.1333 | 15.30 | 25.06 |
| 22 | Massif | spawn-body | 0.2006 s | 0.1507 s | 0.1500 | 31.93 | 13.50 |
| 23 | Massif | remove-body | 0.1674 s | 0.1674 s | 0.1667 | 26.05 | 25.07 |
| 24 | Massif | spawn-body | 0.1507 s | 0.1507 s | 0.1500 | 19.42 | 23.24 |
| 25 | Massif | remove-body | 0.1840 s | 0.1507 s | 0.1500 | 31.94 | 12.43 |
| 26 | Massif | spawn-body | 0.1674 s | 0.1674 s | 0.1667 | 24.92 | 27.16 |
| 27 | Massif | remove-body | 0.1508 s | 0.1508 s | 0.1500 | 20.39 | 27.43 |
| 28 | Massif | spawn-body | 0.1841 s | 0.1507 s | 0.1500 | 31.90 | 10.86 |
| 29 | Massif | remove-body | 0.1508 s | 0.1508 s | 0.1500 | 23.36 | 25.18 |
| 30 | Massif | spawn-body | 0.1341 s | 0.1341 s | 0.1333 | 16.88 | 25.33 |
| 31 | Massif | remove-body | 0.2006 s | 0.1507 s | 0.1500 | 31.91 | 15.40 |
| 32 | Massif | spawn-body | 0.1507 s | 0.1507 s | 0.1500 | 21.70 | 23.88 |
| 33 | Massif | remove-body | 0.1840 s | 0.1508 s | 0.1500 | 31.92 | 12.17 |
| 34 | Massif | spawn-body | 0.1674 s | 0.1674 s | 0.1667 | 24.66 | 25.24 |
| 35 | Massif | remove-body | 0.1340 s | 0.1340 s | 0.1333 | 18.20 | 22.22 |
| 36 | Massif | spawn-body | 0.2006 s | 0.1507 s | 0.1500 | 31.86 | 14.58 |
| 37 | Massif | remove-body | 0.1841 s | 0.1841 s | 0.1833 | 27.02 | 30.22 |
| 38 | Massif | spawn-body | 0.1675 s | 0.1675 s | 0.1667 | 19.50 | 33.76 |
| 39 | Massif | remove-body | 0.1840 s | 0.1507 s | 0.1500 | 31.97 | 10.68 |
| 40 | Lune | modify-body | 0.1503 s | 0.1503 s | 0.1500 | 20.08 | 26.48 |
| 41 | Lune | modify-body | 0.1337 s | 0.1337 s | 0.1333 | 15.04 | 25.52 |
| 42 | Lune | modify-body | 0.1837 s | 0.1504 s | 0.1500 | 31.92 | 11.24 |
| 43 | Lune | modify-body | 0.1671 s | 0.1671 s | 0.1667 | 23.87 | 27.55 |
| 44 | Lune | modify-body | 0.2004 s | 0.1505 s | 0.1500 | 31.99 | 13.33 |
| 45 | Lune | modify-body | 0.1671 s | 0.1671 s | 0.1667 | 26.04 | 24.29 |
| 46 | Lune | modify-body | 0.1337 s | 0.1337 s | 0.1333 | 18.80 | 22.80 |
| 47 | Lune | modify-body | 0.2004 s | 0.1503 s | 0.1500 | 31.97 | 13.38 |
| 48 | Lune | modify-body | 0.1671 s | 0.1671 s | 0.1667 | 26.14 | 23.97 |
| 49 | Lune | modify-body | 0.1504 s | 0.1504 s | 0.1500 | 18.60 | 24.24 |
| 50 | Lune | modify-body | 0.2004 s | 0.1503 s | 0.1500 | 31.91 | 14.11 |
| 51 | Lune | modify-body | 0.1671 s | 0.1671 s | 0.1667 | 26.78 | 25.60 |
| 52 | Lune | modify-body | 0.1504 s | 0.1504 s | 0.1500 | 20.89 | 24.57 |
| 53 | Lune | modify-body | 0.1837 s | 0.1504 s | 0.1500 | 31.90 | 12.19 |
| 54 | Lune | modify-body | 0.1505 s | 0.1505 s | 0.1500 | 24.85 | 23.78 |
| 55 | Lune | modify-body | 0.1337 s | 0.1337 s | 0.1333 | 17.11 | 24.04 |
| 56 | Lune | modify-body | 0.2005 s | 0.1671 s | 0.1667 | 31.92 | 16.90 |
| 57 | Lune | modify-body | 0.1505 s | 0.1505 s | 0.1500 | 23.49 | 22.96 |
| 58 | Lune | modify-body | 0.1337 s | 0.1337 s | 0.1333 | 14.98 | 25.94 |
| 59 | Lune | modify-body | 0.1838 s | 0.1504 s | 0.1500 | 31.89 | 12.41 |
