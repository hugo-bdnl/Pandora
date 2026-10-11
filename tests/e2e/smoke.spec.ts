/**
 * CA-03 (spec 001 5.1): the production build opened at ?scene=r1&mode=B shows a WebGL 2 canvas, receives at least one
 * `frame` from the Worker and logs no console error within 10 s. Run by `npm run test:e2e` (playwright.config.ts serves
 * `npm run build && npm run preview` on :4173). Headed Chrome, real GPU.
 *
 * "At least 1 frame received from the Worker" is read from the PerfProbe export (I3, `&perf=1`): `frames` non empty.
 * If render-dev exposes a dedicated counter, replace `receivedFrames` below (single place).
 */
import { expect, test } from "@playwright/test";

const OBSERVATION_MS = 10_000;

test("CA-03 smoke: r1 / mode B shows a WebGL2 canvas, receives frames, no console error in 10 s", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));

  await page.goto("/?scene=r1&mode=B&perf=1");
  await page.waitForSelector("canvas", { timeout: OBSERVATION_MS });

  const webgl2 = await page.evaluate(() => {
    const canvas = document.querySelector("canvas");
    if (canvas === null) return { present: false, webgl2: false };
    const gl = (canvas as HTMLCanvasElement).getContext("webgl2");
    // getContext returns the existing context of the renderer (same type), or null if it was created with another API.
    return { present: true, webgl2: gl !== null && typeof (gl as WebGL2RenderingContext).createVertexArray === "function" };
  });
  expect(webgl2.present, "canvas present").toBe(true);
  expect(webgl2.webgl2, "canvas uses a WebGL 2 context").toBe(true);

  await expect
    .poll(
      () =>
        page.evaluate(() => {
          // window.__pandoraPerf exposes getReport() (I3); `frames` is an object, not an array, and the report
          // counters carry the bridge counter of `frame` messages received from the Worker.
          const p = (window as unknown as { __pandoraPerf?: { getReport(): { counters: Record<string, number> } } }).__pandoraPerf;
          return p?.getReport().counters["framesReceived"] ?? 0;
        }),
      { timeout: OBSERVATION_MS, message: "at least one frame from the Worker (PerfProbe counters.framesReceived)" },
    )
    .toBeGreaterThan(0);

  await page.waitForTimeout(OBSERVATION_MS);
  expect(errors, "console errors within the observation window").toEqual([]);
});
