/**
 * `TestParticlePropagator`: options B (one shard) and C (k shards) of ADR-0008/0009 in one process. Splits the
 * particles into `k` contiguous shards (`ParticleShard`) and runs them one after the other; the simulation
 * Worker puts each shard in its own Worker (same `ParticleShard` class, same partition), so both give
 * bit-identical results: every particle is propagated alone and the node tables of a shard are a pure function
 * of the ring and of the grid (ADR-0009 rule 9).
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { ParticleShard } from "./particle-shard.ts";
import type { ParticleShardConfig, ParticleShardState } from "./particle-shard.ts";

export interface TestParticlePropagatorConfig extends ParticleShardConfig {
  /** Number of shards, integer >= 1. */
  readonly shardCount: number;
}

/** Resume state of a propagator: one state per shard. */
export interface PropagatorState {
  readonly shards: readonly ParticleShardState[];
}

/**
 * Boundaries of the contiguous partition of `particleCount` particles into `shardCount` shards: shard s
 * owns [boundaries[s], boundaries[s + 1]). Sizes differ by at most one; empty shards are allowed when
 * there are fewer particles than shards.
 */
export function partitionParticles(particleCount: number, shardCount: number): number[] {
  if (!Number.isInteger(particleCount) || particleCount < 0) throw new RangeError("particleCount must be an integer >= 0");
  if (!Number.isInteger(shardCount) || shardCount < 1) throw new RangeError("shardCount must be an integer >= 1");
  const boundaries: number[] = [];
  for (let s = 0; s <= shardCount; s++) boundaries.push(Math.floor((s * particleCount) / shardCount));
  return boundaries;
}

export class TestParticlePropagator {
  readonly shardCount: number;
  readonly shards: ParticleShard[] = [];
  /** First particle index of each shard, plus the total as last entry. */
  private boundaries: number[] = [0];

  constructor(config: TestParticlePropagatorConfig) {
    if (!Number.isInteger(config.shardCount) || config.shardCount < 1) throw new RangeError("shardCount must be an integer >= 1");
    this.shardCount = config.shardCount;
    for (let s = 0; s < this.shardCount; s++) this.shards.push(new ParticleShard(config));
  }

  get particleCount(): number {
    return this.boundaries[this.shardCount] ?? 0;
  }

  /** Index of the first particle of shard `s`. */
  shardStart(s: number): number {
    return this.boundaries[s]!;
  }

  get validatedTimeTdbS(): number {
    return this.shards[0]!.validatedTimeTdbS;
  }

  get gridOriginTdbS(): number {
    return this.shards[0]!.gridOriginTdbS;
  }

  get dtMaxS(): number {
    return this.shards[0]!.dtMaxS;
  }

  /** Polynomials in the ring of the first shard (every shard holds the same). */
  get ringLength(): number {
    return this.shards[0]!.ring.length;
  }

  load(positionM: Float64Array, velocityMPerS: Float64Array): void {
    if (positionM.length % 3 !== 0 || velocityMPerS.length !== positionM.length) {
      throw new RangeError("positionM and velocityMPerS must have the same length, a multiple of 3");
    }
    this.boundaries = partitionParticles(positionM.length / 3, this.shardCount);
    for (let s = 0; s < this.shardCount; s++) {
      const a = 3 * this.boundaries[s]!;
      const b = 3 * this.boundaries[s + 1]!;
      this.shards[s]!.load(positionM.subarray(a, b), velocityMPerS.subarray(a, b));
    }
  }

  /** Gives every shard its own copy of the polynomial (a shard of mode C receives it in a message). */
  pushPolynomial(poly: MassiveStepPolynomial): void {
    for (const shard of this.shards) shard.pushPolynomial(poly);
  }

  clearRing(): void {
    for (const shard of this.shards) shard.clearRing();
  }

  truncateRingFrom(t0TdbS: number): void {
    for (const shard of this.shards) shard.truncateRingFrom(t0TdbS);
  }

  runBlock(blockIndex: number): void {
    for (const shard of this.shards) shard.runBlock(blockIndex);
  }

  propagateTo(tEndTdbS: number): void {
    for (const shard of this.shards) shard.propagateTo(tEndTdbS);
  }

  retireRecordsThrough(blockIndex: number): void {
    for (const shard of this.shards) shard.retireRecordsThrough(blockIndex);
  }

  resetPredictors(): void {
    for (const shard of this.shards) shard.resetPredictors();
  }

  reanchor(newOriginTdbS: number): void {
    for (const shard of this.shards) shard.reanchor(newOriginTdbS);
  }

  captureState(): PropagatorState {
    return { shards: this.shards.map((s) => s.captureState()) };
  }

  restoreState(state: PropagatorState): void {
    if (state.shards.length !== this.shardCount) throw new RangeError("state shard count differs");
    this.shards.forEach((s, i) => s.restoreState(state.shards[i]!));
  }

  sampleInto(tTdbS: number, out: Float64Array, offsetFloats: number, velocityOut?: Float64Array): void {
    for (let s = 0; s < this.shardCount; s++) {
      this.shards[s]!.sampleInto(tTdbS, out, offsetFloats + 3 * this.boundaries[s]!, velocityOut === undefined ? undefined : velocityOut);
    }
  }

  positionInto(out: Float64Array, offsetFloats: number): void {
    for (let s = 0; s < this.shardCount; s++) this.shards[s]!.positionInto(out, offsetFloats + 3 * this.boundaries[s]!);
  }

  velocityInto(out: Float64Array, offsetFloats: number): void {
    for (let s = 0; s < this.shardCount; s++) this.shards[s]!.velocityInto(out, offsetFloats + 3 * this.boundaries[s]!);
  }

  /** Accepted particle sub-steps, summed over shards. */
  get stepCount(): number {
    return this.shards.reduce((acc, sh) => acc + sh.stepCount, 0);
  }

  get iterationCount(): number {
    return this.shards.reduce((acc, sh) => acc + sh.iterationCount, 0);
  }

  /** Single-particle force evaluations, summed over shards. */
  get forceEvalCount(): number {
    return this.shards.reduce((acc, sh) => acc + sh.forceEvalCount, 0);
  }

  get maxSubstepS(): number {
    return this.shards.reduce((acc, sh) => Math.max(acc, sh.maxSubstepS), 0);
  }
}
