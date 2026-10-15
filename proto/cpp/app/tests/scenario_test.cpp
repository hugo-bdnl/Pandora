// CA-22 (volet pose de camera de `path`) et conversions du rendu relatif camera.
#include "pandora/app/scenario.hpp"

#include <catch2/catch_test_macros.hpp>
#include <cmath>

using pandora::app::path_altitude_m;
using pandora::app::path_camera_pose;

TEST_CASE("path: altitude 2 m -> 1e26 m -> 2 m en 60 s", "[app][scenario]") {
    CHECK(std::abs(path_altitude_m(0.0) - 2.0) < 1.0e-9);
    CHECK(std::abs(path_altitude_m(60.0) - 2.0) <= 1.0e-3);
    CHECK(std::abs(path_altitude_m(30.0) / (2.0 * 5.0e25) - 1.0) < 1.0e-12);  // maximum 1e26 m
}

TEST_CASE("CA-22: pose de camera de path a t = 60 s contre t = 0 : <= 1 mm",
          "[app][scenario][CA-22]") {
    const pandora::coords::UniversePos earth =
        pandora::coords::from_meters({-26531002415.56548, 132064399546.2592, 57268703374.95859});
    const double radius = 6371008.4;
    const auto start = path_camera_pose(0.0, earth, radius);
    const auto end = path_camera_pose(60.0, earth, radius);
    const double drift = glm::length(pandora::coords::sub(end.position, start.position));
    CHECK(drift <= 1.0e-3);
    // Hauteur au-dessus de la surface a t = 0 : 2 m (precision ~0,1 mm).
    const double distance = glm::length(pandora::coords::sub(start.position, earth));
    CHECK(std::abs(distance - (radius + 2.0)) <= 1.0e-3);
    // Pas de derive : appeler deux fois donne la meme pose.
    const auto again = path_camera_pose(0.0, earth, radius);
    CHECK(glm::length(pandora::coords::sub(again.position, start.position)) == 0.0);
}

TEST_CASE("to_debug_instances: positions relatives camera exactes a 1e26 m", "[app][scenario]") {
    const auto camera = pandora::coords::from_meters({1.0e26, 0.0, 0.0});
    pandora::app::WorldInstance cube;
    cube.position = camera.add({0.0, 0.0, -1.5});
    cube.scale = glm::dvec3(2.0);
    const auto instances = pandora::app::to_debug_instances(camera, {cube});
    REQUIRE(instances.size() == 1);
    CHECK(std::abs(instances[0].model[3].z + 1.5F) < 1.0e-6F);
    CHECK(instances[0].model[3].x == 0.0F);
    CHECK(instances[0].model[0].x == 2.0F);
}
