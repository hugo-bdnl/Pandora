/**
 * Writes the measured value of a gate check to tests/physics/results/<id>.json (feeds the validation report).
 * Each result carries the commit and a dirty-tree flag (M4): `summarize` of the perf campaign refuses a gate recorded
 * on another commit than the campaign, on a modified tree, or with a failed check (spec 001 section 7).
 */
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const RESULTS_DIR = fileURLToPath(new URL("../results/", import.meta.url));
const REPO_ROOT = fileURLToPath(new URL("../../../", import.meta.url));

/** Paths whose modification makes a measurement non-reproducible from a commit (same list as the perf harness). */
export const MEASURED_PATHS: readonly string[] = ["src", "public", "package.json", "package-lock.json"];

export interface RepoState {
  /** Full `git rev-parse HEAD`, or "unknown" when git is unavailable. */
  readonly commit: string;
  /** True when a measured path has uncommitted changes (or untracked files), or when git failed. */
  readonly dirtyWorkingTree: boolean;
}

function git(args: readonly string[]): string {
  return execFileSync("git", [...args], { cwd: REPO_ROOT, encoding: "utf8" }).trim();
}

export function readRepoState(): RepoState {
  try {
    return { commit: git(["rev-parse", "HEAD"]), dirtyWorkingTree: git(["status", "--porcelain", "--", ...MEASURED_PATHS]).length > 0 };
  } catch {
    return { commit: "unknown", dirtyWorkingTree: true };
  }
}

export interface Measurement {
  readonly ca: string;
  readonly check: string;
  readonly configuration: string;
  readonly measured: unknown;
  readonly threshold: string;
  readonly pass: boolean | null;
  readonly extra?: Readonly<Record<string, unknown>>;
}

let cachedState: RepoState | undefined;

export function recordMeasurement(id: string, m: Measurement): void {
  cachedState ??= readRepoState();
  mkdirSync(RESULTS_DIR, { recursive: true });
  const body = { ...m, commit: cachedState.commit, dirtyWorkingTree: cachedState.dirtyWorkingTree, recordedAt: new Date().toISOString() };
  writeFileSync(`${RESULTS_DIR}${id}.json`, `${JSON.stringify(body, null, 2)}\n`);
}
