/**
 * CA-30: machine configuration survey (CPU, GPU, driver, RAM, OS from Windows CIM; Chrome, cores, WebGL renderer and
 * timer-query availability from the browser) and comparison with the survey of 2026-10-11 (budget 1).
 */
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { checkRenderer } from "./gpu-validity.ts";
import { REFERENCE_MACHINE } from "./thresholds.ts";

const execFileAsync = promisify(execFile);

export interface HostInfo {
  readonly cpu: readonly { readonly Name: string; readonly NumberOfLogicalProcessors: number }[];
  readonly gpu: readonly { readonly Name: string; readonly DriverVersion: string }[];
  readonly ramBytes: number;
  readonly os: { readonly Caption: string; readonly Version: string; readonly BuildNumber: string };
  readonly nodeVersion: string;
}

const CIM_SCRIPT = [
  "$o = [ordered]@{",
  "cpu = @(Get-CimInstance Win32_Processor | Select-Object Name, NumberOfLogicalProcessors);",
  "gpu = @(Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion);",
  "ramBytes = [int64](Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory;",
  "os = (Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber)",
  "}; $o | ConvertTo-Json -Depth 4 -Compress",
].join(" ");

/** Windows only (CIM). Fixed command, no user input. */
export async function readHostInfo(): Promise<HostInfo> {
  const { stdout } = await execFileAsync("powershell", ["-NoProfile", "-NonInteractive", "-Command", CIM_SCRIPT], { windowsHide: true });
  return { ...(JSON.parse(stdout) as Omit<HostInfo, "nodeVersion">), nodeVersion: process.version };
}

export interface BrowserInfo {
  readonly userAgent: string;
  readonly hardwareConcurrency: number;
  readonly deviceMemoryGiB: number | null;
  readonly devicePixelRatio: number;
  readonly screen: string;
  readonly crossOriginIsolated: boolean;
  readonly webgl2: boolean;
  readonly unmaskedVendor: string | null;
  readonly unmaskedRenderer: string | null;
  readonly extensions: readonly string[];
  /** EXT_disjoint_timer_query_webgl2 exposed by this browser/driver (CA-30, CA-32). */
  readonly timerQueryWebgl2: boolean;
}

/** Source of the function evaluated in the page (self-contained, no closure over Node values). */
export function browserInfoProbe(): BrowserInfo {
  const canvas = document.createElement("canvas");
  const gl = canvas.getContext("webgl2");
  const dbg = gl?.getExtension("WEBGL_debug_renderer_info") ?? null;
  const extensions = gl?.getSupportedExtensions() ?? [];
  const nav = navigator as Navigator & { deviceMemory?: number };
  return {
    userAgent: navigator.userAgent,
    hardwareConcurrency: navigator.hardwareConcurrency,
    deviceMemoryGiB: nav.deviceMemory ?? null,
    devicePixelRatio: window.devicePixelRatio,
    screen: `${window.screen.width}x${window.screen.height}`,
    crossOriginIsolated: window.crossOriginIsolated,
    webgl2: gl !== null,
    unmaskedVendor: gl !== null && dbg !== null ? String(gl.getParameter(dbg.UNMASKED_VENDOR_WEBGL)) : null,
    unmaskedRenderer: gl !== null && dbg !== null ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL)) : null,
    extensions,
    timerQueryWebgl2: extensions.includes("EXT_disjoint_timer_query_webgl2"),
  };
}

/** Differences with the survey of 2026-10-11 ("ecart signale", spec CA-30). Empty list = same machine. */
export function diffWithReference(host: HostInfo, browser: BrowserInfo): string[] {
  const diffs: string[] = [];
  const cpu = host.cpu[0]?.Name.trim() ?? "unknown";
  if (!cpu.includes(REFERENCE_MACHINE.cpu)) diffs.push(`CPU: ${cpu} (reference ${REFERENCE_MACHINE.cpu})`);
  const logical = host.cpu.reduce((n, c) => n + c.NumberOfLogicalProcessors, 0);
  if (logical !== REFERENCE_MACHINE.logicalCores) diffs.push(`logical cores: ${logical} (reference ${REFERENCE_MACHINE.logicalCores})`);
  const gpuMatch = host.gpu.find((g) => g.Name.includes(REFERENCE_MACHINE.gpu));
  if (gpuMatch === undefined) diffs.push(`GPU: ${host.gpu.map((g) => g.Name).join(", ")} (reference ${REFERENCE_MACHINE.gpu})`);
  else if (gpuMatch.DriverVersion !== REFERENCE_MACHINE.driver) diffs.push(`driver: ${gpuMatch.DriverVersion} (reference ${REFERENCE_MACHINE.driver})`);
  const ramGiB = host.ramBytes / 1024 ** 3;
  if (Math.abs(ramGiB - REFERENCE_MACHINE.ramGiB) > 0.6) diffs.push(`RAM: ${ramGiB.toFixed(1)} GiB (reference ${REFERENCE_MACHINE.ramGiB})`);
  const hw = checkRenderer(browser.unmaskedRenderer);
  if (!hw.valid) diffs.push(`INVALID hardware acceleration: ${hw.reason}`);
  if (browser.devicePixelRatio !== 1) diffs.push(`devicePixelRatio: ${browser.devicePixelRatio} (required 1)`);
  return diffs;
}

/** CA-30 / section 5 conditions at the start of a run: active power plan and the busiest processes (no admin rights). */
export interface RunConditions {
  /** `powercfg /getactivescheme` output, or null when unavailable (see `unavailable`). */
  readonly powerPlan: string | null;
  /** Busiest processes right now (instant CPU %, all cores summed, so it can exceed 100), or null when unavailable. */
  readonly topProcesses: readonly { readonly name: string; readonly cpuPercent: number }[] | null;
  /** Explicit reasons for anything that could not be read. */
  readonly unavailable: readonly string[];
}

const PROCESS_SCRIPT = [
  "$p = @(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process |",
  "Where-Object { $_.Name -ne '_Total' -and $_.Name -ne 'Idle' } | Sort-Object PercentProcessorTime -Descending |",
  "Select-Object -First 10 @{n='name';e={$_.Name}}, @{n='cpuPercent';e={[double]$_.PercentProcessorTime}});",
  "ConvertTo-Json -InputObject $p -Compress",
].join(" ");

/** Pure parser of the PowerShell JSON (unit-tested). Tolerates a single object instead of an array. */
export function parseTopProcesses(stdout: string): { name: string; cpuPercent: number }[] {
  const parsed: unknown = JSON.parse(stdout);
  const list = Array.isArray(parsed) ? parsed : [parsed];
  return list.flatMap((x) => {
    const e = x as { name?: unknown; cpuPercent?: unknown };
    return typeof e.name === "string" && typeof e.cpuPercent === "number" ? [{ name: e.name, cpuPercent: e.cpuPercent }] : [];
  });
}

/** Windows only. Each failure is recorded in `unavailable` instead of being swallowed. Fixed commands, no user input. */
export async function readRunConditions(): Promise<RunConditions> {
  const unavailable: string[] = [];
  let powerPlan: string | null = null;
  let topProcesses: { name: string; cpuPercent: number }[] | null = null;
  try {
    const { stdout } = await execFileAsync("powercfg", ["/getactivescheme"], { windowsHide: true });
    powerPlan = stdout.trim() || null;
    if (powerPlan === null) unavailable.push("powercfg /getactivescheme returned nothing");
  } catch (e) {
    unavailable.push(`power plan unavailable: ${(e as Error).message}`);
  }
  try {
    const { stdout } = await execFileAsync("powershell", ["-NoProfile", "-NonInteractive", "-Command", PROCESS_SCRIPT], { windowsHide: true });
    topProcesses = parseTopProcesses(stdout);
  } catch (e) {
    unavailable.push(`process list unavailable: ${(e as Error).message}`);
  }
  return { powerPlan, topProcesses, unavailable };
}
