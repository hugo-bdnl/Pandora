/**
 * Dyadic block grid of the test-particle steps (docs/physics/masses-tests-pas-decouples.md section 2.3;
 * ADR-0009 rule 2). Pure functions, no state. Times are RELATIVE to the grid origin t_g (never absolute TDB:
 * the ulp of 3e9 s is 5e-7 s, section 2.2).
 *
 * Level l has step dt_l = dt_max / 2^l and grid points k dt_l. All grids contain the multiples of dt_max,
 * so a step never straddles a block boundary. With dt_max = 675 x 2^12 s, k dt_l is exact in float64.
 * Block time steps: Dehnen & Read 2011, arXiv:1105.1082 section 2.3.3 (citing Makino 1991, PASJ 43:859, not re-read).
 */
import { PARTICLE_LEVEL_MAX, PARTICLE_MIN_STEP_S } from "../constants/constants.ts";

/** Step of level `level`: `dtMaxS / 2^level` (exact: a power-of-two scaling). */
export function levelStepS(dtMaxS: number, level: number): number {
  return dtMaxS * 2 ** -level;
}

/**
 * Smallest level l in [0, PARTICLE_LEVEL_MAX] with `dt_l <= wantedStepS`. A zero, negative or tiny wanted
 * step gives the deepest level (the intra-step test of EF-24 covers what is below, section 2.3). Throws on NaN.
 */
export function chooseLevel(dtMaxS: number, wantedStepS: number): number {
  if (Number.isNaN(wantedStepS)) throw new RangeError("wanted step is NaN");
  if (wantedStepS >= dtMaxS) return 0;
  if (!(wantedStepS > 0)) return PARTICLE_LEVEL_MAX;
  let level = Math.max(0, Math.min(PARTICLE_LEVEL_MAX, Math.ceil(Math.log2(dtMaxS / wantedStepS))));
  // Correct the floating-point log2 so that the contract is exact.
  while (level < PARTICLE_LEVEL_MAX && levelStepS(dtMaxS, level) > wantedStepS) level++;
  while (level > 0 && levelStepS(dtMaxS, level - 1) <= wantedStepS) level--;
  return level;
}

/**
 * End of a step of a level whose step is `levelStepS`, starting at relative time `tRelS`: the next grid point
 * strictly after `tRelS` (strictly before if `direction` is -1), skipping to the following one if the step
 * would be shorter than 1 microsecond. If `tRelS` is not on the grid of this level the step is shorter than
 * `levelStepS`: a particle only rises to a coarser level at a point of the coarser grid.
 */
export function stepEndRelS(tRelS: number, levelStepS: number, direction: 1 | -1 = 1): number {
  if (direction === 1) {
    let k = Math.floor(tRelS / levelStepS) + 1;
    let end = k * levelStepS;
    if (end - tRelS < PARTICLE_MIN_STEP_S) {
      k++;
      end = k * levelStepS;
    }
    return end;
  }
  let k = Math.ceil(tRelS / levelStepS) - 1;
  let end = k * levelStepS;
  if (tRelS - end < PARTICLE_MIN_STEP_S) {
    k--;
    end = k * levelStepS;
  }
  return end;
}
