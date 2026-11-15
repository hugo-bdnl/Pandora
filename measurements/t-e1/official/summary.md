# T-E1 : mesure officielle CA-10 / CA-11

- Commit : 7219851 (`72198514e2f1afeedebfcbaf7421d657cd96c833`), branche feat/e1.1-systeme-solaire. `run.json` des 3 runs `path` : sans « -dirty ».
- Matériel : GPU AMD Radeon RX 6700 (Vulkan, pilote AMD proprietary 26.10.1), 1920 x 1080, présentation `immediate`, release, sans validation, sans profilage. CPU et fréquence écran : non relevés (requête système refusée par le sandbox).
- Machine au repos (owner absent), exécutions séquentielles.

## Commandes
```
cargo build --release -p pandora-lab --locked
target/release/pandora-lab.exe --scenario path --out measurements/t-e1/official/path-N      # N = 1, 2, 3
python tools/harness/cli.py analyze measurements/t-e1/official/path-N --criteria ca10,ca11 --base-b-ms 0.156
cargo build --release -p pandora-lab --features pandora-app/profiling --locked
tracy-capture.exe -o measurements/t-e1/official/path.tracy -f -s 40
target/release/pandora-lab.exe --scenario path --warmup-s 5 --duration-s 25 --out measurements/t-e1/official/tracy-run
python -X utf8 measurements/t-e1/tracy_share.py measurements/t-e1/official/path.tracy measurements/t-e1/official/tracy-run --warmup-s 5
```
Sorties du harnais : `analyze-1.txt`, `analyze-2.txt`, `analyze-3.txt`, `tracy_share.txt`. Trace : `measurements/t-e1/official/path.tracy` (2,5 Mo, non ignoré : versionnable).

## Base B
B = médiane CPU actif de la 1re exécution = **0,156 ms** (1re analyse faite sans `--base-b-ms`, puis refaite avec 0,156 ; runs 2 et 3 : 0,153 ms, rapport 0,98 x B).

## CA-10 : médiane GPU de la passe planètes (ms)

| décade (m) | run 1 | run 2 | run 3 | seuil 0,05 |
|---|---|---|---|---|
| 1e7 | 0,0557 | 0,0556 | 0,0558 | **FAIL** (+11 %) |
| 1e8 | 0,0368 | 0,0367 | 0,0368 | PASS |
| 1e9 | 0,0356 | 0,0355 | 0,0354 | PASS |
| 1e10 | 0,0314 | 0,0310 | 0,0309 | PASS |
| 1e11 | 0,0345 | 0,0346 | 0,0344 | PASS |
| 1e12 à 1e25 | 0,0064 | 0,0064 | 0,0064 | PASS |
| 1e26 | non parcourue | non parcourue | non parcourue | hors périmètre (décision : [1e7 ; 1e26[) |

Décades inférieures (consignées, sans seuil), run 1 / 2 / 3 : 1e0 0,307 / 0,310 / 0,306 ; 1e1 0,301 / 0,308 / 0,298 ; 1e2 0,309 / 0,304 / 0,305 ; 1e3 0,296 / 0,304 / 0,304 ; 1e4 0,301 / 0,305 / 0,304 ; 1e5 0,267 / 0,272 / 0,264 ; 1e6 0,202 / 0,208 / 0,207.

**Verdict CA-10 : FAIL.** Pire décade : 10^7 m, 0,0556 à 0,0558 ms sur 3 runs (reproductible à 0,3 %), seuil 0,05 ms. Les 19 autres décades évaluées passent (pire suivante : 1e8, 0,0368). La mesure indicative du lot (0,036-0,040) était sous-estimée (machine partagée / autre état). Aucun réglage fait.

## CA-11 : CPU actif du fil de rendu

| run | médiane (ms) | p99 (ms) | verdict (<= 1,0 / <= 2,0) |
|---|---|---|---|
| 1 | 0,156 | 0,262 | PASS |
| 2 | 0,153 | 0,230 | PASS |
| 3 | 0,153 | 0,226 | PASS |

Tracy (`tracy_share.txt`, 19 975 frames comparées, chauffe 5 s retirée, trace de 30,66 s, 726 543 zones) :
- actif moyen 0,1732 ms (médiane 0,1674) ; attribué 0,1683 ms par frame ;
- part globale **97,1 %** (seuil 90 %) ; par frame : médiane 97,1 %, p10 96,7 %, min 66,7 % ; 5 frames sur 19 975 sous 90 % ; frames plafonnées : 0.
- « pilote » = `present` seul (décision orchestrateur).

**Verdict CA-11 : PASS** (médiane 0,153-0,156 ms, p99 0,226-0,262 ms, part attribuée 97,1 %, base B 0,156 ms).

## Écarts et anomalies
- `tracy-run/run.json` porte `-dirty` (arbre non propre au moment du build `profiling` : `docs/STATUS.md` modifié et `measurements/t-e1/official/` non suivi, créés après le 1er build). Sans effet sur la part Tracy ; le harnais `analyze` ne lui est pas appliqué. Les 3 runs CA-10/CA-11 sont propres.
- Décade 10^26 signalée FAIL par le harnais (non parcourue) : exclue par décision orchestrateur, le harnais n'est pas modifié.
- Trou connu ~3 % de non-attribué (pont `bridged -> RenderFrame`, `shell.rs`), cf. notes.md.
