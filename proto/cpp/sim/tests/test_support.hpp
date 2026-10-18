// Aides communes des tests de sim : donnees partagees (proto/shared, lecture seule), grandeurs
// conservees, orbites de Kepler analytiques. Les transcendantes passent par det_math (D3), comme
// dans le code de sim.
#pragma once

#include <array>
#include <cstddef>
#include <glm/glm.hpp>
#include <nlohmann/json.hpp>
#include <string>
#include <vector>

#include "pandora/sim/ias15.hpp"
#include "pandora/sim/scene.hpp"
#include "pandora/sim/state.hpp"

namespace pandora::sim::testing {

// proto/shared (PANDORA_SHARED_DIR est fixe par sim/CMakeLists.txt).
std::string shared_path(const std::string& relative);
nlohmann::json read_json_file(const std::string& path);

Ias15Config config_for(const Scene& scene, bool pn, double eps = 1e-9);

// Grandeurs conservees pondérées par GM (G fois les grandeurs physiques : memes erreurs relatives).
double energy_gm(const State& s);                // somme 1/2 mu v^2 - somme_{i<j} mu_i mu_j / r_ij
glm::dvec3 angular_momentum_gm(const State& s);  // somme mu r x v
glm::dvec3 momentum_gm(const State& s);          // somme mu v
double momentum_scale_gm(const State& s);        // somme |mu v|
glm::dvec3 barycentre_m(const State& s);         // somme mu r / somme mu
glm::dvec3 barycentre_velocity(const State& s);

// Orbite de Kepler a deux corps : Soleil (corps 0, GM de DE440) et sonde de GM 1 (corps 1). Plan
// oriente par R = Rz(0,7) Rx(0,3) Rz(0,4) (validation.md). Depart au periastre a l'epoque t0 (T0 =
// 2026-01-01 des mesures appariees : exerce la sommation compensee du temps a t ~ 8e8 s).
struct KeplerSetup {
    double a_m;
    double e;
    double mu_m3_per_s2;
    double period_s;
    State initial;
};
KeplerSetup make_kepler(double a_m, double e, double t0_tdb_s);
// Position relative sonde - Soleil a la duree t_s apres le depart (equation de Kepler, Newton |dE|
// < 1e-15).
glm::dvec3 kepler_relative_position(const KeplerSetup& k, double t_s);

}  // namespace pandora::sim::testing
