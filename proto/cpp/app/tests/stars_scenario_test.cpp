// Lot G4 : projection des etoiles, visee decalee, mesure du centroide, prises 4 a 6.
#include <catch2/catch_approx.hpp>
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <numbers>
#include <optional>
#include <stdexcept>

#include "../src/scenario/stars.hpp"

using Catch::Approx;
using namespace pandora;
using namespace pandora::app::stars_scenario;

namespace {

constexpr std::uint32_t kW = 1920;
constexpr std::uint32_t kH = 1080;
constexpr double kDeg = std::numbers::pi / 180.0;

// clang-tidy ne reconnait pas REQUIRE comme verification : test explicite puis lecture.
template <class T>
T need(const std::optional<T>& value) {
    if (!value.has_value()) {
        throw std::runtime_error("valeur absente");
    }
    return *value;
}

render::CameraPose looking_along_x() {
    return render::look_at_pose(coords::UniversePos{}, {1.0, 0.0, 0.0}, {0.0, 0.0, 1.0});
}

}  // namespace

TEST_CASE("projection : l'axe optique tombe au centre de l'image", "[app][stars]") {
    const auto p = need(project_direction({1.0, 0.0, 0.0}, looking_along_x(), kW, kH));
    CHECK(p.x == Approx(960.0).margin(1e-9));
    CHECK(p.y == Approx(540.0).margin(1e-9));
}

TEST_CASE("projection : 30 degres vers le haut = bord haut, 30 degres de champ vertical",
          "[app][stars]") {
    const double a = 30.0 * kDeg;
    const auto up =
        need(project_direction({std::cos(a), 0.0, std::sin(a)}, looking_along_x(), kW, kH));
    CHECK(up.y == Approx(0.0).margin(1e-6));  // Z ICRF est le haut de l'image
    CHECK(up.x == Approx(960.0).margin(1e-6));
    const auto down =
        need(project_direction({std::cos(a), 0.0, -std::sin(a)}, looking_along_x(), kW, kH));
    CHECK(down.y == Approx(1080.0).margin(1e-6));
}

TEST_CASE("projection : bord droit a tan(theta) = tan(30) x 16/9, droite = -Y", "[app][stars]") {
    const double theta = std::atan(std::tan(30.0 * kDeg) * 16.0 / 9.0);
    const auto right = need(
        project_direction({std::cos(theta), -std::sin(theta), 0.0}, looking_along_x(), kW, kH));
    CHECK(right.x == Approx(1920.0).margin(1e-6));
    CHECK(right.y == Approx(540.0).margin(1e-6));
}

TEST_CASE("projection : derriere la camera = pas de position", "[app][stars]") {
    CHECK_FALSE(project_direction({-1.0, 0.0, 0.0}, looking_along_x(), kW, kH).has_value());
    CHECK_FALSE(
        project_direction({0.0, 1.0, 0.0}, looking_along_x(), kW, kH).has_value());  // 90 deg
}

TEST_CASE("offset_aim : visee a l'angle demande de l'etoile, unitaire", "[app][stars]") {
    const glm::dvec3 star = glm::normalize(glm::dvec3(-0.494323, 2.476731, -0.758485));
    for (const double angle : {0.0, 6.0, 24.0}) {
        for (const double azimuth : {0.0, 1.0, 2.5, 5.0}) {
            const glm::dvec3 aim = offset_aim(star, angle * kDeg, azimuth);
            CHECK(glm::length(aim) == Approx(1.0).margin(1e-12));
            CHECK(std::acos(std::clamp(glm::dot(aim, star), -1.0, 1.0)) ==
                  Approx(angle * kDeg).margin(1e-9));
        }
    }
}

TEST_CASE("offset_aim : l'etoile decalee se projette ou la geometrie le dit", "[app][stars]") {
    const glm::dvec3 star = glm::normalize(glm::dvec3(0.3, -0.8, 0.5));
    const glm::dvec3 aim = offset_aim(star, 20.0 * kDeg, 0.7);
    const auto pose = render::look_at_pose(coords::UniversePos{}, aim, {0.0, 0.0, 1.0});
    const auto p = need(project_direction(star, pose, kW, kH));
    // Distance a l'axe : tan(20 deg) x focale en pixels (540 / tan 30).
    const double expected_radius = std::tan(20.0 * kDeg) * 540.0 / std::tan(30.0 * kDeg);
    CHECK(std::hypot(p.x - 960.0, p.y - 540.0) == Approx(expected_radius).epsilon(5e-3));
}

TEST_CASE("measure_centroid retrouve le centre d'une gaussienne echantillonnee", "[app][stars]") {
    render::CapturedFrame image;
    image.width = 200;
    image.height = 100;
    image.rgba.assign(static_cast<std::size_t>(image.width) * image.height * 4, 0);
    const double cx = 120.37;
    const double cy = 41.81;
    for (std::uint32_t y = 0; y < image.height; ++y) {
        for (std::uint32_t x = 0; x < image.width; ++x) {
            const double dx = x + 0.5 - cx;
            const double dy = y + 0.5 - cy;
            const double v = 200.0 * std::exp(-(dx * dx + dy * dy) / (2.0 * 0.85 * 0.85)) + 3.0;
            auto* px = &image.rgba[(static_cast<std::size_t>(y) * image.width + x) * 4];
            px[0] = px[1] = px[2] = static_cast<std::uint8_t>(std::lround(v));
            px[3] = 255;
        }
    }
    const auto c = need(measure_centroid(image, {118.0, 44.0}, 8, 5));
    CHECK(c.x == Approx(cx).margin(0.03));
    CHECK(c.y == Approx(cy).margin(0.03));
    CHECK_FALSE(measure_centroid(image, {20.0, 90.0}, 5, 5).has_value());  // fond plat
}

TEST_CASE("prises 4 a 6 : distances demandees, Soleil dans le champ en prise 4", "[app][stars]") {
    const coords::UniversePos earth =
        coords::from_meters({-26531002415.56548, 132064399546.2592, 57268703374.95859});
    const glm::dvec3 sun_from_earth(2.6e10, -1.32e11, -5.7e10);
    const double distances[3] = {1.0e13, 1.0e21, 1.0e26};
    for (int n = 4; n <= 6; ++n) {
        const DeepSkyShot shot = deep_sky_shot(n, earth, sun_from_earth);
        const double d = glm::length(coords::sub(shot.camera.position, earth));
        CHECK(d == Approx(distances[n - 4]).epsilon(1e-9));
        CHECK(shot.altitude_m == Approx(distances[n - 4]).epsilon(1e-6));
    }
    const DeepSkyShot four = deep_sky_shot(4, earth, sun_from_earth);
    const auto sun_dir =
        glm::normalize(coords::sub(earth.add(sun_from_earth), four.camera.position));
    const auto sun_px = need(project_direction(sun_dir, four.camera, kW, kH));
    CHECK(sun_px.x == Approx(960.0).margin(1.0));  // le Soleil est au centre
    CHECK(sun_px.y == Approx(540.0).margin(1.0));
    // Prises 5 et 6 : l'origine de l'univers (centre de la galaxie) est au centre de l'image.
    for (int n = 5; n <= 6; ++n) {
        const DeepSkyShot shot = deep_sky_shot(n, earth, sun_from_earth);
        const glm::dvec3 to_origin = -glm::normalize(coords::to_meters(shot.camera.position));
        const auto origin_px = need(project_direction(to_origin, shot.camera, kW, kH));
        CHECK(origin_px.x == Approx(960.0).margin(1.0));
        CHECK(origin_px.y == Approx(540.0).margin(1.0));
    }
    CHECK_THROWS(deep_sky_shot(3, earth, sun_from_earth));
}
