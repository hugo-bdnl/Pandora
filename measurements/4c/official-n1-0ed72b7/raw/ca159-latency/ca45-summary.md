# CA-45 : latence d'un événement immédiat à 1 an/s

- Machine : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1).
- État de la machine : non renseigné.
- Commit : `0ed72b74da27555144b840f5140c6bb0bd0d242c`, 1 fichier(s) modifié(s) ou non suivi(s) dans l'arbre (fichiers de P6f non commités).
- Commande : `PANDORA_CA45_TICK_US=16667 PANDORA_CA45_T0_YEAR=1976 PANDORA_CA45_SUFFIX='' cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`.
- Scène : monde du produit (26 corps massifs dont 12 lunes) et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976 (plage du monde : voir l'en-tête du test), `SetWarp(31557600)`, 3 s de chauffe, présentation toutes les 16667 us, 1,5 s entre essais.

## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
| MasseTest | image EXACTE (protocole § 6.1) | inf | inf | inf | <= 0.5 : NON TENU |
| MasseTest | image quelconque | 0.1589 | 0.1339 | 0.2341 | indicatif |
| Massif | image EXACTE (protocole § 6.1) | inf | inf | inf | <= 0.5 : NON TENU |
| Massif | image quelconque | 0.2338 | 0.1838 | 0.3005 | indicatif |
| Lune | image EXACTE (protocole § 6.1) | inf | inf | inf | <= 0.5 : NON TENU |
| Lune | image quelconque | 0.2335 | 0.2001 | 0.3001 | indicatif |

## Les 60 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice | Avance du monde à l'envoi (j) | Saut d'horloge (j) |
|---|---|---|---|---|---|---|---|
| 0 | MasseTest | spawn-body | aucune | 0.1839 s | 0.1833 | -343.57 | 0.00 |
| 1 | MasseTest | spawn-body | aucune | 0.1673 s | 0.1667 | -524.35 | 0.00 |
| 2 | MasseTest | spawn-body | aucune | 0.1339 s | 0.1333 | -699.06 | 0.00 |
| 3 | MasseTest | spawn-body | aucune | 0.1505 s | 0.1500 | -861.62 | 0.00 |
| 4 | MasseTest | spawn-body | aucune | 0.2007 s | 0.2000 | -1030.18 | 0.00 |
| 5 | MasseTest | spawn-body | aucune | 0.2172 s | 0.2167 | -1217.18 | 0.00 |
| 6 | MasseTest | spawn-body | aucune | 0.1506 s | 0.1500 | -1410.16 | 0.00 |
| 7 | MasseTest | spawn-body | aucune | 0.1672 s | 0.1667 | -1578.77 | 0.00 |
| 8 | MasseTest | spawn-body | aucune | 0.2173 s | 0.2167 | -1721.53 | 0.00 |
| 9 | MasseTest | spawn-body | aucune | 0.1505 s | 0.1500 | -1914.59 | 0.00 |
| 10 | MasseTest | spawn-body | aucune | 0.1673 s | 0.1667 | -2083.27 | 0.00 |
| 11 | MasseTest | spawn-body | aucune | 0.1506 s | 0.1500 | -2258.05 | 0.00 |
| 12 | MasseTest | spawn-body | aucune | 0.2338 s | 0.2333 | -2426.75 | 0.00 |
| 13 | MasseTest | spawn-body | aucune | 0.1506 s | 0.1500 | -2625.88 | 0.00 |
| 14 | MasseTest | spawn-body | aucune | 0.1506 s | 0.1500 | -2794.59 | 0.00 |
| 15 | MasseTest | spawn-body | aucune | 0.2172 s | 0.2167 | -2963.28 | 0.00 |
| 16 | MasseTest | spawn-body | aucune | 0.1339 s | 0.1333 | -3156.23 | 0.00 |
| 17 | MasseTest | spawn-body | aucune | 0.2341 s | 0.2333 | -3286.83 | 0.00 |
| 18 | MasseTest | spawn-body | aucune | 0.1506 s | 0.1500 | -3485.98 | 0.00 |
| 19 | MasseTest | spawn-body | aucune | 0.1507 s | 0.1500 | -3654.73 | 0.00 |
| 20 | Massif | spawn-body | aucune | 0.2673 s | 0.2667 | -363.73 | 0.00 |
| 21 | Massif | remove-body | aucune | 0.2171 s | 0.2167 | -574.94 | 0.00 |
| 22 | Massif | spawn-body | aucune | 0.2504 s | 0.2500 | -767.81 | 0.00 |
| 23 | Massif | remove-body | aucune | 0.2005 s | 0.2000 | -972.86 | 0.00 |
| 24 | Massif | spawn-body | aucune | 0.2838 s | 0.2833 | -1127.65 | 0.00 |
| 25 | Massif | remove-body | aucune | 0.1838 s | 0.1833 | -1344.89 | 0.00 |
| 26 | Massif | spawn-body | aucune | 0.3005 s | 0.3000 | -1493.56 | 0.00 |
| 27 | Massif | remove-body | aucune | 0.2005 s | 0.2000 | -1716.88 | 0.00 |
| 28 | Massif | spawn-body | aucune | 0.2171 s | 0.2167 | -1903.69 | 0.00 |
| 29 | Massif | remove-body | aucune | 0.2671 s | 0.2667 | -2096.52 | 0.00 |
| 30 | Massif | spawn-body | aucune | 0.2171 s | 0.2167 | -2307.68 | 0.00 |
| 31 | Massif | remove-body | aucune | 0.2504 s | 0.2500 | -2500.54 | 0.00 |
| 32 | Massif | spawn-body | aucune | 0.2004 s | 0.2000 | -2705.63 | 0.00 |
| 33 | Massif | remove-body | aucune | 0.2171 s | 0.2167 | -2892.41 | 0.00 |
| 34 | Massif | spawn-body | aucune | 0.2171 s | 0.2167 | -3085.31 | 0.00 |
| 35 | Massif | remove-body | aucune | 0.2338 s | 0.2333 | -3278.19 | 0.00 |
| 36 | Massif | spawn-body | aucune | 0.3003 s | 0.3000 | -3445.19 | 0.00 |
| 37 | Massif | remove-body | aucune | 0.2504 s | 0.2500 | -3668.47 | 0.00 |
| 38 | Massif | spawn-body | aucune | 0.3005 s | 0.3000 | -3841.56 | 0.00 |
| 39 | Massif | remove-body | aucune | 0.2338 s | 0.2333 | -4064.88 | 0.00 |
| 40 | Lune | modify-body | aucune | 0.2168 s | 0.2167 | -363.78 | 0.00 |
| 41 | Lune | modify-body | aucune | 0.2335 s | 0.2333 | -556.50 | 0.00 |
| 42 | Lune | modify-body | aucune | 0.2669 s | 0.2667 | -723.30 | 0.00 |
| 43 | Lune | modify-body | aucune | 0.3001 s | 0.3000 | -902.27 | 0.00 |
| 44 | Lune | modify-body | aucune | 0.2668 s | 0.2667 | -1093.41 | 0.00 |
| 45 | Lune | modify-body | aucune | 0.2502 s | 0.2500 | -1272.39 | 0.00 |
| 46 | Lune | modify-body | aucune | 0.3001 s | 0.3000 | -1445.28 | 0.00 |
| 47 | Lune | modify-body | aucune | 0.2168 s | 0.2167 | -1668.46 | 0.00 |
| 48 | Lune | modify-body | aucune | 0.2335 s | 0.2333 | -1861.19 | 0.00 |
| 49 | Lune | modify-body | aucune | 0.2668 s | 0.2667 | -2059.99 | 0.00 |
| 50 | Lune | modify-body | aucune | 0.2668 s | 0.2667 | -2270.96 | 0.00 |
| 51 | Lune | modify-body | aucune | 0.2168 s | 0.2167 | -2481.94 | 0.00 |
| 52 | Lune | modify-body | aucune | 0.2002 s | 0.2000 | -2674.66 | 0.00 |
| 53 | Lune | modify-body | aucune | 0.2001 s | 0.2000 | -2861.29 | 0.00 |
| 54 | Lune | modify-body | aucune | 0.2835 s | 0.2833 | -3015.92 | 0.00 |
| 55 | Lune | modify-body | aucune | 0.2001 s | 0.2000 | -3232.99 | 0.00 |
| 56 | Lune | modify-body | aucune | 0.2001 s | 0.2000 | -3419.62 | 0.00 |
| 57 | Lune | modify-body | aucune | 0.2168 s | 0.2167 | -3606.25 | 0.00 |
| 58 | Lune | modify-body | aucune | 0.3001 s | 0.3000 | -3766.97 | 0.00 |
| 59 | Lune | modify-body | aucune | 0.2169 s | 0.2167 | -3990.13 | 0.00 |
