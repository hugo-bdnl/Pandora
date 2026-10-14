/**
 * Débit TS massif seul (spec 002 § 2.2 et § 7.1, lot S1 ; re-mesuré le même jour au lot Q3).
 *
 *   node proto/tools/ts-ref/measure-throughput.ts --ts-root=<worktree> --scene-dir=proto/shared/data/scenes \
 *        --out=<fichier> [--years=10] [--reps=5] [--eps=1e-9] [--note="..."]
 *
 * Mesure : Ias15Integrator direct (pas de Worker, pas de particules, pas de rendu), 1 fil, 1PN actif,
 * `step()` jusqu'à ce que t >= t0 + years. Chronomètre `performance.now()` autour de la seule boucle
 * d'intégration (chargement exclu). Une exécution de chauffe (1 an, non retenue) précède les répétitions
 * (JIT V8). Chaque répétition repart d'un intégrateur neuf. Débit = années simulées réellement
 * atteintes / durée ; médiane des répétitions. r1 et bench sont alternés par répétition.
 */
import { writeFileSync } from "node:fs";
import path from "node:path";
import { arg, loadCore, loadScene, machineConditions, makeIntegrator, median } from "./ts-ref-lib.ts";

const tsRoot = arg("ts-root");
const sceneDir = arg("scene-dir");
const out = arg("out");
const years = Number(arg("years", "10"));
const reps = Number(arg("reps", "5"));
const eps = Number(arg("eps", "1e-9"));
const note = arg("note", "");

const core = await loadCore(tsRoot);
const scenes = { r1: loadScene(path.join(sceneDir, "r1-massive.json")), bench: loadScene(path.join(sceneDir, "bench-massive.json")) };

function run(name: "r1" | "bench", spanYears: number): { yearsSimulated: number; wallS: number; steps: number; meanIterations: number } {
  const scene = scenes[name];
  const integ = makeIntegrator(core, scene, eps, true);
  const target = scene.epochTdbS + spanYears * core.JULIAN_YEAR_S;
  const t0 = performance.now();
  while (integ.timeTdbS < target) integ.step();
  const wallS = (performance.now() - t0) / 1000;
  return {
    yearsSimulated: (integ.timeTdbS - scene.epochTdbS) / core.JULIAN_YEAR_S,
    wallS,
    steps: integ.acceptedStepCount,
    meanIterations: integ.iterationCount / integ.acceptedStepCount,
  };
}

const before = machineConditions();
const warmup = { r1: run("r1", 1), bench: run("bench", 0.1) };
const results: Record<string, { yearsPerS: number; wallS: number; steps: number; meanIterations: number; yearsSimulated: number }[]> = { r1: [], bench: [] };
for (let i = 0; i < reps; i++) {
  for (const name of ["r1", "bench"] as const) {
    const r = run(name, years);
    results[name]!.push({ yearsPerS: r.yearsSimulated / r.wallS, ...r });
    console.error(`rep ${i + 1}/${reps} ${name}: ${(r.yearsSimulated / r.wallS).toFixed(4)} an/s (${r.wallS.toFixed(2)} s)`);
  }
}
const after = machineConditions();

const summary = Object.fromEntries(
  (["r1", "bench"] as const).map((name) => {
    const rs = results[name]!;
    const ypS = rs.map((r) => r.yearsPerS);
    return [
      name,
      {
        bodies: scenes[name].bodies.length,
        yearsPerS_median: median(ypS),
        yearsPerS_min: Math.min(...ypS),
        yearsPerS_max: Math.max(...ypS),
        spreadPercent: Number((((Math.max(...ypS) - Math.min(...ypS)) / median(ypS)) * 100).toFixed(1)),
        stepsPerYear: rs[0]!.steps / rs[0]!.yearsSimulated,
        meanIterations: rs[0]!.meanIterations,
        repetitions: rs,
      },
    ];
  }),
);

const doc = {
  schema: "pandora-ts-throughput/1",
  measuredOn: new Date().toISOString().slice(0, 10),
  method: {
    description: "Ias15Integrator du TS appelé directement (hors Worker), massifs seuls, 1PN actif, eps 1e-9, noyau force-kernel.ts, 1 fil, step() jusqu'à t >= t0 + années ; chronomètre autour de la boucle seule",
    spanYearsNominal: years,
    repetitions: reps,
    statistic: "médiane des répétitions du débit (années simulées atteintes / s)",
    warmup: "1 exécution r1 de 1 an et 1 exécution bench de 0,1 an, non retenues",
    order: "r1 et bench alternés à chaque répétition",
    note,
  },
  tsCommit: "ab5f12b734546d9bd8ca6e3ecc0b8a59491c36e8",
  conditionsBefore: before,
  conditionsAfter: after,
  warmup,
  summary,
};
writeFileSync(out, JSON.stringify(doc, null, 2) + "\n");
console.log(JSON.stringify({ r1: summary.r1!.yearsPerS_median, bench: summary.bench!.yearsPerS_median }));
