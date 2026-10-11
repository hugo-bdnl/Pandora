/**
 * CA-22 / D5 (ADR-0008): scene r1, mode C, 1 Julian year with k = 1, 2 and 9 shards: hash of the states of all
 * test particles and of the bodies must be bit-identical (the sharding must not change a single bit).
 * Scene: public/data/perf/scene-r1.json when present, otherwise 14 Horizons bodies + 10^4 seeded test-side particles.
 */
import { describe, expect, it } from "vitest";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { hashFrame } from "./helpers/hash.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { resolveR1Scene } from "./helpers/scene.ts";

const TIMEOUT_MS = 900_000;
const resolved = resolveR1Scene();

describe(`CA-22 / D5 shard-count invariance (scene: ${resolved.source})`, () => {
  it("k = 1, 2 and 9 give bit-identical states after 1 year", () => {
    const hashes = [1, 2, 9].map((k) => {
      const sim = Simulation.create(resolved.scene, { mode: "C", k });
      sim.advanceTo(resolved.scene.epochTdbS + JULIAN_YEAR_S);
      return { k, hash: hashFrame(sim.frame()), steps: sim.stepCount };
    });
    const identical = hashes.every((h) => h.hash === hashes[0]!.hash);
    recordMeasurement("CA-22", {
      ca: "CA-22",
      check: "D5 shard-count invariance",
      configuration: `scene r1 (${resolved.source}), mode C, 1 Julian year, k = 1 / 2 / 9`,
      measured: hashes,
      threshold: "bit-identical",
      pass: identical,
    });
    for (const h of hashes) {
      expect(h.steps, `massive steps, k=${h.k}`).toBe(hashes[0]!.steps);
      expect(h.hash, `state hash, k=${h.k}`).toBe(hashes[0]!.hash);
    }
  }, TIMEOUT_MS);
});
