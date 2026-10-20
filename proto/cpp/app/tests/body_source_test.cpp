// Adaptateur BodySource -> sim::runner (G5) : ordre et metadonnees de la scene, etat initial a
// l'epoque, accord avec Ias15 en pas naturels, statistiques du runner.
#include "pandora/app/body_source.hpp"

#include <catch2/catch_test_macros.hpp>
#include <chrono>
#include <cmath>
#include <stdexcept>
#include <thread>
#include <vector>

#include "pandora/sim/scene.hpp"

namespace {

std::string r1_path() {
    return std::string(PANDORA_SHARED_DIR) + "/data/scenes/r1-massive.json";
}

}  // namespace

TEST_CASE("RunnerBodySource: ordre, rayons et types de la scene", "[app][body_source]") {
    pandora::app::RunnerBodySource source(r1_path(), 0.0);
    const pandora::sim::Scene scene = pandora::sim::load_scene(r1_path());
    REQUIRE(source.bodies().size() == scene.bodies.size());
    for (std::size_t i = 0; i < scene.bodies.size(); ++i) {
        CHECK(source.bodies()[i].id == scene.bodies[i].id);
        CHECK(source.bodies()[i].radius_m == scene.bodies[i].radius_m);
    }
    CHECK(source.bodies()[0].kind == pandora::render::BodyKind::Sun);
    CHECK(source.epoch_tdb_s() == scene.epoch_tdb_s);
}

TEST_CASE("RunnerBodySource: positions a l'epoque = etat initial, sans bornage",
          "[app][body_source]") {
    pandora::app::RunnerBodySource source(r1_path(), 0.0);
    source.start_physics();
    const pandora::sim::Scene scene = pandora::sim::load_scene(r1_path());
    std::vector<glm::dvec3> positions(scene.bodies.size());
    CHECK_FALSE(source.positions_at(scene.epoch_tdb_s, positions));
    for (std::size_t i = 0; i < scene.bodies.size(); ++i) {
        CHECK(glm::length(positions[i] - scene.bodies[i].position_m) < 1.0e-6);
    }
    CHECK(source.stats().clamp_count == 0);
}

TEST_CASE("RunnerBodySource: un instant demande plus tard est integre (la Terre bouge)",
          "[app][body_source]") {
    pandora::app::RunnerBodySource source(r1_path(), 0.0);
    source.start_physics();
    const pandora::sim::Scene scene = pandora::sim::load_scene(r1_path());
    std::vector<glm::dvec3> positions(scene.bodies.size());
    const double one_day_s = 86400.0;
    // Le fil physique rattrape l'instant demande : les premiers appels peuvent etre bornes.
    bool clamped = true;
    for (int attempt = 0; attempt < 500 && clamped; ++attempt) {
        clamped = source.positions_at(scene.epoch_tdb_s + one_day_s, positions);
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }
    REQUIRE_FALSE(clamped);
    // Terre (indice 3) : vitesse orbitale ~ 29,8 km/s -> ~ 2,6e9 m en un jour.
    const double moved = glm::length(positions[3] - scene.bodies[3].position_m);
    CHECK(moved > 2.4e9);
    CHECK(moved < 2.8e9);
}

TEST_CASE("RunnerBodySource: positions_at avant start_physics est refuse", "[app][body_source]") {
    pandora::app::RunnerBodySource source(r1_path(), 0.0);
    std::vector<glm::dvec3> positions(source.bodies().size());
    CHECK_THROWS_AS(source.positions_at(source.epoch_tdb_s(), positions), std::logic_error);
}

TEST_CASE("RunnerBodySource: warp invalide", "[app][body_source]") {
    CHECK_THROWS_AS(pandora::app::RunnerBodySource(r1_path(), -1.0), std::invalid_argument);
    CHECK_THROWS_AS(pandora::app::RunnerBodySource(r1_path(), std::nan("")), std::invalid_argument);
    CHECK_THROWS_AS(pandora::app::RunnerBodySource(r1_path(), HUGE_VAL), std::invalid_argument);
}

TEST_CASE("RunnerBodySource: scene absente", "[app][body_source]") {
    CHECK_THROWS_AS(pandora::app::RunnerBodySource("introuvable.json", 0.0), std::runtime_error);
}
