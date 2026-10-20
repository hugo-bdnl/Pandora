# Q4 : rapport final du prototype de départage rs (Rust + wgpu) contre cpp (C++ 20 + Vulkan)

_2026-10-20. Auteur : qa-engineer (lot Q4). Commit de référence du dépôt : `7cb523f` (campagne Q3 sur `55f0b8a`). Spec : `docs/specs/002-prototype-departage-natif.md`. Ce rapport ne tranche pas : l'owner décide, le solution-architect en tire l'ADR._

Sources : `proto/results/acceptance-{rs,cpp}/q2.{md,json}`, `proto/results/campaign-2026-10-20/q3.{md,json}`, `proto/results/agent-metrics.csv`, `proto/results/agent-log/*.jsonl`, `docs/STATUS.md`, `docs/00-cadrage/decisions-owner.md`. Les indices sont recalculés par `proto/tools/q4_compute.py` (qui appelle `harness/indices.py`, `harness/agents.py`) ; commande de reproduction au § 3.

---

## 1. Synthèse pour l'owner (une page)

**Ce qui a été fait.** Le même simulateur de test a été écrit deux fois par des agents de même modèle : une version en Rust (« rs »), une en C++ (« cpp »). Les deux ont été testées ensuite sur votre PC (Ryzen 5 5500, RX 6700) avec les critères de la spec 002.

**Les deux versions fonctionnent.** Après correction de deux petits défauts de la version cpp (trouvés en recette, voir § 5 point 6), aucun critère éliminatoire n'est en échec ni pour rs ni pour cpp. La physique est identique au bit près entre les deux sur le test `bench` de 10 ans (même empreinte de calcul pour 1, 2, 3 et 6 fils), le rendu passe votre revue visuelle (D35), et les deux sont très au-dessus des 60 images/s demandées (D26) : rs ≈ 590 i/s, cpp ≈ 3 100 i/s sur le parcours « path ».

**Résultat de la grille de décision (§ 9 de la spec).**

| Étape | Résultat |
|---|---|
| Élimination (§ 9.1) | Personne n'est éliminé : les deux passent tous les critères éliminatoires mesurés. |
| Départage (§ 9.2) | Agents : égalité (indice 0,86, notes 4 / 4). Tests et compilation : avantage rs (indice 0,94, notes 5 / 3). Performance : avantage cpp (indice 0,57, notes 3 / 5). |
| Score (§ 9.3) | **rs 80 / cpp 84, écart de 4 points : « Égalité »** (seuil de victoire : 5 points). La recommandation de l'étude (Rust : moins de code non sûr, déterminisme plus simple) s'applique selon la spec, présentée comme une égalité. |

**Trois choses à savoir avant de lire ce résultat.**

1. **Le relevé « agents » est incomplet (critère CA-40 : ÉCHEC selon sa définition).** Des jetons, durées et plantages manquent pour plusieurs lots. La spec dit que, sans relevé complet, le départage par le critère « agents » (20 % du score) n'est pas valable et revient à l'owner. Le calcul ci-dessus est donc **indicatif** pour ce critère. Il est sensible : le verdict passe à « C++ gagne » (76 / 88) si l'indice agents descend sous 0,833, et il est à 0,857. Il suffirait de **2 défauts majeurs de plus du côté rs** (inconnus ou non comptés, voir § 6) pour le faire basculer. Dans l'autre sens, aucune des hypothèses testées ne donne « Rust gagne ».
2. **L'écart de performance vient surtout de l'implémentation, pas de la plateforme.** Les deux termes qui pèsent le plus dans l'indice de performance (temps GPU : 0,97 contre 0,16 ms ; soumission des dessins : 3,4 contre 1,4 ms) viennent d'un choix de dessin des planètes fait dans la version rs (et, pour la soumission, peut-être d'un surcoût propre à wgpu, non démontré). Sur le calcul pur (physique), les deux versions sont à moins de 20 % l'une de l'autre, dans les deux sens. Sans ces deux termes, l'indice de performance serait de 0,96 (notes 5 / 5) au lieu de 0,57 (3 / 5), soit rs 82 / cpp 84.
3. **Deux critères de la grille ne sont pas discriminants et des points restent non expliqués** (images plafonnées à 165 i/s en rs sur « drawcalls », un arrêt inexpliqué en rs, un message de validation Vulkan en rs non compté). Voir § 5 et § 7.

**Ce que le prototype ne mesure pas** : les notes C2 (GPU : rs 3 / cpp 5), C3, C4, C5, C8, C9 sont celles de l'étude, non remesurées. Elles pèsent 65 des 100 points et donnent à cpp +6 points nets (C2, C5, C9 pour cpp ; C4 pour rs) ; les trois critères mesurés (C1, C6, C7) donnent à rs +2 nets (C6 +4, C7 −2, C1 0). C'est cette somme qui donne 80 / 84.

**Différences de fond mesurées** (sans valeur de verdict) : rs compile deux fois plus vite à froid (32 s contre 66 s) mais 7 fois plus lentement en incrémental (31 s contre 4,4 s) ; le binaire rs pèse 15 Mo contre 2,5 Mo ; rs a 197 dépendances externes contre 14 ; démarrage 0,67 s contre 1,15 s ; mémoire rs 751 Mo / 614 Mo (RAM / VRAM) contre 479 / 329 Mo ; 14 lignes `unsafe` en rs, confinées à un fichier.

---

## 2. Tableau des critères d'acceptation (CA-01 à CA-41)

Chemins de preuve relatifs à `proto/results/`. Types : É éliminatoire, Dp départage, I informatif, (D) démonstration par l'owner. « Q2 » = `acceptance-{rs,cpp}/q2.md` (journaux dans `logs/`), « Q3 » = `campaign-2026-10-20/q3.md`.

| CA | Type | rs | cpp | Verdict rs / cpp | Preuve |
|---|---|---|---|---|---|
| CA-01 commande unique de test, clone propre, ≤ 300 s | É | code 0, 24,9 s, 291 tests (1 ignoré) | code 0, 70,5 s, 132 tests. **Q2 : code 8** (test `sim-cli run: gitCommit…` faux sur arbre propre), corrigé par `41985d9`, rejoué en Q3 | PASS / PASS (cpp après correction) | `campaign-2026-10-20/gates-{rs,cpp}.md` ; Q2 ligne CA-01 et section « Corrections après recette » (cpp) |
| CA-02 lint, 0 avertissement | É | 0 échec | 0 échec | PASS / PASS | Q2 ; `gates-*.md` (rejoué en Q3) |
| CA-03 sûreté mémoire, 0 plantage | É | `forbid(unsafe_code)` partout sauf `render` ; 14 lignes `unsafe`, toutes dans `hal_trap.rs` ; 0 plantage sur 19 exécutions d'application Q3 et toutes les exécutions Q2 ; **1 arrêt par le chien de garde sur 16 `drawcalls` release** (cause inconnue, pas un code de plantage) | Suite `asan` : 131/132 (le seul échec est le test gitCommit, pas un rapport ASan) ; 1 exécution `path` en `asan`, stderr sans rapport ASan ; 0 plantage sur 13 exécutions d'application Q3 | PASS / PASS (réserves § 5 point 6 et § 6) | Q2 (rs lignes CA-03) ; `acceptance-cpp/logs/q2-cpp-asan.log`, `asan-path-stdout.txt`, `asan-path-stderr.txt` ; Q3 ligne CA-03 |
| CA-04 licences | É | `cargo deny check licenses bans sources` : « bans ok, licenses ok, sources ok » | Aucune ligne dans le tableau Q2 (**trou de recette**). Journal vcpkg : licences déclarées Apache-2.0, BSD-2-Clause, BSL-1.0, MIT, Zlib ; contrôle ajouté au lot Q4 : fichiers `copyright` de l'installation vcpkg locale lus, aucune mention GPL/LGPL/AGPL (glfw3 : zlib ; hwloc : BSD ; stb : licence par fichier, non lue) | PASS / PASS (cpp : preuve partielle) | `acceptance-rs/logs/cargo-deny.log` ; `acceptance-cpp/logs/q2-cpp-dev-cold.log` l. 76-85 ; `D:/pandora-build/cpp/local/vcpkg_installed/x64-windows/share/*/copyright` (hors dépôt) |
| CA-05 déterminisme D1 à D3, D6 | É | D1, D2, D3 : 0 occurrence ; `clippy.toml` interdit 8 méthodes ; garde FMA et FTZ/DAZ dans les tests | D1 : 85 unités `/fp:precise` ; D2 : 85 unités sans AVX ; D3 : 0 appel hors `sim/det_math/` | PASS / PASS | Q2 lignes CA-05 |
| CA-10 porte physique | É | Horizons +1 an : Terre 0,189 km (≤ 1), Jupiter 0,122, Pluton 0,126, Lune 13,4 km (≤ 60), Cérès 0,201 (≤ 3), Soleil 0,041 ; TOL-10 à TOL-19 dans la suite (ex. TOL-10 6,5e-16 ≤ 1e-12 ; Mercure 42,9812 contre 42,9809 "/siècle) | Mêmes valeurs Horizons (identiques à rs) ; TOL-10 à TOL-19 : 9 tests passés dans la suite | PASS / PASS | Q2 lignes CA-10 ; `acceptance-rs/logs/q2-rs-nextest-nocapture.log` l. 2124, 2269 ; `acceptance-cpp/logs/q2-cpp-dev-cold.log` (tests 12 à 20) |
| CA-11 fidélité contre le TS (≤ 1 m à +1 an, ≤ 1 km à +100 ans) | É | 0 m aux deux instants (identique au TS) | 0 m aux deux instants | PASS / PASS | Q2 lignes CA-11 |
| CA-12 coût de l'intégrateur (±5 %) | I | pas par an 286,3 et itérations 3,53011 : +0,00 % | idem : +0,00 % | I / I | Q2 lignes CA-12 |
| CA-13 débit mono-fil ≥ 1,5 × TS du jour (r1 60,79 ; bench 0,5382 an/s) | É ; ratio Dp | r1 120,0 an/s (1,97 ×) ; bench 0,8457 (1,57 ×) | r1 102,8 (1,69 ×) ; bench 0,9313 (1,73 ×) | PASS / PASS | Q3 lignes CA-13 ; `campaign-2026-10-20/steps/ts/` |
| CA-14 hachage identique 1, 2, 3, 6 fils ; accélération ≥ 3 | É ; débit Dp | 1 hachage ; accélération **3,91** ; débit 6 fils 1,847 an/s | 1 hachage (le même que rs) ; accélération **3,57** ; débit 6 fils 2,214 an/s | PASS / PASS | Q3 § 4 ; `steps/ca14/q3-*.json` ; confirmation `confirm-clean-binaries/ca14/` (rs 3,99 ; cpp 3,36) |
| CA-15 déterminisme | É (debug/release I) | r1 100 ans (101 échantillons), bench 10 ans (11), `--slices 3600`, snapshot, runner : identiques ; debug = release | idem (100 et 10 échantillons) ; runner 16 tests | PASS / PASS | Q2 lignes CA-15 |
| CA-16 procédural | É | 1 hachage forward/reverse/shuffle:42, relances identiques, version+1 différente, = oracle du harnais | idem | PASS / PASS | Q2 lignes CA-16 |
| CA-17 concordance rs / cpp | I | `bench` 10 ans `per-target` : même hachage final `869b0d7d…98c9` ; procgen : les deux égalent l'oracle (donc égaux entre eux) ; r1 100 ans : écart nul au TS pour les deux (pas de comparaison de hachages rs / cpp enregistrée) | idem | I / I | Q3 « Hors critère » ; Q2 CA-16 oracle ; Q2 CA-11 |
| CA-20 fluidité `path` (fps médian ≥ 60, p99 ≤ 25 ms, 0 bornage) | É | fps 592,7 / 582,5 / 587,8 ; p99 3,33 / 2,97 / 2,93 ms ; 0 bornage | fps 3 246,8 / 3 105,6 / 3 105,6 ; p99 1,49 / 1,55 / 1,56 ms ; 0 bornage | PASS / PASS | Q3 lignes CA-20 ; `steps/path/` |
| CA-21 temps GPU médian (≤ 6 ms, alerte > 9) | Dp | 0,97 ms (max par décade 1,98) | 0,164 ms (max par décade 2,27) | I / I (aucune alerte) | Q3 ligne CA-21 et § 5 (décades) |
| CA-22 précision 10 km à 0, 10²¹, 10²⁶ m ; pose `path` ≤ 1 mm | É | tests verts ; pose à t = 60 s contre 0 : 3,3e-5 m | 3 tests CA-22 verts (dont frontière de cellule) | PASS / PASS | `acceptance-rs/logs/q2-rs-nextest-nocapture.log` l. 253-262, 519 ; `acceptance-cpp/logs/q2-cpp-dev-cold.log` tests 75, 76, 108 |
| CA-23 tremblement ≤ 0,5 px | É | 0,0000 px (masque constant 380 953 px, 10 176 frames release) | 0,0000 px (389 376 px, 25 368 frames) | PASS / PASS (**non discriminant** : valeur nulle, pas de contrôle négatif) | Q2 lignes CA-23 |
| CA-24 z-fighting | É | 0 pixel bleu (origine : 2 157 frames, loin : 1 460) ; couverture rouge 1,0000 | 0 pixel bleu (3 248 / 2 105) ; couverture 1,0000 | PASS / PASS | Q2 lignes CA-24 |
| CA-25 validation Vulkan, 0 erreur | É | 0 erreur, 0 avertissement (debug path, jitter, zfight, drawcalls, shots, stars) ; **mais** un message `VUID-VkBufferCreateInfo-None-09500` figure dans la fin de stderr des exécutions debug (§ 7, D1) | 0 erreur, 0 avertissement | PASS / PASS (rs : réserve) | Q2 lignes CA-25 ; `acceptance-rs/logs/q2-final.log` l. 43, 50, 58 |
| CA-26 périmètre visuel | É (D) | Validé par l'owner (D35) | Validé par l'owner (D35) | PASS / PASS | `docs/00-cadrage/decisions-owner.md` D35 ; `q2-captures-owner/{rs,cpp}/` |
| CA-27 direction des étoiles ≤ 1 px | I | 0,117 px | 0,129 px (hors centre : 0,039 px ; contrôle hors axe absent côté rs) | I / I | Q2 lignes CA-27 |
| CA-28 coût CPU de soumission (`drawcalls`) | Dp | 3,423 ms (3,423 / 3,383 / 3,423) ; `submit ≤ frame` sur 29 641 frames | 1,394 ms (1,394 / 1,379 / 1,402) ; sur 111 591 frames | Dp : rs 2,46 × cpp | Q3 lignes CA-28 ; `steps/drawcalls/` |
| CA-29 trappe Vulkan (rs) | É (rs) | `meshShader` et `sparseBinding` = `vulkaninfo` (les deux à true) ; tampon de 256 mots écrit par dispatch ash, relu par wgpu ; 3 tests | sans objet | PASS / n.a. (non discriminant) | `acceptance-rs/logs/ca29.log` |
| CA-30 mémoire ≤ 4 Go | É ; valeurs I | RAM 751 Mo, VRAM 614 Mo | RAM 479 Mo, VRAM 329 Mo | PASS / PASS | Q3 lignes CA-30 |
| CA-31 démarrage ≤ 5 s | É ; valeur I | 0,67 s (0,669 à 0,684) | 1,15 s (1,131 à 1,195) | PASS / PASS | Q3 ligne CA-31 ; `steps/startup/` |
| CA-32 empreinte | I | `pandora-proto.exe` 14,13 Mo + `pandora-sim.exe` 1,12 Mo, 0 DLL ; 17 626 lignes (tests 3 043, shaders 1 056) ; 197 crates externes ; 14 lignes `unsafe` | 1,59 Mo + 0,29 Mo + `glfw3.dll` 0,23 + `tbb12.dll` 0,34 ; 14 457 lignes (tests 3 686, shaders 975) ; 14 ports vcpkg | I / I | Q3 lignes CA-32 ; `deps.json` ; `steps/builds/` |
| CA-40 relevé agents complet | É (campagne) | voir § 4 | voir § 4 | **FAIL** (commun) | `agent-metrics.csv`, `agent-log/` ; § 4 |
| CA-41 temps de build et de test | Dp | propre 31,9 s ; incrémental **31,2 s (ALERT > 15 s)** ; complet 92,0 s ; test 24,9 s (arbre propre) | propre 66,1 s ; incrémental 4,4 s ; complet 66,3 s ; test 70,5 s (arbre propre) | Dp : voir IT § 3 | Q3 lignes CA-41 ; `steps/builds/` |

Bilan des verdicts : tous les CA éliminatoires de type mesure sont PASS pour les deux variantes (cpp après correction de CA-01 et CA-28 trouvés en Q2) ; CA-40, éliminatoire « pour la campagne », est FAIL pour les deux.

---

## 3. Indices du § 9.2 (formules, entrées, résultats)

Reproduction : `cd proto/tools && python -I q4_compute.py` (lecture seule, imprime tout le JSON ci-dessous). Le pilote `harness/q4.py` (`run_q4`) n'a pas été utilisé : il attend `campaign.json` et `q3-<variante>.json` à la racine du dossier de campagne alors que Q3 les range dans `steps/` et `q3.json` (§ 8, H2).

### 3.1 IA, critère C1 Agents (poids 20)

`IA` = moyenne géométrique de (total cpp + 1) / (total rs + 1) sur 4 totaux des lots comparables (L0, P1 à P3, G1 à G5) ; GT exclu.

| Total | rs | cpp | Rapport (cpp+1)/(rs+1) |
|---|---|---|---|
| Builds en échec | 88 | 81 | 0,921 |
| Défauts bloquants + majeurs + plantages | 1 + 11 + 0 = 12 | 0 + 10 + 0 = 10 | 0,846 |
| Jetons | 3 042 825 | 2 502 039 | 0,822 |
| Appels d'agent | 18 | 15 | 0,842 |

**IA = 0,857** → bande `1/1,2 < IA < 1,2` → notes **C1 : 4 / 4** (étude : 5 / 2). Seuils voisins : 0,833 (en dessous : 3 / 5) et 1,2.

Autres totaux (informatifs) : builds rs 308 / cpp 276 ; erreurs de compilation rs 292 / cpp 569 (dont 320 sur L0-cpp) ; défauts mineurs rs 34 / cpp 42 ; appels d'outils 435 / 411 ; durée 180,6 / 188,5 min.

Sensibilités (même formule) :

| Hypothèse | IA | Notes C1 |
|---|---|---|
| Base (CSV tel quel) | 0,857 | 4 / 4 |
| Échecs de build relus dans les journaux (rs 90, cpp 95 dont +2 de L0-cpp) | 0,887 | 4 / 4 |
| Jetons et appels sur les lots où les deux existent (hors P3 et G3) | 0,909 | 4 / 4 |
| P3-cpp imputé comme P3-rs (1 appel, 392 821 jetons) | 0,903 | 4 / 4 |
| Arrêt du chien de garde rs compté comme 1 plantage | 0,841 | 4 / 4 |
| rs + 1 défaut majeur | 0,841 | 4 / 4 |
| **rs + 2 défauts majeurs** | **0,827** | **3 / 5** |
| cpp + 1 défaut majeur (test gitCommit, classé mineur dans le CSV) | 0,876 | 4 / 4 |

### 3.2 IT, critère C6 Tests et CI (poids 10)

`IT` = moyenne géométrique de cpp / rs sur : build propre, build incrémental, durée de la commande unique de test (Q3).

| Entrée | rs | cpp | cpp / rs |
|---|---|---|---|
| Build propre du projet (s) | 31,93 | 66,10 | 2,070 |
| Build incrémental (s) | 31,24 | 4,41 | 0,141 |
| Commande unique de test, arbre propre (s, CA-01) | 24,9 | 70,5 | 2,831 |

**IT = 0,939** → `IT ≥ 1/1,2` → notes **C6 : 5 / 3** (identique à l'étude). Choix d'entrée : la durée de test est celle de CA-01 (arbre propre) et non celle de l'étape « builds » (rs 30,2 s, cpp 122,4 s), qui inclut une recompilation du profil de test après les retouches de `ias15` (Q3 § 6 point 5). Avec ces dernières : IT = 1,059, mêmes notes. Le rapport 0,141 de l'incrémental (rs 7 fois plus lent) est compensé par les deux autres termes ; la note ne change pas.

### 3.3 IP, critère C7 Performance (poids 5)

`IP` = moyenne géométrique de rs / cpp sur : débit r1 mono-fil, débit bench mono-fil, débit bench 6 fils, inverse du temps GPU médian, inverse du temps de soumission (médiane des passes Q3).

| Entrée | rs | cpp | Rapport |
|---|---|---|---|
| Débit r1 mono-fil (an/s) | 119,98 | 102,84 | 1,167 |
| Débit bench mono-fil (an/s) | 0,8457 | 0,9313 | 0,908 |
| Débit bench 6 fils (an/s) | 1,847 | 2,214 | 0,834 |
| 1 / temps GPU médian `path` (ms) | 0,974 | 0,164 | 0,168 |
| 1 / `cpu_submit_ms` `drawcalls` (ms) | 3,423 | 1,394 | 0,407 |

**IP = 0,571** → `IP ≤ 0,75` → notes **C7 : 3 / 5** (étude : 4 / 5).

Sensibilité : les 3 débits seuls donnent 0,960 (5 / 5) ; avec la soumission sans le GPU 0,775 (4 / 5) ; avec le GPU sans la soumission 0,621 (3 / 5). Les deux termes GPU et soumission portent à eux seuls l'écart (§ 5 point 1).

### 3.4 Scores et verdict (§ 9.2 et 9.3)

Notes inchangées de l'étude (rs / cpp) : C2 3 / 5, C3 4 / 4, C4 5 / 3, C5 4 / 5, C8 5 / 5, C9 3 / 5. Poids : C1 20, C2 15, C3 10, C4 15, C5 10, C6 10, C7 5, C8 5, C9 10. Score = Σ(note × poids) / 5.

- rs : (4×20 + 3×15 + 4×10 + 5×15 + 4×10 + 5×10 + 3×5 + 5×5 + 3×10) / 5 = 400 / 5 = **80**
- cpp : (4×20 + 5×15 + 4×10 + 3×15 + 5×10 + 3×10 + 5×5 + 5×5 + 5×10) / 5 = 420 / 5 = **84**
- Écart cpp − rs = 4 < 5 → **Égalité** (§ 9.3).

Auto-contrôle de la formule : notes de l'étude (C1 5/2, C7 4/5) → 85 / 76 (test du harnais) ; ligne « C1 = 5/2, C7 = 4/5 » ci-dessous.

| Notes C1 (rs/cpp) | C7 = 4/5 | C7 = 5/5 | C7 = 3/5 (mesuré) |
|---|---|---|---|
| 5 / 2 (étude) | 85 / 76 Rust | 86 / 76 Rust | 84 / 76 Rust |
| 5 / 3 | 85 / 80 Rust | 86 / 80 Rust | 84 / 80 Égalité |
| **4 / 4 (mesuré)** | 81 / 84 Égalité | 82 / 84 Égalité | **80 / 84 Égalité** |
| 3 / 5 | 77 / 88 C++ | 78 / 88 C++ | 76 / 88 C++ |
| 2 / 5 | 73 / 88 C++ | 74 / 88 C++ | 72 / 88 C++ |

C6 est fixé à 5 / 3 dans toute la table. La zone « Égalité » est large ; les deux bascules possibles passent par C1.

---

## 4. CA-40 et métriques agents

### 4.1 CA-40 selon sa définition

Définition (spec § 8.5) : « 100 % des lots comparables ont une ligne complète dans `agent-metrics.csv` et un journal `agent-log` non vide ».

- **Journaux** : 18 lots comparables (9 × 2) ; 18 journaux présents et non vides. OK.
- **Lignes complètes** : au sens du harnais (`agents.check_complete` : toutes les cellules numériques et « Dépassement » renseignées), **les 18 lignes comportent au moins une cellule vide** (vérifié en exécutant le harnais : « 18 problème(s) »). Cause commune : la colonne « Plantages / ASan » est vide partout.
- **Verdict : FAIL.**

Trous par nature (sur les 18 lignes comparables) :

| Trou | Lots | Récupérable ? |
|---|---|---|
| Plantages / ASan vide | les 18 | Oui : Q2 et Q3 relèvent 0 plantage et 0 rapport ASan pour les deux variantes (le seul arrêt est l'arrêt du chien de garde rs, hors plantage) ; la cellule n'a simplement pas été renseignée |
| Itér. 1er vert vide | P1, P2, P3, G1, G2 (rs) ; P1, P2, G1, G2 (cpp) | Oui, depuis les journaux (calculé par `agents.summarize_log` : rs 2, 3, 2, 6, 8 ; cpp 2, 4, 5, 3) ; non utilisé par l'indice IA. Les valeurs déjà saisies pour L0-cpp (5) et G3-cpp (24) diffèrent du journal (1 et 24/28 selon le filtre) : incertain |
| Jetons, appels d'outils, durée | G3 (rs et cpp) ; P3-cpp (aussi appels et dépassement) | **Non** : pieds de résultat d'appels perdus |
| Défauts bloquants/majeurs/mineurs | P3-rs | **Non** (revue non reportée) |
| Défauts des passes de correction 2 à 4 de G3-rs, passe refusée de G3-cpp | G3 | Non comptés (pas de décompte) |

Le CSV et les journaux divergent pour trois lignes (builds / échecs) : P2-cpp (CSV 23 builds, 8 échecs ; journal 38, 15), P3-rs (22, 7 ; journal 31, 9) et G2-cpp (10, 1 ; journal 27, 8). La spec (§ 6.1) prend les journaux comme source ; les notes du CSV expliquent des exclusions partielles (échecs causés par un autre lot, appels communs de correction) mais pas l'écart entier. Effet sur IA : 0,857 → 0,887 (tableau § 3.1), pas de changement de note.

### 4.2 Conséquence sur l'indice agents (pondération 20 %)

- **Selon la spec** : CA-40 est éliminatoire « pour la campagne (sans relevé, pas de départage par C1 : retour owner) ». Le résultat C1 = 4 / 4 est donc **non probant au sens strict** ; la spec ne dit pas quelle note C1 appliquer dans ce cas. Les deux lectures sont dans la table du § 3.4 : C1 de l'étude (5 / 2) → Rust gagne (84 / 76 avec C7 mesuré) ; C1 mesuré (4 / 4) → Égalité (80 / 84).
- **Robustesse du chiffre** : les trous non récupérables (jetons de G3 et P3-cpp, défauts de P3-rs) touchent 2 des 4 totaux de l'indice. Les sensibilités testées (§ 3.1) laissent IA entre 0,83 et 0,91, donc dans la bande 4 / 4, avec une seule bascule possible, vers 3 / 5 (C++ gagne), si le côté rs cumule 2 défauts majeurs de plus que le CSV. Aucune hypothèse testée ne remonte IA à 1,2 (5 / 3).
- **Biais connus du relevé** (§ 6) : ils jouent dans les deux sens.

---

## 5. Les huit points demandés

### Point 1. Écart `path` (cpp ≈ 3 100 i/s contre rs ≈ 590) et GPU médian (0,16 contre 0,97 ms)

Mesures (Q3, 3 passes) : fps médian rs 583 à 593, cpp 3 106 à 3 247 ; temps CPU de frame médian rs 1,64 à 1,67 ms, cpp 0,30 à 0,32 ms ; temps GPU médian rs 0,94 à 1,01 ms, cpp 0,154 à 0,165 ms ; p99 rs ≈ 3 ms, cpp ≈ 1,5 ms. rs est à près de 10 fois et cpp à plus de 50 fois les 60 i/s de D26 : **CA-20 n'est en danger pour aucune des deux**.

Données qui corroborent l'attribution de l'orchestrateur (`STATUS.md` : choix G3, passe planètes rs ~1 ms à toutes altitudes contre un scissor par corps en cpp, CPU par frame rs plus élevé) :

- Par décade d'altitude (Q3 § 5), la passe « planètes » rs vaut 0,61 à 0,77 ms **à toutes les altitudes**, y compris à 10²⁰ m où l'on ne voit presque rien ; la passe planètes cpp tombe à 0,011 à 0,026 ms dès 10⁷ m (0,23 ms au sol). Le temps GPU total rs hors atmosphère reste donc d'environ 0,8 ms partout, celui de cpp d'environ 0,16 ms.
- Les passes étoiles, galaxie, tonemap et interface sont du même ordre de grandeur dans les deux variantes (par exemple à 10¹⁵ m : étoiles 0,053 contre 0,050 ms, tonemap 0,062 contre 0,078 ms) ; la LUT d'atmosphère au sol coûte plus en rs (0,097 contre 0,024 ms, petit en valeur absolue). L'écart se concentre sur les planètes : à 10¹⁵ m, 0,623 ms (rs) contre 0,014 ms (cpp).
- Aux altitudes de 10⁵ à 10⁶ m, c'est cpp qui est plus lent (2,27 ms contre 1,50 ms, atmosphère) : le coût de l'atmosphère n'est pas à l'avantage systématique de l'une des variantes.

Ce qui relève de la **plateforme** (à retenir) : le calcul pur à un fil est équivalent (r1 : rs 1,17 × cpp ; bench : cpp 1,10 × rs) ; à 6 fils cpp débite 1,20 × rs (rs accélère mieux : 3,91 contre 3,57, mais part plus bas : `per-target` mono-fil 0,473 contre 0,619 an/s) ; le démarrage et la mémoire sont plus favorables à cpp pour la mémoire, à rs pour le démarrage. Rien dans ces chiffres ne désigne une limite de wgpu ou de Rust sur le rendu de `path`.

Ce qui relève de l'**implémentation** (lot G3) : la structure de la passe planètes. **Réserve QA** : l'attribution à G3 est cohérente avec les mesures par passe mais n'a pas été vérifiée par une expérience contrôlée (par exemple une version rs avec un scissor par corps) ; Q3 n'a pas accès au code (instruction de Q3) et ce lot ne mesure rien. Elle reste une explication très probable, pas une preuve. Il n'est pas non plus démontré que le surcoût CPU par frame de rs (1,65 ms contre 0,31) soit entièrement imputable à ce choix et non en partie à la couche wgpu.

### Point 2. `drawcalls` rs plafonné à 165 i/s malgré `immediate`

Mesures : rs fps médian 165,36 / 165,44 / 165,39 (3 passes), `cpu_frame_ms` 5,97 ms, `p99` 7,1 à 7,2 ms ; cpp 632 à 643 i/s, `cpu_frame_ms` 1,55 à 1,58 ms. L'écran est à 165 Hz. Le même exécutable rs atteint 583 à 593 i/s sur `path` avec le même mode de présentation, donc `immediate` n'est pas globalement ignoré. La période (6,05 ms) est égale au `cpu_frame_ms` rs (5,97 ms) : la frame est occupée de bout en bout, sans temps mort hors de la mesure. Les trois passes sont à 0,05 % l'une de l'autre, ce qui rend improbable une coïncidence de charge et suggère une synchronisation à la fréquence d'affichage (présentation bloquante, file de présentation, ou équivalent dans wgpu / le pilote) ; **c'est une hypothèse, non testée**.

**Non expliqué.** À consigner pour l'ADR : (a) `cpu_submit_ms` (3,42 ms) ne contient pas cette attente (définition CA-28 : préparation des instances jusqu'au retour de `queue submit`, présentation exclue) ; CA-28 n'est pas affecté, l'indice IP non plus ; (b) en revanche `cpu_frame_ms` et les fps de `drawcalls` rs **ne sont pas des coûts CPU** ; (c) le temps GPU de `drawcalls` rs (1,29 à 1,82 ms, très variable d'une passe à l'autre) est aussi supérieur à celui de cpp (0,85 à 0,88 ms) ; (d) une exécution de confirmation avec binaires propres donne le même comportement (`confirm-clean-binaries/drawcalls/` : 165,6 i/s recalculés depuis `frames.csv`, `cpu_submit_ms` 3,465 ms ; cpp 643,9 i/s). Cause non recherchée (pas d'accès au code en Q3, mesures interdites en Q4).

### Point 3. CA-13 : référence TS 4 fois plus haute pour `r1`, marges `bench`

- La référence du 2026-10-12 (14,9 et 0,445 an/s) avait été mesurée **sous charge** ; la re-mesure du jour en machine au repos, plan « Haute performance » (spec § 7.1 : même jour), donne r1 60,79 an/s (4,08 fois plus) et bench 0,5382 an/s (1,21 fois plus). Sources : `steps/ts/throughput-2026-10-20.json`, `q3.md` § 6 point 6.
- Effet : le seuil de CA-13 pour `r1` passe de 22,4 à 91,2 an/s. Les ratios mesurés (rs 1,97 ; cpp 1,69) passent encore, mais avec la référence du 12/10 ils seraient 8,05 et 6,90 : l'ancien seuil était très indulgent pour `r1`. Avec la bonne référence, c'est `bench` qui contraint.
- Marges `bench` : rs 1,57 × (4,8 % au-dessus de 1,5 ; écart-type des 5 répétitions 0,5 %) ; cpp 1,73 × (15 % ; 0,5 %). Pour `r1`, rs 1,97 (écart-type 2,5 %), cpp 1,69 (1,9 %). La marge de rs sur `bench` est la plus mince de CA-13. Elle est stable en répétitions mais dépend de la référence TS, elle-même mesurée sur 5 répétitions seulement (dispersion de la référence TS non reportée dans ce rapport).
- Conséquence sur le départage : CA-13 est éliminatoire, les deux passent. Les ratios entrent dans IP par les débits absolus (r1, bench), pas par les ratios au TS.

### Point 4. CA-14 : rs 3,91, cpp 3,57 ; débit 6 fils cpp 1,20 × rs

- Mesures (5 répétitions, médianes, machine au repos, alternance rs / cpp) : rs 1 fil 0,4726, 6 fils 1,847 → 3,91 (écart-type 2,6 %) ; cpp 0,6192 et 2,214 → 3,57 (3,4 %). Hachage final identique pour 1, 2, 3, 6 fils, et identique entre rs et cpp (`869b0d7d…98c9`).
- Marge sur le seuil de 3 : rs +30 % ; cpp +19 %. Par répétition (même rang), cpp va de 3,42 à 3,74 : toujours > 3. Pire cas croisé (min 6 fils / max 1 fil) : rs 3,79 ; cpp 3,42.
- Confirmation avec binaires propres (3 répétitions) : rs 3,99 ; **cpp 3,36** (+12 % sur le seuil). La marge cpp est **mince et plus bruitée** (3 fils cpp : 1,469 ; 1,694 ; 1,654). Pas de critère d'alerte, mais un deuxième run machine chargée peut passer sous 3 : l'état antérieur (2,5 à 3,1 sous charge, `STATUS.md`) l'a montré pour les deux.
- Débit absolu à 6 fils : cpp 2,214 an/s contre rs 1,847, soit cpp 1,20 × rs (entre dans IP : 0,834). Le débit mono-fil `per-target` est inférieur au `pairwise` de CA-13 dans les deux variantes (rs 0,473 contre 0,846 ; cpp 0,619 contre 0,931) : le `per-target` à 6 fils n'atteint que 2,2 fois (rs) et 2,4 fois (cpp) le `pairwise` mono-fil.
- À noter : la machine a 6 cœurs / 12 fils ; le seuil de 3 sur 6 fils n'est atteint qu'avec une efficacité d'au moins 50 %, atteinte ici à 65 % (rs) et 60 % (cpp).

### Point 5. Build incrémental rs 31,2 s contre 4,4 s cpp (ALERT) ; binaires « -dirty »

- Mesures : rs 31,2 s (31,10 à 31,33) ; cpp 4,4 s (4,38 à 4,55 sur 4 répétitions, la première à 11,9 s). Cible indicative ≤ 15 s : **ALERT rs**, INFO cpp. Build propre du projet : rs 31,9 s, cpp 66,1 s (rs 2,07 × plus rapide). Build complet dépendances comprises : rs 92,0 s, cpp 66,3 s (égal au propre pour cpp : seuls les objets du projet sont supprimés, `vcpkg_installed` conservé, donc non comparable).
- Build incrémental rs : le résultat dit seulement que le temps de reconstruction après une modification de `ias15.rs` est de 31 s dans la configuration mesurée (builds sous `D:/pandora-build`, Defender actif). Le profil de compilation et la cause (recompilation de la crate, édition de liens, paramètres d'optimisation) **n'ont pas été analysés**. La proximité avec le build propre du projet (31,9 s) suggère que presque toute la chaîne est recompilée, hypothèse non vérifiée.
- **Défaut du harnais** (`measure_incremental`, constaté en Q3 § 6 point 1 et § 7, non corrigé) : après la dernière mesure, il restaure le fichier mais ne reconstruit pas, donc les binaires de toute la campagne portent `gitCommit = 55f0b8ad…-dirty`. Le seul changement source est une ligne de commentaire. Contrôle : binaires reconstruits sur arbre propre ; rs : 24 octets différents par exécutable ; cpp-proto : 74 ; cpp-sim : 16 007 sur 285 696 (297 plages, dont l'horodatage PE ; identité binaire non prouvée pour cpp-sim). Confirmation rejouée sur binaires propres : CA-14 (rs 3,99 / cpp 3,36), `path` (584,8 / 3 154,6 fps), GPU (1,00 / 0,16 ms), `cpu_submit_ms` (3,465 / 1,380 ms) : écarts ≤ 6 % avec les valeurs retenues, plus le bruit connu à 3 fils cpp. **Les valeurs du rapport sont celles des binaires « -dirty »**. Correction recommandée du harnais : reconstruire après restauration (non faite : la campagne est close et ce lot ne relance aucune mesure ; le défaut n'influence pas les résultats d'après la confirmation).

### Point 6. Fiabilité

- **Chien de garde rs** : 1 arrêt sur 16 exécutions `drawcalls` release (Q2 : 1 sur 6 ; Q3 : 0 sur 3 + 6 supplémentaires + 1 de confirmation = 0 sur 10). L'arrêt est l'échéance murale du harnais, sans stderr et sans code d'erreur : on ne peut pas dire s'il s'agit d'un blocage de l'application, de la présentation, ou d'un défaut du harnais. **ALERT ouverte, cause inconnue.** Rapprochement possible, non vérifié, avec le point 2 (comportement particulier de `drawcalls` rs). Compteur d'incidents cpp : 0 sur 13 exécutions d'application Q3 et sur toutes celles de Q2. CA-03 reste PASS pour rs (aucun code de plantage), mais l'arrêt, s'il était compté comme plantage, déplacerait IA de 0,857 à 0,841 (pas de changement de note).
- **Défauts trouvés en Q2, attribués au lot fautif** (`agent-metrics.csv`, ligne Q2) : cpp, test `sim-cli run: gitCommit…` faux sur arbre propre (CA-01 en échec jusqu'à la correction ; classé mineur, lot P3-cpp) ; cpp, `cpu_frame_ms` décalé d'une frame par rapport à `cpu_submit_ms` (ALERT CA-28 : 610 puis 907 frames avec `submit > frame` en Q2, 0 après correction ; classé mineur, lot G5-cpp). Côté rs, un défaut de nature voisine (colonnes `gpu_*_ms` décalées d'environ 4 frames, lot G1) avait été trouvé avant Q2 et corrigé en G5 (`STATUS.md`). Aucun défaut de Q2 attribué à rs au-delà de l'ALERT chien de garde.
- **Réserve de processus à vérifier** : le commit de correction cpp `41985d9` (3 fichiers, 7 insertions / 4 suppressions sous `proto/cpp/`) porte la mention « Claude Opus 5.5 » (modèle de l'orchestrateur), alors que les agents de lots sont « sonnet ». Si l'orchestrateur a lui-même édité ce code, c'est contraire à la règle d'équité 3 (« l'orchestrateur ne corrige jamais lui-même du code sous `proto/rs/` ou `proto/cpp/` ») et l'intervention n'est pas dans la colonne « Interventions » de P3-cpp / G5-cpp. Effet d'équité probable faible (7 lignes), à consigner.
- **Autres points de fiabilité rs consignés** (`STATUS.md`) : test `frame_graph_renders_with_timestamps_and_no_validation_message` instable (1 échec non reproduit en Q2 et Q3) ; test `a_dead_physics_thread_reports_its_real_error` peut sortir sans vérifier si le démarrage échoue (mineur).

### Point 7. Limites de la preuve

- **CA-23 non discriminant** : l'écart du centroïde vaut exactement 0,0000 px dans les deux variantes (masque de taille constante sur toutes les frames). Un test qui ne peut pas échouer n'a pas été confronté à un contrôle négatif (une pose volontairement bruitée n'a pas été injectée). Le critère ne distingue donc pas les variantes et ne prouve la robustesse que par l'absence de défaut visible. **CA-22** (tests numériques des positions à 10²⁶ m) apporte la preuve numérique la plus solide.
- **CA-29 non discriminant** : sur la RX 6700 les deux fonctionnalités (`meshShader`, `sparseBinding`) sont à true, donc la lecture « égale à `vulkaninfo` » ne sépare pas un vrai d'un faux. Le dispatch brut tourne sur un **device wgpu privé** (file exclusive) : il prouve que `as_hal` donne accès à Vulkan brut et que wgpu relit un tampon écrit hors de sa chaîne, **pas** que du Vulkan brut peut s'intercaler dans la frame de rendu de l'application sur la file de rendu. Seul `hal_trap.rs` contient du `unsafe` (14 lignes).
- **Mesures de performance de G5 faussées** (owner en jeu sur la machine) : aucun chiffre de G5 n'est utilisé ; seules les mesures de Q3 comptent (machine au repos sauf écarts de Q3 § 2 : plan d'alimentation changé temporairement, processus de fond de l'owner non fermés, Defender actif sur D:).
- **CA-26** : validé en démonstration par l'owner, avec défauts communs consignés (D35) : Soleil réduit à un point en shot 4, galaxie factice en losange (shot 5), shot 6 en point compact, textures basse résolution, gain des étoiles de +14,3 mag non appliqué au Soleil, cadrages des shots 2 et 3 différents entre variantes (rs : océan sans continent visible ; cpp : textures floues). Ils ne départagent pas les variantes (D35). Le contrôle automatique de CA-26 en Q2 (image non uniforme) ne prouve pas le rendu : seule la revue de l'owner le fait.
- **Une machine, un jeu de mesures** : pas de seconde machine, pas d'autre carte graphique ; les résultats portent sur l'AMD RX 6700 avec son pilote propriétaire. Aucun test sur GPU NVIDIA ou Intel : le coût du « validation layer » de wgpu et des chemins Vulkan peut varier.
- **N = 1 par lot** pour tout le critère agents (une exécution par variante et par lot) : pas d'estimation de bruit ; deux agents du même modèle ne donnent pas de distribution.
- **Échantillons CA-15** : rs 101 échantillons (an 0 à 100) contre 100 en cpp (an 1 à 100) ; sans effet sur le verdict.
- **CA-27 hors centre** : contrôle présent côté cpp (0,039 px), absent côté rs ; asymétrie de couverture, non éliminatoire (type I).

### Point 8. CA-40 et métriques agents

Voir § 4. Résumé : **CA-40 échoue** (18 lignes sur 18 avec au moins une cellule vide ; journaux 18 sur 18 présents). Trous réels : jetons, appels d'outils et durée de G3 (les deux variantes) ; appels, jetons, outils, durée et dépassement de P3-cpp ; défauts de P3-rs ; plantages / ASan jamais renseignés (récupérables : 0). Biais : chaque variante a reçu en G3 des alertes issues de la revue de l'autre (le relevé ne dit pas laquelle a le plus profité de l'information de l'autre) ; G3-cpp a été restauré d'un `stash@{0}` du 16/10 (le travail de ce lot n'est pas le résultat d'une exécution continue) ; dépassement G3 : rs 4 appels de correction, cpp 3 (2 prévus) ; G4 : dépassement des deux ; interruptions de quota API sur P1, G1, G2, P2, P3 (jetons et durée = appel de reprise seulement) ; défauts des passes de correction G3 non comptés ; classement de sévérité harmonisé a posteriori par l'orchestrateur (G1, P2). Effet sur l'indice : voir § 4.2.

---

## 6. Biais et limites de la comparaison agents (récapitulatif)

| Biais | Direction probable | Chiffré ? |
|---|---|---|
| Jetons et durée G3 manquants (rs, cpp) ; P3-cpp absent des totaux d'appels et de jetons | Totaux cpp sous-estimés plus que rs (P3-cpp en plus) : favorise cpp dans IA | Oui : IA passe de 0,857 à 0,903 en imputant P3-cpp ; 0,909 en excluant P3 et G3 |
| Défauts de P3-rs non relevés ; défauts des passes de correction G3 non décomptés (rs : 4 appels, cpp : 3 appels dont une passe refusée) | Probablement sous-estime rs (plus de passes) : favorise rs | Non : hypothèse « rs + 1 ou + 2 majeurs » testée (0,841 ; 0,827) |
| Builds : CSV partiellement exclu des échecs causés par un autre lot ; les journaux donnent rs 90 / cpp 95 | Défavorise cpp si on suit le CSV | Oui : 0,887 |
| Alertes de la revue de l'autre variante transmises en G3 (les deux) | Réduit les différences en G3 ; sens net non déterminable | Non |
| G3-cpp restauré d'un stash | Réduit les builds / jetons mesurés de G3-cpp | Non |
| Interruptions de quota API (P1, P2, P3, G1, G2, G4) | Jetons et durée sous-estimés dans les deux variantes, non symétriquement | Non |
| Correction cpp `41985d9` signée Opus (§ 5 point 6) | Favorise cpp si c'est une intervention hors agent | Non (7 lignes) |
| Sévérités harmonisées par l'orchestrateur a posteriori | Neutre en principe | Non |
| Les fautes de Q2 de cpp classées « mineur » | Favorise cpp (IA ne compte que bloquants + majeurs + plantages) | Oui : « cpp + 1 majeur » 0,876 |

Biais hors critère agents : la comparaison de performance compare deux implémentations de rendu non équivalentes (G3) ; une partie de l'écart de C7 mesure l'implémentation, pas la plateforme (§ 5 point 1).

---

## 7. Défauts et points ouverts pour l'owner

| # | Sujet | Gravité | État |
|---|---|---|---|
| D1 | Message de validation `VUID-VkBufferCreateInfo-None-09500` (usage de tampon à 0 sans `VkBufferUsageFlags2CreateInfo`) visible dans la fin de stderr des exécutions debug rs de Q2 (path, jitter, zfight, drawcalls, shots), alors que `run.json.validation` annonce 0 erreur et 0 avertissement avec la couche active. Soit le message est de sévérité « info » ou « verbose », soit le compteur ne le voit pas. Les fichiers stderr n'ont pas été conservés (`raw/`), donc non vérifiable sans relancer une exécution debug | À vérifier avant de s'appuyer sur CA-25 pour rs | Ouvert |
| D2 | Arrêt chien de garde rs (1 / 16 `drawcalls`) | ALERT | Ouvert, cause inconnue |
| D3 | `drawcalls` rs plafonné à 165 i/s malgré `immediate` | ALERT | Ouvert, non expliqué |
| D4 | CA-04 cpp absent du tableau Q2 (audit non fait en recette) ; contrôle ajouté ici, hors dépôt | Mineur | Comblé partiellement |
| D5 | Harnais : `measure_incremental` laisse des binaires « -dirty » | Mineur | Non corrigé (Q3 § 7) |
| D6 | CSV `agent-metrics.csv` divergent des journaux (P2-cpp, P3-rs, G2-cpp) et trous (CA-40) | Majeur pour C1 | Ouvert |
| D7 | Build incrémental rs 31,2 s (cible 15 s) | ALERT | Mesure ; cause non analysée |
| D8 | Test rs `frame_graph_renders_with_timestamps_and_no_validation_message` instable ; test rs `a_dead_physics_thread_reports_its_real_error` | Mineur | Consigné (`STATUS.md`) |
| D9 | Commit cpp `41985d9` : intervention probable de l'orchestrateur sur du code cpp, non notée dans « Interventions » | Équité | À confirmer |

---

## 8. Corrections et ajouts du harnais (lot Q4)

- **H1 (ajout)** `proto/tools/q4_compute.py` : script de calcul seul (aucune mesure, aucune application). Lit `q3.json`, `agent-metrics.csv`, `agent-log/`, appelle `indices.decide`, imprime les entrées, IA / IT / IP, les notes, les scores et les sensibilités citées dans ce rapport.
- **H2 (constat, non corrigé)** `harness/q4.py::run_q4` attend `<campagne>/campaign.json` et `<campagne>/q3-<variante>.json` ; Q3 produit `steps/*/q3-<variante>.json`, `steps/*/campaign.json` et `q3.json`. Le pilote ne peut donc pas tourner sur le dossier de Q3 tel quel. `q4_compute.py` le contourne ; une correction propre est un adaptateur de chargement (hors du périmètre demandé).
- **Tests du harnais** : voir ci-dessous.

Suite du harnais, relancée après l'ajout de `q4_compute.py` : `cd proto/tools && python -m unittest discover -s harness/tests -t .` → `Ran 131 tests in 141.278s` / `OK`. Aucun fichier de `harness/` n'a été modifié ; `q4_compute.py` n'a pas de test dédié (script de calcul qui réutilise des fonctions déjà testées ; son exécution reproduit 80 / 84, vérifiée à la main au § 3.4).

## Note de l'orchestrateur (2026-10-20, après le rapport)

- **Message `VUID-VkBufferCreateInfo-None-09500` en rs** : c'est la sonde de démarrage voulue
  (`proto/rs/crates/render/src/validation.rs`, `probe_received`) ; ses messages sont comptés puis retirés du décompte.
  La preuve de CA-25 rs n'est pas affaiblie.
- **Règle d'équité 3 : écart confirmé.** Le commit `41985d9` (test `gitCommit` et `cpu_frame_ms` cpp, 3 lignes) a été
  écrit par l'orchestrateur et non par l'agent propriétaire. Effet sur C1 : il manque à cpp un appel de correction et ses
  jetons ; les défauts sont mineurs et n'entrent pas dans `IA`. Le biais favorise légèrement cpp. Consigné dans
  `agent-metrics.csv` (colonne Interventions, lignes P3-cpp et G5-cpp).
