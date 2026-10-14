/**
 * Référence d'états TS (spec 002 § 2.2, lot S1).
 *
 *   node proto/tools/ts-ref/gen-reference.ts --ts-root=<worktree> --scene=<scène massive> --years=100 \
 *        --out=<fichier> [--eps=1e-9] [--pn=on]
 *
 * Intégrateur : Ias15Integrator du TS (noyau `force-kernel.ts`, 1 fil), pas naturels uniquement
 * (`step()`, jamais `stepTo`) : la suite de pas est celle de l'intégration libre. L'état à chaque
 * année julienne k (t0 + k * 365,25 j) est la sortie dense du pas qui contient cet instant (R&S 2015
 * éq. 6-7), sans couper de pas. Une variante qui coupe ses pas aux instants d'échantillonnage
 * (`step_to`) s'écarte de cette référence au niveau de l'erreur de troncature.
 */
import { writeFileSync } from "node:fs";
import { arg, loadCore, loadScene, makeIntegrator, stateSha256 } from "./ts-ref-lib.ts";

const tsRoot = arg("ts-root");
const scenePath = arg("scene");
const years = Number(arg("years"));
const eps = Number(arg("eps", "1e-9"));
const pn = arg("pn", "on") === "on";
const out = arg("out");

const core = await loadCore(tsRoot);
const scene = loadScene(scenePath);
const n = scene.bodies.length;
const integ = makeIntegrator(core, scene, eps, pn);
const gm = integ.state().gmM3PerS2;
const pos = new Float64Array(3 * n);
const vel = new Float64Array(3 * n);

interface Sample {
  year: number;
  tTdbS: number;
  stepsSoFar: number;
  stateSha256: string;
  bodies: { id: string; positionM: number[]; velocityMPerS: number[] }[];
}
const samples: Sample[] = [];
function capture(year: number, t: number, stepsSoFar: number): void {
  integ.denseOutputInto(t, pos, vel);
  samples.push({
    year,
    tTdbS: t,
    stepsSoFar,
    stateSha256: stateSha256(t, pos, vel, gm),
    bodies: scene.bodies.map((b, i) => ({
      id: b.id,
      positionM: [pos[3 * i]!, pos[3 * i + 1]!, pos[3 * i + 2]!],
      velocityMPerS: [vel[3 * i]!, vel[3 * i + 1]!, vel[3 * i + 2]!],
    })),
  });
}

// k = 0 : état initial (pas de sortie dense avant le premier pas) = la scène elle-même
{
  const p0 = new Float64Array(3 * n);
  const v0 = new Float64Array(3 * n);
  scene.bodies.forEach((b, i) => {
    p0.set(b.positionM, 3 * i);
    v0.set(b.velocityMPerS, 3 * i);
  });
  samples.push({
    year: 0,
    tTdbS: scene.epochTdbS,
    stepsSoFar: 0,
    stateSha256: stateSha256(scene.epochTdbS, p0, v0, gm),
    bodies: scene.bodies.map((b) => ({ id: b.id, positionM: [...b.positionM], velocityMPerS: [...b.velocityMPerS] })),
  });
}

const stepsAtYear: number[] = [0];
const wall0 = performance.now();
let lastEnd = scene.epochTdbS;
for (let k = 1; k <= years; k++) {
  const target = scene.epochTdbS + k * core.JULIAN_YEAR_S;
  while (lastEnd < target) lastEnd = integ.step().tEndTdbS;
  capture(k, target, integ.acceptedStepCount);
  stepsAtYear.push(integ.acceptedStepCount);
}
const wallS = (performance.now() - wall0) / 1000;
const steps = integ.acceptedStepCount;
const stepsPerYear = stepsAtYear.slice(1).map((s, i) => s - stepsAtYear[i]!);

const doc = {
  schema: "pandora-state/1",
  variant: "ts",
  note: "Référence TS : pas naturels, états annuels par sortie dense (voir gen-reference.ts). Ne jamais régénérer depuis rs/cpp.",
  tsRoot: "worktree de feat/perf-prototype",
  scene: scene.name,
  eps,
  pn: pn ? "on" : "off",
  kernel: "force-kernel.ts (Newton + 1PN solaire), 1 fil",
  years,
  wallSInformative: Number(wallS.toFixed(2)),
  stepCount: steps,
  stepsPerYearMean: Number((steps / years).toFixed(3)),
  stepsPerYearMin: Math.min(...stepsPerYear),
  stepsPerYearMax: Math.max(...stepsPerYear),
  meanIterations: integ.iterationCount / steps,
  iterationCount: integ.iterationCount,
  rejectionCount: integ.rejectionCount,
  forceEvalCount: integ.forceEvalCount,
  samples,
  final: samples[samples.length - 1],
};
writeFileSync(out, JSON.stringify(doc));
console.log(
  JSON.stringify({ out, scene: scene.name, years, stepCount: steps, stepsPerYear: doc.stepsPerYearMean, meanIterations: doc.meanIterations, rejections: doc.rejectionCount, wallS: Number(wallS.toFixed(2)) }),
);
