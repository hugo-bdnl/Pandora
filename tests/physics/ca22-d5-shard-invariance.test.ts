/**
 * CA-22 / D5 (ADR-0008, extended by D21: spec 001 section 11.2, masses-tests-pas-decouples.md section 7): scene r1,
 * 1 Julian year. The hash of the states of all test particles and of the bodies must be bit-identical for
 *   - mode C with k = 1, 2, 9 and the default maximum k = max(1, logical cores - 3) (spec 001 section 4);
 *   - mode B versus mode C with k = 1 (B must be exactly C with one shard).
 * The particle sub-step count and the particle force-evaluation count (summed over shards) must be identical too:
 * the shared mass tables may depend only on level, start instant and polynomials, never on the shard content.
 * Invariance to the production cadence (warp, ring size) is NOT checked here nor by CA-15 (which slices `advanceTo` in the
 * test process): it is covered by the tests of src/sim-core/particles/particle-shard.test.ts (shard on real r1 polynomials)
 * and src/sim-worker/engine.test.ts (engine with two warps).
 * Scene: public/data/perf/scene-r1.json when present, otherwise 14 Horizons bodies + 10^4 seeded test-side particles.
 */
import { availableParallelism } from "node:os";
import { describe, expect, it } from "vitest";
import type { ParticleMode } from "../../src/contracts/index.ts";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { hashFrame } from "./helpers/hash.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { resolveR1Scene } from "./helpers/scene.ts";

const TIMEOUT_MS = 900_000;
const resolved = resolveR1Scene();
const K_PROTOCOL_MAX = 9; // spec 001 section 6 (k = 9 for the campaign)
const K_DEFAULT_MAX = Math.max(1, availableParallelism() - 3); // spec 001 section 4 default

interface Row {
  readonly label: string;
  readonly hash: string;
  readonly steps: number;
  readonly particleSubsteps: number;
  readonly particleForceEvals: number;
}

function run(label: string, mode: ParticleMode, k: number | undefined): Row {
  const sim = Simulation.create(resolved.scene, { mode, ...(k !== undefined ? { k } : {}) });
  sim.advanceTo(resolved.scene.epochTdbS + JULIAN_YEAR_S);
  const c = { substeps: sim.particleStepCount, forceEvals: sim.particleForceEvalCount };
  return { label, hash: hashFrame(sim.frame()), steps: sim.stepCount, particleSubsteps: c.substeps, particleForceEvals: c.forceEvals };
}

function expectIdentical(rows: readonly Row[]): void {
  const ref = rows[0]!;
  for (const r of rows) {
    expect(r.steps, `massive steps, ${r.label}`).toBe(ref.steps);
    expect(r.particleSubsteps, `particle sub-steps, ${r.label}`).toBe(ref.particleSubsteps);
    expect(r.particleForceEvals, `particle force evaluations, ${r.label}`).toBe(ref.particleForceEvals);
    expect(r.hash, `state hash, ${r.label}`).toBe(ref.hash);
  }
}

describe(`CA-22 / D5 shard-count invariance (scene: ${resolved.source})`, () => {
  it("mode C with k = 1, 2, 9 and the default maximum gives bit-identical states after 1 year", () => {
    const ks = [...new Set([1, 2, K_PROTOCOL_MAX, K_DEFAULT_MAX])];
    const rows = ks.map((k) => run(`C k=${k}`, "C", k));
    const identical = rows.every((r) => r.hash === rows[0]!.hash && r.particleSubsteps === rows[0]!.particleSubsteps);
    recordMeasurement("CA-22", {
      ca: "CA-22",
      check: "D5 shard-count invariance",
      configuration: `scene r1 (${resolved.source}), mode C, 1 Julian year, k = ${ks.join(" / ")} (default max on this machine: ${K_DEFAULT_MAX})`,
      measured: rows,
      threshold: "bit-identical (hash, step counts, particle sub-step counts)",
      pass: identical,
    });
    expectIdentical(rows);
  }, TIMEOUT_MS);

  // Scope: B and C(k = 1) share the same code path inside `Simulation` (one shard, same blocks), so this only guards
  // against the two modes diverging in `Simulation` itself. The proof that the Worker protocol (shard messages, loopback
  // vs real Worker transport) changes nothing is in src/sim-worker/engine.test.ts; it is not claimed here.
  it("mode B is bit-identical to mode C with k = 1", () => {
    const b = run("B", "B", undefined);
    const c1 = run("C k=1", "C", 1);
    recordMeasurement("CA-22_B-vs-C1", {
      ca: "CA-22",
      check: "B equals C(k = 1)",
      configuration: `scene r1 (${resolved.source}), 1 Julian year`,
      measured: [b, c1],
      threshold: "bit-identical (hash, step counts, particle sub-step counts)",
      pass: b.hash === c1.hash && b.particleSubsteps === c1.particleSubsteps && b.particleForceEvals === c1.particleForceEvals,
    });
    expectIdentical([b, c1]);
  }, TIMEOUT_MS);
});
