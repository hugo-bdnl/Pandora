/** CA-31 report helpers (pure). The micro-benchmark itself is run by run-microbench.ts, not by Vitest. */
import { describe, expect, it } from "vitest";
import { compareWithHypothesis, renderMicrobenchTable } from "./microbench-report.ts";
import type { MicrobenchDocument } from "./microbench-report.ts";

const r = (label: string, v: number) => ({ label, interactionsPerEval: 1, runs: 5, interactionsPerSRuns: [v], medianInteractionsPerS: v });

describe("CA-31 report", () => {
  it("classifies against the 1-3e8 hypothesis", () => {
    expect(compareWithHypothesis(5e7)).toBe("below");
    expect(compareWithHypothesis(2e8)).toBe("within");
    expect(compareWithHypothesis(5e8)).toBe("above");
  });
  it("renders a row per case with 'non mesuré' when the Chrome column is absent", () => {
    const doc: MicrobenchDocument = {
      ca: "CA-31", node: "v25", platform: "win32/x64", chromeVersion: null, runsPerCase: 5, hypothesisPerCoreInteractionsPerS: [1e8, 3e8], measuredAt: "",
      nodeMain: [r("massive N=14", 2e8)], nodeWorker: [r("massive N=14", 1.9e8)], chromeWorker: null,
    };
    const t = renderMicrobenchTable(doc);
    expect(t).toContain("| massive N=14 | 200.0 M/s | 190.0 M/s | non mesuré | within |");
  });
});
