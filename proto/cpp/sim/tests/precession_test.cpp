// CA-10, TOL-19 : precession 1PN de Mercure (validation.md, "Kepler a deux corps", ligne
// "Precession 1PN"). Test nouveau, absent du TS. Protocole : Soleil + Mercure (etats Horizons
// barycentriques de la fixture T0 ; differences = etats heliocentriques), 1PN actif, 100 ans ;
// direction du vecteur de Laplace-Runge-Lenz echantillonnee 4001 fois, pente par moindres carres ;
// comparaison au taux analytique 6 pi mu / (c^2 a (1 - e^2) P) avec a, e osculateurs initiaux. mu =
// GM du Soleil (DE440), comme dans le protocole.
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <iostream>
#include <vector>

#include "det_math/det_math.hpp"
#include "pandora/sim/constants.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/sampling.hpp"
#include "test_support.hpp"

namespace sim = pandora::sim;
namespace tst = pandora::sim::testing;

namespace {

constexpr double kTol19 = 1e-3;  // TOL-19 : ecart relatif au taux analytique
constexpr int kSamples = 4001;
constexpr double kYears = 100.0;

glm::dvec3 km_to_m(const nlohmann::json& v) {
    return {v.at(0).get<double>() * 1000.0, v.at(1).get<double>() * 1000.0,
            v.at(2).get<double>() * 1000.0};
}

glm::dvec3 lrl_vector(const sim::State& s, double mu) {
    const glm::dvec3 r = s.position_m[1] - s.position_m[0];
    const glm::dvec3 v = s.velocity_m_per_s[1] - s.velocity_m_per_s[0];
    const glm::dvec3 l = glm::cross(r, v);
    return glm::cross(v, l) - mu * r / glm::length(r);
}

}  // namespace

TEST_CASE("TOL-19: precession 1PN de Mercure contre le taux analytique",
          "[sim][ca10][precession]") {
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/r1-massive.json"));
    const auto horizons =
        tst::read_json_file(tst::shared_path("data/fixtures/horizons/t0-2026-01-01.json"));
    const auto& hb = horizons.at("bodies");
    REQUIRE(hb.at(0).at("id") == "sun");
    REQUIRE(hb.at(1).at("id") == "mercury");

    const double mu_sun = sim::kGmSunM3PerS2;
    sim::State s0{scene.epoch_tdb_s,
                  {km_to_m(hb[0].at("positionKm")), km_to_m(hb[1].at("positionKm"))},
                  {km_to_m(hb[0].at("velocityKmPerS")), km_to_m(hb[1].at("velocityKmPerS"))},
                  {scene.bodies[0].gm_m3_per_s2, scene.bodies[1].gm_m3_per_s2}};

    sim::Ias15Config cfg{};
    cfg.eps = 1e-9;
    cfg.pn = true;
    cfg.kernel = sim::Kernel::Pairwise;
    cfg.threads = 1;
    cfg.primary_index = 0;
    sim::Ias15 integ(cfg);
    integ.reset(s0);

    // Elements osculateurs initiaux.
    const glm::dvec3 r0 = s0.position_m[1] - s0.position_m[0];
    const glm::dvec3 v0 = s0.velocity_m_per_s[1] - s0.velocity_m_per_s[0];
    const double r0n = glm::length(r0);
    const double a = 1.0 / (2.0 / r0n - glm::dot(v0, v0) / mu_sun);
    const glm::dvec3 a_vec0 = lrl_vector(s0, mu_sun);
    const double ecc = glm::length(a_vec0) / mu_sun;
    const double period_s = 2.0 * sim::kPi * std::sqrt(a * a * a / mu_sun);
    const double c = sim::kSpeedOfLightMPerS;
    const double rate_rad_per_s =
        (6.0 * sim::kPi * mu_sun / (c * c * a * (1.0 - ecc * ecc))) / period_s;

    // Base du plan orbital : e1 // A0, e3 // L0, e2 = e3 x e1.
    const glm::dvec3 e1 = a_vec0 / glm::length(a_vec0);
    const glm::dvec3 l0 = glm::cross(r0, v0);
    const glm::dvec3 e3 = l0 / glm::length(l0);
    const glm::dvec3 e2 = glm::cross(e3, e1);

    std::vector<double> t_rel;
    std::vector<double> theta;
    const double span_s = kYears * sim::kJulianYearS;
    for (int k = 0; k < kSamples; ++k) {
        const double dt = span_s * (static_cast<double>(k) / (kSamples - 1));
        const sim::State s = (k == 0) ? s0 : sim::advance_to_natural_sample(integ, s0.t_tdb_s + dt);
        const glm::dvec3 av = lrl_vector(s, mu_sun);
        t_rel.push_back(dt);
        theta.push_back(pandora::det_math::atan2(glm::dot(av, e2), glm::dot(av, e1)));
    }
    // Pente par moindres carres de theta(t).
    double mt = 0.0;
    double mth = 0.0;
    for (int k = 0; k < kSamples; ++k) {
        mt += t_rel[static_cast<std::size_t>(k)];
        mth += theta[static_cast<std::size_t>(k)];
    }
    mt /= kSamples;
    mth /= kSamples;
    double num = 0.0;
    double den = 0.0;
    for (int k = 0; k < kSamples; ++k) {
        const double dt = t_rel[static_cast<std::size_t>(k)] - mt;
        num += dt * (theta[static_cast<std::size_t>(k)] - mth);
        den += dt * dt;
    }
    const double slope = num / den;
    const double rel = std::fabs(slope - rate_rad_per_s) / rate_rad_per_s;
    const double arcsec_per_century = 180.0 * 3600.0 / sim::kPi * slope * 100.0 * sim::kJulianYearS;
    std::cout << "[CA-10] TOL-19 | Soleil+Mercure, 1PN, 100 ans, 4001 echantillons | a = " << a
              << " m, e = " << ecc << " | precession mesuree " << arcsec_per_century
              << " arcsec/siecle, analytique "
              << rate_rad_per_s * 180.0 * 3600.0 / sim::kPi * 100.0 * sim::kJulianYearS
              << " | ecart relatif " << rel << " | seuil " << kTol19 << " | "
              << (rel <= kTol19 ? "PASS" : "FAIL") << '\n';
    REQUIRE(rel <= kTol19);
}
