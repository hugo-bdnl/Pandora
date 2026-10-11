/**
 * Conserved quantities of an N-body state with GM weights (docs/physics/validation.md, "Conservation").
 * Energy is E/G = sum 1/2 mu_i v_i^2 - sum_{i<j} mu_i mu_j / r_ij (G cancels in the relative drift).
 * All sums are Neumaier-compensated so that the test-side rounding stays far below TOL-15 (1e-13).
 */
export class CompensatedSum {
  private sum = 0;
  private c = 0;
  add(x: number): void {
    const t = this.sum + x;
    this.c += Math.abs(this.sum) >= Math.abs(x) ? this.sum - t + x : x - t + this.sum;
    this.sum = t;
  }
  get value(): number {
    return this.sum + this.c;
  }
}

export interface Invariants {
  readonly energy: number;
  readonly angularMomentum: readonly [number, number, number];
  readonly momentum: readonly [number, number, number];
  /** sum |mu_i v_i|, normalisation of TOL-12. */
  readonly momentumScale: number;
  readonly totalMu: number;
  /** mu-weighted centre of position, m. */
  readonly barycentreM: readonly [number, number, number];
}

export function computeInvariants(positionM: Float64Array, velocityMPerS: Float64Array, gm: readonly number[]): Invariants {
  const n = gm.length;
  const kinetic = new CompensatedSum();
  const potential = new CompensatedSum();
  const L = [new CompensatedSum(), new CompensatedSum(), new CompensatedSum()] as const;
  const P = [new CompensatedSum(), new CompensatedSum(), new CompensatedSum()] as const;
  const R = [new CompensatedSum(), new CompensatedSum(), new CompensatedSum()] as const;
  const scale = new CompensatedSum();
  const total = new CompensatedSum();
  for (let i = 0; i < n; i++) {
    const mu = gm[i]!;
    const x = positionM[3 * i]!;
    const y = positionM[3 * i + 1]!;
    const z = positionM[3 * i + 2]!;
    const vx = velocityMPerS[3 * i]!;
    const vy = velocityMPerS[3 * i + 1]!;
    const vz = velocityMPerS[3 * i + 2]!;
    kinetic.add(0.5 * mu * (vx * vx + vy * vy + vz * vz));
    L[0].add(mu * (y * vz - z * vy));
    L[1].add(mu * (z * vx - x * vz));
    L[2].add(mu * (x * vy - y * vx));
    P[0].add(mu * vx);
    P[1].add(mu * vy);
    P[2].add(mu * vz);
    R[0].add(mu * x);
    R[1].add(mu * y);
    R[2].add(mu * z);
    scale.add(mu * Math.sqrt(vx * vx + vy * vy + vz * vz));
    total.add(mu);
    for (let j = i + 1; j < n; j++) {
      const dx = positionM[3 * j]! - x;
      const dy = positionM[3 * j + 1]! - y;
      const dz = positionM[3 * j + 2]! - z;
      potential.add((-mu * gm[j]!) / Math.sqrt(dx * dx + dy * dy + dz * dz));
    }
  }
  const totalMu = total.value;
  return {
    energy: kinetic.value + potential.value,
    angularMomentum: [L[0].value, L[1].value, L[2].value],
    momentum: [P[0].value, P[1].value, P[2].value],
    momentumScale: scale.value,
    totalMu,
    barycentreM: [R[0].value / totalMu, R[1].value / totalMu, R[2].value / totalMu],
  };
}

export function vectorNorm(v: readonly [number, number, number]): number {
  return Math.hypot(v[0], v[1], v[2]);
}

export function vectorDiffNorm(a: readonly [number, number, number], b: readonly [number, number, number]): number {
  return Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
}
