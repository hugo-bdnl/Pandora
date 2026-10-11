/**
 * Scene builders for the physics gate. Everything is derived from the Horizons fixtures
 * (tests/fixtures/horizons) and from test-side seeded generators; nothing is produced by the simulator.
 */
import type { SceneBody, SceneDescription, SceneParticles } from "../../../src/contracts/index.ts";
import { SCENE_FORMAT_VERSION } from "../../../src/contracts/index.ts";
import { AU_M, GM_SUN_M3_PER_S2 } from "../../../src/sim-core/constants/constants.ts";
import { loadHorizonsFixture, loadOfficialScene, r1BodiesFromFixture } from "./fixtures.ts";
import { keplerState, rotationFromAngles } from "./kepler.ts";

export const T0_FIXTURE = loadHorizonsFixture("t0-2026-01-01.json");
/** T0 of spec 001: 2026-01-01 00:00 TDB, s since J2000 TDB (JD 2461041.5). */
export const T0_TDB_S = T0_FIXTURE.header.tdbSecondsSinceJ2000;
/** Seed of the test-side particle generator (recorded in the generated scene). */
export const TEST_SCENE_SEED = 20261001;

/** Reproducible PRNG (mulberry32). */
export function makeRng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export interface ParticleSpec {
  readonly count: number;
  readonly aMinAu: number;
  readonly aMaxAu: number;
  readonly eMax: number;
  readonly iMaxDeg: number;
}

/** GM given to every test particle: tiny, used only for impacts (contracts/scene.ts). */
export const PARTICLE_GM_M3_PER_S2 = 1;

/** Heliocentric Keplerian particles around the Sun body, barycentric state. */
export function generateParticles(sun: SceneBody, specs: readonly ParticleSpec[], seed: number): SceneParticles {
  const rng = makeRng(seed);
  const pos: number[] = [];
  const vel: number[] = [];
  const gm: number[] = [];
  for (const spec of specs) {
    for (let k = 0; k < spec.count; k++) {
      const a = (spec.aMinAu + (spec.aMaxAu - spec.aMinAu) * rng()) * AU_M;
      const e = spec.eMax * rng();
      const inc = ((spec.iMaxDeg * Math.PI) / 180) * rng();
      const raan = 2 * Math.PI * rng();
      const argPeri = 2 * Math.PI * rng();
      const meanAnomaly = 2 * Math.PI * rng();
      const s = keplerState(
        { mu: GM_SUN_M3_PER_S2, a, e, meanAnomalyAtEpochRad: meanAnomaly, rotation: rotationFromAngles(raan, inc, argPeri) },
        0,
      );
      pos.push(sun.positionM[0] + s.position[0], sun.positionM[1] + s.position[1], sun.positionM[2] + s.position[2]);
      vel.push(sun.velocityMPerS[0] + s.velocity[0], sun.velocityMPerS[1] + s.velocity[1], sun.velocityMPerS[2] + s.velocity[2]);
      gm.push(PARTICLE_GM_M3_PER_S2);
    }
  }
  return { count: gm.length, positionM: pos, velocityMPerS: vel, gmM3PerS2: gm };
}

/** R1 particle population of spec 001 section 4: 8000 main belt + 2000 Kuiper belt. */
export const R1_PARTICLE_SPECS: readonly ParticleSpec[] = [
  { count: 8000, aMinAu: 2.1, aMaxAu: 3.3, eMax: 0.2, iMaxDeg: 15 },
  { count: 2000, aMinAu: 30, aMaxAu: 50, eMax: 0.1, iMaxDeg: 10 },
];

export const NO_PARTICLES: SceneParticles = { count: 0, positionM: [], velocityMPerS: [], gmM3PerS2: [] };

/** 14 R1 bodies at T0 from the Horizons fixture + the given particles. */
export function r1FixtureScene(particles: SceneParticles = NO_PARTICLES, name = "qa-r1-fixture"): SceneDescription {
  return {
    formatVersion: SCENE_FORMAT_VERSION,
    name,
    epochTdbS: T0_TDB_S,
    seed: TEST_SCENE_SEED,
    primaryIndex: 0,
    bodies: r1BodiesFromFixture(T0_FIXTURE),
    particles,
  };
}

export interface ResolvedScene {
  readonly scene: SceneDescription;
  readonly source: "official public/data/perf/scene-r1.json" | "test-generated (fixture + seeded particles)";
}

/**
 * Scene `r1` for the determinism checks (CA-15, CA-16, CA-22): the official file of tools/perf-scene when
 * it exists (so that the gate exercises what is shipped), otherwise 14 fixture bodies + 10^4 test-side particles.
 */
export function resolveR1Scene(): ResolvedScene {
  const official = loadOfficialScene("r1");
  if (official !== null) return { scene: official, source: "official public/data/perf/scene-r1.json" };
  const bodies = r1BodiesFromFixture(T0_FIXTURE);
  return {
    scene: r1FixtureScene(generateParticles(bodies[0]!, R1_PARTICLE_SPECS, TEST_SCENE_SEED)),
    source: "test-generated (fixture + seeded particles)",
  };
}

export interface KeplerScenario {
  readonly variant: "particle" | "massive";
  readonly aM: number;
  readonly e: number;
  readonly startAt: "periapsis" | "apoapsis";
}

/** Probe GM in the "massive" variant: a real massive body of negligible mass (mass ratio ~7e-21). */
export const MASSIVE_PROBE_GM_M3_PER_S2 = 1;

/** Fixed, non axis-aligned orbital plane for the Kepler checks. */
export const KEPLER_ROTATION = rotationFromAngles(0.7, 0.3, 0.4);

/** Sun at rest at the origin + one probe (test particle or negligible-mass massive body). */
export function keplerScene(s: KeplerScenario): { scene: SceneDescription; mu: number; meanAnomalyAtEpochRad: number } {
  const probeGm = s.variant === "massive" ? MASSIVE_PROBE_GM_M3_PER_S2 : 0;
  const mu = GM_SUN_M3_PER_S2 + probeGm;
  const meanAnomalyAtEpochRad = s.startAt === "periapsis" ? 0 : Math.PI;
  const st = keplerState({ mu, a: s.aM, e: s.e, meanAnomalyAtEpochRad, rotation: KEPLER_ROTATION }, 0);
  const sun: SceneBody = { id: "sun", name: "Sun", gmM3PerS2: GM_SUN_M3_PER_S2, radiusM: 6.957e8, positionM: [0, 0, 0], velocityMPerS: [0, 0, 0] };
  const base = { formatVersion: SCENE_FORMAT_VERSION, name: `kepler-${s.variant}`, epochTdbS: T0_TDB_S, seed: 0, primaryIndex: -1 } as const;
  if (s.variant === "massive") {
    const probe: SceneBody = { id: "probe", name: "probe", gmM3PerS2: MASSIVE_PROBE_GM_M3_PER_S2, radiusM: 1, positionM: st.position, velocityMPerS: st.velocity };
    return { scene: { ...base, bodies: [sun, probe], particles: NO_PARTICLES }, mu, meanAnomalyAtEpochRad };
  }
  const particles: SceneParticles = { count: 1, positionM: [...st.position], velocityMPerS: [...st.velocity], gmM3PerS2: [PARTICLE_GM_M3_PER_S2] };
  return { scene: { ...base, bodies: [sun], particles }, mu, meanAnomalyAtEpochRad };
}
