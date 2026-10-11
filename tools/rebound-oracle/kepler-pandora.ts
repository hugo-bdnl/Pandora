// Kepler two-body check of Pandora IAS15 (massive Sun + probe of GM 1), same ICs as tests/physics/ca10-12-kepler.test.ts.
// Usage: node tools/rebound-oracle/kepler-pandora.ts <e> <M0 rad> <periods> [raan,inc,argp rad].
// Prints |dr|/a of the exact state at t_int (first step end >= target), at 10.37 P and at the end when periods > 20.
import { AU_M, GM_SUN_M3_PER_S2 } from "../../src/sim-core/constants/constants.ts";
import { Ias15Integrator } from "../../src/sim-core/integrators/ias15.ts";
import { keplerState, orbitalPeriodS, rotationFromAngles } from "../../tests/physics/helpers/kepler.ts";

const PROBE_GM = 1;
const T0_S = 8.2e8;

const [eArg, m0Arg, nArg, angArg] = process.argv.slice(2);
const e = Number(eArg);
const m0 = Number(m0Arg);
const periods = Number(nArg);
const ang = (angArg ?? "0.7,0.3,0.4").split(",").map(Number);
if (![e, m0, periods, ...ang].every(Number.isFinite) || ang.length !== 3 || e < 0 || e >= 1 || periods <= 0) {
  throw new RangeError("usage: kepler-pandora.ts <e in [0,1)> <M0 rad> <periods > 0> [raan,inc,argp]");
}

const mu = GM_SUN_M3_PER_S2 + PROBE_GM;
const orbit = { mu, a: AU_M, e, meanAnomalyAtEpochRad: m0, rotation: rotationFromAngles(ang[0]!, ang[1]!, ang[2]!) };
const s0 = keplerState(orbit, 0);
const integ = new Ias15Integrator({ pn: false });
integ.reset({
  tTdbS: T0_S,
  positionM: Float64Array.from([0, 0, 0, ...s0.position]),
  velocityMPerS: Float64Array.from([0, 0, 0, ...s0.velocity]),
  gmM3PerS2: Float64Array.from([GM_SUN_M3_PER_S2, PROBE_GM]),
  primaryIndex: -1,
});
const period = orbitalPeriodS(mu, AU_M);
const marks = periods > 20 ? [10.37, periods] : [periods];
const out: string[] = [];
for (const m of marks) {
  const target = T0_S + m * period;
  while (integ.timeTdbS < target) integ.step();
  const st = integ.state();
  const rel = [0, 1, 2].map((i) => st.positionM[3 + i]! - st.positionM[i]!);
  const ref = keplerState(orbit, st.tTdbS - T0_S).position;
  const err = Math.hypot(rel[0]! - ref[0], rel[1]! - ref[1], rel[2]! - ref[2]) / AU_M;
  out.push(`${m}P: ${err.toExponential(2)}`);
}
const itPerStep = (integ.iterationCount / integ.acceptedStepCount).toFixed(3);
console.log(process.argv.slice(2).join(" "), "|", out.join("  "), "| steps", integ.acceptedStepCount, "it/step", itPerStep);
