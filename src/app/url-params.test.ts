import { describe, expect, it } from "vitest";
import { DEFAULT_LEAD_FRAMES } from "../contracts/index.ts";
import { parseAppParams } from "./url-params.ts";

const ok = (search: string, cores = 12) => {
  const r = parseAppParams(search, cores);
  if (!r.ok) throw new Error(r.errors.join("; "));
  return r.params;
};
const errors = (search: string) => {
  const r = parseAppParams(search, 12);
  if (r.ok) throw new Error("expected refusal");
  return r.errors;
};

describe("parseAppParams (I4)", () => {
  it("applies the documented defaults", () => {
    expect(ok("")).toEqual({
      scene: "r1",
      mode: "B",
      k: 9, // max(1, 12 - 3)
      path: "full",
      logDepth: true,
      perf: false,
      warpYearsPerS: 1,
      eps: 1e-9,
      sim: "real",
      leadFrames: DEFAULT_LEAD_FRAMES,
    });
    expect(ok("", 2).k).toBe(1);
    expect(ok("", 1).k).toBe(1);
  });

  it("reads every parameter", () => {
    const p = ok("?scene=bench&mode=C&k=4&path=b&logdepth=0&perf=1&warp=0.5&eps=1e-7");
    expect(p).toMatchObject({ scene: "bench", mode: "C", k: 4, path: "b", logDepth: false, perf: true, warpYearsPerS: 0.5, eps: 1e-7 });
  });

  it("refuses invalid values explicitly, naming the parameter and the value", () => {
    expect(errors("?scene=r2")[0]).toContain('scene="r2"');
    expect(errors("?mode=D")[0]).toContain("A|B|C");
    expect(errors("?k=0")[0]).toContain('k="0"');
    expect(errors("?k=2.5")[0]).toContain('k="2.5"');
    expect(errors("?k=-3")[0]).toContain("integer >= 1");
    expect(errors("?path=x")[0]).toContain("full|a|b|c");
    expect(errors("?logdepth=yes")[0]).toContain("1|0");
    expect(errors("?perf=true")[0]).toContain("1|0");
    expect(errors("?warp=0")[0]).toContain("> 0");
    expect(errors("?warp=")[0]).toContain("warp");
    expect(errors("?warp=abc")[0]).toContain("warp");
    expect(errors("?warp=Infinity")[0]).toContain("warp");
    expect(errors("?eps=-1e-9")[0]).toContain("eps");
    expect(errors("?lead=0")[0]).toContain("lead");
  });

  it("bounds eps to [1e-16, 1e-3] and k to [1, hardwareConcurrency]", () => {
    expect(ok("?eps=1e-16").eps).toBe(1e-16);
    expect(ok("?eps=1e-3").eps).toBe(1e-3);
    expect(errors("?eps=1e-17")[0]).toContain("[1e-16, 0.001]");
    expect(errors("?eps=0.01")[0]).toContain('eps="0.01"');
    expect(ok("?k=12").k).toBe(12);
    expect(errors("?k=13")[0]).toContain("[1, 12]");
    expect(parseAppParams("?k=64", Number.NaN).ok).toBe(true);
    expect(parseAppParams("?k=65", Number.NaN).ok).toBe(false);
  });

  it("refuses unknown and duplicated parameters, and reports all problems at once", () => {
    expect(errors("?wrap=2")[0]).toContain('unknown parameter "wrap"');
    expect(errors("?mode=A&mode=B")).toContain('parameter "mode" given more than once');
    expect(errors("?scene=zz&mode=Q&k=0")).toHaveLength(3);
  });
});
