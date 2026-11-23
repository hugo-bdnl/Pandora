# D1 : démonstrations owner (E1.1)

| CA | Volet | Résultat | Preuve |
|---|---|---|---|
| CA-75 | réseau coupé, application fonctionnelle | **PASS** (2026-11-23) | `ca75-20261123T091916Z/` |
| CA-71 | vol « Saturne » puis « Saturn », vidéo | **PASS** (D96) : vidéo du vol vers « Saturn » (saisie « sa », suggestion) ; les deux noms essayés par l'owner, non filmés | vidéo, 17,3 à 25 s |
| CA-86 | démo EF-30 depuis le dossier portable, vidéo | **PASS** (owner, 2026-11-23) | vidéo, 60 à 100 s |
| CA-61 | contrôle à l'œil (Cérès, Soleil, océans de la Terre, D92) | **PASS** (owner, 2026-11-23) | vidéo, 110 à 140 s |

## CA-75 (2026-11-23, dossier portable `Pandora-0.0.0-q3`, commit `6110994`)

0 adaptateur physique actif au départ. 62 relevés `Get-NetTCPConnection` et `Get-NetUDPEndpoint` sur 39 s, jusqu'à ce que
l'owner ferme Pandora : 0 TCP, 0 UDP. `PANDORA_FIRST_FRAME` puis `PANDORA_DONE`, stderr vide. Le relevé sur 60 s complètes,
réseau actif, est déjà fait en Q2 (`measurements/q2/ca75-connections.csv`, 0 connexion).

`resultat.json` de ce dossier est faux, à cause de deux défauts du script, corrigés depuis (`ca75-offline.ps1`).
- `connexions_vues` = 274 : le temps s'écrivait avec une virgule décimale (locale fr), confondue avec le séparateur CSV.
  Le recomptage sur les deux dernières colonnes donne 0.
- `code_sortie` = null : le handle du processus n'était pas mis en cache avant `WaitForExit`.

## Vidéo du 2026-11-23

`unknown_2026.11.23-10.24_clip_1.mp4` (Radeon ReLive, H.264, 1920 x 1080, 142 s), SHA-256
`14fac5d462c6aec9b736731f2d58e80c31015e0890cc9f00fef42c3bbd4aacb3`. Hors git (`measurements/**/*.mp4`) ; archivée dans la
release GitHub `e1.1` sous le nom `d1-demos-e1.1-2026-11-23.mp4` (même empreinte, vérifiée le 2026-11-23).

| Temps | Contenu |
|---|---|
| 0 à 15 s | Terre, interface en anglais (5 s : fenêtre de Claude visible) |
| 17,3 à 25 s | recherche « sa », suggestion « Saturn », vol, arrivée en suivi sur Saturne |
| 25 à 58 s | recherches de la Terre (dont « aerth » : « No matching body »), Soleil, Terre de près |
| 60 à 100 s | « Démonstration » : confirmation de perte des événements, vol vers la Lune, tir, impact, rapport d'impact (95 s) |
| 105 à 140 s | Soleil, Cérès de près, Soleil de près, Terre au ras des océans |

Note de l'orchestrateur : le premier examen (navigateur intégré) avait conclu à une image fixe. C'était faux : ce
lecteur ne rafraîchissait pas l'image au déplacement. Extraction refaite avec le décodeur Windows (WPF `MediaPlayer`) :
29 images distinctes sur 29.
