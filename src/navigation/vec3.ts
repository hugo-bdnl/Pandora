/** Float64 3-vector helpers (immutable tuples). Navigation runs once per frame: clarity over allocation. */
export type Vec3 = readonly [number, number, number];

export const ZERO: Vec3 = [0, 0, 0];

export const add = (a: Vec3, b: Vec3): Vec3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const scale = (a: Vec3, k: number): Vec3 => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a: Vec3, b: Vec3): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
export const length = (a: Vec3): number => Math.hypot(a[0], a[1], a[2]);
export const lerp = (a: Vec3, b: Vec3, s: number): Vec3 => [
  a[0] + (b[0] - a[0]) * s,
  a[1] + (b[1] - a[1]) * s,
  a[2] + (b[2] - a[2]) * s,
];

/** Unit vector; throws on a zero or non finite vector (a zero direction is a programming error). */
export function normalize(a: Vec3): Vec3 {
  const n = length(a);
  if (!(n > 0) || !Number.isFinite(n)) throw new RangeError(`cannot normalize vector [${a.join(", ")}]`);
  return [a[0] / n, a[1] / n, a[2] / n];
}

/** Hermite smoothstep on [0,1] (zero slope at both ends). */
export const smoothstep = (s: number): number => {
  const x = Math.min(1, Math.max(0, s));
  return x * x * (3 - 2 * x);
};
