// Noyaux de forces : accelerations newtoniennes N corps (noyaux `pairwise` et `per-target`) et
// correction 1PN solaire. Autorite : docs/physics/modele-dynamique.md. Port du noyau TS de
// reference (force-kernel.ts, branche feat/perf-prototype) avec, pour `pairwise`, le meme ordre
// d'operations flottantes (resultats bit a bit identiques au TS) ; les boucles internes utilisent
// SSE2 (deux paires par instruction, operations IEEE voie par voie, sans FMA : D1, D2).
//
// Conventions : SI, float64 ; vecteurs entrelaces [x0, y0, z0, x1, ...] ; GM en m^3/s^2 ; aucun
// adoucissement (des corps confondus donnent inf/NaN ; les collisions sont a la charge de
// l'appelant). Determinisme (D1, D4) : ordre de boucle fixe (indices croissants), seulement
// + - * / sqrt, aucune reduction d'ordre variable.
//
// Mutation sur place (regle 5) : chaque fonction ecrit dans le tableau d'acceleration ou l'espace
// de travail fournis par l'appelant pour eviter une allocation par evaluation de force (boucle
// chaude de l'integrateur). Les entrees ne sont jamais modifiees.
#pragma once

#include <cstddef>
#include <vector>

namespace pandora::sim::forces {

// Espace de travail en structure de tableaux (SoA).
struct ForceWorkspace {
    std::vector<double> x;
    std::vector<double> y;
    std::vector<double> z;
    std::vector<double> ax;
    std::vector<double> ay;
    std::vector<double> az;
    void resize(std::size_t n);
    // Copie les positions entrelacees dans x, y, z.
    void load_positions(const double* position_m, std::size_t n);
};

// Noyau `pairwise` : accelerations newtoniennes par somme directe sur les paires i < j :
// d = r_j - r_i, s = 1 / |d|^3, a_i += mu_j s d, a_j -= mu_i s d. `acc_out` (3 n valeurs) est
// ecrit.
void compute_newton_accelerations(const double* position_m, const double* gm_m3_per_s2,
                                  std::size_t n, double* acc_out, ForceWorkspace& ws);

// Noyau `per-target` sur les cibles [i_begin, i_end) : a_i = somme sur j croissant (j != i) de
// (mu_j s_ij) d_ij, avec d_ij = r_j - r_i et s_ij = 1 / (|d_ij|^2 |d_ij|). Chaque cible est
// independante : le partage des cibles entre fils ne change aucun bit (D4). `ws` doit contenir les
// positions (load_positions).
void newton_per_target_range(const ForceWorkspace& ws, const double* gm_m3_per_s2, std::size_t n,
                             std::size_t i_begin, std::size_t i_end, double* acc_out);

// Terme 1PN de Schwarzschild du corps primaire (Soleil), IERS TN36 eq. 10.12, beta = gamma = 1 :
// da = mu / (c^2 r^3) [ (4 mu / r - v^2) r + 4 (r.v) v ], r et v heliocentriques ; ajoute aux corps
// autres que le primaire, et la reaction sur le primaire a_primary -= somme_i (mu_i / mu_primary)
// da_i (conserve somme mu_i v_i). `acc_in_out` est accumule.
void add_solar_post_newtonian(const double* position_m, const double* velocity_m_per_s,
                              const double* gm_m3_per_s2, std::size_t n, std::size_t primary_index,
                              double* acc_in_out);

// Version en deux temps, pour le noyau parallele : da_i des corps [i_begin, i_end) (le primaire est
// ignore), puis cumul sequentiel dans l'ordre des indices (acc_i += da_i, reaction sur le
// primaire). Meme resultat bit a bit que add_solar_post_newtonian.
void solar_post_newtonian_range(const double* position_m, const double* velocity_m_per_s,
                                const double* gm_m3_per_s2, std::size_t primary_index,
                                std::size_t i_begin, std::size_t i_end, double* da_out);
void accumulate_solar_post_newtonian(const double* da, const double* gm_m3_per_s2, std::size_t n,
                                     std::size_t primary_index, double* acc_in_out);

}  // namespace pandora::sim::forces
