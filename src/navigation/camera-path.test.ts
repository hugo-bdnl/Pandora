import { describe, expect, it } from "vitest";
import { CAMERA_VFOV_DEG } from "./camera-pose.ts";
import {
  CameraPath,
  ECLIPTIC_NORTH,
  SEGMENT_DURATION_S,
  blendPoses,
  distanceForScreenFraction,
  sunRelativeOffset,
  viewUpAngle,
  type BodyPositionSource,
} from "./camera-path.ts";
import { resolveBodyIndex } from "./body-lookup.ts";
import { dot, length, normalize, sub, type Vec3 } from "./vec3.ts";

const AU = 149_597_870_700;
const R_EARTH = 6_371_008.4;
const R_SATURN = 58_232_000;

const bodies = [
  { id: "sun", radiusM: 695_700_000 },
  { id: "earth", radiusM: R_EARTH },
  { id: "saturn", radiusM: R_SATURN },
];
const SATURN_POLE: Vec3 = normalize([0.0789, 0.0659, 0.9947]); // approx (RA 40.6, Dec 83.5)

/** Bodies on circular orbits in the ecliptic plane around a fixed Sun at the origin. */
function positions(tSim: number): BodyPositionSource {
  const eps = (84381.406 / 3600) * (Math.PI / 180);
  const turn = (a: number, w: number): Vec3 => [
    a * Math.cos(w * tSim),
    a * Math.sin(w * tSim) * Math.cos(eps),
    a * Math.sin(w * tSim) * Math.sin(eps),
  ];
  const year = 2 * Math.PI / (365.25 * 86400);
  return (i) => (i === 0 ? [0, 0, 0] : i === 1 ? turn(AU, year) : turn(9.5 * AU, year / 29.4));
}

const path = new CameraPath({ bodies, poleOf: (id) => (id === "saturn" ? SATURN_POLE : null) });

describe("resolveBodyIndex", () => {
  it("matches exact ids, then ids with a non-letter suffix, never a longer name", () => {
    const ids = ["sun", "earth-moon-barycenter", "moon", "mars", "marsh"];
    expect(resolveBodyIndex(ids, "sun")).toBe(0);
    expect(resolveBodyIndex(ids, "earth")).toBe(1);
    expect(resolveBodyIndex(ids, "mars")).toBe(3);
    expect(resolveBodyIndex(ids, "venus")).toBe(-1);
  });
});

describe("CameraPath", () => {
  it("throws when a required body is missing", () => {
    expect(() => new CameraPath({ bodies: [bodies[0]], poleOf: () => null })).toThrow(/earth/);
  });

  it("reports 60 s for the full path and 20 s for single segments", () => {
    expect(path.durationS("full")).toBe(60);
    expect(path.durationS("b")).toBe(20);
  });

  it("(a) pulls back from 3 au to 14 au around the Sun", () => {
    const p = positions(0);
    const start = path.poseAt("a", 0, p);
    const end = path.poseAt("a", SEGMENT_DURATION_S, p);
    expect(length(sub(start.positionM, start.targetM)) / AU).toBeCloseTo(3, 6);
    expect(length(sub(end.positionM, end.targetM)) / AU).toBeCloseTo(14, 6);
    // Jupiter's orbit (5.2 au) fits in the vertical field of view at the end.
    expect(14 * Math.tan((CAMERA_VFOV_DEG * Math.PI) / 360)).toBeGreaterThan(5.2);
  });

  it("(b) frames Earth over about one third of the screen height, with atmosphere", () => {
    const p = positions(1e7);
    for (const t of [0, 10, 20]) {
      const pose = path.poseAt("b", t, p);
      const d = length(sub(pose.positionM, pose.targetM));
      const angularDiameter = 2 * Math.asin(R_EARTH / d);
      expect(angularDiameter / ((CAMERA_VFOV_DEG * Math.PI) / 180)).toBeCloseTo(1 / 3, 6);
      expect(pose.targetM).toEqual(p(1));
    }
    expect(distanceForScreenFraction(R_EARTH, 1 / 3) / R_EARTH).toBeCloseTo(7.66, 1);
  });

  it("(b) keeps the lit phase constant while the Earth moves (Sun-relative frame)", () => {
    const phaseAngle = (tSim: number) => {
      const p = positions(tSim);
      const pose = path.poseAt("b", 5, p);
      const toSun = normalize(sub(p(0), p(1)));
      const toCam = normalize(sub(pose.positionM, pose.targetM));
      return Math.acos(dot(toSun, toCam));
    };
    expect(phaseAngle(0)).toBeCloseTo(phaseAngle(2.2e7), 9);
  });

  it("(c) looks at Saturn from 25 degrees above its ring plane at 6 radii", () => {
    const p = positions(3e8);
    const pose = path.poseAt("c", 7, p);
    const rel = sub(pose.positionM, pose.targetM);
    expect(length(rel) / R_SATURN).toBeCloseTo(6, 6);
    const elevation = Math.asin(dot(normalize(rel), SATURN_POLE));
    expect((elevation * 180) / Math.PI).toBeCloseTo(25, 6);
  });

  it("full path is continuous at both ends of each cross-fade and across the whole path", () => {
    const p = positions(0);
    for (const t of [18.5, 21.5, 38.5, 41.5]) {
      const before = path.poseAt("full", t - 1e-7, p);
      const after = path.poseAt("full", t + 1e-7, p);
      const dist = length(sub(before.positionM, before.targetM));
      expect(length(sub(after.positionM, before.positionM)) / dist).toBeLessThan(1e-5);
      expect(length(sub(after.targetM, before.targetM)) / dist).toBeLessThan(1e-5);
    }
    // No teleport inside a cross-fade: a 10 ms step never exceeds 5 % of the cross-fade span.
    const span = length(sub(p(1), p(2)));
    let prev = path.poseAt("full", 38, p);
    for (let t = 38.01; t <= 42; t += 0.01) {
      const pose = path.poseAt("full", t, p);
      expect(length(sub(pose.positionM, prev.positionM))).toBeLessThan(0.05 * span);
      prev = pose;
    }
  });

  it("full path never puts the camera inside a body and never looks along 'up'", () => {
    const p = positions(1.2e8);
    for (let t = 0; t <= 60; t += 0.25) {
      const pose = path.poseAt("full", t, p);
      for (let i = 0; i < bodies.length; i++) {
        const dist = length(sub(pose.positionM, p(i)));
        expect(dist).toBeGreaterThan(bodies[i].radiusM * 1.5);
      }
      const a = viewUpAngle(pose);
      expect(a).toBeGreaterThan(0.1);
      expect(a).toBeLessThan(Math.PI - 0.1);
      expect(Number.isFinite(length(pose.positionM))).toBe(true);
    }
  });

  it("holds the last pose after 60 s and ping-pongs single segments", () => {
    const p = positions(0);
    expect(path.poseAt("full", 99, p)).toEqual(path.poseAt("full", 60, p));
    expect(path.poseAt("a", 25, p).positionM).toEqual(path.poseAt("a", 15, p).positionM);
    expect(path.poseAt("a", 40, p).positionM).toEqual(path.poseAt("a", 0, p).positionM);
  });

  it("blendPoses returns the end points and moves the camera in log distance", () => {
    const a = { positionM: [1e12, 0, 0] as Vec3, targetM: [0, 0, 0] as Vec3, up: ECLIPTIC_NORTH };
    const b = { positionM: [0, 1e6, 0] as Vec3, targetM: [0, 0, 0] as Vec3, up: ECLIPTIC_NORTH };
    expect(blendPoses(a, b, 0).positionM[0]).toBeCloseTo(1e12, 0);
    expect(length(blendPoses(a, b, 1).positionM)).toBeCloseTo(1e6, 3);
    expect(length(blendPoses(a, b, 0.5).positionM)).toBeCloseTo(1e9, -3);
  });

  it("sunRelativeOffset is orthogonal-consistent: unit distance and requested elevation", () => {
    const off = sunRelativeOffset(normalize([1, 0.2, 0.1]), ECLIPTIC_NORTH, 1.1, 0.3, 5);
    expect(length(off)).toBeCloseTo(5, 12);
    expect(Math.asin(dot(normalize(off), ECLIPTIC_NORTH))).toBeCloseTo(0.3, 12);
  });
});
