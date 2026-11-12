# CA-45 : latence d'un événement immédiat à 1 an/s

- Machine : AMD Ryzen 5 5500 (6 coeurs, 12 fils logiques), 16 Go de RAM, Windows 11 Pro 10.0.26300, profil release.
- État de la machine : machine de développement NON mise au repos : session interactive ouverte, autres processus présents, charge non mesurée (la commande de lecture a été refusée par l'environnement).
- Commit : `00801e119dbbea5cd55a3f3b3af172453096531d`, 10 fichier(s) modifié(s) ou non suivi(s) dans l'arbre (fichiers de P6f non commités).
- Commande : `PANDORA_CA45_TICK_US=1000 PANDORA_CA45_SUFFIX='' cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`.
- Scène : 14 corps massifs et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976 (plage du monde : voir l'en-tête du test), `SetWarp(31557600)`, 3 s de chauffe, présentation toutes les 1000 us, 1,5 s entre essais.

## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
| MasseTest | image EXACTE (protocole § 6.1) | inf | 0.0588 | inf | <= 0.5 : NON TENU |
| MasseTest | image quelconque | 0.1059 | 0.0588 | 0.5669 | indicatif |
| Massif | image EXACTE (protocole § 6.1) | inf | 0.3240 | inf | <= 0.5 : NON TENU |
| Massif | image quelconque | 0.1687 | 0.1183 | 0.4465 | indicatif |

## Les 40 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice | Avance du monde à l'envoi (j) | Saut d'horloge (j) |
|---|---|---|---|---|---|---|---|
| 0 | MasseTest | spawn-body | 0.0718 s | 0.0718 s | 0.0407 | 24.05 | 0.00 |
| 1 | Massif | spawn-body | aucune | 0.1669 s | 0.1627 | -50.94 | 0.00 |
| 2 | MasseTest | spawn-body | aucune | 0.1130 s | 0.1087 | -140.53 | 0.00 |
| 3 | Massif | remove-body | 0.3240 s | 0.1705 s | 0.1664 | 4.54 | 0.00 |
| 4 | MasseTest | spawn-body | 0.1186 s | 0.0761 s | 0.0718 | -17.45 | 0.00 |
| 5 | Massif | spawn-body | aucune | 0.2130 s | 0.2084 | -6.71 | 0.00 |
| 6 | MasseTest | spawn-body | 0.0588 s | 0.0588 s | 0.0539 | 19.58 | 0.00 |
| 7 | Massif | remove-body | aucune | 0.1574 s | 0.1532 | -68.02 | 0.00 |
| 8 | MasseTest | spawn-body | 0.1913 s | 0.0929 s | 0.0887 | -16.66 | 0.00 |
| 9 | Massif | spawn-body | aucune | 0.2235 s | 0.2193 | -106.10 | 0.00 |
| 10 | MasseTest | spawn-body | aucune | 0.1101 s | 0.1059 | -69.32 | 0.00 |
| 11 | Massif | remove-body | aucune | 0.1560 s | 0.1530 | -202.21 | 0.00 |
| 12 | MasseTest | spawn-body | aucune | 0.2078 s | 0.2049 | -116.88 | 0.00 |
| 13 | Massif | spawn-body | aucune | 0.4019 s | 0.3978 | -165.70 | 0.00 |
| 14 | MasseTest | spawn-body | aucune | 0.1016 s | 0.0951 | -425.18 | 0.00 |
| 15 | Massif | remove-body | aucune | 0.1781 s | 0.1740 | -192.32 | 0.00 |
| 16 | MasseTest | spawn-body | aucune | 0.0922 s | 0.0876 | -196.70 | 0.00 |
| 17 | Massif | spawn-body | aucune | 0.1531 s | 0.1489 | -376.81 | 0.00 |
| 18 | MasseTest | spawn-body | aucune | 0.4326 s | 0.4285 | -546.18 | 0.00 |
| 19 | Massif | remove-body | aucune | 0.1183 s | 0.1123 | -1137.41 | 0.00 |
| 20 | MasseTest | spawn-body | aucune | 0.0889 s | 0.0856 | -1164.96 | 0.00 |
| 21 | Massif | spawn-body | aucune | 0.1623 s | 0.1579 | -1311.52 | 0.00 |
| 22 | MasseTest | spawn-body | 0.2920 s | 0.1634 s | 0.1593 | -17.51 | 0.00 |
| 23 | Massif | remove-body | aucune | 0.1811 s | 0.1769 | -38.02 | 0.00 |
| 24 | MasseTest | spawn-body | 0.1418 s | 0.1018 s | 0.0977 | -3.52 | 0.00 |
| 25 | Massif | spawn-body | aucune | 0.4465 s | 0.4429 | -68.19 | 0.00 |
| 26 | MasseTest | spawn-body | aucune | 0.3507 s | 0.3465 | -63.04 | 0.00 |
| 27 | Massif | remove-body | aucune | 0.1714 s | 0.1668 | -304.01 | 0.00 |
| 28 | MasseTest | spawn-body | aucune | 0.0961 s | 0.0920 | -197.03 | 0.00 |
| 29 | Massif | spawn-body | aucune | 0.2726 s | 0.2685 | -153.71 | 0.00 |
| 30 | MasseTest | spawn-body | aucune | 0.5398 s | 0.5357 | -100.89 | 0.00 |
| 31 | Massif | remove-body | aucune | 0.1640 s | 0.1598 | -538.62 | 0.00 |
| 32 | MasseTest | spawn-body | aucune | 0.5669 s | 0.5638 | -712.07 | 0.00 |
| 33 | Massif | spawn-body | aucune | 0.1565 s | 0.1524 | -293.21 | 0.00 |
| 34 | MasseTest | spawn-body | aucune | 0.2170 s | 0.2128 | -302.63 | 0.00 |
| 35 | Massif | remove-body | aucune | 0.1640 s | 0.1599 | -324.79 | 0.00 |
| 36 | MasseTest | spawn-body | aucune | 0.4034 s | 0.3989 | -369.53 | 0.00 |
| 37 | Massif | spawn-body | aucune | 0.2841 s | 0.2801 | -256.19 | 0.00 |
| 38 | MasseTest | spawn-body | aucune | 0.0658 s | 0.0627 | -441.09 | 0.00 |
| 39 | Massif | remove-body | aucune | 0.1450 s | 0.1400 | -579.33 | 0.00 |
