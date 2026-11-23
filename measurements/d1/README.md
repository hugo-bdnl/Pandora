# D1 : démonstrations owner (E1.1)

| CA | Volet | Résultat | Preuve |
|---|---|---|---|
| CA-75 | réseau coupé, application fonctionnelle | **PASS** (2026-11-23) | `ca75-20261123T091916Z/` |
| CA-71 | vol « Saturne » puis « Saturn », vidéo | en attente : vidéo à refaire | voir plus bas |
| CA-86 | démo EF-30 depuis le dossier portable, vidéo | en attente : vidéo à refaire | voir plus bas |
| CA-61 | contrôle à l'œil (Cérès, Soleil, océans de la Terre, D92) | en attente : confirmation de l'owner point par point | |

## CA-75 (2026-11-23, dossier portable `Pandora-0.0.0-q3`, commit `6110994`)

0 adaptateur physique actif au départ. 62 relevés `Get-NetTCPConnection` et `Get-NetUDPEndpoint` sur 39 s, jusqu'à ce que
l'owner ferme Pandora : 0 TCP, 0 UDP. `PANDORA_FIRST_FRAME` puis `PANDORA_DONE`, stderr vide. Le relevé sur 60 s complètes,
réseau actif, est déjà fait en Q2 (`measurements/q2/ca75-connections.csv`, 0 connexion).

`resultat.json` de ce dossier est faux, à cause de deux défauts du script, corrigés depuis (`ca75-offline.ps1`).
- `connexions_vues` = 274 : le temps s'écrivait avec une virgule décimale (locale fr), confondue avec le séparateur CSV.
  Le recomptage sur les deux dernières colonnes donne 0.
- `code_sortie` = null : le handle du processus n'était pas mis en cache avant `WaitForExit`.

## Vidéos du 2026-11-23

Les enregistrements `unknown_2026.11.23-10.21.mp4` (6,5 s) et `unknown_2026.11.23-10.24_clip_1.mp4` (143 s) montrent
une seule image fixe de la Terre (différence nulle entre les images, pas de 4 s sur toute la durée) : simulation en pause au 2026-01-20 23:58:51
UTC, après l'impact de la démo. Ni le vol vers Saturne ni le déroulé de la démo n'y figurent. Ils ne servent pas de preuve.
