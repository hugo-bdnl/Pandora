// CA-10, conservation sur les 14 corps de r1 (validation.md, "Conservation") : TOL-10 a TOL-15.
// Seuils : docs/physics/tolerances.md. Echantillonnage tous les 0,1 an par sortie dense du pas
// naturel.
#include <algorithm>
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <iostream>

#include "pandora/sim/constants.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/sampling.hpp"
#include "test_support.hpp"

namespace sim = pandora::sim;
namespace tst = pandora::sim::testing;

namespace {

constexpr double kTol10 = 1e-12;  // TOL-10 : energie, Newton pur, 100 ans
constexpr double kTol11 = 1e-12;  // TOL-11 : moment cinetique, idem
constexpr double kTol12 = 1e-14;  // TOL-12 : quantite de mouvement, idem
constexpr double kTol13M = 1.0;   // TOL-13 : barycentre, m
constexpr double kTol14 = 1e-8;   // TOL-14 : energie newtonienne avec 1PN, 100 ans
constexpr double kTol15 = 1e-13;  // TOL-15 : Newton pur, 10 ans (energie et moment cinetique)

struct Drift {
    double energy = 0.0;
    double angular = 0.0;
    double momentum = 0.0;
    double barycentre_m = 0.0;
    std::uint64_t steps = 0;
};

Drift measure(bool pn, double years) {
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/r1-massive.json"));
    sim::Ias15 integ(tst::config_for(scene, pn));
    const sim::State s0 = sim::scene_initial_state(scene);
    integ.reset(s0);
    const double e0 = tst::energy_gm(s0);
    const glm::dvec3 l0 = tst::angular_momentum_gm(s0);
    const glm::dvec3 p0 = tst::momentum_gm(s0);
    const double p_scale = tst::momentum_scale_gm(s0);
    const glm::dvec3 r0 = tst::barycentre_m(s0);
    const glm::dvec3 v0 = tst::barycentre_velocity(s0);
    Drift d;
    const int samples = static_cast<int>(std::lround(years * 10.0));
    for (int k = 1; k <= samples; ++k) {
        const double t = s0.t_tdb_s + (k * 0.1) * sim::kJulianYearS;
        const sim::State s = sim::advance_to_natural_sample(integ, t);
        d.energy = std::max(d.energy, std::fabs(tst::energy_gm(s) - e0) / std::fabs(e0));
        d.angular =
            std::max(d.angular, glm::length(tst::angular_momentum_gm(s) - l0) / glm::length(l0));
        d.momentum = std::max(d.momentum, glm::length(tst::momentum_gm(s) - p0) / p_scale);
        d.barycentre_m = std::max(d.barycentre_m,
                                  glm::length(tst::barycentre_m(s) - r0 - v0 * (t - s0.t_tdb_s)));
    }
    d.steps = integ.step_count();
    return d;
}

void row(const char* id, const char* config, double measured, double tol, const char* unit = "") {
    std::cout << "[CA-10] " << id << " | " << config << " | mesure " << measured << unit
              << " | seuil " << tol << unit << " | " << (measured <= tol ? "PASS" : "FAIL") << '\n';
}

}  // namespace

TEST_CASE("TOL-10 a TOL-13: 14 corps, Newton pur, 100 ans", "[sim][ca10][conservation]") {
    const Drift d = measure(false, 100.0);
    const char* cfg = "r1, Newton pur, 100 ans, echantillon 0,1 an";
    row("TOL-10 (energie)", cfg, d.energy, kTol10);
    row("TOL-11 (moment cinetique)", cfg, d.angular, kTol11);
    row("TOL-12 (quantite de mouvement)", cfg, d.momentum, kTol12);
    row("TOL-13 (barycentre)", cfg, d.barycentre_m, kTol13M, " m");
    std::cout << "[CA-10] pas acceptes (Newton pur, 100 ans) : " << d.steps << '\n';
    REQUIRE(d.energy <= kTol10);
    REQUIRE(d.angular <= kTol11);
    REQUIRE(d.momentum <= kTol12);
    REQUIRE(d.barycentre_m <= kTol13M);
}

TEST_CASE("TOL-14: energie newtonienne avec 1PN, 100 ans (oscillation bornee)",
          "[sim][ca10][conservation]") {
    const Drift d = measure(true, 100.0);
    row("TOL-14 (energie, 1PN)", "r1, 1PN actif, 100 ans, echantillon 0,1 an", d.energy, kTol14);
    REQUIRE(d.energy <= kTol14);
}

TEST_CASE("TOL-15: CI, Newton pur, 10 ans", "[sim][ca10][conservation]") {
    const Drift d = measure(false, 10.0);
    row("TOL-15 (energie)", "r1, Newton pur, 10 ans", d.energy, kTol15);
    row("TOL-15 (moment cinetique)", "r1, Newton pur, 10 ans", d.angular, kTol15);
    REQUIRE(d.energy <= kTol15);
    REQUIRE(d.angular <= kTol15);
}
