# Lot 4e : démonstrations owner (E1.2)

| CA | Volet | Résultat | Preuve |
|---|---|---|---|
| CA-114 (c) | tableau des géocroiseurs présenté | **Présenté** le 2026-12-22, J2 terrestre gardé (D141) | `../e12-1b/ca114c-geocroiseurs.md` |
| CA-158 | scène de charge présentée | **Accepté, consigné** (D142) | `../4c/verdicts.md` |
| CA-145 | vidéo jouée par l'owner | **PASS** : jouée, relue et publiée le 2026-12-22 (release `e1.2-video-0.1.1`) | ci-dessous |
| CA-146 | démo EF-30 depuis le dossier portable | **PASS** (même vidéo) | ci-dessous |

## Version filmée

Dossier portable `Pandora-0.1.1`, construit par `tools/package/make_portable.py` au commit `30f177b`.
`pandora.exe` SHA-256 `889f62cd69b92eee9bfae25f47ad1e82b8f11d84b01746673836f587b6c77a5b`.

## Déroulé de la vidéo (CA-145, CA-146)

Une seule prise. Un point non filmé n'est pas validé (défaut D96).

1. Interface en français (« FR » en haut à droite), puis démarrer l'enregistrement.
2. « Rechercher » : `Europe`, Entrée ; attendre l'arrivée (système de Jupiter).
3. « Rechercher » : `Titan`, Entrée ; attendre l'arrivée (système de Saturne).
4. « Rechercher » : `Charon`, Entrée ; attendre l'arrivée (système de Pluton).
5. « Rechercher » : `Uranus`, puis `Terre`, en attendant chaque arrivée (CA-128 : axes et rotation relus à l'image).
6. « Fichier », « Démonstration » ; ne plus rien toucher : vol vers la Lune, tir, impact, rapport d'impact.
7. Laisser le rapport affiché 5 s, puis arrêter l'enregistrement.

La vidéo reste hors git (`measurements/**/*.mp4`) ; elle est jointe à une release GitHub et son SHA-256 est consigné ici
avant le verdict (D84).

## Vidéo du 2026-12-22

- Original (local, non publié : il montre le bureau) : AMD Software, 118,4 s, 1920 × 1080,
  SHA-256 `02c5dbd01aa6333fda5b3224cac69c0ab2d1e314dc0710a824d7ae36050b4dc7`.
- Copie publiée `ca145-lunes-demo-0.1.1.mp4` : de 12,6 à 116,8 s de l'original, sans coupe interne, sans le son, réencodée,
  104,2 s, SHA-256 `8b17113829ed7ba8bc6ed704f9ceaa0d9d63c7ed9014fb7c4a799e34ce936375`.

Relecture à l'image (orchestrateur ; temps de l'original, une image toutes les 2 s, plus fin aux points clés) :

| Temps | Constat |
|---|---|
| 2,5 à 3,5 s | `pandora.exe` lancé depuis le dossier `Pandora-0.1.1` |
| 3,5 à 10 s | fenêtre blanche, zone de rendu plus petite que la fenêtre, puis première image vers 10,5 s |
| 30 s | Europe atteinte, Jupiter derrière elle |
| 44 s | Titan atteint (système de Saturne) |
| 54 s | Charon atteint (système de Pluton) |
| 66 s | Uranus atteint : disque uni, axe non lisible à l'image |
| 18 à 24 s, 76 à 80 s | Terre : le 2026-01-01 à 0 h UTC, Australie et Nouvelle-Zélande de jour, Antarctique éclairé, nuit à l'ouest de l'Asie du Sud-Est ; nord en haut |
| 82 à 108 s | démonstration : partie chargée, Lune, météore créé, approche |
| 109,5 à 116 s | impact, deux avertissements et rapport : 20,000 km/s, 44,9°, cratère final 905 m |

Écarts au déroulé : interface en anglais jusqu'à 105 s, puis passée en français pendant la démonstration (sans effet sur la
simulation). L'impact a lieu sur la partie non éclairée de la Lune : seul le rapport le montre.
