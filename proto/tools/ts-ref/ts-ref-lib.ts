/**
 * Bibliothèque commune des scripts de référence TS (spec 002, lot S1).
 * Les scripts vivent dans le dépôt principal mais importent le code TS du worktree
 * (`--ts-root`, branche feat/perf-prototype) : aucun fichier de cette branche n'est modifié.
 */
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

export interface SceneBody {
  id: string;
  name: string;
  gmM3PerS2: number;
  radiusM: number;
  positionM: number[];
  velocityMPerS: number[];
}
export interface Scene {
  name: string;
  epochTdbS: number;
  primaryIndex: number;
  bodies: SceneBody[];
}

export function arg(name: string, fallback?: string): string {
  const prefix = `--${name}=`;
  const v = process.argv.find((a) => a.startsWith(prefix))?.slice(prefix.length) ?? fallback;
  if (v === undefined) throw new Error(`missing --${name}=...`);
  return v;
}

export interface Ias15 {
  reset(i: object): void;
  step(): { tEndTdbS: number; iterations: number; rejections: number };
  denseOutputInto(t: number, p: Float64Array, v: Float64Array): void;
  state(): { tTdbS: number; gmM3PerS2: Float64Array };
  readonly acceptedStepCount: number;
  readonly iterationCount: number;
  readonly forceEvalCount: number;
  readonly rejectionCount: number;
  readonly timeTdbS: number;
}
export interface TsCore {
  Ias15Integrator: new (c: { eps?: number; pn?: boolean }) => Ias15;
  JULIAN_YEAR_S: number;
}

export async function loadCore(tsRoot: string): Promise<TsCore> {
  const u = (p: string): string => pathToFileURL(path.join(tsRoot, p)).href;
  const ias = await import(u("src/sim-core/integrators/ias15.ts"));
  const cst = await import(u("src/sim-core/constants/constants.ts"));
  return { Ias15Integrator: ias.Ias15Integrator, JULIAN_YEAR_S: cst.JULIAN_YEAR_S };
}

export function loadScene(file: string): Scene {
  return JSON.parse(readFileSync(file, "utf8")) as Scene;
}

export function makeIntegrator(core: TsCore, scene: Scene, eps: number, pn: boolean): Ias15 {
  const n = scene.bodies.length;
  const pos = new Float64Array(3 * n);
  const vel = new Float64Array(3 * n);
  const gm = new Float64Array(n);
  scene.bodies.forEach((b, i) => {
    gm[i] = b.gmM3PerS2;
    pos.set(b.positionM, 3 * i);
    vel.set(b.velocityMPerS, 3 * i);
  });
  const integ = new core.Ias15Integrator({ eps, pn });
  integ.reset({ tTdbS: scene.epochTdbS, positionM: pos, velocityMPerS: vel, gmM3PerS2: gm, primaryIndex: scene.primaryIndex });
  return integ;
}

/** D7 (spec 002 § 2.4) : SHA-256 des octets little-endian de t, puis x,y,z,vx,vy,vz,GM de chaque corps. */
export function stateSha256(t: number, pos: Float64Array, vel: Float64Array, gm: Float64Array): string {
  const n = gm.length;
  const a = new Float64Array(1 + 7 * n);
  a[0] = t;
  for (let i = 0; i < n; i++) {
    a.set(pos.subarray(3 * i, 3 * i + 3), 1 + 7 * i);
    a.set(vel.subarray(3 * i, 3 * i + 3), 4 + 7 * i);
    a[7 + 7 * i] = gm[i]!;
  }
  return createHash("sha256").update(Buffer.from(a.buffer)).digest("hex");
}

export function median(xs: number[]): number {
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m]! : (s[m - 1]! + s[m]!) / 2;
}

function ps(cmd: string): string {
  try {
    return execFileSync("powershell", ["-NoProfile", "-Command", cmd], { encoding: "utf8", timeout: 30000 }).trim();
  } catch (e) {
    return `unavailable: ${(e as Error).message.slice(0, 100)}`;
  }
}

/** Conditions de mesure (machine, charge, alimentation). */
export function machineConditions(): Record<string, unknown> {
  const cpus = os.cpus();
  return {
    capturedAt: new Date().toISOString(),
    node: process.version,
    platform: `${os.platform()} ${os.release()}`,
    cpuModel: cpus[0]?.model,
    logicalCores: cpus.length,
    totalMemGiB: Number((os.totalmem() / 2 ** 30).toFixed(1)),
    freeMemGiB: Number((os.freemem() / 2 ** 30).toFixed(1)),
    cpuLoadPercentNow: ps("(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average"),
    powerScheme: ps("powercfg /getactivescheme"),
    topProcessesByCpuTime: ps(
      "Get-Process | Sort-Object CPU -Descending | Select-Object -First 8 | ForEach-Object { $_.ProcessName + ' cpu=' + [math]::Round($_.CPU) + 's' }",
    ).split(/\r?\n/),
  };
}
