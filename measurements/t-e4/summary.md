# T-E4 : mode de presentation, frequence d'ecran, `drawcalls` en `immediate` (CA-14)

Machine au repos, AMD Radeon RX 6700, Vulkan, fenetre 1920 x 1080, release, sans validation. Ecran 165 Hz.
**Verdict CA-14 : FAIL** pour `drawcalls` en `immediate` (seuil 1,1 x 165 = 181,5 fps). Cause PARTIELLEMENT attribuee (voir plus bas).

## Code livre (device.rs, metrics.rs, shell.rs)
- `run.json` : `displayRefreshHz` (winit `current_monitor().refresh_rate_millihertz()`, 165.0 ici ; `null` si inconnu), `presentModeRequested`,
  `presentModeObtained`, `presentFallbackReason` si different. Valeur LUE EN FIN DE RUN (juste avant la destruction de la fenetre), pas au
  demarrage ; sous Windows winit donne un entier de Hz (165000 mHz), pas une fraction du type 164,96.
- Repli : `choose_present_mode` (fonction pure, 2 tests avec liste de modes simulee). La ligne `PANDORA_PRESENT_FALLBACK <raison>` est ecrite
  sur **stderr** des la creation du Renderer. Preuve reelle : `--present mailbox` -> la surface ne propose que `[Immediate, Fifo, FifoRelaxed]`,
  repli fifo journalise (`official/dc-mailbox-fallback/run.json`).
- Tests : `displayRefreshHz` = 144.0 et `null` (inconnu) dans `run_json`.
- Le harnais lit `--refresh-hz` a la main (modification de `tools/` hors de ce lot).

## Mesures `drawcalls` en `immediate` (defauts, 60 s dont 10 s de chauffe)
Commit du clone 7c7e48b (HEAD f4a612e + diff T-E4 limite a `crates/`, sha256 du diff
37dfc8bac5b54c7502f38f8eba331857b81c6fb14389353cfb685cf6958fa6a4), 6 runs `official/dc-imm-{1..6}` :

| run | fps moyen | fps median | CPU actif moyen (ms) | attente moyenne (ms) | cpu_submit_ms med (p99) |
|---|---|---|---|---|---|
| 1 | 144,3 | 150,1 | 5,54 | 1,09 | 4,29 (6,62) |
| 2 | 152,7 | 157,2 | 4,96 | 1,34 | 4,15 (5,69) |
| 3 | 163,1 | 171,5 | 4,88 | 1,00 | 4,06 (5,66) |
| 4 | 157,6 | 162,8 | 4,81 | 1,29 | 3,99 (5,51) |
| 5 | 163,4 | 171,7 | 4,84 | 1,03 | 4,03 (5,59) |
| 6 | 164,0 | 173,1 | 4,79 | 1,06 | 3,99 (5,52) |

Serie precedente (commit 79b85dd, `run-79b85dd/dc-imm-{1..3}`) : fps median 171,8 / 170,4 / 171,1, `cpu_submit_ms` 3,99 / 3,80 / 3,83.
Dispersion run a run importante (150 a 173 fps median) : les deux premiers runs de la serie officielle sont plus lents (CPU actif 5,5 / 5,0 ms).
La moyenne est toujours inferieure a la mediane de 6 a 9 fps (arrets ponctuels de 2 a 20 ms, voir acquisition). **`cpu_submit_ms` remesure apres T-E1 :
mediane 4,0 a 4,3 ms (3,8 a 4,0 sur la serie 79b85dd)**, equivalent aux 4,1-4,3 de T-E1.
Pour memoire `fifo` : 166,8 fps median (run-79b85dd/dc-fifo) ; `path` en `immediate` : 891 fps median (run-79b85dd/path-imm).

## Cause : deux contributions, la premiere n'est pas dans nos fichiers
Decomposition d'une frame (moyennes, serie 3-6) : 5,8-6,1 ms de frame murale = **CPU actif ~4,8 ms (~81 %)** + **attente ~1,0-1,3 ms**.
Le CPU actif est la soumission de 10^4 dessins (`cpu_submit_ms` ~4,0 ms, `geometry.rs`).

**L'attente est dominee par l'acquisition de l'image de swapchain** (`get_current_texture` -> `vkAcquireNextImageKHR`), un appel bloquant
(captures `tracy-acquire/*.tracy`, zone temporaire « diag acquire » non livree, `tools-diag/diag-hacks.diff`, 20 s apres 5 s de chauffe) :

| capture | frame murale | acquire moy. | med. | p90 | p99 | max | > 1 ms | present moy. |
|---|---|---|---|---|---|---|---|---|
| drawcalls, fenetre | 6,08 ms | 0,85 | 0,52 | 1,96 | 3,66 | 4,3 | 25 % | 0,13 |
| drawcalls, plein ecran sans bordure | 5,59 ms | 0,67 | 0,46 | 1,72 | 2,93 | 3,1 | 14 % | 0,11 |
| path, fenetre | 1,28 ms | 0,94 | 0,64 | 1,83 | 3,77 | 5,0 | 27 % | 0,10 |
| path, plein ecran sans bordure | 1,03 ms | 0,71 | 0,60 | 0,99 | 3,06 | 3,8 | 8 % | 0,09 |
(Le max de 21 ms releve par la revue vient de la capture `run-79b85dd/tracy/drawcalls-diag.tracy`, 4110 frames.)
`present` ne bloque pas (0,1 ms). L'acquisition coute ~0,9 ms que la frame dure 1,3 ou 6 ms : c'est une attente de LIBERATION de l'image par
la chaine de presentation (pilote AMD / compositeur DWM), pas du travail de notre part. En `path` elle represente 70-75 % de la frame.

Preuve que cette attente est recouvrable : avec 1 ms (resp. 3 ms) de travail CPU AJOUTE avant l'acquisition (boucle active
`PANDORA_PRESPIN_US`, `path`), l'acquisition tombe de 0,94 ms moy. a 0,40 (resp. 0,33) et la part > 1 ms de 27 % a 9 % (7 %). Un plancher
~0,17-0,19 ms (mediane) et une queue (p99 2,4-3,2 ms) subsistent.

## Hypotheses testees (`sweep/`, 30 s, `sweep/sweep.txt`)
| essai (drawcalls) | fps moy / med | attente moy. (ms) | conclusion |
|---|---|---|---|
| fenetre, immediate, latence 2 (livre) | 164,1 / 172,1 | 1,04 | reference |
| latence 1 | 152,3 / 162,8 | 1,45 | pire (explique le 165,0 fps d'un run precedent : coincidence avec le vsync, pas un plafond) |
| latence 3 / 4 | 164,0 / 171,9 ; 163,5 / 171,7 | 1,04 ; 0,97 | aucun effet : pas une attente de frames en vol |
| mailbox | (non proposee : repli fifo) 154,9 / 163,7 | 1,30 | indisponible sur cette surface |
| fifo | 156,4 / 163,8 | 1,29 | vsync 165 Hz |
| plein ecran sans bordure, immediate | 167,1 / 174,6 | 0,82 | +3 fps moy., -0,2 ms d'attente, insuffisant seul |
| plein ecran exclusif (winit `Fullscreen::Exclusive`, 1920x1080 meilleur mode) | echec | | le device est perdu a l'initialisation (« Buffer geometry-vertices is invalid », `Validation Error`) : non exploitable sans travail sur app/render |
`path` (CPU actif 0,17 ms) : fenetre 812 / 1124 fps, sans bordure 999 / 1124 ; fifo et repli mailbox 165,0.
Plafond de ~1100 fps en `path` = debit de la chaine de presentation en immediate, pas l'ecran : pas de plafond a 165 fps.

## Conclusion et options chiffrees pour l'owner
Il n'y a pas de plafond de presentation a la frequence de l'ecran, mais `drawcalls` reste ~7-12 % sous le seuil : CPU de soumission ~4,8 ms ET
~1,0 ms d'attente d'acquisition (pilote / compositeur). Ecart a combler : 5,8 ms -> 5,51 ms (-0,3 ms) en mediane, -0,5 ms en moyenne.
1. **Acquisition tardive** (fichiers `submit.rs` / `frame_graph.rs`, hors T-E4) : enregistrer la scene dans la cible HDR, acquerir la swapchain
   seulement avant le blit / tonemap / UI (deux encodeurs). Gain attendu 0,4-0,6 ms moy. d'apres l'essai a 3 ms (0,85 -> ~0,35) : frame ~5,3 ms,
   ~188 fps. NON VERIFIE (extrapolation).
2. **Reduire le CPU de soumission** dans `geometry.rs` (-0,3 ms = -7 % de `cpu_submit_ms`), p. ex. moins d'appels wgpu par dessin.
3. Plein ecran sans bordure pour les mesures : +3 fps moyens seulement ; exclusif : echec d'initialisation a investiguer.
4. Accepter FAIL documente (CA-14 : « cause documentee ») : la cause est le CPU de soumission + une attente d'acquisition mesuree, pas un plafond.
Recommandation : 1 (levier le plus gros, mesure indirectement), puis 2.
