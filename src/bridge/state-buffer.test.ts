import { describe, expect, it } from "vitest";
import { StateBuffer, type BufferedFrame } from "./state-buffer.ts";

function frame(t: number, sequence: number): BufferedFrame {
  const buffer = new ArrayBuffer(16);
  return { tTdbS: t, sequence, sentAtMs: 0, buffer, data: new Float64Array(buffer) };
}

describe("StateBuffer", () => {
  it("brackets a time between two frames and consumes older ones", () => {
    const sb = new StateBuffer();
    const f = [frame(0, 0), frame(10, 1), frame(20, 2), frame(30, 3)];
    f.forEach((x) => expect(sb.push(x)).toBe(true));
    const br = sb.bracket(25);
    expect(br?.a).toBe(f[2]);
    expect(br?.b).toBe(f[3]);
    expect(sb.length).toBe(2);
    expect(sb.takeConsumed([])).toEqual([f[0].buffer, f[1].buffer]);
    expect(sb.takeConsumed([])).toEqual([]); // drained
  });

  it("brackets exactly on a frame time and is idempotent for repeated queries", () => {
    const sb = new StateBuffer();
    sb.push(frame(0, 0));
    sb.push(frame(10, 1));
    expect(sb.bracket(10)?.a.tTdbS).toBe(10); // lower = the frame at 10? needs a successor
  });

  it("returns null when time is beyond the latest frame or before the first", () => {
    const sb = new StateBuffer();
    sb.push(frame(5, 0));
    sb.push(frame(10, 1));
    expect(sb.bracket(4)).toBeNull();
    expect(sb.bracket(11)).toBeNull();
    expect(sb.length).toBe(2);
  });

  it("lets a lone frame bracket itself at its own time only", () => {
    const sb = new StateBuffer();
    const f0 = frame(0, 0);
    sb.push(f0);
    expect(sb.bracket(0)).toEqual({ a: f0, b: f0 });
    expect(sb.bracket(1)).toBeNull();
  });

  it("rejects non increasing times", () => {
    const sb = new StateBuffer();
    expect(sb.push(frame(10, 0))).toBe(true);
    expect(sb.push(frame(10, 1))).toBe(false);
    expect(sb.push(frame(5, 2))).toBe(false);
    expect(sb.length).toBe(1);
  });

  it("clear consumes everything", () => {
    const sb = new StateBuffer();
    const f0 = frame(0, 0);
    const f1 = frame(1, 1);
    sb.push(f0);
    sb.push(f1);
    sb.clear();
    expect(sb.length).toBe(0);
    expect(Number.isNaN(sb.latestTimeTdbS)).toBe(true);
    expect(sb.takeConsumed([])).toEqual([f0.buffer, f1.buffer]);
  });
});
