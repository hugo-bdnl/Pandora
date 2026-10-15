// CA-10 : precision contre JPL Horizons a T0 + 1 an (validation.md, "Banc de precision" ; colonne
// "+ 1 an" de TOL-01 a TOL-06). Les fixtures Horizons ne sont jamais regenerees depuis le
// simulateur. Modele : Newton + 1PN du Soleil, 14 corps, IAS15 eps = 1e-9. T0 = 2026-01-01 00:00
// TDB, + 1 an = 365,25 j (fixture t0-plus-365.25d).
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <cstddef>
#include <iostream>
#include <string>

#include "pandora/sim/constants.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/sampling.hpp"
#include "test_support.hpp"

namespace sim = pandora::sim;
namespace tst = pandora::sim::testing;

namespace {

// Seuils "+ 1 an" de tolerances.md, km : TOL-01 (Mercure, Venus, Terre, Mars) 1 ; TOL-02 (Jupiter,
// Saturne, Uranus) 1 ; TOL-03 (Neptune, Pluton) 1 ; TOL-04 (Lune) 60 ; TOL-05 (Ceres, Pallas,
// Vesta) 3 ; TOL-06 (Soleil) 1.
struct Limit {
    const char* tol;
    double km;
};
constexpr Limit kLimits[14] = {
    {"TOL-06", 1.0},   // sun
    {"TOL-01", 1.0},   // mercury
    {"TOL-01", 1.0},   // venus
    {"TOL-01", 1.0},   // earth
    {"TOL-04", 60.0},  // moon
    {"TOL-01", 1.0},   // mars
    {"TOL-02", 1.0},   // jupiter
    {"TOL-02", 1.0},   // saturn
    {"TOL-02", 1.0},   // uranus
    {"TOL-03", 1.0},   // neptune
    {"TOL-03", 1.0},   // pluto
    {"TOL-05", 3.0},   // ceres
    {"TOL-05", 3.0},   // pallas
    {"TOL-05", 3.0},   // vesta
};

glm::dvec3 km_to_m(const nlohmann::json& v) {
    return {v.at(0).get<double>() * 1000.0, v.at(1).get<double>() * 1000.0,
            v.at(2).get<double>() * 1000.0};
}

}  // namespace

TEST_CASE("CA-10: Horizons a T0 + 1 an (TOL-01 a TOL-06, colonne + 1 an)",
          "[sim][ca10][horizons]") {
    const sim::Scene scene = sim::load_scene(tst::shared_path("data/scenes/r1-massive.json"));
    const auto t0 =
        tst::read_json_file(tst::shared_path("data/fixtures/horizons/t0-2026-01-01.json"));
    const auto t1 =
        tst::read_json_file(tst::shared_path("data/fixtures/horizons/t0-plus-365.25d.json"));
    REQUIRE(t0.at("header").at("tdbSecondsSinceJ2000").get<double>() == scene.epoch_tdb_s);
    const double t_target = t1.at("header").at("tdbSecondsSinceJ2000").get<double>();
    REQUIRE(t_target == scene.epoch_tdb_s + sim::kJulianYearS);
    const auto& hb0 = t0.at("bodies");
    const auto& hb1 = t1.at("bodies");
    REQUIRE(hb1.size() == 14);

    // Controle de coherence : la scene est bien l'etat Horizons de T0 (a 1e-6 m pres : une
    // multiplication par 1000).
    for (std::size_t i = 0; i < 14; ++i) {
        REQUIRE(glm::length(km_to_m(hb0[i].at("positionKm")) - scene.bodies[i].position_m) < 1e-5);
    }

    sim::Ias15 integ(tst::config_for(scene, true));
    integ.reset(sim::scene_initial_state(scene));
    const sim::State end = sim::advance_to_natural_sample(integ, t_target);

    bool all_pass = true;
    for (std::size_t i = 0; i < 14; ++i) {
        const double err_km =
            glm::length(end.position_m[i] - km_to_m(hb1[i].at("positionKm"))) / 1000.0;
        const bool pass = err_km <= kLimits[i].km;
        all_pass = all_pass && pass;
        std::cout << "[CA-10] " << kLimits[i].tol << " | " << scene.bodies[i].id
                  << ", T0+365,25 j, Newton+1PN | mesure " << err_km << " km | seuil "
                  << kLimits[i].km << " km | " << (pass ? "PASS" : "FAIL") << '\n';
    }
    REQUIRE(all_pass);
}
