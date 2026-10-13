/**
 * CA-10, CA-11, CA-12 (spec 001 5.2): two-body Kepler checks against the analytic solution, through the I2 API
 * (`Simulation.create`) for the three test-particle options (A, B, C) and for a massive negligible-mass probe
 * (IAS15 massive path). Thresholds: TOL-16, TOL-17, TOL-18 (docs/physics/tolerances.md).
 *
 * D21 (spec 001 section 11.2): in modes B and C the probe MUST go through the decoupled test-particle path (blocks of
 * natural steps, negative steps for CA-12); checked with the particle counters: sub-steps > 0, force evaluations > 0 and
 * at least duration / dt_max (32 d, masses-tests-pas-decouples.md 2.4) sub-steps, since no sub-step can exceed dt_max.
 * The massive probe variant must NOT use it (0 particle sub-steps). Mode A has no propagator (0 and 0).
 * LIMIT: the I2 API only advances forward, so the "there and back" leg of CA-12 is run, as before, forward in time from
 * the velocity-reversed state; true negative steps of the particle path are not reachable through `Simulation` (open question).
 * Reference: tests/physics/helpers/kepler.ts (textbook Kepler equation, |dE| < 1e-15), independent of the simulator.
 * Two comparisons per check:
 *   (exact)  `frame()` = exact integration state at the actual time t_int >= target (steps are never shortened)
 *            versus the analytic state AT t_int;
 *   (dense)  `frame(target)` = dense-output state at the exact target time, as served to the renderer, versus
 *            the analytic state at the target (CA-10/11: r(NP) vs r(0), literally the spec wording).
 * Orbit: a = 1 au, Sun = DE440 GM at rest at the origin, plane Rz(0.7)Rx(0.3)Rz(0.4); e = 0.9 starts at periapsis
 * and at apoapsis (the periapsis start is the stiffest for step control).
 * CA-12 reverses by negating the velocities of the EXACT state at the actual end time t_int (new scene, epoch = t_int)
 * and runs the same duration back (the API only advances forward and `advanceTo` overshoots); the return state is
 * read by dense output at the exact time t_int + (t_int - t0). Only that last read depends on the dense output.
 */
import { describe, expect, it } from "vitest";
import type { ParticleMode, SceneDescription } from "../../src/contracts/index.ts";
import { AU_M } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import type { SimulationFrame } from "../../src/sim-core/simulation/simulation.ts";
import { distance3, keplerState, orbitalPeriodS } from "./helpers/kepler.ts";
import type { KeplerOrbit } from "./helpers/kepler.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { KEPLER_ROTATION, keplerScene } from "./helpers/scene.ts";
import { TOL_16_KEPLER_CIRCULAR, TOL_17_KEPLER_ECCENTRIC, TOL_18_REVERSIBILITY } from "./helpers/tolerances.ts";

const A_M = AU_M;
const TIMEOUT_MS = 600_000;

interface Variant {
  readonly label: string;
  readonly kind: "particle" | "massive";
  readonly mode: ParticleMode;
  readonly k?: number;
}

const VARIANTS: readonly Variant[] = [
  { label: "massive probe (IAS15)", kind: "massive", mode: "B" },
  { label: "particle mode A", kind: "particle", mode: "A" },
  { label: "particle mode B", kind: "particle", mode: "B" },
  { label: "particle mode C k=2", kind: "particle", mode: "C", k: 2 },
];

/** Position of the probe relative to the Sun in a frame. */
function probeRelative(frame: SimulationFrame, kind: Variant["kind"]): number[] {
  if (kind === "particle") return Array.from(frame.particlePositionM.subarray(0, 3));
  const p = frame.massivePositionM;
  return [p[3]! - p[0]!, p[4]! - p[1]!, p[5]! - p[2]!];
}

function probeVelocityRelative(frame: SimulationFrame, kind: Variant["kind"]): number[] {
  if (kind === "particle") return Array.from(frame.particleVelocityMPerS.subarray(0, 3));
  const v = frame.massiveVelocityMPerS;
  return [v[3]! - v[0]!, v[4]! - v[1]!, v[5]! - v[2]!];
}

function make(v: Variant, scene: SceneDescription): Simulation {
  return Simulation.create(scene, { mode: v.mode, ...(v.k !== undefined ? { k: v.k } : {}), pn: false });
}

/** Decoupled schema maximum sub-step, 32 d (masses-tests-pas-decouples.md 2.4). */
const DT_MAX_S = 32 * 86400;

/** The probe went through the path its variant is supposed to use (see the header). */
function expectProbePath(sim: Simulation, v: Variant, durationS: number): void {
  const c = { substeps: sim.particleStepCount, forceEvals: sim.particleForceEvalCount };
  if (v.kind === "particle" && v.mode !== "A") {
    expect(c.substeps, `${v.label}: decoupled particle sub-steps`).toBeGreaterThanOrEqual(Math.floor(durationS / DT_MAX_S));
    expect(c.forceEvals, `${v.label}: particle force evaluations`).toBeGreaterThan(0);
  } else {
    expect(c.substeps, `${v.label}: no particle sub-step expected`).toBe(0);
    expect(c.forceEvals, `${v.label}: no particle force evaluation expected`).toBe(0);
  }
}

function orbitOf(mu: number, e: number, m0: number): KeplerOrbit {
  return { mu, a: A_M, e, meanAnomalyAtEpochRad: m0, rotation: KEPLER_ROTATION };
}

/** |r_sim - r_kepler| / a for the exact state and for the dense-output state at the target. */
function errors(sim: Simulation, v: Variant, orbit: KeplerOrbit, epochS: number, targetS: number) {
  const exact = sim.frame();
  const tInt = sim.tTdbS;
  const refExact = keplerState(orbit, tInt - epochS).position;
  const dense = sim.frame(targetS);
  const refDense = keplerState(orbit, targetS - epochS).position;
  return {
    tIntS: tInt,
    exactOverA: distance3(probeRelative(exact, v.kind), refExact) / A_M,
    denseOverA: distance3(probeRelative(dense, v.kind), refDense) / A_M,
  };
}

describe.each(VARIANTS)("Kepler through I2: $label", (v) => {
  it("CA-10: e = 0, 1000 periods, |dr|/a <= TOL-16", () => {
    const { scene, mu, meanAnomalyAtEpochRad } = keplerScene({ variant: v.kind, aM: A_M, e: 0, startAt: "periapsis" });
    const sim = make(v, scene);
    const period = orbitalPeriodS(mu, A_M);
    const target = scene.epochTdbS + 1000 * period;
    sim.advanceTo(target);
    expectProbePath(sim, v, target - scene.epochTdbS);
    const err = errors(sim, v, orbitOf(mu, 0, meanAnomalyAtEpochRad), scene.epochTdbS, target);
    // Literal wording of CA-10: r(NP) vs r(0), from the dense output at the exact time NP x P.
    const rEnd = probeRelative(sim.frame(target), v.kind);
    const r0 = keplerState(orbitOf(mu, 0, meanAnomalyAtEpochRad), 0).position;
    const literal = distance3(rEnd, r0) / A_M;
    recordMeasurement(`CA-10_${v.label.replace(/\W+/g, "-")}`, {
      ca: "CA-10",
      check: "Kepler circular, 1000 periods",
      configuration: `${v.label}, a = 1 au, e = 0, pn off`,
      measured: { exactOverA: err.exactOverA, denseOverA: err.denseOverA, literalDrOverA: literal, stepCount: sim.stepCount },
      threshold: `TOL-16 = ${TOL_16_KEPLER_CIRCULAR}`,
      pass: Math.max(err.exactOverA, err.denseOverA, literal) <= TOL_16_KEPLER_CIRCULAR,
    });
    expect(err.exactOverA, "exact state vs analytic at t_int").toBeLessThanOrEqual(TOL_16_KEPLER_CIRCULAR);
    expect(err.denseOverA, "dense output at NP vs analytic").toBeLessThanOrEqual(TOL_16_KEPLER_CIRCULAR);
    expect(literal, "|r(NP) - r(0)| / a").toBeLessThanOrEqual(TOL_16_KEPLER_CIRCULAR);
  }, TIMEOUT_MS);

  describe.each([
    { startAt: "periapsis" as const },
    { startAt: "apoapsis" as const },
  ])("e = 0.9 from $startAt", ({ startAt }) => {
    it("CA-11: t = 10.37 P and 1000 periods, |dr|/a <= TOL-17", () => {
      const { scene, mu, meanAnomalyAtEpochRad } = keplerScene({ variant: v.kind, aM: A_M, e: 0.9, startAt });
      const sim = make(v, scene);
      const orbit = orbitOf(mu, 0.9, meanAnomalyAtEpochRad);
      const period = orbitalPeriodS(mu, A_M);
      const tMid = scene.epochTdbS + 10.37 * period;
      sim.advanceTo(tMid);
      const mid = errors(sim, v, orbit, scene.epochTdbS, tMid);
      const tEnd = scene.epochTdbS + 1000 * period;
      sim.advanceTo(tEnd);
      expectProbePath(sim, v, tEnd - scene.epochTdbS);
      const end = errors(sim, v, orbit, scene.epochTdbS, tEnd);
      const worst = Math.max(mid.exactOverA, mid.denseOverA, end.exactOverA, end.denseOverA);
      recordMeasurement(`CA-11_${v.label.replace(/\W+/g, "-")}_${startAt}`, {
        ca: "CA-11",
        check: "Kepler e = 0.9, t = 10.37 P and 1000 periods",
        configuration: `${v.label}, a = 1 au, e = 0.9, start ${startAt}, pn off`,
        measured: { atTenPointThirtySevenPeriods: mid, atThousandPeriods: end, stepCount: sim.stepCount },
        threshold: `TOL-17 = ${TOL_17_KEPLER_ECCENTRIC}`,
        pass: worst <= TOL_17_KEPLER_ECCENTRIC,
      });
      expect(mid.exactOverA, "t = 10.37 P, exact state").toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
      expect(mid.denseOverA, "t = 10.37 P, dense output").toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
      expect(end.exactOverA, "1000 P, exact state").toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
      expect(end.denseOverA, "1000 P, dense output").toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
    }, TIMEOUT_MS);
  });

  it("CA-12: e = 0.9, 10 periods there and back, |dr|/a <= TOL-18", () => {
    const { scene, mu, meanAnomalyAtEpochRad } = keplerScene({ variant: v.kind, aM: A_M, e: 0.9, startAt: "periapsis" });
    const period = orbitalPeriodS(mu, A_M);
    const tTarget = scene.epochTdbS + 10 * period;
    const forward = make(v, scene);
    forward.advanceTo(tTarget);
    expectProbePath(forward, v, tTarget - scene.epochTdbS);
    // Turning state = EXACT state at the actual integration time (no dense output); the return leg lasts exactly as long.
    const turn = forward.frame();
    const tTurn = forward.tTdbS;
    const duration = tTurn - scene.epochTdbS;

    // Reverse: same positions, negated velocities, epoch = turning time.
    const reversed: SceneDescription = {
      ...scene,
      epochTdbS: tTurn,
      bodies: scene.bodies.map((b, i) => ({
        ...b,
        positionM: [turn.massivePositionM[3 * i]!, turn.massivePositionM[3 * i + 1]!, turn.massivePositionM[3 * i + 2]!],
        velocityMPerS: [-turn.massiveVelocityMPerS[3 * i]!, -turn.massiveVelocityMPerS[3 * i + 1]!, -turn.massiveVelocityMPerS[3 * i + 2]!],
      })),
      particles:
        scene.particles.count === 0
          ? scene.particles
          : {
              ...scene.particles,
              positionM: Array.from(turn.particlePositionM),
              velocityMPerS: Array.from(turn.particleVelocityMPerS, (x) => -x),
            },
    };
    const back = make(v, reversed);
    const tBack = tTurn + duration;
    back.advanceTo(tBack);
    expectProbePath(back, v, tBack - tTurn);
    const home = back.frame(tBack);
    const r0 = keplerState(orbitOf(mu, 0.9, meanAnomalyAtEpochRad), 0).position;
    const rHome = probeRelative(home, v.kind);
    const dr = distance3(rHome, r0) / A_M;
    const vHome = probeVelocityRelative(home, v.kind);
    const v0 = keplerState(orbitOf(mu, 0.9, meanAnomalyAtEpochRad), 0).velocity;
    const dvOverV = Math.hypot(vHome[0]! + v0[0], vHome[1]! + v0[1], vHome[2]! + v0[2]) / Math.hypot(v0[0], v0[1], v0[2]);
    recordMeasurement(`CA-12_${v.label.replace(/\W+/g, "-")}`, {
      ca: "CA-12",
      check: "Reversibility e = 0.9, 10 periods there and back",
      configuration: `${v.label}, a = 1 au, e = 0.9, from periapsis, pn off`,
      measured: { drOverA: dr, velocityReturnRelativeError: dvOverV, forwardSteps: forward.stepCount, backSteps: back.stepCount },
      threshold: `TOL-18 = ${TOL_18_REVERSIBILITY}`,
      pass: dr <= TOL_18_REVERSIBILITY,
    });
    expect(dr, "|r - r0| / a after the round trip").toBeLessThanOrEqual(TOL_18_REVERSIBILITY);
  }, TIMEOUT_MS);
});
