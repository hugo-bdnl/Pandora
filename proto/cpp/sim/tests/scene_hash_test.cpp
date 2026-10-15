// Chargement de scene et hachage d'etat D7 (spec 002, 2.4 et 4.1).
#include <catch2/catch_test_macros.hpp>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <stdexcept>
#include <string>

#include "pandora/sim/scene.hpp"
#include "pandora/sim/state.hpp"
#include "test_support.hpp"

namespace sim = pandora::sim;
namespace fs = std::filesystem;
using sim::testing::shared_path;

namespace {

// Hachage D7 de l'etat initial de r1, calcule par le TS de reference (crypto.createHash,
// proto/tools/ts-ref) et consigne dans reference/ts/r1-100y.json (samples[0].stateSha256) : verifie
// le format des octets (D7).
constexpr const char* kR1InitialHashFromTs =
    "91ede72283151ece54ae05b3b332d861ec105d836977fc54092188be9b9be091";

fs::path write_temp(const std::string& name, const std::string& content) {
    const fs::path p = fs::temp_directory_path() / ("pandora-scene-test-" + name + ".json");
    std::ofstream(p, std::ios::binary) << content;
    return p;
}

}  // namespace

TEST_CASE("scene: r1 se charge (14 corps, Soleil primaire, epoque 2026-01-01 TDB)",
          "[sim][scene]") {
    const sim::Scene scene = sim::load_scene(shared_path("data/scenes/r1-massive.json"));
    REQUIRE(scene.format_version == 1);
    REQUIRE(scene.name == "r1");
    REQUIRE(scene.epoch_tdb_s == 820497600.0);
    REQUIRE(scene.primary_index == 0);
    REQUIRE(scene.bodies.size() == 14);
    REQUIRE(scene.bodies[0].id == "sun");
    // GM du Soleil de DE440 : 1,327 124 400 412 794 19e20 (constantes.md), egalite float64 avec le
    // JSON.
    REQUIRE(scene.bodies[0].gm_m3_per_s2 == 132712440041279470000.0);
    REQUIRE(scene.bodies[1].velocity_m_per_s.x == 33311.54717745245);
}

TEST_CASE("scene: bench se charge (300 corps)", "[sim][scene]") {
    const sim::Scene scene = sim::load_scene(shared_path("data/scenes/bench-massive.json"));
    REQUIRE(scene.bodies.size() == 300);
}

TEST_CASE("state_hash: D7 egale le hachage du TS sur l'etat initial de r1", "[sim][hash]") {
    const sim::Scene scene = sim::load_scene(shared_path("data/scenes/r1-massive.json"));
    REQUIRE(sim::state_hash(sim::scene_initial_state(scene)) == kR1InitialHashFromTs);

    const auto ref = sim::testing::read_json_file(shared_path("reference/ts/r1-100y.json"));
    REQUIRE(ref.at("samples").at(0).at("stateSha256") == kR1InitialHashFromTs);
}

TEST_CASE("state_hash: sensible au dernier bit et au temps", "[sim][hash]") {
    const sim::Scene scene = sim::load_scene(shared_path("data/scenes/r1-massive.json"));
    sim::State s = sim::scene_initial_state(scene);
    const std::string h0 = sim::state_hash(s);
    s.velocity_m_per_s[3].z = std::nextafter(s.velocity_m_per_s[3].z, 1e30);
    REQUIRE(sim::state_hash(s) != h0);
    s = sim::scene_initial_state(scene);
    s.t_tdb_s = std::nextafter(s.t_tdb_s, 1e30);
    REQUIRE(sim::state_hash(s) != h0);
}

TEST_CASE("scene: les fichiers invalides sont refuses avec une erreur explicite", "[sim][scene]") {
    REQUIRE_THROWS_AS(sim::load_scene((fs::temp_directory_path() / "pandora-absent.json").string()),
                      std::runtime_error);

    const std::string body =
        R"({"id":"a","name":"A","gmM3PerS2":1e10,"radiusM":1,"positionM":[0,0,0],"velocityMPerS":[0,0,0]})";
    const auto make = [&](const std::string& head, const std::string& bodies) {
        return "{" + head + R"("name":"t","epochTdbS":0,"bodies":[)" + bodies + "]}";
    };
    const auto bad = [&](const std::string& tag, const std::string& json) {
        const fs::path p = write_temp(tag, json);
        INFO(tag);
        REQUIRE_THROWS_AS(sim::load_scene(p.string()), std::runtime_error);
        fs::remove(p);
    };
    const std::string ok_head = R"("formatVersion":1,"primaryIndex":0,)";
    bad("json", "{ pas du json");
    bad("not-object", "[1,2]");
    bad("version", make(R"("formatVersion":2,"primaryIndex":0,)", body));
    bad("primary-range", make(R"("formatVersion":1,"primaryIndex":1,)", body));
    bad("no-bodies", make(ok_head, ""));
    bad("gm-zero",
        make(
            ok_head,
            R"({"id":"a","name":"A","gmM3PerS2":0,"radiusM":1,"positionM":[0,0,0],"velocityMPerS":[0,0,0]})"));
    bad("vec-len",
        make(
            ok_head,
            R"({"id":"a","name":"A","gmM3PerS2":1,"radiusM":1,"positionM":[0,0],"velocityMPerS":[0,0,0]})"));
    bad("vec-string",
        make(
            ok_head,
            R"({"id":"a","name":"A","gmM3PerS2":1,"radiusM":1,"positionM":[0,0,"x"],"velocityMPerS":[0,0,0]})"));
    bad("radius-neg",
        make(
            ok_head,
            R"({"id":"a","name":"A","gmM3PerS2":1,"radiusM":-1,"positionM":[0,0,0],"velocityMPerS":[0,0,0]})"));

    const fs::path good = write_temp("good", make(ok_head, body));
    REQUIRE(sim::load_scene(good.string()).bodies.size() == 1);
    fs::remove(good);
}
