# CA-45 : latence d'un événement immédiat à 1 an/s

- Machine : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1).
- État de la machine : non renseigné.
- Commit : `9892b9a71f5564fe74bcb86d25a042e6a8fe04f3`, 1 fichier(s) modifié(s) ou non suivi(s) dans l'arbre (fichiers de P6f non commités).
- Commande : `PANDORA_CA45_TICK_US=16667 PANDORA_CA45_T0_YEAR=1976 PANDORA_CA45_SUFFIX='' cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`.
- Scène : monde du produit (26 corps massifs dont 12 lunes) et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976 (plage du monde : voir l'en-tête du test), `SetWarp(31557600)`, 3 s de chauffe, présentation toutes les 16667 us, 1,5 s entre essais.

## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
| MasseTest | image EXACTE (protocole § 6.1) | 0.0922 | 0.0505 | 0.1007 | <= 0.5 : TENU |
| MasseTest | image quelconque | 0.0922 | 0.0505 | 0.1007 | indicatif |
| Massif | image EXACTE (protocole § 6.1) | 0.1674 | 0.1340 | 0.2007 | <= 0.5 : TENU |
| Massif | image quelconque | 0.1508 | 0.1340 | 0.1675 | indicatif |
| Lune | image EXACTE (protocole § 6.1) | 0.1671 | 0.1337 | 0.2004 | <= 0.5 : TENU |
| Lune | image quelconque | 0.1504 | 0.1337 | 0.1672 | indicatif |

## Les 60 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice | Avance du monde à l'envoi (j) | Saut d'horloge (j) |
|---|---|---|---|---|---|---|---|
| 0 | MasseTest | spawn-body | 0.0673 s | 0.0673 s | 0.0333 | 20.01 | 0.00 |
| 1 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.96 | 0.00 |
| 2 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.91 | 0.00 |
| 3 | MasseTest | spawn-body | 0.0838 s | 0.0838 s | 0.0500 | 30.14 | 0.00 |
| 4 | MasseTest | spawn-body | 0.0672 s | 0.0672 s | 0.0333 | 22.84 | 0.00 |
| 5 | MasseTest | spawn-body | 0.0506 s | 0.0506 s | 0.0167 | 15.39 | 0.00 |
| 6 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0167 | 31.91 | 0.00 |
| 7 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0167 | 31.82 | 0.00 |
| 8 | MasseTest | spawn-body | 0.0839 s | 0.0839 s | 0.0500 | 25.56 | 0.00 |
| 9 | MasseTest | spawn-body | 0.0505 s | 0.0505 s | 0.0167 | 18.18 | 0.00 |
| 10 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.82 | 0.00 |
| 11 | MasseTest | spawn-body | 0.1006 s | 0.1006 s | 0.0167 | 31.99 | 0.00 |
| 12 | MasseTest | spawn-body | 0.0840 s | 0.0840 s | 0.0500 | 28.30 | 0.00 |
| 13 | MasseTest | spawn-body | 0.0672 s | 0.0672 s | 0.0333 | 20.92 | 0.00 |
| 14 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0167 | 31.98 | 0.00 |
| 15 | MasseTest | spawn-body | 0.1007 s | 0.1007 s | 0.0167 | 31.99 | 0.00 |
| 16 | MasseTest | spawn-body | 0.1007 s | 0.1007 s | 0.0667 | 30.96 | 0.00 |
| 17 | MasseTest | spawn-body | 0.0672 s | 0.0672 s | 0.0333 | 23.62 | 0.00 |
| 18 | MasseTest | spawn-body | 0.0506 s | 0.0506 s | 0.0167 | 16.27 | 0.00 |
| 19 | MasseTest | spawn-body | 0.1005 s | 0.1005 s | 0.0167 | 31.98 | 0.00 |
| 20 | Massif | spawn-body | 0.1508 s | 0.1508 s | 0.1500 | 20.10 | 26.99 |
| 21 | Massif | remove-body | 0.1341 s | 0.1341 s | 0.1333 | 15.44 | 24.31 |
| 22 | Massif | spawn-body | 0.2006 s | 0.1507 s | 0.1500 | 31.93 | 13.11 |
| 23 | Massif | remove-body | 0.1673 s | 0.1673 s | 0.1667 | 25.65 | 24.59 |
| 24 | Massif | spawn-body | 0.1508 s | 0.1508 s | 0.1500 | 18.56 | 26.35 |
| 25 | Massif | remove-body | 0.1840 s | 0.1507 s | 0.1500 | 31.94 | 12.45 |
| 26 | Massif | spawn-body | 0.1674 s | 0.1674 s | 0.1667 | 25.00 | 25.44 |
| 27 | Massif | remove-body | 0.1507 s | 0.1507 s | 0.1500 | 18.80 | 25.48 |
| 28 | Massif | spawn-body | 0.2006 s | 0.1506 s | 0.1500 | 31.91 | 13.43 |
| 29 | Massif | remove-body | 0.1675 s | 0.1675 s | 0.1667 | 25.95 | 25.89 |
| 30 | Massif | spawn-body | 0.1508 s | 0.1508 s | 0.1500 | 20.12 | 25.43 |
| 31 | Massif | remove-body | 0.1840 s | 0.1507 s | 0.1500 | 31.98 | 12.26 |
| 32 | Massif | spawn-body | 0.1674 s | 0.1674 s | 0.1667 | 24.79 | 24.60 |
| 33 | Massif | remove-body | 0.1340 s | 0.1340 s | 0.1333 | 17.61 | 24.94 |
| 34 | Massif | spawn-body | 0.2006 s | 0.1507 s | 0.1500 | 31.94 | 13.39 |
| 35 | Massif | remove-body | 0.1674 s | 0.1674 s | 0.1667 | 25.94 | 25.45 |
| 36 | Massif | spawn-body | 0.1507 s | 0.1507 s | 0.1500 | 19.79 | 25.72 |
| 37 | Massif | remove-body | 0.2007 s | 0.1674 s | 0.1667 | 31.93 | 17.07 |
| 38 | Massif | spawn-body | 0.1675 s | 0.1675 s | 0.1667 | 23.49 | 28.90 |
| 39 | Massif | remove-body | 0.1840 s | 0.1508 s | 0.1500 | 31.99 | 11.78 |
| 40 | Lune | modify-body | 0.1504 s | 0.1504 s | 0.1500 | 20.03 | 24.73 |
| 41 | Lune | modify-body | 0.1838 s | 0.1504 s | 0.1500 | 31.87 | 11.88 |
| 42 | Lune | modify-body | 0.1504 s | 0.1504 s | 0.1500 | 24.53 | 22.28 |
| 43 | Lune | modify-body | 0.1671 s | 0.1671 s | 0.1667 | 15.27 | 36.99 |
| 44 | Lune | modify-body | 0.1838 s | 0.1504 s | 0.1500 | 31.93 | 11.93 |
| 45 | Lune | modify-body | 0.1504 s | 0.1504 s | 0.1500 | 24.63 | 22.66 |
| 46 | Lune | modify-body | 0.1337 s | 0.1337 s | 0.1333 | 15.81 | 23.18 |
| 47 | Lune | modify-body | 0.2004 s | 0.1671 s | 0.1667 | 31.99 | 17.31 |
| 48 | Lune | modify-body | 0.1505 s | 0.1505 s | 0.1500 | 23.95 | 22.07 |
| 49 | Lune | modify-body | 0.1837 s | 0.1503 s | 0.1500 | 31.84 | 12.52 |
| 50 | Lune | modify-body | 0.1505 s | 0.1505 s | 0.1500 | 25.17 | 23.31 |
| 51 | Lune | modify-body | 0.1338 s | 0.1338 s | 0.1333 | 17.05 | 21.93 |
| 52 | Lune | modify-body | 0.1838 s | 0.1505 s | 0.1500 | 31.91 | 12.64 |
| 53 | Lune | modify-body | 0.1671 s | 0.1671 s | 0.1667 | 25.34 | 24.50 |
| 54 | Lune | modify-body | 0.1337 s | 0.1337 s | 0.1333 | 18.31 | 23.05 |
| 55 | Lune | modify-body | 0.1837 s | 0.1504 s | 0.1500 | 31.94 | 10.69 |
| 56 | Lune | modify-body | 0.1671 s | 0.1671 s | 0.1667 | 23.40 | 25.43 |
| 57 | Lune | modify-body | 0.1337 s | 0.1337 s | 0.1333 | 17.33 | 23.52 |
| 58 | Lune | modify-body | 0.1837 s | 0.1504 s | 0.1500 | 31.99 | 12.38 |
| 59 | Lune | modify-body | 0.1672 s | 0.1672 s | 0.1667 | 25.12 | 23.86 |
