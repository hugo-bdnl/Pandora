import { describe, expect, it } from "vitest";
import { AU_M, GM_SUN_M3_PER_S2 } from "../constants/constants.ts";
import { Ias15Integrator } from "../integrators/ias15.ts";
import type { RingEntry } from "../particles/polynomial-ring.ts";
import { MassiveTrack } from "./massive-track.ts";

const MU = GM_SUN_M3_PER_S2;

function integrator(): Ias15Integrator {
  const it = new Ias15Integrator({ eps: 1e-9, pn: true });
  const r = 0.4 * AU_M;
  it.reset({
    tTdbS: 1e9,
    positionM: new Float64Array([0, 0, 0, r, 0, 0, 0, 2 * r, 0]),
    velocityMPerS: new Float64Array([0, 0, 0, 0, Math.sqrt(MU / r), 0, -Math.sqrt(MU / (2 * r)), 0, 0]),
    gmM3PerS2: new Float64Array([MU, 2e22, 3e15]),
    primaryIndex: 0,
  });
  return it;
}

function sameEntries(a: MassiveTrack, b: MassiveTrack): void {
  expect(a.ring.length).toBe(b.ring.length);
  for (let i = 0; i < a.ring.length; i++) {
    const ea = a.ring.entry(i).packed;
    const eb = b.ring.entry(i).packed;
    expect(ea.length).toBe(eb.length);
    for (let k = 0; k < ea.length; k++) expect(Object.is(ea[k], eb[k]), `entry ${i} float ${k}`).toBe(true);
  }
}

describe("MassiveTrack", () => {
  it("advanceToCover takes natural steps until the integrator covers the target and reports every new entry", () => {
    const track = new MassiveTrack(integrator(), true);
    const pushed: RingEntry[] = [];
    track.advanceToCover(1e9 + 90 * 86_400, (e) => pushed.push(e));
    expect(track.timeTdbS).toBeGreaterThanOrEqual(1e9 + 90 * 86_400);
    expect(pushed.length).toBe(track.ring.length);
    expect(track.ring.endTdbS).toBeGreaterThanOrEqual(1e9 + 90 * 86_400 - 1e-3);
    expect(pushed.every((e) => e.resume !== null)).toBe(true);
    // Idempotent: nothing more to do.
    track.advanceToCover(1e9 + 80 * 86_400, () => {
      throw new Error("must not push");
    });
  });

  it("cutAt ends exactly at the target, with the same result whether the ring already covered it or not", () => {
    const tCut = 1e9 + 41.3 * 86_400;
    const ahead = new MassiveTrack(integrator(), true);
    ahead.advanceToCover(1e9 + 100 * 86_400, () => {});
    const truncated: number[] = [];
    ahead.cutAt(tCut, (t0) => truncated.push(t0), () => {});
    const lazy = new MassiveTrack(integrator(), true);
    lazy.advanceToCover(1e9 + 20 * 86_400, () => {});
    lazy.cutAt(tCut, () => {}, () => {});
    expect(ahead.timeTdbS).toBe(tCut);
    expect(lazy.timeTdbS).toBe(tCut);
    expect(truncated.length).toBe(1);
    sameEntries(ahead, lazy);
    const sa = ahead.integrator.state();
    const sb = lazy.integrator.state();
    for (let i = 0; i < sa.positionM.length; i++) expect(Object.is(sa.positionM[i], sb.positionM[i])).toBe(true);
    // The ring now ends at the cut and the next natural step starts there.
    expect(Math.abs(ahead.ring.endTdbS - tCut)).toBeLessThan(1e-3);
  });

  it("stepOnce (pre-integration, one step at a time) gives the entries of advanceToCover and a cut in the middle of the pre-integrated span is unchanged (A14)", () => {
    const blockEnd = 1e9 + 32 * 86_400;
    const preEnd = 1e9 + 64 * 86_400;
    const reference = new MassiveTrack(integrator(), true);
    const stepwise = new MassiveTrack(integrator(), true);
    // Reference written out here (no use of the track's own stepping): step, then copy into the ring.
    while (reference.integrator.timeTdbS < preEnd) {
      const resume = reference.integrator.snapshot();
      reference.integrator.step();
      reference.ring.push(reference.integrator.livePolynomial(), resume);
    }
    let taken = 0;
    while (stepwise.timeTdbS < preEnd) {
      stepwise.stepOnce(() => {
        taken++;
      });
    }
    expect(taken).toBe(reference.ring.length);
    sameEntries(reference, stepwise);
    const tCut = blockEnd + 5.7 * 86_400;
    const noPre = new MassiveTrack(integrator(), true);
    noPre.advanceToCover(blockEnd, () => {});
    for (const track of [reference, stepwise, noPre]) track.cutAt(tCut, () => {}, () => {});
    sameEntries(reference, noPre);
    sameEntries(stepwise, noPre);
    const sa = stepwise.integrator.state();
    const sb = noPre.integrator.state();
    for (let i = 0; i < sa.positionM.length; i++) expect(Object.is(sa.positionM[i], sb.positionM[i])).toBe(true);
    for (let i = 0; i < sa.velocityMPerS.length; i++) expect(Object.is(sa.velocityMPerS[i], sb.velocityMPerS[i])).toBe(true);
  }, 60_000);

  it("cutAt on a step boundary and the continuation afterwards are deterministic", () => {
    const a = new MassiveTrack(integrator(), true);
    a.advanceToCover(1e9 + 30 * 86_400, () => {});
    const boundary = a.ring.entry(3).t0TdbS;
    a.cutAt(boundary, () => {}, () => {});
    expect(a.timeTdbS).toBe(boundary);
    a.advanceToCover(boundary + 20 * 86_400, () => {});
    const b = new MassiveTrack(integrator(), true);
    b.advanceToCover(1e9 + 30 * 86_400, () => {});
    b.cutAt(boundary, () => {}, () => {});
    b.advanceToCover(boundary + 20 * 86_400, () => {});
    sameEntries(a, b);
  });

  it("stateAtInto reads the dense output of the entry containing the time", () => {
    const track = new MassiveTrack(integrator(), false);
    track.advanceToCover(1e9 + 30 * 86_400, () => {});
    const pos = new Float64Array(9);
    const vel = new Float64Array(9);
    const t = track.ring.entry(5).t0TdbS + 0.5 * track.ring.entry(5).dtS;
    track.stateAtInto(t, pos, vel);
    const check = integrator();
    check.stepTo(t);
    const s = check.state();
    // Dense output and a step cut at t agree to the integration accuracy (metres at most over 40 days).
    for (let i = 0; i < 9; i++) expect(Math.abs(pos[i]! - s.positionM[i]!)).toBeLessThan(1);
  });

  it("without resume states a cut inside the ring is refused", () => {
    const track = new MassiveTrack(integrator(), false);
    track.advanceToCover(1e9 + 30 * 86_400, () => {});
    expect(() => track.cutAt(1e9 + 10 * 86_400, () => {}, () => {})).toThrow(Error);
  });
});
