/**
 * CA-19 (spec 001 section 11.2; masses-tests-pas-decouples.md sections 3 and 7, "Independance"): adding, modifying or
 * removing the test particle P1 does not change the trajectory of P2, bit for bit.
 *
 * The I2 API has no event API (events are out of scope), so "add / modify / remove" is expressed by scenes with
 * the same 14 bodies and the same P2 population:
 *   - reference : P1 (close encounter with the Earth, verified by the independent RK4 of helpers/encounter.ts), then P2;
 *   - removed   : P2 only (P1 absent);
 *   - modified  : P1' (another encounter, other target and geometry), then P2;
 *   - appended  : P2 then P1 (P1 appended last; also moves P2 to another index and, in C, possibly another shard).
 * P2 = 3 belt particles (seeded). Compared: the full state (position, velocity) of the P2 particles at 4 instants over
 * 1 year (exact bytes of `frame()`), and the 14 massive bodies (D3). Run in B and in C with k = 2 and 3.
 * A second family (P1 = belt particle, same time levels as P2) checks that shared per-level tables do not couple particles.
 */
import { describe, expect, it } from "vitest";
import type { ParticleMode, SceneParticles } from "../../src/contracts/index.ts";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { makeVerifiedEncounter } from "./helpers/encounter.ts";
import type { VerifiedEncounter } from "./helpers/encounter.ts";
import { r1BodiesFromFixture } from "./helpers/fixtures.ts";
import { hashMassive } from "./helpers/hash.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { generateParticles, PARTICLE_GM_M3_PER_S2, r1FixtureScene, T0_FIXTURE, T0_TDB_S } from "./helpers/scene.ts";

const TIMEOUT_MS = 900_000;
const bodies = r1BodiesFromFixture(T0_FIXTURE);
const CHECKPOINTS_YEARS = [0.25, 0.5, 0.75, 1] as const;
const P2_SEED = 19;
const P1_BELT_SEED = 1919;
const P1_BELT_MODIFIED_SEED = 1920;

const beltSpec = [{ count: 3, aMinAu: 2.3, aMaxAu: 3.2, eMax: 0.1, iMaxDeg: 5 }];
const p2 = generateParticles(bodies[0]!, beltSpec, P2_SEED);
const p1BeltSpec = [{ count: 1, aMinAu: 2.2, aMaxAu: 3.3, eMax: 0.2, iMaxDeg: 10 }];
const p1Belt = generateParticles(bodies[0]!, p1BeltSpec, P1_BELT_SEED);
const p1BeltModified = generateParticles(bodies[0]!, p1BeltSpec, P1_BELT_MODIFIED_SEED);

let encEarth: VerifiedEncounter | undefined;
let encMars: VerifiedEncounter | undefined;
function earthEncounter(): VerifiedEncounter {
  encEarth ??= makeVerifiedEncounter(bodies, { targetId: "earth", desiredPeriapsisAu: 0.003, relativeSpeedMPerS: 5000 }, 20);
  return encEarth;
}
function marsEncounter(): VerifiedEncounter {
  encMars ??= makeVerifiedEncounter(bodies, { targetId: "mars-system", desiredPeriapsisAu: 0.004, relativeSpeedMPerS: 3500 }, 1919);
  return encMars;
}

function fromEncounter(e: VerifiedEncounter): SceneParticles {
  return { count: 1, positionM: [...e.particle.positionM], velocityMPerS: [...e.particle.velocityMPerS], gmM3PerS2: [PARTICLE_GM_M3_PER_S2] };
}

function concat(parts: readonly SceneParticles[]): SceneParticles {
  return {
    count: parts.reduce((n, p) => n + p.count, 0),
    positionM: parts.flatMap((p) => [...p.positionM]),
    velocityMPerS: parts.flatMap((p) => [...p.velocityMPerS]),
    gmM3PerS2: parts.flatMap((p) => [...p.gmM3PerS2]),
  };
}

interface Trace {
  /** Bytes of [position, velocity] of the P2 particles at each checkpoint. */
  readonly p2States: Buffer[];
  readonly massiveHashes: string[];
}

/** Runs one scene; the P2 particles are the `p2.count` particles starting at index `p2Index`. */
function trace(mode: ParticleMode, k: number | undefined, particles: SceneParticles, p2Index: number): Trace {
  const sim = Simulation.create(r1FixtureScene(particles, "qa-ca19"), { mode, ...(k !== undefined ? { k } : {}) });
  const p2States: Buffer[] = [];
  const massiveHashes: string[] = [];
  for (const y of CHECKPOINTS_YEARS) {
    sim.advanceTo(T0_TDB_S + y * JULIAN_YEAR_S);
    const f = sim.frame();
    const a = 3 * p2Index;
    const b = a + 3 * p2.count;
    const pos = f.particlePositionM.slice(a, b);
    const vel = f.particleVelocityMPerS.slice(a, b);
    p2States.push(Buffer.concat([Buffer.from(pos.buffer), Buffer.from(vel.buffer)]));
    massiveHashes.push(hashMassive(f));
  }
  return { p2States, massiveHashes };
}

function sameBytes(x: Trace, y: Trace): boolean {
  return x.p2States.every((s, i) => Buffer.compare(s, y.p2States[i]!) === 0);
}

const CONFIGS = [
  { label: "B", mode: "B" as const, k: undefined },
  { label: "C k=2", mode: "C" as const, k: 2 },
  { label: "C k=3", mode: "C" as const, k: 3 },
];

describe.each(CONFIGS)("CA-19 independence of P2 from P1, option $label (1 yr)", ({ label, mode, k }) => {
  it("P2 is bit-identical with P1 (Earth encounter), without P1, with P1' (Mars encounter) and with P1 appended last", () => {
    const withP1 = trace(mode, k, concat([fromEncounter(earthEncounter()), p2]), 1);
    const without = trace(mode, k, p2, 0);
    const modified = trace(mode, k, concat([fromEncounter(marsEncounter()), p2]), 1);
    const appended = trace(mode, k, concat([p2, fromEncounter(earthEncounter())]), 0);
    const checks = {
      withVsWithout: sameBytes(withP1, without),
      withVsModified: sameBytes(withP1, modified),
      withVsAppendedLast: sameBytes(withP1, appended),
      massiveIdentical: [without, modified, appended].every((t) => t.massiveHashes.every((h, i) => h === withP1.massiveHashes[i])),
    };
    recordMeasurement(`CA-19_${mode}${k ?? ""}_encounter`, {
      ca: "CA-19",
      check: "Independence of P2 from P1 (add / modify / remove), P1 in a close encounter",
      configuration: `option ${label}, 14 bodies, 3 belt P2 (seed ${P2_SEED}), P1 = Earth encounter (periapsis ${earthEncounter().periapsisM} m), P1' = Mars encounter (periapsis ${marsEncounter().periapsisM} m), 1 yr, checkpoints ${CHECKPOINTS_YEARS.join("/")} yr`,
      measured: checks,
      threshold: "bit-identical",
      pass: Object.values(checks).every(Boolean),
    });
    expect(checks.withVsWithout, "P2 with P1 vs without P1").toBe(true);
    expect(checks.withVsModified, "P2 with P1 vs with modified P1'").toBe(true);
    expect(checks.withVsAppendedLast, "P2 with P1 first vs P1 appended last").toBe(true);
    expect(checks.massiveIdentical, "14 massive bodies identical (D3)").toBe(true);
  }, TIMEOUT_MS);

  it("P2 is unchanged when P1 is a belt particle of the same time levels, then modified", () => {
    const withP1 = trace(mode, k, concat([p1Belt, p2]), 1);
    const without = trace(mode, k, p2, 0);
    const modified = trace(mode, k, concat([p1BeltModified, p2]), 1);
    const checks = { withVsWithout: sameBytes(withP1, without), withVsModified: sameBytes(withP1, modified) };
    recordMeasurement(`CA-19_${mode}${k ?? ""}_belt`, {
      ca: "CA-19",
      check: "Independence of P2 from P1 (add / modify / remove), P1 a belt particle",
      configuration: `option ${label}, 14 bodies, 3 belt P2 (seed ${P2_SEED}), P1 belt seeds ${P1_BELT_SEED} / ${P1_BELT_MODIFIED_SEED}, 1 yr`,
      measured: checks,
      threshold: "bit-identical",
      pass: Object.values(checks).every(Boolean),
    });
    expect(checks.withVsWithout, "P2 with P1 vs without P1").toBe(true);
    expect(checks.withVsModified, "P2 with P1 vs with modified P1").toBe(true);
  }, TIMEOUT_MS);
});
