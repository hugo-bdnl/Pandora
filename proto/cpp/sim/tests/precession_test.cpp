// CA-10, TOL-19 : precession 1PN de Mercure (validation.md, "Kepler a deux corps", ligne
// "Precession 1PN"). Test nouveau, absent du TS. Protocole : Soleil + Mercure (etats Horizons
// barycentriques de la fixture T0 ; differences = etats heliocentriques), 1PN actif, 100 ans ;
// direction du vecteur de Laplace-Runge-Lenz echantillonnee 4001 fois (angle deroule), pente par
// moindres carres ; comparaison au taux analytique 6 pi mu / (c^2 a (1 - e^2) P) avec a, e
// osculateurs initiaux. mu = GM du Soleil de la scene (conversion de l'en-tete DE440).
// Variante galileenne : une translation uniforme d'environ 30 km/s appliquee aux deux corps ne doit
// pas changer le taux (le terme 1PN solaire n'utilise que des quantites heliocentriques).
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

constexpr double kTol19 = 1e-3;              // TOL-19 : ecart relatif au taux analytique
constexpr double kGalileanAgreement = 1e-6;  // m4 : meme taux avec ou sans translation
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

struct Precession {
    double slope_rad_per_s;
    double analytic_rad_per_s;
    double semi_major_axis_m;
    double eccentricity;
};

// Mesure la precession avec une translation galileenne `boost` (m/s) ajoutee aux deux corps.
Precession measure(const glm::dvec3& boost) {
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/r1-massive.json"));
    const auto horizons =
        tst::read_json_file(tst::shared_path("data/fixtures/horizons/t0-2026-01-01.json"));
    const auto& hb = horizons.at("bodies");
    REQUIRE(hb.at(0).at("id") == "sun");
    REQUIRE(hb.at(1).at("id") == "mercury");

    const double mu_sun = scene.bodies[0].gm_m3_per_s2;
    sim::State s0{
        scene.epoch_tdb_s,
        {km_to_m(hb[0].at("positionKm")), km_to_m(hb[1].at("positionKm"))},
        {km_to_m(hb[0].at("velocityKmPerS")) + boost, km_to_m(hb[1].at("velocityKmPerS")) + boost},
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
    const double a = 1.0 / (2.0 / glm::length(r0) - glm::dot(v0, v0) / mu_sun);
    const glm::dvec3 a_vec0 = lrl_vector(s0, mu_sun);
    const double ecc = glm::length(a_vec0) / mu_sun;
    const double period_s = 2.0 * sim::kPi * std::sqrt(a * a * a / mu_sun);
    const double c = sim::kSpeedOfLightMPerS;
    const double rate = (6.0 * sim::kPi * mu_sun / (c * c * a * (1.0 - ecc * ecc))) / period_s;

    // Base du plan orbital : e1 // A0, e3 // L0, e2 = e3 x e1.
    const glm::dvec3 e1 = a_vec0 / glm::length(a_vec0);
    const glm::dvec3 l0 = glm::cross(r0, v0);
    const glm::dvec3 e3 = l0 / glm::length(l0);
    const glm::dvec3 e2 = glm::cross(e3, e1);

    std::vector<double> t_rel;
    std::vector<double> theta;
    const double span_s = kYears * sim::kJulianYearS;
    constexpr double kTwoPi = 2.0 * sim::kPi;
    for (int k = 0; k < kSamples; ++k) {
        const double dt = span_s * (static_cast<double>(k) / (kSamples - 1));
        const sim::State s = (k == 0) ? s0 : sim::advance_to_natural_sample(integ, s0.t_tdb_s + dt);
        const glm::dvec3 av = lrl_vector(s, mu_sun);
        double angle = pandora::det_math::atan2(glm::dot(av, e2), glm::dot(av, e1));
        if (!theta.empty()) {  // deroulage : on garde la determination continue de l'angle
            const double previous = theta.back();
            angle += kTwoPi * std::floor((previous - angle) / kTwoPi + 0.5);
        }
        t_rel.push_back(dt);
        theta.push_back(angle);
    }
    // Pente par moindres carres de theta(t).
    double mt = 0.0;
    double mth = 0.0;
    for (std::size_t k = 0; k < t_rel.size(); ++k) {
        mt += t_rel[k];
        mth += theta[k];
    }
    mt /= kSamples;
    mth /= kSamples;
    double num = 0.0;
    double den = 0.0;
    for (std::size_t k = 0; k < t_rel.size(); ++k) {
        const double dt = t_rel[k] - mt;
        num += dt * (theta[k] - mth);
        den += dt * dt;
    }
    return {num / den, rate, a, ecc};
}

double arcsec_per_century(double rad_per_s) {
    return 180.0 * 3600.0 / sim::kPi * rad_per_s * 100.0 * sim::kJulianYearS;
}

}  // namespace

TEST_CASE("TOL-19: precession 1PN de Mercure contre le taux analytique",
          "[sim][ca10][precession]") {
    const Precession p = measure(glm::dvec3(0.0));
    const double rel = std::fabs(p.slope_rad_per_s - p.analytic_rad_per_s) / p.analytic_rad_per_s;
    std::cout << "[CA-10] TOL-19 | Soleil+Mercure, 1PN, 100 ans, 4001 echantillons | a = "
              << p.semi_major_axis_m << " m, e = " << p.eccentricity << " | precession mesuree "
              << arcsec_per_century(p.slope_rad_per_s) << " arcsec/siecle, analytique "
              << arcsec_per_century(p.analytic_rad_per_s) << " | ecart relatif " << rel
              << " | seuil " << kTol19 << " | " << (rel <= kTol19 ? "PASS" : "FAIL") << '\n';
    REQUIRE(rel <= kTol19);
}

TEST_CASE("TOL-19: invariance galileenne (translation de ~30 km/s sur les deux corps)",
          "[sim][ca10][precession]") {
    const Precession base = measure(glm::dvec3(0.0));
    // ~30 km/s (vitesse orbitale de la Terre), direction quelconque non alignee sur les axes.
    const Precession boosted = measure(glm::dvec3(18000.0, -21000.0, 12000.0));
    const double agreement =
        std::fabs(boosted.slope_rad_per_s - base.slope_rad_per_s) / std::fabs(base.slope_rad_per_s);
    const double rel = std::fabs(boosted.slope_rad_per_s - boosted.analytic_rad_per_s) /
                       boosted.analytic_rad_per_s;
    std::cout << "[CA-10] TOL-19 (variante galileenne, |v| = "
              << glm::length(glm::dvec3(18000.0, -21000.0, 12000.0)) << " m/s) | pente avec "
              << arcsec_per_century(boosted.slope_rad_per_s) << " contre sans "
              << arcsec_per_century(base.slope_rad_per_s)
              << " arcsec/siecle | ecart relatif entre les "
              << "deux " << agreement << " (seuil " << kGalileanAgreement
              << ") | ecart a l'analytique " << rel << " | "
              << (agreement <= kGalileanAgreement && rel <= kTol19 ? "PASS" : "FAIL") << '\n';
    REQUIRE(agreement <= kGalileanAgreement);
    REQUIRE(rel <= kTol19);
}

TEST_CASE("constantes: GM du Soleil egal a celui de la scene r1 (en-tete DE440)",
          "[sim][constants]") {
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/r1-massive.json"));
    REQUIRE(sim::kGmSunM3PerS2 == scene.bodies[0].gm_m3_per_s2);
}
