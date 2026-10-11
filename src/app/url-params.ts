/**
 * URL parameters of the prototype (interface I4, spec 001 section 4). An invalid or unknown parameter is
 * refused with an explicit message: there is no silent default for a value the user typed.
 *
 *   ?scene=r1|bench  &mode=A|B|C  &k=<int in [1, hardwareConcurrency]>  &path=full|a|b|c  &logdepth=1|0
 *   &perf=1  &warp=<years per second, > 0>  &eps=<IAS15 epsilon in [1e-16, 1e-3]>
 * Extra (not in I4): &sim=fake|real selects the Worker (default `real`; `fake` is the Keplerian stand-in of lot L2);
 * &lead=<int >= 1> sets the Worker lead in frames (default 2, DEFAULT_LEAD_FRAMES) for clamp experiments.
 */
import type { ParticleMode } from "../contracts/index.ts";
import { DEFAULT_EPS, DEFAULT_LEAD_FRAMES } from "../contracts/index.ts";
import type { PathId } from "../navigation/camera-path.ts";

export type SceneName = "r1" | "bench";
export type SimSource = "fake" | "real";

export interface AppParams {
  readonly scene: SceneName;
  readonly mode: ParticleMode;
  /** Number of particle shards (mode C). */
  readonly k: number;
  readonly path: PathId;
  readonly logDepth: boolean;
  readonly perf: boolean;
  /** Simulated years per real second. */
  readonly warpYearsPerS: number;
  readonly eps: number;
  readonly sim: SimSource;
  /** Frames of simulated time the Worker stays ahead (extra parameter, default `DEFAULT_LEAD_FRAMES`). */
  readonly leadFrames: number;
}

export type ParseResult =
  | { readonly ok: true; readonly params: AppParams }
  | { readonly ok: false; readonly errors: readonly string[] };

const KNOWN = ["scene", "mode", "k", "path", "logdepth", "perf", "warp", "eps", "sim", "lead"] as const;

/** Accepted IAS15 epsilon range (a value outside it is a typo or makes the run meaningless). */
export const EPS_MIN = 1e-16;
export const EPS_MAX = 1e-3;
/** Upper bound of `k` when `navigator.hardwareConcurrency` is unavailable. */
export const K_FALLBACK_MAX = 64;

const NUMBER = /^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/;
const INTEGER = /^[1-9]\d*$/;

function oneOf<T extends string>(name: string, raw: string | undefined, allowed: readonly T[], fallback: T, errors: string[]): T {
  if (raw === undefined) return fallback;
  if ((allowed as readonly string[]).includes(raw)) return raw as T;
  errors.push(`${name}="${raw}" is invalid, expected one of ${allowed.join("|")}`);
  return fallback;
}

function positiveNumber(name: string, raw: string | undefined, fallback: number, errors: string[]): number {
  if (raw === undefined) return fallback;
  const v = NUMBER.test(raw) ? Number(raw) : Number.NaN;
  if (Number.isFinite(v) && v > 0) return v;
  errors.push(`${name}="${raw}" is invalid, expected a finite number > 0`);
  return fallback;
}

function boundedNumber(name: string, raw: string | undefined, fallback: number, min: number, max: number, errors: string[]): number {
  if (raw === undefined) return fallback;
  const v = NUMBER.test(raw) ? Number(raw) : Number.NaN;
  if (Number.isFinite(v) && v >= min && v <= max) return v;
  errors.push(`${name}="${raw}" is invalid, expected a finite number in [${min}, ${max}]`);
  return fallback;
}

export function parseAppParams(search: string, hardwareConcurrency: number): ParseResult {
  const errors: string[] = [];
  const query = new URLSearchParams(search);
  const seen = new Set<string>();
  for (const key of query.keys()) {
    if (!(KNOWN as readonly string[]).includes(key)) errors.push(`unknown parameter "${key}", known: ${KNOWN.join(", ")}`);
    if (seen.has(key)) errors.push(`parameter "${key}" given more than once`);
    seen.add(key);
  }
  const get = (name: string) => query.get(name) ?? undefined;

  const scene = oneOf<SceneName>("scene", get("scene"), ["r1", "bench"], "r1", errors);
  const mode = oneOf<ParticleMode>("mode", get("mode"), ["A", "B", "C"], "B", errors);
  const path = oneOf<PathId>("path", get("path"), ["full", "a", "b", "c"], "full", errors);
  const logdepth = oneOf("logdepth", get("logdepth"), ["1", "0"], "1", errors);
  const perf = oneOf("perf", get("perf"), ["1", "0"], "0", errors);
  const sim = oneOf<SimSource>("sim", get("sim"), ["fake", "real"], "real", errors);
  const warp = positiveNumber("warp", get("warp"), 1, errors);
  const eps = boundedNumber("eps", get("eps"), DEFAULT_EPS, EPS_MIN, EPS_MAX, errors);

  const kMax = Number.isFinite(hardwareConcurrency) && hardwareConcurrency >= 1 ? Math.floor(hardwareConcurrency) : K_FALLBACK_MAX;
  const defaultK = Math.max(1, Math.floor(hardwareConcurrency) - 3);
  const rawK = get("k");
  let k = defaultK;
  if (rawK !== undefined) {
    if (!INTEGER.test(rawK) || !Number.isSafeInteger(Number(rawK))) errors.push(`k="${rawK}" is invalid, expected an integer >= 1`);
    else if (Number(rawK) > kMax) errors.push(`k="${rawK}" is out of range, expected an integer in [1, ${kMax}] (hardware threads)`);
    else k = Number(rawK);
  }

  const rawLead = get("lead");
  let leadFrames = DEFAULT_LEAD_FRAMES;
  if (rawLead !== undefined) {
    if (INTEGER.test(rawLead) && Number.isSafeInteger(Number(rawLead))) leadFrames = Number(rawLead);
    else errors.push(`lead="${rawLead}" is invalid, expected an integer >= 1`);
  }

  if (errors.length > 0) return { ok: false, errors };
  return {
    ok: true,
    params: { scene, mode, k, path, logDepth: logdepth === "1", perf: perf === "1", warpYearsPerS: warp, eps, sim, leadFrames },
  };
}
