# CA-45 : latence d'un événement immédiat à 1 an/s

**Verdict : TENU** (mesure de référence du 2026-11-12, arbre propre, présentation à 60 Hz ; les exécutions provisoires sont `ca45-summary-60hz-run1.md` et, à 1 ms, `ca45-summary-1ms.md`).

- Machine : AMD Ryzen 5 5500 (6 coeurs, 12 fils logiques), 16 Go de RAM, Windows 11 Pro 10.0.26300, profil release (renseignée par l'orchestrateur : machine de référence, mesure lancée par l'owner).
- État de la machine : au repos selon l'owner (déclaré, charge non mesurée).
- Commit : `d95c262575f471e0aa089c63b034c71e4e978ad1`, 0 fichier(s) modifié(s) ou non suivi(s) dans l'arbre.
- Commande : `PANDORA_CA45_TICK_US=16667 PANDORA_CA45_T0_YEAR=1976 PANDORA_CA45_SUFFIX='' cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`.
- Scène : 14 corps massifs et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976 (plage du monde : voir l'en-tête du test), `SetWarp(31557600)`, 3 s de chauffe, présentation toutes les 16667 us, 1,5 s entre essais.

## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
| MasseTest | image EXACTE (protocole § 6.1) | 0.1032 | 0.1023 | 0.1041 | <= 0.5 : TENU |
| MasseTest | image quelconque | 0.1032 | 0.1023 | 0.1041 | indicatif |
| Massif | image EXACTE (protocole § 6.1) | 0.1372 | 0.1205 | 0.1402 | <= 0.5 : TENU |
| Massif | image quelconque | 0.1040 | 0.0876 | 0.1207 | indicatif |

## Les 40 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice | Avance du monde à l'envoi (j) | Saut d'horloge (j) |
|---|---|---|---|---|---|---|---|
| 0 | MasseTest | spawn-body | 0.1041 s | 0.1041 s | 0.0167 | 30.74 | 0.00 |
| 1 | Massif | spawn-body | 0.1205 s | 0.0882 s | 0.0833 | 30.93 | 0.00 |
| 2 | MasseTest | spawn-body | 0.1039 s | 0.1039 s | 0.0167 | 30.90 | 0.00 |
| 3 | Massif | remove-body | 0.1372 s | 0.1041 s | 0.1000 | 29.71 | 0.00 |
| 4 | MasseTest | spawn-body | 0.1036 s | 0.1036 s | 0.0167 | 31.11 | 0.00 |
| 5 | Massif | spawn-body | 0.1232 s | 0.1040 s | 0.1000 | 31.11 | 0.00 |
| 6 | MasseTest | spawn-body | 0.1036 s | 0.1036 s | 0.0167 | 31.33 | 0.00 |
| 7 | Massif | remove-body | 0.1385 s | 0.1076 s | 0.1000 | 31.24 | 0.00 |
| 8 | MasseTest | spawn-body | 0.1035 s | 0.1035 s | 0.0167 | 31.10 | 0.00 |
| 9 | Massif | spawn-body | 0.1395 s | 0.1072 s | 0.1000 | 31.10 | 0.00 |
| 10 | MasseTest | spawn-body | 0.1030 s | 0.1030 s | 0.0167 | 31.19 | 0.00 |
| 11 | Massif | remove-body | 0.1372 s | 0.1040 s | 0.1000 | 31.17 | 0.00 |
| 12 | MasseTest | spawn-body | 0.1032 s | 0.1032 s | 0.0167 | 31.23 | 0.00 |
| 13 | Massif | spawn-body | 0.1402 s | 0.0900 s | 0.0833 | 31.36 | 0.00 |
| 14 | MasseTest | spawn-body | 0.1034 s | 0.1034 s | 0.0167 | 31.33 | 0.00 |
| 15 | Massif | remove-body | 0.1378 s | 0.1060 s | 0.1000 | 30.80 | 0.00 |
| 16 | MasseTest | spawn-body | 0.1028 s | 0.1028 s | 0.0167 | 31.12 | 0.00 |
| 17 | Massif | spawn-body | 0.1374 s | 0.1207 s | 0.1167 | 31.10 | 0.00 |
| 18 | MasseTest | spawn-body | 0.1030 s | 0.1030 s | 0.0167 | 31.33 | 0.00 |
| 19 | Massif | remove-body | 0.1206 s | 0.0888 s | 0.0833 | 30.81 | 0.00 |
| 20 | MasseTest | spawn-body | 0.1035 s | 0.1035 s | 0.0167 | 31.03 | 0.00 |
| 21 | Massif | spawn-body | 0.1372 s | 0.1041 s | 0.1000 | 30.12 | 0.00 |
| 22 | MasseTest | spawn-body | 0.1027 s | 0.1027 s | 0.0167 | 31.25 | 0.00 |
| 23 | Massif | remove-body | 0.1218 s | 0.0911 s | 0.0833 | 31.08 | 0.00 |
| 24 | MasseTest | spawn-body | 0.1035 s | 0.1035 s | 0.0167 | 31.17 | 0.00 |
| 25 | Massif | spawn-body | 0.1373 s | 0.1031 s | 0.1000 | 31.37 | 0.00 |
| 26 | MasseTest | spawn-body | 0.1029 s | 0.1029 s | 0.0167 | 31.19 | 0.00 |
| 27 | Massif | remove-body | 0.1372 s | 0.1040 s | 0.1000 | 31.19 | 0.00 |
| 28 | MasseTest | spawn-body | 0.1023 s | 0.1023 s | 0.0167 | 31.26 | 0.00 |
| 29 | Massif | spawn-body | 0.1240 s | 0.0916 s | 0.0833 | 31.14 | 0.00 |
| 30 | MasseTest | spawn-body | 0.1030 s | 0.1030 s | 0.0167 | 31.04 | 0.00 |
| 31 | Massif | remove-body | 0.1218 s | 0.0901 s | 0.0833 | 31.27 | 0.00 |
| 32 | MasseTest | spawn-body | 0.1031 s | 0.1031 s | 0.0167 | 31.42 | 0.00 |
| 33 | Massif | spawn-body | 0.1209 s | 0.0876 s | 0.0833 | 31.03 | 0.00 |
| 34 | MasseTest | spawn-body | 0.1037 s | 0.1037 s | 0.0167 | 31.00 | 0.00 |
| 35 | Massif | remove-body | 0.1231 s | 0.1041 s | 0.1000 | 31.28 | 0.00 |
| 36 | MasseTest | spawn-body | 0.1032 s | 0.1032 s | 0.0167 | 31.23 | 0.00 |
| 37 | Massif | spawn-body | 0.1206 s | 0.0902 s | 0.0833 | 31.08 | 0.00 |
| 38 | MasseTest | spawn-body | 0.1028 s | 0.1028 s | 0.0167 | 31.12 | 0.00 |
| 39 | Massif | remove-body | 0.1373 s | 0.1041 s | 0.1000 | 31.11 | 0.00 |
