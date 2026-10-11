/**
 * Generator of the performance scenes (spec 001 section 4, interface I4):
 *
 *   node tools/perf-scene/generate.ts [--t0=public/data/perf/horizons-t0.json] [--outDir=public/data/perf] [--seed=1346456132]
 *
 * Reads the Horizons T0 state written by `tools/ephemeris/fetch-horizons-t0.ts` and writes
 * `scene-r1.json` (14 bodies + 10^4 test particles: 8000 main belt, 2000 Kuiper) and `scene-bench.json`
 * (the same + 286 synthetic massive bodies in the main belt). The generator is deterministic: a fixed
 * seed (recorded in each file as `seed` and in `provenance`), the integer PRNG mulberry32, no clock.
 * The logic lives in `src/sim-core/ephemeris/synthetic-orbits.ts` (unit tested); distribution choices
 * not fixed by the spec are listed in the `provenance` block of each file.
 *
 * Files are `SceneDescription` JSON (contracts/scene.ts) plus an ignored `provenance` field.
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { validateSceneDescription } from "../../src/sim-core/ephemeris/scene-validation.ts";
import { generatePerfScene, PERF_SCENE_SEED } from "../../src/sim-core/ephemeris/synthetic-orbits.ts";
import type { HorizonsT0File } from "../../src/sim-core/ephemeris/synthetic-orbits.ts";

function arg(name: string, fallback: string): string {
  const prefix = `--${name}=`;
  return process.argv.find((a) => a.startsWith(prefix))?.slice(prefix.length) ?? fallback;
}

const t0Path = arg("t0", "public/data/perf/horizons-t0.json");
const outDir = arg("outDir", "public/data/perf");
const seed = Number(arg("seed", String(PERF_SCENE_SEED)));
if (!Number.isInteger(seed) || seed < 0 || seed > 0xffffffff) throw new RangeError("--seed must be an integer in [0, 2^32)");

const t0 = JSON.parse(readFileSync(t0Path, "utf8")) as HorizonsT0File;
mkdirSync(outDir, { recursive: true });
for (const kind of ["r1", "bench"] as const) {
  const { scene, provenance } = generatePerfScene(t0, kind, seed);
  validateSceneDescription(scene);
  const path = join(outDir, `scene-${kind}.json`);
  writeFileSync(path, `${JSON.stringify({ ...scene, provenance })}\n`);
  console.log(`${path}: ${scene.bodies.length} bodies, ${scene.particles.count} particles, seed ${seed}`);
}
