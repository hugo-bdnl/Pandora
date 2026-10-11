/**
 * Constants of the IAS15 scheme derived from the Gauss-Radau nodes (Rein & Spiegel 2015 section 2;
 * Everhart 1985). Clean-room: only the nodes are taken from docs/physics/modele-dynamique.md
 * (roots of P7 + P8 on [-1, 1] mapped to [0, 1], computed there with 40 digits); every other
 * coefficient is derived here, once at module load, with exact integer (BigInt) fixed-point arithmetic
 * at 60 decimal digits and converted to the nearest double, so that no coefficient carries more than
 * one rounding.
 *
 * Notation: h_0 = 0 < h_1 < ... < h_7 < 1 are the nodes (dimensionless time in the step). The
 * acceleration over a step is
 *     F(h) = a0 + b_0 h + b_1 h^2 + ... + b_6 h^7                      (monomial form, R&S eq. 2)
 *          = a0 + g_1 N_1(h) + ... + g_7 N_7(h),  N_k(h) = prod_{m<k} (h - h_m)   (Newton form, eq. 4)
 * with g_k the divided differences F[h_0..h_k] (eq. 5). N_k expands as sum_j n[k][j] h^j, hence
 *     b_{j-1} = sum_{k>=j} n[k][j] g_k          (matrix `IAS15_G_TO_B`, "c" in the literature)
 *     g_k     = sum_{j>=k} d[k][j] b_{j-1}      (matrix `IAS15_B_TO_G`, the inverse)
 *
 * Layouts (all `Float64Array`, row-major):
 *   IAS15_H[n]              n = 0..7
 *   IAS15_G_TO_B[j*7 + k-1] coefficient of g_k in b_j, j = 0..6, k = 1..7 (zero for k < j+1)
 *   IAS15_B_TO_G[k-1)*7 + j] coefficient of b_j in g_k
 *   IAS15_H_INV[k]          1 / h_k, k = 1..7
 *   IAS15_R_INV[8*k + m]    1 / (h_k - h_m), 0 < m < k <= 7
 */

const NODE_DECIMALS = [
  "0",
  "0.056262560536922146465652191032",
  "0.180240691736892364987579942809",
  "0.352624717113169637373907770171",
  "0.547153626330555383001448557652",
  "0.734210177215410531523210608307",
  "0.885320946839095768090359762932",
  "0.977520613561287501891174500429",
] as const;

/** Fixed-point scale: 60 decimal digits. */
const DIGITS = 60;
const SCALE = 10n ** BigInt(DIGITS);

function fromDecimal(s: string): bigint {
  const [intPart = "0", fracPart = ""] = s.split(".");
  const frac = (fracPart + "0".repeat(DIGITS)).slice(0, DIGITS);
  return BigInt(intPart) * SCALE + BigInt(frac);
}

const mul = (a: bigint, b: bigint): bigint => (a * b) / SCALE;

/** Correctly rounded conversion of a fixed-point value to a double (via its decimal expansion). */
function toDouble(x: bigint): number {
  const neg = x < 0n;
  const abs = neg ? -x : x;
  const text = `${abs / SCALE}.${(abs % SCALE).toString().padStart(DIGITS, "0")}`;
  const value = Number(text);
  return neg ? -value : value;
}

function buildCoefficients(): {
  h: Float64Array;
  gToB: Float64Array;
  bToG: Float64Array;
  hInv: Float64Array;
  rInv: Float64Array;
} {
  const nodes = NODE_DECIMALS.map(fromDecimal);

  // n[k][j]: coefficient of h^j in N_k(h) = prod_{m=0}^{k-1} (h - h_m), k = 1..7, j = 1..k.
  const n: bigint[][] = [];
  let poly: bigint[] = [SCALE]; // N_0 = 1
  for (let k = 1; k <= 7; k++) {
    const hm = nodes[k - 1]!;
    const next: bigint[] = new Array<bigint>(poly.length + 1).fill(0n);
    for (let j = 0; j < poly.length; j++) {
      next[j + 1] = next[j + 1]! + poly[j]!; // * h
      next[j] = next[j]! - mul(poly[j]!, hm); // * (-h_m)
    }
    poly = next;
    n[k] = poly.slice();
  }

  // M[j][k-1] = n[k][j+1] (upper triangular with unit diagonal), b = M g.
  const m: bigint[][] = Array.from({ length: 7 }, () => new Array<bigint>(7).fill(0n));
  for (let k = 1; k <= 7; k++) for (let j = 1; j <= k; j++) m[j - 1]![k - 1] = n[k]![j]!;

  // Inverse of a unit upper-triangular matrix by back substitution (no division needed).
  const inv: bigint[][] = Array.from({ length: 7 }, () => new Array<bigint>(7).fill(0n));
  for (let col = 0; col < 7; col++) {
    for (let row = col; row >= 0; row--) {
      let s = row === col ? SCALE : 0n;
      for (let t = row + 1; t <= col; t++) s -= mul(m[row]![t]!, inv[t]![col]!);
      inv[row]![col] = s;
    }
  }

  const gToB = new Float64Array(49);
  const bToG = new Float64Array(49);
  // g_k = sum_j inv[k-1][j] b_j  (rows of inv index g, columns index b): b = M g => g = M^-1 b.
  for (let r = 0; r < 7; r++) {
    for (let c = 0; c < 7; c++) {
      gToB[r * 7 + c] = toDouble(m[r]![c]!);
      bToG[r * 7 + c] = toDouble(inv[r]![c]!);
    }
  }

  const hInv = new Float64Array(8);
  const rInv = new Float64Array(64);
  for (let k = 1; k <= 7; k++) {
    hInv[k] = toDouble((SCALE * SCALE) / nodes[k]!);
    for (let q = 1; q < k; q++) rInv[8 * k + q] = toDouble((SCALE * SCALE) / (nodes[k]! - nodes[q]!));
  }
  return { h: Float64Array.from(NODE_DECIMALS, (s) => Number(s)), gToB, bToG, hInv, rInv };
}

const built = buildCoefficients();

/** Nodes h_0..h_7 in [0, 1). */
export const IAS15_H: Float64Array = built.h;
/** b_j = sum_k IAS15_G_TO_B[j*7 + k-1] g_k  (zero below the diagonal). */
export const IAS15_G_TO_B: Float64Array = built.gToB;
/** g_k = sum_j IAS15_B_TO_G[(k-1)*7 + j] b_j. */
export const IAS15_B_TO_G: Float64Array = built.bToG;
/** 1 / h_k. */
export const IAS15_H_INV: Float64Array = built.hInv;
/** 1 / (h_k - h_m) at index 8*k + m. */
export const IAS15_R_INV: Float64Array = built.rInv;

/** Order of the step polynomial (number of b coefficient sets). */
export const IAS15_B_COUNT = 7;
