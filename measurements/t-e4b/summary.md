# T-E4b : acquisition tardive de la swapchain (D46, CA-14)

Rédigé par l'orchestrateur à partir du retour de render-dev (2026-10-28) ; données brutes dans ce dossier.

## Traçabilité

- Base : `1f91d65`. Après : commit de clone `319f9d78083672cbe586e93fb28893e2becaf0ae` = base + `te4b.diff`.
- sha256 de `te4b.diff` (`git diff --binary`) : `0b78a2ab403afee7ccdda7ecc7a5f31d6cf906787bc6026f9e3e3a669b0bb415`,
  identique au diff de l'arbre principal au moment du commit (vérifié par l'orchestrateur).
- RX 6700, Vulkan, écran 165 Hz (`displayRefreshHz`), 1920 × 1080, release, `immediate`.
- Runs base et après **entrelacés** dans la même séance, selon render-dev : l'ordre n'est pas vérifiable dans les
  artefacts (`run.json` sans horodatage de départ). La base varie de 167 à 188 fps médian ; les 3 runs après dépassent
  les 3 runs de base, le verdict ne dépend pas de l'ordre.

## Changement

`Renderer::render` : attente des timestamps → enregistrement de la scène (HDR + profondeur, emplacements avant
`tonemap`) dans un premier encodeur → **acquisition** → second encodeur (`tonemap` ou copie de secours, capture,
UI) → **une seule soumission** → `present`. Frame sans image (Outdated, Timeout, Occluded, Lost) : la scène
enregistrée est abandonnée (`FrameGraph::abandon_scene`), aucun échantillon GPU, pas de blocage (test
`an_abandoned_scene_leaves_no_sample_and_the_next_frames_still_measure`). La copie de secours efface la swapchain
elle-même (`LoadOp::Clear`).

**Écart au brief** : soumettre la scène avant l'acquisition est plus lent (médiane 167-175 fps contre 188 en base,
acquisition ≈ 0,96 ms constante) ; seul le recouvrement de l'acquisition par l'enregistrement CPU est utile.
Hypothèse non vérifiée : avec la scène déjà en file GPU, `vkAcquireNextImageKHR` (pilote AMD) attend plus.

## CA-14 : `drawcalls` immediate (60 s dont 10 s de chauffe), seuil 1,1 × 165 = 181,5 fps

| run | base fps moy / méd | après fps moy / méd | attente moy (ms) base → après |
|---|---|---|---|
| 1 | 167,7 / 166,9 | 195,9 / 198,0 | 0,81 → 0,36 |
| 2 | 180,5 / 182,0 | 196,1 / 197,5 | 0,77 → 0,36 |
| 3 | 185,0 / 188,3 | 201,0 / 202,9 | 0,75 → 0,36 |

**Verdict : PASS** (médiane 197,5 à 202,9 ; moyenne 195,9 à 201,0). `cpu_submit_ms` (3,6-3,8 ms) et CPU actif
(4,4-4,5 ms) inchangés : le gain vient de l'attente (frame 5,2-5,7 → 4,7-4,9 ms).

Acquisition (Tracy, zone temporaire de diagnostic non livrée, builds `profiling`, 20 s) :

| capture | moyenne | médiane | p99 | > 1 ms |
|---|---|---|---|---|
| drawcalls base | 0,62 | 0,69 | 0,97 | 0 % |
| drawcalls après | 0,23 | 0,22 | 0,42 | 0 % |
| path base | 0,65 | 0,61 | 0,98 | 1 % |
| path après | 0,48 | 0,48 | 0,66 | 0 % |

## Non-régression CA-10 / CA-11 (`path`, 3 runs base et après, `--base-b-ms 0.156`)

| | base | après |
|---|---|---|
| passe planètes 10⁷ m (consignée, D45) | 0,0518-0,0520 ms | 0,0466-0,0474 ms |
| passe planètes 10⁸ m | 0,0330 ms | 0,0308-0,0312 ms |
| décades 10⁹ à 10²⁵ | PASS | PASS |
| CPU actif médiane / p99 | 0,144-0,146 / 0,211-0,219 ms | 0,173-0,176 / 0,242-0,252 ms |
| fps `path` moyen / médian | 1102-1107 / 1161-1165 | 1285-1300 / 1301-1311 |
| part attribuée Tracy (`tracy_share.py`) | 97,4 % | 98,0 % (0 frame sur 24 862 < 90 %) |

CPU actif de `path` : +0,03 ms (second encodeur), sous le seuil de 1 ms et sous 1,2 × B (0,187 ms). Contrôle § 5.2
(actif + attente ≤ frame) : 0 frame en défaut. Un run de validation wgpu (8 s, 0 erreur annoncée par render-dev) n'est **pas archivé** : non retenu comme preuve.
