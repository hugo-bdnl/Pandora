/**
 * Pure planning of the performance campaign (spec 001 section 11 A3: options B and C only; budget 6.2: C with k = 9)
 * and naming of run files. No fs, no browser: unit-tested in perf-lib.test.ts.
 */

/** Spec 001 section 11 (A3) and budget 6.2: option C runs with k = 9 unless told otherwise. */
export const DEFAULT_C_K = 9;
export const RUNS_PER_CASE = 3;

export interface PlannedRun {
  readonly scene: "r1" | "bench";
  readonly mode: "B" | "C";
  readonly k: number | null;
  readonly run: number;
  /** "" = the campaign directory (counted in the verdict); "info-k<k>" = information runs, never counted. */
  readonly subdir: string;
}

export interface CampaignPlanOptions {
  readonly k?: number | undefined;
  /** k of the information runs (e.g. 2); null/undefined = none. */
  readonly infoK?: number | null | undefined;
  readonly infoScene?: "r1" | "bench" | "both" | undefined;
}

export function validateK(k: number, what = "k"): number {
  if (!Number.isInteger(k) || k < 1 || k > 64) throw new RangeError(`${what} must be an integer in [1, 64], got ${String(k)}`);
  return k;
}

export function planCampaign(opts: CampaignPlanOptions = {}): PlannedRun[] {
  const k = validateK(opts.k ?? DEFAULT_C_K);
  const plan: PlannedRun[] = [];
  for (const scene of ["r1", "bench"] as const) {
    for (const mode of ["B", "C"] as const) {
      for (let run = 1; run <= RUNS_PER_CASE; run++) plan.push({ scene, mode, k: mode === "C" ? k : null, run, subdir: "" });
    }
  }
  if (opts.infoK !== undefined && opts.infoK !== null) {
    const infoK = validateK(opts.infoK, "info k");
    if (opts.infoScene !== undefined && !["r1", "bench", "both"].includes(opts.infoScene)) throw new RangeError(`info scene must be r1|bench|both, got ${String(opts.infoScene)}`);
    const scenes = opts.infoScene === "both" ? (["r1", "bench"] as const) : [opts.infoScene ?? "r1"];
    for (const scene of scenes) {
      for (let run = 1; run <= RUNS_PER_CASE; run++) plan.push({ scene, mode: "C", k: infoK, run, subdir: `info-k${infoK}` });
    }
  }
  return plan;
}

/** "" when eps is the default (absent or 1e-9), otherwise "-eps<value>" so that two eps never share a file name. */
export function epsTag(eps: string | null): string {
  if (eps === null) return "";
  const v = Number(eps);
  if (!Number.isFinite(v) || v <= 0) throw new RangeError(`eps must be a positive number, got ${eps}`);
  return v === 1e-9 ? "" : `-eps${eps}`;
}

export interface LabelParts {
  readonly scene: string;
  readonly mode: string;
  readonly k: number | null;
  readonly capped: boolean;
  readonly path: string;
  readonly logdepth: string;
  readonly eps: string | null;
  readonly run: number;
}

export function optionLabel(o: LabelParts): string {
  const variant = `${o.mode}${o.mode === "C" ? `k${o.k ?? DEFAULT_C_K}` : ""}${epsTag(o.eps)}${o.capped ? "-capped" : ""}${o.path !== "full" ? `-path-${o.path}-logdepth${o.logdepth}` : ""}`;
  return `${o.scene}_${variant}_run${o.run}`;
}
