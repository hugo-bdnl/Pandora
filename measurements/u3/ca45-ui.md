# CA-45 depuis l'interface : latence d'un événement immédiat à 1 an/s

- **Mesure non officielle** : `PANDORA_MACHINE` n'est pas renseignée.
- État de la machine : non renseigné.
- Commit : `e037aa1e2ec374d96a632b10fe4af35f6d29a425`, 10 fichier(s) modifié(s) ou non suivi(s) dans l'arbre.
- Commande : `PANDORA_CA45_T0_YEAR=1976 cargo nextest run -p pandora-app --release --locked --run-ignored ignored-only -E 'test(u3g_ca45)' --no-capture`.
- Scène : 14 corps massifs et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976, `SetWarp(31557600)`, 3 s de chauffe, présentation à 60 Hz, 1,5 s entre essais.
- Commandes : fonctions pures des formulaires d'`ui` (« Créer » météore et astéroïde, « Supprimer »), « maintenant » selon D76 (pause, envoi, reprise), routées par `dispatch` ; émission à l'image k, envoi à l'image k + 1.

## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
| MasseTest | image EXACTE (protocole § 6.2) | 0.3280 | 0.1533 | 0.4701 | <= 0.5 : TENU |
| MasseTest | image quelconque | 0.3280 | 0.1533 | 0.4701 | indicatif |
| Massif | image EXACTE (protocole § 6.2) | 0.2966 | 0.1725 | 0.5208 | <= 0.5 : TENU |
| Massif | image quelconque | 0.2791 | 0.1708 | 0.5041 | indicatif |

## Les 40 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice |
|---|---|---|---|---|---|
| 0 | MasseTest | spawn-body | 0.2866 s | 0.2866 s | 0.2866 |
| 1 | Massif | spawn-body | 0.2207 s | 0.1874 s | 0.1874 |
| 2 | MasseTest | spawn-body | 0.3194 s | 0.3194 s | 0.3194 |
| 3 | Massif | remove-body | 0.2873 s | 0.2541 s | 0.2541 |
| 4 | MasseTest | spawn-body | 0.4028 s | 0.4028 s | 0.4028 |
| 5 | Massif | spawn-body | 0.3549 s | 0.3549 s | 0.3549 |
| 6 | MasseTest | spawn-body | 0.2046 s | 0.2046 s | 0.2046 |
| 7 | Massif | remove-body | 0.4873 s | 0.4707 s | 0.4707 |
| 8 | MasseTest | spawn-body | 0.3030 s | 0.3030 s | 0.3030 |
| 9 | Massif | spawn-body | 0.2217 s | 0.2041 s | 0.2041 |
| 10 | MasseTest | spawn-body | 0.3564 s | 0.3564 s | 0.3564 |
| 11 | Massif | remove-body | 0.3062 s | 0.2874 s | 0.2874 |
| 12 | MasseTest | spawn-body | 0.4701 s | 0.4701 s | 0.4701 |
| 13 | Massif | spawn-body | 0.4389 s | 0.4208 s | 0.4208 |
| 14 | MasseTest | spawn-body | 0.2530 s | 0.2530 s | 0.2530 |
| 15 | Massif | remove-body | 0.1725 s | 0.1725 s | 0.1725 |
| 16 | MasseTest | spawn-body | 0.3027 s | 0.3027 s | 0.3027 |
| 17 | Massif | spawn-body | 0.2207 s | 0.1874 s | 0.1874 |
| 18 | MasseTest | spawn-body | 0.3531 s | 0.3531 s | 0.3531 |
| 19 | Massif | remove-body | 0.2722 s | 0.2541 s | 0.2541 |
| 20 | MasseTest | spawn-body | 0.4364 s | 0.4364 s | 0.4364 |
| 21 | Massif | spawn-body | 0.4043 s | 0.3874 s | 0.3874 |
| 22 | MasseTest | spawn-body | 0.2035 s | 0.2035 s | 0.2035 |
| 23 | Massif | remove-body | 0.5208 s | 0.5041 s | 0.5041 |
| 24 | MasseTest | spawn-body | 0.3368 s | 0.3368 s | 0.3368 |
| 25 | Massif | spawn-body | 0.1876 s | 0.1876 s | 0.1876 |
| 26 | MasseTest | spawn-body | 0.3371 s | 0.3371 s | 0.3371 |
| 27 | Massif | remove-body | 0.3059 s | 0.2874 s | 0.2874 |
| 28 | MasseTest | spawn-body | 0.4372 s | 0.4372 s | 0.4372 |
| 29 | Massif | spawn-body | 0.4541 s | 0.4374 s | 0.4374 |
| 30 | MasseTest | spawn-body | 0.2705 s | 0.2705 s | 0.2705 |
| 31 | Massif | remove-body | 0.1873 s | 0.1708 s | 0.1708 |
| 32 | MasseTest | spawn-body | 0.2871 s | 0.2871 s | 0.2871 |
| 33 | Massif | spawn-body | 0.2060 s | 0.1874 s | 0.1874 |
| 34 | MasseTest | spawn-body | 0.3365 s | 0.3365 s | 0.3365 |
| 35 | Massif | remove-body | 0.2873 s | 0.2708 s | 0.2708 |
| 36 | MasseTest | spawn-body | 0.4398 s | 0.4398 s | 0.4398 |
| 37 | Massif | spawn-body | 0.3707 s | 0.3541 s | 0.3541 |
| 38 | MasseTest | spawn-body | 0.1533 s | 0.1533 s | 0.1533 |
| 39 | Massif | remove-body | 0.3704 s | 0.3704 s | 0.3704 |
