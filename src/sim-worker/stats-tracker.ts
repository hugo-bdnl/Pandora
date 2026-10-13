/**
 * Windowed statistics of the simulation Worker (`stats` message of I1, sent about once per second).
 * Pure accumulation: the engine feeds counters and busy times, `closeWindow` returns the `WorkerStats`
 * of the elapsed window and starts the next one. No clock of its own.
 */
import type { WorkerBusy, WorkerStats } from "../contracts/index.ts";
import { JULIAN_YEAR_S } from "../sim-core/constants/constants.ts";

export class StatsTracker {
  private readonly shardCount: number;
  private readonly particleCount: number;
  private windowStartMs: number;
  private massiveBusyMs = 0;
  private readonly shardBusyMs: number[];
  private steps = 0;
  private iterations = 0;
  private massiveForceEvals = 0;
  private particleForceEvals = 0;
  private integratedSimS = 0;
  private emittedSimS = 0;
  private particleSubsteps = 0;
  private validatedSimS = 0;

  /**
   * @param shardCount number of particle-shard Workers (mode C), 0 otherwise
   * @param particleCount number of test particles (normalises single-particle force evaluations)
   */
  constructor(startMs: number, shardCount: number, particleCount: number) {
    this.windowStartMs = startMs;
    this.shardCount = shardCount;
    this.particleCount = particleCount;
    this.shardBusyMs = new Array<number>(shardCount).fill(0);
  }

  addMassiveBusy(ms: number): void {
    this.massiveBusyMs += ms;
  }

  /** `shardIndex` is 0-based among the shard Workers. */
  addShardBusy(shardIndex: number, ms: number): void {
    this.shardBusyMs[shardIndex] = (this.shardBusyMs[shardIndex] ?? 0) + ms;
  }

  /** One accepted massive step: iterations used, force evaluations spent (incl. rejected attempts), simulated seconds covered. */
  recordMassiveStep(iterations: number, forceEvals: number, simSeconds: number): void {
    this.steps++;
    this.iterations += iterations;
    this.massiveForceEvals += forceEvals;
    this.integratedSimS += simSeconds;
  }

  /** Several accepted massive steps at once (a block's worth of production): iterations, force evaluations, simulated seconds. */
  recordMassiveSteps(count: number, iterations: number, forceEvals: number, simSeconds: number): void {
    this.steps += count;
    this.iterations += iterations;
    this.massiveForceEvals += forceEvals;
    this.integratedSimS += simSeconds;
  }

  /** Single-particle force evaluations done by the particle propagator(s) (modes B and C). */
  recordParticleEvals(evals: number): void {
    this.particleForceEvals += evals;
  }

  /** One validated block (modes B and C): accepted particle sub-steps and simulated seconds it covers. */
  recordParticleBlock(substeps: number, simSeconds: number): void {
    this.particleSubsteps += substeps;
    this.validatedSimS += simSeconds;
  }

  /** Simulated seconds made available to the main thread by emitted frames. */
  recordEmittedSimSeconds(simSeconds: number): void {
    this.emittedSimS += simSeconds;
  }

  /** Closes the window ending at `nowMs` and starts a new one. */
  closeWindow(nowMs: number, timeOriginMs: number, bufferAllocCount: number, extras: { readonly ringLength: number; readonly validatedLagS: number; readonly framesDelayedByBlocks?: number } = { ringLength: 0, validatedLagS: 0 }): WorkerStats {
    const windowMs = Math.max(nowMs - this.windowStartMs, 1e-3);
    const windowS = windowMs / 1000;
    const ratio = (ms: number): number => Math.min(1, Math.max(0, ms / windowMs));
    const busyRatio: WorkerBusy[] = [{ workerId: 0, role: "massive", busyRatio: ratio(this.massiveBusyMs) }];
    for (let s = 0; s < this.shardCount; s++) busyRatio.push({ workerId: s + 1, role: "particles", busyRatio: ratio(this.shardBusyMs[s]!) });
    const integratedYears = this.integratedSimS / JULIAN_YEAR_S;
    const validatedYears = this.validatedSimS / JULIAN_YEAR_S;
    const particlePasses = this.particleCount > 0 ? this.particleForceEvals / this.particleCount : 0;
    const stats: WorkerStats = {
      simYearsPerS: this.emittedSimS / JULIAN_YEAR_S / windowS,
      busyRatio,
      stepsPerSimYear: integratedYears > 0 ? this.steps / integratedYears : 0,
      meanIterationsPerStep: this.steps > 0 ? this.iterations / this.steps : 0,
      forceEvalsPerS: (this.massiveForceEvals + particlePasses) / windowS,
      bufferAllocCount,
      sentAtMs: timeOriginMs + nowMs,
      particleSubstepsPerSimYear: validatedYears > 0 && this.particleCount > 0 ? this.particleSubsteps / this.particleCount / validatedYears : 0,
      particleForceEvalsPerSubstep: this.particleSubsteps > 0 ? this.particleForceEvals / this.particleSubsteps : 0,
      ringLength: extras.ringLength,
      validatedLagS: Math.max(0, extras.validatedLagS),
      ...(extras.framesDelayedByBlocks !== undefined ? { framesDelayedByBlocks: extras.framesDelayedByBlocks } : {}),
    };
    this.windowStartMs = nowMs;
    this.massiveBusyMs = 0;
    this.shardBusyMs.fill(0);
    this.steps = 0;
    this.iterations = 0;
    this.massiveForceEvals = 0;
    this.particleForceEvals = 0;
    this.integratedSimS = 0;
    this.emittedSimS = 0;
    this.particleSubsteps = 0;
    this.validatedSimS = 0;
    return stats;
  }
}
