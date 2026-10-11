/**
 * CA-37 VRAM sampling, method of budget-performance.md section 4: Windows performance counter
 * `\GPU Process Memory(pid_<pid of Chrome's GPU process>*)\Dedicated Usage`, sampled every second with `typeperf`.
 * (Counter set verified on the reference machine on 2026-10-11 with `Get-Counter -ListSet "GPU Process Memory"`:
 *  Shared Usage, Dedicated Usage, Non Local Usage, Local Usage, Total Committed.)
 * Several adapter instances may match the wildcard: their values are summed.
 */
import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { max } from "./stats.ts";

export interface VramSample {
  /** ms since the sampler started (monotonic clock of the harness). */
  readonly tMs: number;
  readonly bytes: number;
}

export function counterPath(gpuPid: number): string {
  if (!Number.isInteger(gpuPid) || gpuPid <= 0) throw new RangeError(`invalid pid ${gpuPid}`);
  return `\\GPU Process Memory(pid_${gpuPid}*)\\Dedicated Usage`;
}

/**
 * Parses one typeperf CSV data line: `"10/11/2026 20:00:01.123","123456","789"` -> summed bytes of the numeric columns.
 * Header, blank, and the closing "Exiting"/"The command completed" lines return null.
 */
export function parseTypeperfLine(line: string): number | null {
  const cells = line.trim().split(",").map((c) => c.trim().replace(/^"|"$/g, ""));
  if (cells.length < 2) return null;
  const values = cells.slice(1).map((c) => (c === "" ? Number.NaN : Number(c)));
  if (values.some((v) => !Number.isFinite(v))) return null;
  return values.reduce((a, b) => a + b, 0);
}

export class VramSampler {
  private child: ChildProcess | null = null;
  private buffer = "";
  private readonly started = performance.now();
  readonly samples: VramSample[] = [];
  stderr = "";

  private readonly gpuPid: number;
  private readonly periodS: number;

  constructor(gpuPid: number, periodS = 1) {
    this.gpuPid = gpuPid;
    this.periodS = periodS;
  }

  start(): void {
    this.child = spawn("typeperf", [counterPath(this.gpuPid), "-si", String(this.periodS)], { windowsHide: true });
    this.child.stdout?.on("data", (chunk: Buffer) => {
      this.buffer += chunk.toString("utf8");
      const lines = this.buffer.split(/\r?\n/);
      this.buffer = lines.pop() ?? "";
      for (const l of lines) {
        const bytes = parseTypeperfLine(l);
        if (bytes !== null) this.samples.push({ tMs: performance.now() - this.started, bytes });
      }
    });
    this.child.stderr?.on("data", (c: Buffer) => (this.stderr += c.toString("utf8")));
  }

  stop(): void {
    this.child?.kill();
    this.child = null;
  }

  /** Resolves once typeperf delivered its first sample (it needs ~3 s to start), false on timeout. */
  async waitForSample(timeoutMs: number): Promise<boolean> {
    const deadline = Date.now() + timeoutMs;
    while (this.samples.length === 0) {
      if (Date.now() > deadline) return false;
      await new Promise((r) => setTimeout(r, 100));
    }
    return true;
  }

  /** Samples taken between two harness instants (ms since sampler start). */
  between(fromMs: number, toMs: number): VramSample[] {
    return this.samples.filter((s) => s.tMs >= fromMs && s.tMs <= toMs);
  }

  csv(): string {
    return `t_ms,dedicated_usage_bytes\n${this.samples.map((s) => `${s.tMs.toFixed(0)},${s.bytes}`).join("\n")}\n`;
  }

  /** Time since the sampler started, ms, on the same clock as `samples[].tMs`. */
  now(): number {
    return performance.now() - this.started;
  }
}

/** CA-37: peak during the measurement window minus the about:blank baseline (peak of the baseline window). */
export function vramDeltaBytes(baseline: readonly VramSample[], measured: readonly VramSample[]): number | null {
  if (baseline.length === 0 || measured.length === 0) return null;
  return max(measured.map((s) => s.bytes)) - max(baseline.map((s) => s.bytes));
}
