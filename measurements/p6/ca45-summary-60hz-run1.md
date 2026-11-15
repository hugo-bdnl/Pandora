# CA-45 : latence d'un événement immédiat à 1 an/s

- Machine : AMD Ryzen 5 5500 (6 coeurs, 12 fils logiques), 16 Go de RAM, Windows 11 Pro 10.0.26300, profil release.
- État de la machine : machine de développement NON mise au repos : session interactive ouverte, autres processus présents, charge non mesurée (la commande de lecture a été refusée par l'environnement).
- Commit : `00801e119dbbea5cd55a3f3b3af172453096531d`, 8 fichier(s) modifié(s) ou non suivi(s) dans l'arbre (fichiers de P6f non commités).
- Commande : `PANDORA_CA45_TICK_US=16667 PANDORA_CA45_SUFFIX='-60hz' cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`.
- Scène : 14 corps massifs et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976 (plage du monde : voir l'en-tête du test), `SetWarp(31557600)`, 3 s de chauffe, présentation toutes les 16667 us, 1,5 s entre essais.

## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
| MasseTest | image EXACTE (protocole § 6.1) | 0.0976 | 0.0877 | 0.1551 | <= 0.5 : TENU |
| MasseTest | image quelconque | 0.0976 | 0.0877 | 0.1551 | indicatif |
| Massif | image EXACTE (protocole § 6.1) | 0.1721 | 0.1381 | inf | <= 0.5 : TENU |
| Massif | image quelconque | 0.1384 | 0.1211 | 0.3960 | indicatif |

## Les 40 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice | Avance du monde à l'envoi (j) | Saut d'horloge (j) |
|---|---|---|---|---|---|---|---|
| 0 | MasseTest | spawn-body | 0.1042 s | 0.1042 s | 0.0167 | 31.96 | 0.00 |
| 1 | Massif | spawn-body | 0.1708 s | 0.1375 s | 0.1333 | 30.24 | 8.68 |
| 2 | MasseTest | spawn-body | 0.0877 s | 0.0877 s | 0.0167 | 30.39 | 0.00 |
| 3 | Massif | remove-body | 0.1898 s | 0.1561 s | 0.1500 | 30.35 | 13.59 |
| 4 | MasseTest | spawn-body | 0.0885 s | 0.0885 s | 0.0167 | 30.24 | 0.00 |
| 5 | Massif | spawn-body | 0.1899 s | 0.1374 s | 0.1333 | 30.52 | 10.13 |
| 6 | MasseTest | spawn-body | 0.1047 s | 0.1047 s | 0.0167 | 30.65 | 0.00 |
| 7 | Massif | remove-body | 0.1722 s | 0.1377 s | 0.1333 | 27.90 | 10.99 |
| 8 | MasseTest | spawn-body | 0.1051 s | 0.1051 s | 0.0167 | 30.58 | 0.00 |
| 9 | Massif | spawn-body | 0.1713 s | 0.1374 s | 0.1333 | 30.26 | 9.43 |
| 10 | MasseTest | spawn-body | 0.1048 s | 0.1048 s | 0.0167 | 30.65 | 0.00 |
| 11 | Massif | remove-body | 0.1392 s | 0.1392 s | 0.1333 | 30.31 | 10.58 |
| 12 | MasseTest | spawn-body | 0.0878 s | 0.0878 s | 0.0167 | 30.33 | 0.00 |
| 13 | Massif | spawn-body | 0.1381 s | 0.1381 s | 0.1333 | 26.40 | 14.35 |
| 14 | MasseTest | spawn-body | 0.0877 s | 0.0877 s | 0.0167 | 30.33 | 0.00 |
| 15 | Massif | remove-body | 0.1714 s | 0.1375 s | 0.1333 | 27.46 | 10.62 |
| 16 | MasseTest | spawn-body | 0.1048 s | 0.1048 s | 0.0168 | 30.49 | 0.00 |
| 17 | Massif | spawn-body | 0.1887 s | 0.1550 s | 0.1501 | 30.53 | 12.64 |
| 18 | MasseTest | spawn-body | 0.0880 s | 0.0880 s | 0.0167 | 30.20 | 0.00 |
| 19 | Massif | remove-body | 0.1887 s | 0.1542 s | 0.1500 | 30.58 | 14.41 |
| 20 | MasseTest | spawn-body | 0.0910 s | 0.0910 s | 0.0167 | 30.57 | 0.00 |
| 21 | Massif | spawn-body | aucune | 0.3960 s | 0.3855 | -7.58 | 0.00 |
| 22 | MasseTest | spawn-body | 0.1091 s | 0.1091 s | 0.0167 | 30.69 | 0.00 |
| 23 | Massif | remove-body | 0.1882 s | 0.1211 s | 0.1167 | 26.24 | 10.08 |
| 24 | MasseTest | spawn-body | 0.0897 s | 0.0897 s | 0.0167 | 30.28 | 0.00 |
| 25 | Massif | spawn-body | 0.1713 s | 0.1375 s | 0.1333 | 29.71 | 9.28 |
| 26 | MasseTest | spawn-body | 0.1064 s | 0.1064 s | 0.0167 | 30.55 | 0.00 |
| 27 | Massif | remove-body | 0.1888 s | 0.1543 s | 0.1500 | 26.14 | 18.04 |
| 28 | MasseTest | spawn-body | 0.0884 s | 0.0884 s | 0.0167 | 30.43 | 0.00 |
| 29 | Massif | spawn-body | 0.2064 s | 0.1719 s | 0.1678 | 29.88 | 18.64 |
| 30 | MasseTest | spawn-body | 0.1052 s | 0.1052 s | 0.0167 | 30.47 | 0.00 |
| 31 | Massif | remove-body | 0.1552 s | 0.1552 s | 0.1500 | 29.98 | 16.93 |
| 32 | MasseTest | spawn-body | 0.0885 s | 0.0885 s | 0.0167 | 30.32 | 0.00 |
| 33 | Massif | spawn-body | 0.1880 s | 0.1552 s | 0.1503 | 28.56 | 14.57 |
| 34 | MasseTest | spawn-body | 0.0880 s | 0.0880 s | 0.0167 | 30.23 | 0.00 |
| 35 | Massif | remove-body | 0.1385 s | 0.1385 s | 0.1333 | 29.64 | 11.33 |
| 36 | MasseTest | spawn-body | 0.1047 s | 0.1047 s | 0.0167 | 30.49 | 0.00 |
| 37 | Massif | spawn-body | 0.1713 s | 0.1374 s | 0.1333 | 29.44 | 9.37 |
| 38 | MasseTest | spawn-body | 0.1551 s | 0.1551 s | 0.0167 | 30.67 | 0.00 |
| 39 | Massif | remove-body | 0.1720 s | 0.1383 s | 0.1342 | 26.26 | 12.10 |
