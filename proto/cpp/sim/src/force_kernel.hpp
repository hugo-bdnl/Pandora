// Noyau de forces : accelerations newtoniennes N corps (noyau `pairwise`) et correction 1PN
// solaire. Autorite : docs/physics/modele-dynamique.md. Port du noyau TS de reference
// (force-kernel.ts, branche feat/perf-prototype) avec le meme ordre d'operations flottantes.
//
// Conventions : SI, float64 ; vecteurs entrelaces [x0, y0, z0, x1, ...] ; GM en m^3/s^2 ; aucun
// adoucissement (des corps confondus donnent inf/NaN ; les collisions sont a la charge de
// l'appelant). Determinisme (D1, D4) : ordre de boucle fixe (indices croissants, paires i < j),
// seulement + - * / sqrt, aucune reduction d'ordre variable.
//
// Mutation sur place (regle 5) : chaque fonction ecrit dans le tableau d'acceleration fourni par
// l'appelant pour eviter une allocation par evaluation de force (boucle chaude de l'integrateur).
// Les entrees ne sont jamais modifiees.
#pragma once

#include <cstddef>

namespace pandora::sim::forces {

// Accelerations newtoniennes par somme directe sur les paires i < j :
// d = r_j - r_i, s = 1 / |d|^3, a_i += mu_j s d, a_j -= mu_i s d. `acc_out` (3 n valeurs) est remis
// a zero puis rempli.
void compute_newton_accelerations(const double* position_m, const double* gm_m3_per_s2,
                                  std::size_t n, double* acc_out);

// Terme 1PN de Schwarzschild du corps primaire (Soleil), IERS TN36 eq. 10.12, beta = gamma = 1 :
// da = mu / (c^2 r^3) [ (4 mu / r - v^2) r + 4 (r.v) v ], r et v heliocentriques ; ajoute aux corps
// autres que le primaire, et la reaction sur le primaire a_primary -= somme_i (mu_i / mu_primary)
// da_i (conserve somme mu_i v_i). `acc_in_out` est accumule.
void add_solar_post_newtonian(const double* position_m, const double* velocity_m_per_s,
                              const double* gm_m3_per_s2, std::size_t n, std::size_t primary_index,
                              double* acc_in_out);

}  // namespace pandora::sim::forces
