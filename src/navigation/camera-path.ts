/**
 * Scripted camera path of the prototype (budget-performance.md 6.1): 3 x 20 s,
 *  (a) overview pulling back to beyond Jupiter's orbit, particles visible;
 *  (b) Earth close-up, disc (atmosphere included) about one third of the screen height;
 *  (c) Saturn follow, rings visible, belt side of the sky.
 * Poses are defined relative to the (moving) bodies and computed in float64 from interpolated
 * positions, so they stay valid at any warp. Pure functions of (time, body positions): testable in Node.
 *
 * Segments b and c use a Sun-relative frame (the camera follows the body's heliocentric motion) so the
 * lit phase stays constant at 1 yr/s instead of sweeping around the body 6 degrees per frame.
 */
import { CAMERA_VFOV_DEG, type CameraPose } from "./camera-pose.ts";
import { add, cross, dot, length, lerp, normalize, scale, smoothstep, sub, type Vec3 } from "./vec3.ts";
import { resolveBodyIndex } from "./body-lookup.ts";

export type PathId = "full" | "a" | "b" | "c";

export const SEGMENT_DURATION_S = 20;
const SEGMENT_COUNT = 3;
/** Half width of the cross-fade around the boundary between two segments, s. */
const BLEND_HALF_S = 1.5;

const AU_M = 149_597_870_700;
const DEG = Math.PI / 180;
/** Mean obliquity of the ecliptic at J2000 (IAU 2006), rad. */
const OBLIQUITY_RAD = (84381.406 / 3600) * DEG;

/** North ecliptic pole in ICRF; used as camera up and as the reference "north". */
export const ECLIPTIC_NORTH: Vec3 = [0, -Math.sin(OBLIQUITY_RAD), Math.cos(OBLIQUITY_RAD)];
const ECLIPTIC_X: Vec3 = [1, 0, 0];
const ECLIPTIC_Y: Vec3 = cross(ECLIPTIC_NORTH, ECLIPTIC_X);

/** Overview: distance from the Sun at start / end of segment (a), au; elevation above the ecliptic. */
const OVERVIEW_START_AU = 3;
const OVERVIEW_END_AU = 14;
const OVERVIEW_ELEVATION_RAD = 35 * DEG;

/** Distance so that a sphere of radius R spans `fraction` of the vertical field of view. */
export function distanceForScreenFraction(radiusM: number, fraction: number): number {
  return radiusM / Math.sin((CAMERA_VFOV_DEG * DEG * fraction) / 2);
}

export interface CameraPathBody {
  readonly id: string;
  readonly radiusM: number;
}

export interface CameraPathConfig {
  readonly bodies: readonly CameraPathBody[];
  /** Spin axis (unit, ICRF) of a body, or null when unknown. */
  readonly poleOf: (bodyId: string) => Vec3 | null;
}

/** Position of body `index` in the current interpolated state, m. */
export type BodyPositionSource = (bodyIndex: number) => Vec3;

export class CameraPath {
  private readonly sun: number;
  private readonly earth: number;
  private readonly saturn: number;
  private readonly earthRadiusM: number;
  private readonly saturnRadiusM: number;
  private readonly saturnPole: Vec3;

  constructor(config: CameraPathConfig) {
    const ids = config.bodies.map((b) => b.id);
    const find = (key: string): number => {
      const i = resolveBodyIndex(ids, key);
      if (i < 0) throw new Error(`camera path needs body "${key}", not in [${ids.join(", ")}]`);
      return i;
    };
    this.sun = find("sun");
    this.earth = find("earth");
    this.saturn = find("saturn");
    this.earthRadiusM = config.bodies[this.earth].radiusM;
    this.saturnRadiusM = config.bodies[this.saturn].radiusM;
    this.saturnPole = config.poleOf(config.bodies[this.saturn].id) ?? ECLIPTIC_NORTH;
  }

  /** Length of one pass of the path, s (full = 3 segments; a, b, c = one segment, ping-pong looped). */
  durationS(path: PathId): number {
    return path === "full" ? SEGMENT_COUNT * SEGMENT_DURATION_S : SEGMENT_DURATION_S;
  }

  /** Pose at path time `tS` (>= 0). `full` holds its last pose after 60 s; a, b, c loop back and forth. */
  poseAt(path: PathId, tS: number, positionOf: BodyPositionSource): CameraPose {
    const t = Math.max(0, tS);
    if (path === "full") return this.fullPose(Math.min(t, this.durationS("full")), positionOf);
    const index = path === "a" ? 0 : path === "b" ? 1 : 2;
    const phase = t % (2 * SEGMENT_DURATION_S);
    const local = phase < SEGMENT_DURATION_S ? phase : 2 * SEGMENT_DURATION_S - phase;
    return this.segmentPose(index, local, positionOf);
  }

  private fullPose(t: number, positionOf: BodyPositionSource): CameraPose {
    const k = Math.min(SEGMENT_COUNT - 1, Math.floor(t / SEGMENT_DURATION_S));
    const nearest = Math.round(t / SEGMENT_DURATION_S); // boundary index 0..3
    const boundary = nearest * SEGMENT_DURATION_S;
    if (nearest >= 1 && nearest <= SEGMENT_COUNT - 1 && Math.abs(t - boundary) < BLEND_HALF_S) {
      const s = smoothstep((t - (boundary - BLEND_HALF_S)) / (2 * BLEND_HALF_S));
      const from = this.segmentPose(nearest - 1, t - (boundary - SEGMENT_DURATION_S), positionOf);
      const to = this.segmentPose(nearest, t - boundary, positionOf);
      return blendPoses(from, to, s);
    }
    return this.segmentPose(k, t - k * SEGMENT_DURATION_S, positionOf);
  }

  private segmentPose(index: number, localS: number, positionOf: BodyPositionSource): CameraPose {
    const u = Math.min(1, Math.max(0, localS / SEGMENT_DURATION_S));
    switch (index) {
      case 0:
        return this.overview(u, positionOf);
      case 1:
        return this.earthCloseUp(u, positionOf);
      default:
        return this.saturnFollow(u, positionOf);
    }
  }

  private overview(u: number, positionOf: BodyPositionSource): CameraPose {
    const sun = positionOf(this.sun);
    const eased = smoothstep(u);
    const distanceM = AU_M * OVERVIEW_START_AU * (OVERVIEW_END_AU / OVERVIEW_START_AU) ** eased;
    const azimuth = 0.3 + 0.8 * u;
    const c = Math.cos(OVERVIEW_ELEVATION_RAD);
    const horizontal = add(scale(ECLIPTIC_X, Math.cos(azimuth)), scale(ECLIPTIC_Y, Math.sin(azimuth)));
    const dir = add(scale(horizontal, c), scale(ECLIPTIC_NORTH, Math.sin(OVERVIEW_ELEVATION_RAD)));
    return { positionM: add(sun, scale(dir, distanceM)), targetM: sun, up: ECLIPTIC_NORTH };
  }

  private earthCloseUp(u: number, positionOf: BodyPositionSource): CameraPose {
    const earth = positionOf(this.earth);
    const sunDir = normalize(sub(positionOf(this.sun), earth));
    const distanceM = distanceForScreenFraction(this.earthRadiusM, 1 / 3);
    const offset = sunRelativeOffset(sunDir, ECLIPTIC_NORTH, (60 + 30 * u) * DEG, 15 * DEG, distanceM);
    return { positionM: add(earth, offset), targetM: earth, up: ECLIPTIC_NORTH };
  }

  private saturnFollow(u: number, positionOf: BodyPositionSource): CameraPose {
    const saturn = positionOf(this.saturn);
    const sunDir = normalize(sub(positionOf(this.sun), saturn));
    const distanceM = 6 * this.saturnRadiusM;
    const offset = sunRelativeOffset(sunDir, this.saturnPole, (100 + 20 * u) * DEG, 25 * DEG, distanceM);
    return { positionM: add(saturn, offset), targetM: saturn, up: ECLIPTIC_NORTH };
  }
}

/**
 * Offset from a body, in a frame made of the Sun direction projected on the equatorial plane of
 * `pole`: `thetaRad` is the azimuth from the Sun direction, `elevationRad` the angle above that plane.
 */
export function sunRelativeOffset(sunDir: Vec3, pole: Vec3, thetaRad: number, elevationRad: number, distanceM: number): Vec3 {
  const n = normalize(pole);
  const w = normalize(cross(n, sunDir));
  const uAxis = cross(w, n);
  const ce = Math.cos(elevationRad);
  const planar = add(scale(uAxis, Math.cos(thetaRad)), scale(w, Math.sin(thetaRad)));
  return scale(add(scale(planar, ce), scale(n, Math.sin(elevationRad))), distanceM);
}

/**
 * Cross-fade between two poses (dezoom, traverse, zoom of sequences.md 5, smooth at both ends): the
 * look-at point moves linearly from one target to the other; the camera distance to it goes from the
 * source distance to the destination distance in log space (constant zoom rate), bulging to half the
 * target separation at mid-way so both bodies stay in view; the direction is a normalised lerp.
 */
export function blendPoses(from: CameraPose, to: CameraPose, s: number): CameraPose {
  const target = lerp(from.targetM, to.targetM, s);
  const relFrom = sub(from.positionM, from.targetM);
  const relTo = sub(to.positionM, to.targetM);
  const dFrom = length(relFrom);
  const dTo = length(relTo);
  const mixed = lerp(scale(relFrom, 1 / dFrom), scale(relTo, 1 / dTo), s);
  const mixedLen = length(mixed);
  const dir = mixedLen > 1e-9 ? scale(mixed, 1 / mixedLen) : scale(relTo, 1 / dTo);
  const lnFrom = Math.log(dFrom);
  const lnTo = Math.log(dTo);
  const lnMid = (lnFrom + lnTo) / 2;
  const separationM = length(sub(to.targetM, from.targetM));
  const lnBulge = Math.max(lnMid, Math.log(Math.max(1, 0.5 * separationM))) - lnMid;
  const bump = Math.sin(Math.PI * s) ** 2;
  const distance = Math.exp(lnFrom + (lnTo - lnFrom) * s + lnBulge * bump);
  const up = normalize(lerp(from.up, to.up, s));
  return { positionM: add(target, scale(dir, distance)), targetM: target, up };
}

/** Angle between the view direction and `up`, rad (guard against a degenerate look-at). */
export function viewUpAngle(pose: CameraPose): number {
  const view = normalize(sub(pose.targetM, pose.positionM));
  return Math.acos(Math.min(1, Math.max(-1, dot(view, pose.up))));
}
