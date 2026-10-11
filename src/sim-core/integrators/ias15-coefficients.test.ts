import { describe, expect, it } from "vitest";
import { IAS15_B_TO_G, IAS15_G_TO_B, IAS15_H, IAS15_H_INV, IAS15_R_INV } from "./ias15-coefficients.ts";

/** Nodes of docs/physics/modele-dynamique.md (40-digit mpmath values, rounded to 30 digits there). */
const DOC_NODES = [
  0, 0.056262560536922146465652191032, 0.180240691736892364987579942809, 0.352624717113169637373907770171,
  0.547153626330555383001448557652, 0.734210177215410531523210608307, 0.885320946839095768090359762932,
  0.977520613561287501891174500429,
];

/** Divided differences g_1..g_7 of F at the nodes, same recurrence the integrator uses. */
function gFromForces(f: number[]): number[] {
  const g: number[] = [0];
  for (let k = 1; k <= 7; k++) {
    let t = (f[k]! - f[0]!) * IAS15_H_INV[k]!;
    for (let m = 1; m < k; m++) t = (t - g[m]!) * IAS15_R_INV[8 * k + m]!;
    g.push(t);
  }
  return g;
}

describe("IAS15 Gauss-Radau coefficients (Rein & Spiegel 2015 section 2, Everhart 1985)", () => {
  it("nodes equal the documented values to double precision", () => {
    expect(IAS15_H.length).toBe(8);
    for (let n = 0; n < 8; n++) expect(IAS15_H[n]).toBe(DOC_NODES[n]);
  });

  it("g <-> b conversion matrices are mutual inverses", () => {
    for (let r = 0; r < 7; r++) {
      for (let c = 0; c < 7; c++) {
        let s = 0;
        for (let k = 0; k < 7; k++) s += IAS15_B_TO_G[r * 7 + k]! * IAS15_G_TO_B[k * 7 + c]!;
        expect(Math.abs(s - (r === c ? 1 : 0))).toBeLessThan(1e-12);
      }
    }
  });

  it("collocation reproduces any degree-7 acceleration polynomial: forces at the nodes -> g -> b gives back b", () => {
    const a0 = 0.37;
    const b = [1.5, -2.25, 0.75, 3.0, -1.0, 0.5, 2.0];
    const force = (h: number): number => a0 + b.reduce((acc, bk, k) => acc + bk * h ** (k + 1), 0);
    const f = Array.from(IAS15_H, (h) => force(h));
    const g = gFromForces(f);
    for (let j = 0; j < 7; j++) {
      let bj = 0;
      for (let k = 1; k <= 7; k++) bj += IAS15_G_TO_B[j * 7 + (k - 1)]! * g[k]!;
      // Newton -> monomial conversion amplifies rounding of the forces by ~1e4 (conditioning of the node set).
      expect(Math.abs(bj - b[j]!)).toBeLessThan(1e-10 * Math.max(1, Math.abs(b[j]!)));
    }
  });

  it("b -> g -> forces at nodes gives back the forces", () => {
    const b = [0.2, -0.1, 0.05, 0.01, -0.02, 0.003, 0.0007];
    const g = Array.from({ length: 8 }, (_, k) => (k === 0 ? 0 : b.reduce((acc, bj, j) => acc + IAS15_B_TO_G[(k - 1) * 7 + j]! * bj, 0)));
    // Newton form evaluated at node n must equal the monomial form.
    for (let n = 1; n < 8; n++) {
      const h = IAS15_H[n]!;
      let newton = 0;
      let basis = h;
      for (let k = 1; k <= 7; k++) {
        newton += g[k]! * basis;
        basis *= h - IAS15_H[k]!;
      }
      const mono = b.reduce((acc, bk, k) => acc + bk * h ** (k + 1), 0);
      expect(Math.abs(newton - mono)).toBeLessThan(1e-14);
    }
  });
});
