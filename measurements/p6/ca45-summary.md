# CA-45 : latence d'un événement immédiat à 1 an/s

**Verdict : tenu, mesure provisoire (machine non au repos, arbre non propre) ; à refaire au repos.** Fichier canonique : présentation à 60 Hz, exécution 2 (l'exécution 1 est `ca45-summary-60hz-run1.md`, la variante à 1 ms `ca45-summary-1ms.md`).

- Machine : AMD Ryzen 5 5500 (6 coeurs, 12 fils logiques), 16 Go de RAM, Windows 11 Pro 10.0.26300, profil release.
- État de la machine : machine de développement NON mise au repos : session interactive ouverte, autres processus présents, charge non mesurée (la commande de lecture a été refusée par l'environnement).
- Commit : `00801e119dbbea5cd55a3f3b3af172453096531d`, 10 fichier(s) modifié(s) ou non suivi(s) dans l'arbre (fichiers de P6f non commités).
- Commande (telle qu'écrite à l'époque ; départ en 1976 par `PANDORA_CA45_T0_YEAR=1976`, aujourd'hui le défaut du test, et fichiers alors suffixés `-60hz-run2`, renommés depuis) : `PANDORA_CA45_TICK_US=16667 PANDORA_CA45_T0_YEAR=1976 PANDORA_CA45_SUFFIX='-60hz-run2' cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`.
- Scène : 14 corps massifs et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976 (plage du monde : voir l'en-tête du test), `SetWarp(31557600)`, 3 s de chauffe, présentation toutes les 16667 us, 1,5 s entre essais.

## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
| MasseTest | image EXACTE (protocole § 6.1) | 0.1046 | 0.0876 | 0.1552 | <= 0.5 : TENU |
| MasseTest | image quelconque | 0.1046 | 0.0876 | 0.1385 | indicatif |
| Massif | image EXACTE (protocole § 6.1) | 0.1719 | 0.1212 | 0.2221 | <= 0.5 : TENU |
| Massif | image quelconque | 0.1375 | 0.1207 | 0.1551 | indicatif |

## Les 40 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice | Avance du monde à l'envoi (j) | Saut d'horloge (j) |
|---|---|---|---|---|---|---|---|
| 0 | MasseTest | spawn-body | 0.1046 s | 0.1046 s | 0.0167 | 17.42 | 0.00 |
| 1 | Massif | spawn-body | 0.1756 s | 0.1209 s | 0.1167 | 30.56 | 5.64 |
| 2 | MasseTest | spawn-body | 0.0884 s | 0.0884 s | 0.0167 | 30.19 | 0.00 |
| 3 | Massif | remove-body | 0.2221 s | 0.1547 s | 0.1500 | 28.56 | 19.89 |
| 4 | MasseTest | spawn-body | 0.1049 s | 0.1049 s | 0.0167 | 30.68 | 0.00 |
| 5 | Massif | spawn-body | 0.1896 s | 0.1541 s | 0.1499 | 29.75 | 16.18 |
| 6 | MasseTest | spawn-body | 0.1043 s | 0.1043 s | 0.0167 | 30.67 | 0.00 |
| 7 | Massif | remove-body | 0.1710 s | 0.1375 s | 0.1334 | 27.43 | 10.32 |
| 8 | MasseTest | spawn-body | 0.1047 s | 0.1047 s | 0.0167 | 30.56 | 0.00 |
| 9 | Massif | spawn-body | 0.1713 s | 0.1374 s | 0.1333 | 30.30 | 9.00 |
| 10 | MasseTest | spawn-body | 0.1048 s | 0.1048 s | 0.0167 | 30.68 | 0.00 |
| 11 | Massif | remove-body | 0.1243 s | 0.1243 s | 0.1167 | 30.64 | 5.03 |
| 12 | MasseTest | spawn-body | 0.1049 s | 0.1049 s | 0.0167 | 30.51 | 0.00 |
| 13 | Massif | spawn-body | 0.1551 s | 0.1551 s | 0.1500 | 30.68 | 16.21 |
| 14 | MasseTest | spawn-body | 0.1048 s | 0.1048 s | 0.0167 | 30.50 | 0.00 |
| 15 | Massif | remove-body | 0.1880 s | 0.1541 s | 0.1500 | 27.76 | 18.57 |
| 16 | MasseTest | spawn-body | 0.0881 s | 0.0881 s | 0.0167 | 30.20 | 0.00 |
| 17 | Massif | spawn-body | 0.1906 s | 0.1544 s | 0.1503 | 27.02 | 16.54 |
| 18 | MasseTest | spawn-body | 0.1552 s | 0.1385 s | 0.0167 | 30.63 | 0.00 |
| 19 | Massif | remove-body | 0.1718 s | 0.1374 s | 0.1333 | 30.52 | 8.55 |
| 20 | MasseTest | spawn-body | 0.1062 s | 0.1062 s | 0.0167 | 30.65 | 0.00 |
| 21 | Massif | spawn-body | 0.1212 s | 0.1212 s | 0.1167 | 26.30 | 8.46 |
| 22 | MasseTest | spawn-body | 0.1044 s | 0.1044 s | 0.0167 | 30.59 | 0.00 |
| 23 | Massif | remove-body | 0.1880 s | 0.1214 s | 0.1167 | 30.50 | 5.75 |
| 24 | MasseTest | spawn-body | 0.1039 s | 0.1039 s | 0.0167 | 30.79 | 0.00 |
| 25 | Massif | spawn-body | 0.1882 s | 0.1541 s | 0.1500 | 29.77 | 16.40 |
| 26 | MasseTest | spawn-body | 0.1049 s | 0.1049 s | 0.0167 | 30.74 | 0.00 |
| 27 | Massif | remove-body | 0.1543 s | 0.1207 s | 0.1167 | 27.47 | 3.90 |
| 28 | MasseTest | spawn-body | 0.1050 s | 0.1050 s | 0.0167 | 30.66 | 0.00 |
| 29 | Massif | spawn-body | 0.1891 s | 0.1541 s | 0.1500 | 31.97 | 14.82 |
| 30 | MasseTest | spawn-body | 0.0876 s | 0.0876 s | 0.0167 | 30.44 | 0.00 |
| 31 | Massif | remove-body | 0.1713 s | 0.1375 s | 0.1333 | 28.90 | 11.49 |
| 32 | MasseTest | spawn-body | 0.1042 s | 0.1042 s | 0.0167 | 30.69 | 0.00 |
| 33 | Massif | spawn-body | 0.1233 s | 0.1233 s | 0.1167 | 30.57 | 5.07 |
| 34 | MasseTest | spawn-body | 0.1042 s | 0.1042 s | 0.0167 | 30.65 | 0.00 |
| 35 | Massif | remove-body | 0.1721 s | 0.1376 s | 0.1333 | 29.35 | 10.85 |
| 36 | MasseTest | spawn-body | 0.1045 s | 0.1045 s | 0.0166 | 30.60 | 0.00 |
| 37 | Massif | spawn-body | 0.1881 s | 0.1551 s | 0.1508 | 27.47 | 16.10 |
| 38 | MasseTest | spawn-body | 0.1041 s | 0.1041 s | 0.0167 | 30.76 | 0.00 |
| 39 | Massif | remove-body | 0.1547 s | 0.1211 s | 0.1167 | 30.57 | 3.63 |
