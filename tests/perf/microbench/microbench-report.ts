/** Rendering of the CA-31 results as the Annex A table "Micro-banc" (pure, unit-tested). */
import type { BenchResult } from "../../../tools/microbench/force-kernel-bench.ts";

/** Budget-performance.md section 3: NON VERIFIED hypothesis, 1-3 x 10^8 pair interactions/s/core. */
export const HYPOTHESIS_RANGE_PER_S = [1e8, 3e8] as const;

export interface MicrobenchDocument {
  readonly ca: "CA-31";
  readonly node: string;
  readonly platform: string;
  readonly chromeVersion: string | null;
  readonly runsPerCase: number;
  readonly hypothesisPerCoreInteractionsPerS: readonly [number, number];
  readonly measuredAt: string;
  readonly nodeMain: readonly BenchResult[];
  readonly nodeWorker: readonly BenchResult[];
  readonly chromeWorker: readonly BenchResult[] | null;
}

const mega = (x: number | undefined): string => (x === undefined ? "non mesuré" : `${(x / 1e6).toFixed(1)} M/s`);

/** Position of a throughput relative to the 1-3e8 band: "below" / "within" / "above". */
export function compareWithHypothesis(interactionsPerS: number): "below" | "within" | "above" {
  const [lo, hi] = HYPOTHESIS_RANGE_PER_S;
  return interactionsPerS < lo ? "below" : interactionsPerS > hi ? "above" : "within";
}

export function renderMicrobenchTable(doc: MicrobenchDocument): string {
  const lines = ["| Cas | Node (interactions/s) | Worker Node (interactions/s) | Worker Chrome (interactions/s) | Hypothèse 1–3 × 10⁸ |", "|---|---|---|---|---|"];
  for (const r of doc.nodeMain) {
    const w = doc.nodeWorker.find((x) => x.label === r.label);
    const c = doc.chromeWorker?.find((x) => x.label === r.label);
    const ref = c?.medianInteractionsPerS ?? w?.medianInteractionsPerS ?? r.medianInteractionsPerS;
    lines.push(`| ${r.label} | ${mega(r.medianInteractionsPerS)} | ${mega(w?.medianInteractionsPerS)} | ${mega(c?.medianInteractionsPerS)} | ${compareWithHypothesis(ref)} |`);
  }
  return lines.join("\n");
}
