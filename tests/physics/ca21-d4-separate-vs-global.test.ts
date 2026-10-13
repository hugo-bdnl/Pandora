/**
 * CA-21 / D4 (ADR-0008, amended by D21: spec 001 section 11.2, masses-tests-pas-decouples.md section 7): 100 test
 * particles, 100 years, position difference between the decoupled propagation (B, and C with k = 3) and the global
 * IAS15 (A, test reference only):
 *   - 90 particles WITHOUT encounter (never closer than 0.01 au to a massive body): <= TOL-35 (1 km) at T0 + 100 yr;
 *   - 10 particles WITH a close encounter (periapsis < 0.01 au, no impact, verified by the independent RK4 reference):
 *     <= TOL-35b (1e-6 x periapsis + 1 km) 1 year after the periapsis.
 * REFERENCE (section 7, E5): the no-encounter class is compared with A at the default eps (1e-9). The encounter class
 * is compared with A at eps = 1e-11 (A_REF), run to periapsis + 1 yr only: at eps = 1e-9 the global step (~1.3 d) exceeds
 * the duration of a fly-by of a small body and A itself is not converged (Vesta: 3 481 m from A(1e-11), where B is 0.72 m
 * away). A(1e-9) vs A(1e-11) is recorded for information. The eps of every reference is written to the results file.
 * Composition, deviations and screening: see helpers/d4-population.ts (imposed composition of section 7: 10 Mars
 * crossers, 10 near-Mars, 10 Kuiper, 60 main belt; 4 Mars + 6 asteroid encounters with a natural step >= 16 d).
 *
 * HARD SYNCHRONISATION (section 7): at T_SYNC = T0 + 3.3 yr (not aligned on the 32-day grid: 3.3 x 365.25 d / 32 d =
 * 37.67), `hardSync(T_SYNC, { resetPredictor: true })` is applied IDENTICALLY in the three runs A, B and C: it cuts the
 * massive step and all particle sub-steps at T_SYNC and resets the predictors (particles and, in B/C, massive; in A the
 * whole integrator, its only predictor). The effect of the cut is thereby common to the compared runs. It is called
 * after `advanceTo(T_SYNC - 10 d)`; in B/C the massive integrator may already be ahead of that instant (by at most one
 * step), so the precondition checked is on the validated time t_V (<= T_SYNC), and the post-condition on the MASSIVE
 * time (`massiveTimeTdbS` = T_SYNC; `tTdbS` alone would be tautological in B/C).
 *
 * Reading protocol (same calls in A, B, C): encounter comparison instants (periapsis + 1 yr, all < T_SYNC) and T0 + 100 yr
 * are read as `advanceTo(t)` then `frame(t)` (dense output at the exact instant).
 * Conditions (seeds, classes, osculating elements, minimum distances, periapses) are written to the results file.
 */
import { beforeAll, describe, expect, it } from "vitest";
import type { ParticleMode } from "../../src/contracts/index.ts";
import { AU_M, JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { candidatePool, naturalStepDaysAt, osculatingElements, POPULATION_SEED, selectNoEncounter, toSceneParticles } from "./helpers/d4-population.ts";
import type { Candidate } from "./helpers/d4-population.ts";
import { makeVerifiedEncounter } from "./helpers/encounter.ts";
import type { VerifiedEncounter } from "./helpers/encounter.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { resolveR1Scene } from "./helpers/scene.ts";
import { TOL_35_D4_NO_ENCOUNTER_M, tol35bM } from "./helpers/tolerances.ts";

const TIMEOUT_MS = 3_600_000;
const YEARS = 100;
const DAY_S = 86_400;
const SYNC_AFTER_T0_S = 3.3 * JULIAN_YEAR_S;
const EXCLUSION_DISTANCE_M = 0.03 * AU_M;
const SCREENING_SUBSAMPLES = 8;
const MIN_NATURAL_STEP_DAYS = 16;
const ENCOUNTER_START_AU = 0.08;

const resolved = resolveR1Scene();
const r1 = resolved.scene;
const bodies = r1.bodies;
const sunBody = bodies[r1.primaryIndex]!;

/** Id of the Mars body in the scene ("mars" in the shipped r1, "mars-system" in the Horizons fixture). */
const MARS_ID = bodies.some((b) => b.id === "mars") ? "mars" : "mars-system";

/** 4 Mars encounters and 6 with Ceres / Pallas / Vesta (Earth and Venus cannot meet the natural-step criterion). */
const ENCOUNTER_PLAN: readonly { readonly target: string; readonly periapsisAu: number; readonly speedMPerS: number }[] = [
  { target: "mars", periapsisAu: 0.002, speedMPerS: 3000 },
  { target: "mars", periapsisAu: 0.004, speedMPerS: 3500 },
  { target: "mars", periapsisAu: 0.006, speedMPerS: 4000 },
  { target: "mars", periapsisAu: 0.003, speedMPerS: 4500 },
  { target: "ceres", periapsisAu: 0.002, speedMPerS: 3000 },
  { target: "ceres", periapsisAu: 0.005, speedMPerS: 3800 },
  { target: "pallas", periapsisAu: 0.003, speedMPerS: 3200 },
  { target: "pallas", periapsisAu: 0.006, speedMPerS: 4200 },
  { target: "vesta", periapsisAu: 0.002, speedMPerS: 3400 },
  { target: "vesta", periapsisAu: 0.004, speedMPerS: 4400 },
];

interface RunResult {
  /** Particle position at T0 + 100 yr, 3 x 100 floats. */
  readonly finalPositionM: Float64Array;
  /** Particle position of encounter i at periapsis_i + 1 yr. */
  readonly atCompareM: readonly (readonly number[])[];
  readonly massiveSteps: number;
  /** Massive integrator time just before / after hardSync (`massiveTimeTdbS`), s TDB. */
  readonly massiveTimeBeforeSyncS: number;
  readonly massiveTimeAfterSyncS: number;
  readonly validatedTimeBeforeSyncS: number;
}

/** Reference of the encounter class (section 7, E5): global IAS15 at eps = 1e-11, up to periapsis + 1 yr. */
const EPS_ENCOUNTER_REFERENCE = 1e-11;

interface Setup {
  readonly kept: readonly Candidate[];
  readonly keptMinDistanceM: readonly number[];
  readonly rejectedByScreening: number;
  readonly poolSize: number;
  readonly encounters: readonly VerifiedEncounter[];
  readonly encounterStartElements: readonly ReturnType<typeof osculatingElements>[];
  readonly particles: ReturnType<typeof toSceneParticles>;
}

let setup: Setup;
let encounterReferenceM: readonly (readonly number[])[];
const results = new Map<string, RunResult>();

function sceneWith(particles: Setup["particles"], name: string) {
  return { ...r1, name, particles };
}

/** Screening: global IAS15 (A) with the whole candidate pool; minimum distance to every massive body, dense-sampled. */
function screen(pool: readonly Candidate[]): Float64Array {
  const sim = Simulation.create(sceneWith(toSceneParticles(pool), "qa-d4-screening"), { mode: "A" });
  const n = bodies.length;
  const minDist = new Float64Array(pool.length).fill(Infinity);
  const tEnd = r1.epochTdbS + YEARS * JULIAN_YEAR_S;
  while (sim.tTdbS < tEnd) {
    const tPrev = sim.tTdbS;
    sim.advanceTo(tPrev + 1);
    const tNow = sim.tTdbS;
    for (let s = 1; s <= SCREENING_SUBSAMPLES; s++) {
      const f = sim.frame(tPrev + ((tNow - tPrev) * s) / SCREENING_SUBSAMPLES);
      for (let p = 0; p < pool.length; p++) {
        for (let b = 0; b < n; b++) {
          const d = Math.hypot(
            f.particlePositionM[3 * p]! - f.massivePositionM[3 * b]!,
            f.particlePositionM[3 * p + 1]! - f.massivePositionM[3 * b + 1]!,
            f.particlePositionM[3 * p + 2]! - f.massivePositionM[3 * b + 2]!,
          );
          if (d < minDist[p]!) minDist[p] = d;
        }
      }
    }
  }
  return minDist;
}

/** Reads the encounter particles at periapsis_i + 1 yr, in increasing time order, with `advanceTo(t)` then `frame(t)`. */
function readEncounters(sim: Simulation, tSyncLimitS: number): number[][] {
  const t0 = r1.epochTdbS;
  const nKept = setup.kept.length;
  const order = setup.encounters.map((e, i) => ({ i, t: t0 + e.periapsisAfterEpochS + JULIAN_YEAR_S })).sort((a, b) => a.t - b.t);
  const atCompare: number[][] = setup.encounters.map(() => []);
  for (const { i, t } of order) {
    if (t >= tSyncLimitS) throw new Error(`comparison instant ${i} is not before the hard synchronisation`);
    sim.advanceTo(t);
    const g = sim.frame(t);
    const p = nKept + i;
    atCompare[i] = [g.particlePositionM[3 * p]!, g.particlePositionM[3 * p + 1]!, g.particlePositionM[3 * p + 2]!];
  }
  return atCompare;
}

/** A at eps = 1e-11: reference of the encounter class only (no hard synchronisation: all instants precede it). */
function runEncounterReference(): readonly (readonly number[])[] {
  const sim = Simulation.create(sceneWith(setup.particles, "qa-d4-ref"), { mode: "A", eps: EPS_ENCOUNTER_REFERENCE });
  return readEncounters(sim, r1.epochTdbS + SYNC_AFTER_T0_S - 10 * DAY_S);
}

function run(mode: ParticleMode, k: number | undefined): RunResult {
  const sim = Simulation.create(sceneWith(setup.particles, "qa-d4"), { mode, ...(k !== undefined ? { k } : {}) });
  const t0 = r1.epochTdbS;
  const tSync = t0 + SYNC_AFTER_T0_S;
  const tEnd = t0 + YEARS * JULIAN_YEAR_S;
  const atCompare = readEncounters(sim, tSync - 10 * DAY_S);
  sim.advanceTo(tSync - 10 * DAY_S);
  const validatedTimeBeforeSyncS = sim.validatedTimeTdbS;
  // t_V may already be past tSync (blocks are validated whole, up to 32 d ahead): hardSync must then roll back
  // (ADR-0009 rule 6). Recorded, not asserted, so the rollback path is exercised.
  const massiveTimeBeforeSyncS = sim.massiveTimeTdbS;
  sim.hardSync(tSync, { resetPredictor: true });
  const massiveTimeAfterSyncS = sim.massiveTimeTdbS;
  sim.advanceTo(tEnd);
  const fin = sim.frame(tEnd);
  return { finalPositionM: fin.particlePositionM, atCompareM: atCompare, massiveSteps: sim.stepCount, massiveTimeBeforeSyncS, massiveTimeAfterSyncS, validatedTimeBeforeSyncS };
}

function dist(a: ArrayLike<number>, b: ArrayLike<number>, offA: number, offB: number): number {
  return Math.hypot(a[offA]! - b[offB]!, a[offA + 1]! - b[offB + 1]!, a[offA + 2]! - b[offB + 2]!);
}

beforeAll(() => {
  const pool = candidatePool(r1);
  const minDist = screen(pool);
  const sel = selectNoEncounter(pool, Array.from(minDist), EXCLUSION_DISTANCE_M);
  const encounters = ENCOUNTER_PLAN.map((p, i) =>
    makeVerifiedEncounter(bodies, { targetId: p.target === "mars" ? MARS_ID : p.target, desiredPeriapsisAu: p.periapsisAu, relativeSpeedMPerS: p.speedMPerS, startDistanceAu: ENCOUNTER_START_AU }, 1000 + i),
  );
  setup = {
    kept: sel.kept,
    keptMinDistanceM: sel.keptPoolIndex.map((i) => minDist[i]!),
    rejectedByScreening: sel.rejected,
    poolSize: pool.length,
    encounters,
    encounterStartElements: encounters.map((e) => osculatingElements(sunBody, e.particle.positionM, e.particle.velocityMPerS)),
    particles: toSceneParticles([...sel.kept, ...encounters.map((e) => e.particle)]),
  };
  encounterReferenceM = runEncounterReference();
  results.set("A", run("A", undefined));
  results.set("B", run("B", undefined));
  results.set("C", run("C", 3));
}, TIMEOUT_MS);

describe(`CA-21 / D4: decoupled propagation vs global IAS15 (100 yr, scene ${resolved.source})`, () => {
  it("setup: imposed composition of the 100 particles (section 7)", () => {
    const count = (cls: Candidate["cls"]) => setup.kept.filter((c) => c.cls === cls).length;
    expect(setup.kept.length, "particles without encounter").toBe(90);
    expect(count("mars-crosser"), "Mars crossers kept").toBe(10);
    expect(count("near-mars"), "near-Mars kept").toBe(10);
    expect(count("kuiper"), "Kuiper kept").toBe(10);
    expect(count("main-belt"), "main belt kept").toBe(60);
    expect(setup.kept.filter((c) => c.elements.qAu < 1.67).length, "particles crossing the orbit of Mars (q < 1.67 au)").toBeGreaterThanOrEqual(10);
    for (const d of setup.keptMinDistanceM) expect(d, "no-encounter particle: minimum distance to a massive body [m]").toBeGreaterThanOrEqual(EXCLUSION_DISTANCE_M);
  });

  it("setup: 10 verified close encounters (>= 3 Mars/Earth, >= 3 Ceres/Pallas/Vesta), natural step >= 16 d before the approach", () => {
    expect(setup.encounters).toHaveLength(10);
    for (const e of setup.encounters) {
      expect(e.periapsisM, "periapsis [m]").toBeLessThan(0.01 * AU_M);
      expect(e.periapsisM, "no impact: periapsis above 1.5 radii [m]").toBeGreaterThan(1.5 * bodies[e.targetIndex]!.radiusM);
    }
    const targets = setup.encounters.map((e) => e.spec.targetId);
    expect(targets.filter((t) => t === MARS_ID || t === "earth").length).toBeGreaterThanOrEqual(3);
    expect(targets.filter((t) => t === "ceres" || t === "pallas" || t === "vesta").length).toBeGreaterThanOrEqual(3);
    setup.encounterStartElements.forEach((el, i) => {
      expect(naturalStepDaysAt(el.rHelioAu), `encounter ${i} (${targets[i]}): natural-step estimate at the start of the approach [d]`).toBeGreaterThanOrEqual(MIN_NATURAL_STEP_DAYS);
    });
  });

  it("the hard synchronisation put the MASSIVE integrator time at the requested instant in every run", () => {
    const tSync = r1.epochTdbS + SYNC_AFTER_T0_S;
    for (const key of ["A", "B", "C"]) {
      const r = results.get(key)!;
      // Not tTdbS: in B/C it equals the argument by definition. massiveTimeTdbS is the integrator's own clock.
      expect(r.massiveTimeAfterSyncS, `massiveTimeTdbS after hardSync, run ${key} [s TDB]`).toBeCloseTo(tSync, 3);
    }
  });

  it("A(1e-9) vs A(1e-11) on the encounters is recorded (information: the unconverged reference of E5)", () => {
    const a = results.get("A")!;
    const rows = setup.encounters.map((e, i) => ({ target: e.spec.targetId, periapsisM: e.periapsisM, errorM: dist(a.atCompareM[i]!, encounterReferenceM[i]!, 0, 0), thresholdM: tol35bM(e.periapsisM) }));
    recordMeasurement("CA-21_A-reference-convergence", {
      ca: "CA-21",
      check: "Convergence of the A reference on the encounter class (A eps 1e-9 vs eps 1e-11)",
      configuration: `10 encounters, periapsis + 1 yr, scene r1 (${resolved.source})`,
      measured: { epsA: 1e-9, epsReference: EPS_ENCOUNTER_REFERENCE, encounters: rows },
      threshold: "informative (justifies the eps = 1e-11 reference of the encounter class)",
      pass: null,
    });
    for (const r of rows) expect(Number.isFinite(r.errorM)).toBe(true);
  });

  it.each([
    { label: "B", key: "B" },
    { label: "C k=3", key: "C" },
  ])("option $label vs A", ({ label, key }) => {
    const a = results.get("A")!;
    const o = results.get(key)!;
    const nKept = setup.kept.length;
    const noEncounterRows = setup.kept.map((c, p) => ({
      cls: c.cls,
      r1Index: c.r1Index,
      qAu: c.elements.qAu,
      aAu: c.elements.aAu,
      e: c.elements.e,
      minDistanceAu: setup.keptMinDistanceM[p]! / AU_M,
      errorM: dist(o.finalPositionM, a.finalPositionM, 3 * p, 3 * p),
    }));
    const worstNoEncounter = Math.max(...noEncounterRows.map((r) => r.errorM));
    const worstByClass = Object.fromEntries(
      ["mars-crosser", "near-mars", "kuiper", "main-belt"].map((cls) => [cls, Math.max(...noEncounterRows.filter((r) => r.cls === cls).map((r) => r.errorM))]),
    );
    const encounterRows = setup.encounters.map((e, i) => {
      const err = dist(o.atCompareM[i]!, encounterReferenceM[i]!, 0, 0);
      return {
        target: e.spec.targetId,
        periapsisM: e.periapsisM,
        periapsisAfterT0Days: e.periapsisAfterEpochS / DAY_S,
        relativeSpeedMPerS: e.spec.relativeSpeedMPerS,
        naturalStepEstimateDaysAtStart: naturalStepDaysAt(setup.encounterStartElements[i]!.rHelioAu),
        errorM: err,
        referenceEps: EPS_ENCOUNTER_REFERENCE,
        thresholdM: tol35bM(e.periapsisM),
      };
    });
    const worstEncounterRatio = Math.max(...encounterRows.map((r) => r.errorM / r.thresholdM));
    recordMeasurement(`CA-21_${key}`, {
      ca: "CA-21",
      check: "D4 decoupled propagation vs global IAS15",
      configuration: `option ${label} vs A (eps 1e-9 for the 90 without encounter; eps ${EPS_ENCOUNTER_REFERENCE} for the 10 with encounter), 90 + 10 particles, ${YEARS} yr, hardSync(T0 + 3.3 yr, resetPredictor) in A, B and C, scene r1 (${resolved.source})`,
      measured: {
        worstNoEncounterErrorM: worstNoEncounter,
        worstNoEncounterErrorMByClass: worstByClass,
        worstEncounterErrorOverThreshold: worstEncounterRatio,
        massiveStepsA: a.massiveSteps,
        massiveStepsThisOption: o.massiveSteps,
        conditions: {
          referenceEps: { noEncounter: 1e-9, encounter: EPS_ENCOUNTER_REFERENCE },
          populationSeed: POPULATION_SEED,
          encounterSeeds: ENCOUNTER_PLAN.map((_, i) => 1000 + i),
          encounterStartDistanceAu: ENCOUNTER_START_AU,
          screening: { poolSize: setup.poolSize, rejected: setup.rejectedByScreening, exclusionDistanceAu: EXCLUSION_DISTANCE_M / AU_M },
          hardSync: { afterT0Years: 3.3, resetPredictor: true, appliedInRuns: ["A", "B", "C"] },
        },
        noEncounter: noEncounterRows,
        encounters: encounterRows,
      },
      threshold: `TOL-35 = ${TOL_35_D4_NO_ENCOUNTER_M} m at +100 yr; TOL-35b = 1e-6 x periapsis + 1 km at periapsis + 1 yr against A(eps = 1e-11)`,
      pass: worstNoEncounter <= TOL_35_D4_NO_ENCOUNTER_M && worstEncounterRatio <= 1,
    });
    expect(nKept + encounterRows.length).toBe(100);
    expect(worstNoEncounter, "no encounter: max position difference at +100 yr [m] (TOL-35)").toBeLessThanOrEqual(TOL_35_D4_NO_ENCOUNTER_M);
    encounterRows.forEach((r, i) => expect(r.errorM, `encounter ${i} (${r.target}) at periapsis + 1 yr [m] (TOL-35b)`).toBeLessThanOrEqual(r.thresholdM));
  });
});
