/**
 * Micro-benchmark of the force kernel (spec 001 CA-31): pair interactions per second per core.
 *
 * Environment-agnostic (Node or Worker): uses only `performance.now()`. Lives in tools/ because the
 * simulation core may not read a clock. Importable by the qa harness (tests/perf) for the Worker run.
 *
 * "Interaction" = one evaluated pair (see force-kernel.ts). Median of `runs` timed runs per case,
 * after a warm-up. Each timed run repeats the evaluation until `minRunMs` has elapsed.
 */
import {
  addSolarPostNewtonianToMassive,
  addSolarPostNewtonianToParticles,
  computeMassiveNewtonAccelerations,
  computeParticleNewtonAccelerations,
} from "../../src/sim-core/forces/force-kernel.ts";
import { AU_M, GM_SUN_M3_PER_S2 } from "../../src/sim-core/constants/constants.ts";

export interface BenchCase {
  readonly label: string;
  readonly kind: "massive" | "particles";
  readonly massiveCount: number;
  /** 0 for kind "massive". */
  readonly particleCount: number;
  /** Include the solar 1PN term (as in the real force evaluation). */
  readonly pn: boolean;
}

export interface BenchResult {
  readonly label: string;
  /** Pair interactions per evaluation. */
  readonly interactionsPerEval: number;
  readonly runs: number;
  /** Per-run throughput, interactions/s, in run order. */
  readonly interactionsPerSRuns: readonly number[];
  readonly medianInteractionsPerS: number;
}

export interface BenchOptions {
  readonly runs?: number;
  readonly minRunMs?: number;
  readonly cases?: readonly BenchCase[];
}

/** CA-31 cases: N = 14, N = 300, and 10^4 particles x 300 bodies; plus the R1 particle case 10^4 x 14. */
export const DEFAULT_CASES: readonly BenchCase[] = [
  { label: "massive N=14 (Newton+1PN)", kind: "massive", massiveCount: 14, particleCount: 0, pn: true },
  { label: "massive N=300 (Newton+1PN)", kind: "massive", massiveCount: 300, particleCount: 0, pn: true },
  { label: "particles 1e4 x 14 (Newton+1PN)", kind: "particles", massiveCount: 14, particleCount: 10_000, pn: true },
  { label: "particles 1e4 x 300 (Newton+1PN)", kind: "particles", massiveCount: 300, particleCount: 10_000, pn: true },
  { label: "particles 1e4 x 300 (Newton only)", kind: "particles", massiveCount: 300, particleCount: 10_000, pn: false },
];

/** Reproducible pseudo-random numbers (mulberry32): the benchmark itself must be deterministic. */
function prng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

interface Workload {
  readonly evaluate: () => void;
  readonly interactionsPerEval: number;
}

function buildWorkload(c: BenchCase): Workload {
  const rand = prng(1);
  const n = c.massiveCount;
  const gm = new Float64Array(n);
  const pos = new Float64Array(3 * n);
  const vel = new Float64Array(3 * n);
  gm[0] = GM_SUN_M3_PER_S2;
  for (let i = 1; i < n; i++) {
    gm[i] = 1e17 + rand() * 1e20;
    const a = (2.1 + 1.2 * rand()) * AU_M;
    const phi = 2 * Math.PI * rand();
    pos[3 * i] = a * Math.cos(phi);
    pos[3 * i + 1] = a * Math.sin(phi);
    pos[3 * i + 2] = (rand() - 0.5) * 0.1 * a;
    const v = Math.sqrt(GM_SUN_M3_PER_S2 / a);
    vel[3 * i] = -v * Math.sin(phi);
    vel[3 * i + 1] = v * Math.cos(phi);
  }
  if (c.kind === "massive") {
    const acc = new Float64Array(3 * n);
    return {
      interactionsPerEval: (n * (n - 1)) / 2,
      evaluate: () => {
        computeMassiveNewtonAccelerations(pos, gm, n, acc);
        if (c.pn) addSolarPostNewtonianToMassive(pos, vel, gm, n, 0, acc);
      },
    };
  }
  const p = c.particleCount;
  const ppos = new Float64Array(3 * p);
  const pvel = new Float64Array(3 * p);
  for (let k = 0; k < p; k++) {
    const a = (2 + 48 * rand()) * AU_M;
    const phi = 2 * Math.PI * rand();
    ppos[3 * k] = a * Math.cos(phi);
    ppos[3 * k + 1] = a * Math.sin(phi);
    ppos[3 * k + 2] = (rand() - 0.5) * 0.2 * a;
    const v = Math.sqrt(GM_SUN_M3_PER_S2 / a);
    pvel[3 * k] = -v * Math.sin(phi);
    pvel[3 * k + 1] = v * Math.cos(phi);
  }
  const pacc = new Float64Array(3 * p);
  return {
    interactionsPerEval: p * n,
    evaluate: () => {
      computeParticleNewtonAccelerations(ppos, p, pos, gm, n, pacc);
      if (c.pn) addSolarPostNewtonianToParticles(ppos, pvel, p, pos, vel, gm, 0, pacc);
    },
  };
}

function median(values: readonly number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = sorted.length >> 1;
  return sorted.length % 2 === 1 ? sorted[mid]! : (sorted[mid - 1]! + sorted[mid]!) / 2;
}

/** Runs the benchmark. Pure function of the machine speed; prints nothing. */
export function runForceKernelBench(options: BenchOptions = {}): BenchResult[] {
  const runs = options.runs ?? 5;
  const minRunMs = options.minRunMs ?? 300;
  const cases = options.cases ?? DEFAULT_CASES;
  return cases.map((c) => {
    const w = buildWorkload(c);
    // Warm-up so that the JIT has compiled the kernel before timing.
    const warmStart = performance.now();
    while (performance.now() - warmStart < 100) w.evaluate();
    const perRun: number[] = [];
    for (let r = 0; r < runs; r++) {
      let evals = 0;
      const t0 = performance.now();
      let elapsedMs = 0;
      while (elapsedMs < minRunMs) {
        w.evaluate();
        evals++;
        elapsedMs = performance.now() - t0;
      }
      perRun.push((evals * w.interactionsPerEval) / (elapsedMs / 1000));
    }
    return {
      label: c.label,
      interactionsPerEval: w.interactionsPerEval,
      runs,
      interactionsPerSRuns: perRun,
      medianInteractionsPerS: median(perRun),
    };
  });
}
