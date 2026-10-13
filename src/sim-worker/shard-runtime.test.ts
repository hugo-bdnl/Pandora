import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { SceneDescription } from "../contracts/index.ts";
import { PARTICLE_DT_MAX_S } from "../sim-core/constants/constants.ts";
import { Ias15Integrator } from "../sim-core/integrators/ias15.ts";
import { packPolynomial, packedPolynomialLength } from "../sim-core/particles/polynomial-ring.ts";
import { ShardRuntime } from "./shard-runtime.ts";
import type { FromShardMessage } from "./shard-protocol.ts";

const R1 = JSON.parse(readFileSync(new URL("../../public/data/perf/scene-r1.json", import.meta.url), "utf8")) as SceneDescription;
const H = PARTICLE_DT_MAX_S;
const PARTICLES = 3000;

function setup(yieldFn: (() => Promise<void>) | null): { runtime: ShardRuntime; out: FromShardMessage[]; push: (blocks: number) => void } {
  const out: FromShardMessage[] = [];
  const runtime = new ShardRuntime((m) => out.push(m), () => performance.now(), yieldFn);
  const n = R1.bodies.length;
  const pos = new Float64Array(3 * n);
  const vel = new Float64Array(3 * n);
  R1.bodies.forEach((b, i) => {
    pos.set(b.positionM, 3 * i);
    vel.set(b.velocityMPerS, 3 * i);
  });
  const gm = Float64Array.from(R1.bodies.map((b) => b.gmM3PerS2));
  const it = new Ias15Integrator({ eps: 1e-9, pn: true });
  it.reset({ tTdbS: R1.epochTdbS, positionM: pos, velocityMPerS: vel, gmM3PerS2: gm, primaryIndex: R1.primaryIndex });
  runtime.handle({
    type: "shard-init",
    shardIndex: 0,
    massiveCount: n,
    gmM3PerS2: gm,
    radiusM: Float64Array.from(R1.bodies.map((b) => b.radiusM)),
    primaryIndex: R1.primaryIndex,
    primaryPositionM: Float64Array.from(R1.bodies[R1.primaryIndex]!.positionM),
    eps: 1e-9,
    pn: true,
    gridOriginTdbS: R1.epochTdbS,
    dtMaxS: H,
    positionM: Float64Array.from(R1.particles.positionM.slice(0, 3 * PARTICLES)),
    velocityMPerS: Float64Array.from(R1.particles.velocityMPerS.slice(0, 3 * PARTICLES)),
  });
  const push = (blocks: number): void => {
    const polynomials: Float64Array[] = [];
    while (it.timeTdbS < R1.epochTdbS + blocks * H) {
      it.step();
      polynomials.push(packPolynomial(it.livePolynomial(), new Float64Array(packedPolynomialLength(n))));
    }
    runtime.handle({ type: "ring-push", generation: 0, polynomials });
  };
  return { runtime, out, push };
}

const tick = (): Promise<void> => new Promise((resolve) => setImmediate(resolve));

describe("ShardRuntime: slicing of a block (sample latency behind a running block)", () => {
  it("serves a shard-sample posted behind block-run before the block report, and the result equals the unsliced run", async () => {
    const sync = setup(null);
    sync.push(3);
    sync.runtime.handle({ type: "block-run", generation: 0, blockIndex: 0 });
    sync.runtime.handle({ type: "block-run", generation: 0, blockIndex: 1 });
    sync.runtime.handle({ type: "shard-sample", generation: 0, requestId: 1, tTdbS: R1.epochTdbS + H });
    sync.runtime.handle({ type: "shard-sample", generation: 0, requestId: 2, tTdbS: R1.epochTdbS + 0.5 * H });
    sync.runtime.handle({ type: "shard-sample", generation: 0, requestId: 3, tTdbS: R1.epochTdbS + 1.5 * H });

    const sliced = setup(tick);
    sliced.push(3);
    sliced.runtime.handle({ type: "block-run", generation: 0, blockIndex: 0 });
    while (!sliced.out.some((m) => m.type === "block-report")) await tick();
    sliced.runtime.handle({ type: "block-run", generation: 0, blockIndex: 1 });
    sliced.runtime.handle({ type: "shard-sample", generation: 0, requestId: 1, tTdbS: R1.epochTdbS + H });
    sliced.runtime.handle({ type: "shard-sample", generation: 0, requestId: 2, tTdbS: R1.epochTdbS + 0.5 * H });
    // The samples are answered while the second block is still being computed.
    expect(sliced.out.filter((m) => m.type === "block-report")).toHaveLength(1);
    expect(sliced.out.filter((m) => m.type === "shard-samples")).toHaveLength(2);
    while (sliced.out.filter((m) => m.type === "block-report").length < 2) await tick();
    expect(sliced.out.filter((m) => m.type === "shard-error")).toHaveLength(0);
    sliced.runtime.handle({ type: "shard-sample", generation: 0, requestId: 3, tTdbS: R1.epochTdbS + 1.5 * H });

    const samples = (o: FromShardMessage[]): Float64Array[] => o.flatMap((m) => (m.type === "shard-samples" ? [m.positionM] : []));
    const a = samples(sync.out);
    const b = samples(sliced.out);
    expect(b).toHaveLength(3);
    b.forEach((s, i) => {
      expect(s.length).toBe(a[i]!.length);
      for (let j = 0; j < s.length; j++) expect(Object.is(s[j], a[i]![j])).toBe(true);
    });
  }, 30_000);
});

