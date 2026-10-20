# ADR-0001 : Plateforme web et moteur de rendu Three.js, sous condition d'un prototype de performance

- Statut : Accepté (2026-10-11) ; remplacé par ADR-0010 (2026-10-20, décisions owner D22 et D36)
- Décideurs : owner (Hugo), orchestrateur, solution-architect

## Contexte
Le produit est un projet perso doublé d'une vitrine publique (site public, code privé, budget 0 €). Le rendu
visé est « type NASA Eyes » ; la physique est un N-corps réel. Cible matérielle : 60 fps en 1080p sur GPU
milieu de gamme (GTX 1660 / RTX 3050), 30 fps sur portable à iGPU récent. L'owner s'inquiète de la
performance (« en C++ ce serait pas mieux ? »).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| Web + Three.js (WebGL 2, WebGPU plus tard) | Diffusion par URL sans installation (vitrine) ; NASA Eyes web est bâti sur Three.js (moteur JPL « Pioneer », log depth, Float64) : preuve que le rendu visé est atteignable ; écosystème et docs abondants ; hébergement statique gratuit | Physique JS plus lente que du natif (écart **NON VÉRIFIÉ** pour notre charge) ; reverse-Z non porté sur le WebGPURenderer ; tests visuels sensibles au GPU | https://eyes.nasa.gov/apps/solar-system/ (bundle inspecté 2026-10-11) ; https://threejs.org/docs/ ; https://discourse.threejs.org/t/does-three-js-webgpu-support-reverse-z-buffer/87687 |
| Web + Babylon.js | Moteur plus intégré ; mode « large world » (floating origin, matrices haute précision) | Mode large world expérimental ; pas de référence astronomique équivalente à Eyes | https://doc.babylonjs.com/ (Babylon 9.0, constaté 2026-10-11) |
| Natif C++ (ou Unreal / Godot) | Performance CPU maximale, double précision native | Installation requise, contraire à la vitrine web ; distribution multi-OS ; coût de développement plus élevé | — |

## Décision
Plateforme web avec Three.js, **conditionnée** à un prototype de performance go/no-go qui est la première
tâche de développement : ≈ 300 corps massifs + 10⁴ particules + une atmosphère, 60 fps en 1080p sur la
machine de référence, physique ≥ 1 an simulé par seconde.

- En cas d'échec côté physique : noyau physique réécrit en C++ ou Rust compilé en WASM, derrière la même
  interface `Integrator` (ADR-0002) ; le rendu web est conservé.
- En cas d'échec côté rendu, ou si le WASM ne suffit pas : réexamen du natif par un nouvel ADR.

La crainte de l'owner est prise au sérieux mais tranchée par une mesure plutôt que par principe : le goulot
probable est la physique, isolable et portable en WASM sans toucher au rendu.

## Conséquences
- Plus facile : diffusion, itération rapide, réutilisation de l'approche éprouvée par Eyes.
- Plus difficile : budget CPU serré dans le navigateur ; précision du GPU en float32 (traité par ADR-0003).
- Risque : le prototype échoue. Suivi : mesures consignées (fps, ms/frame, années simulées/s) avec
  configuration matérielle, avant tout développement de fonctionnalité.
