#include "pandora/app/orientation.hpp"

#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <numbers>

using namespace pandora::app;

TEST_CASE("orientation: le pole de la Terre est +Z ICRF (alpha = 0, delta = 90)",
          "[app][orientation]") {
    const glm::dvec3 pole = body_orientation("earth", 0.0) * glm::dvec3(0.0, 0.0, 1.0);
    CHECK(std::abs(pole.x) < 1e-12);
    CHECK(std::abs(pole.y) < 1e-12);
    CHECK(std::abs(pole.z - 1.0) < 1e-12);
}

TEST_CASE("orientation: meridien origine de la Terre a J2000 et rotation sideree",
          "[app][orientation]") {
    const auto elements = rotation_elements("earth");
    REQUIRE(elements);
    CHECK(std::abs(prime_meridian_rad(*elements, 0.0) - 190.147 * std::numbers::pi / 180.0) <
          1e-12);
    // Longitude 0 du corps a J2000 : Rz(alpha + 90) Rx(0) Rz(W) applique a +X = angle alpha+90+W.
    const glm::dvec3 lon0 = body_orientation("earth", 0.0) * glm::dvec3(1.0, 0.0, 0.0);
    const double angle = std::atan2(lon0.y, lon0.x);
    const double expected = (90.0 + 190.147) * std::numbers::pi / 180.0;
    CHECK(std::abs(std::remainder(angle - expected, 2.0 * std::numbers::pi)) < 1e-12);
    // Un jour solaire plus tard (86400 s) : W avance de 360.9856235 deg.
    CHECK(std::abs(std::remainder(prime_meridian_rad(*elements, 86400.0) -
                                      prime_meridian_rad(*elements, 0.0) -
                                      360.9856235 * std::numbers::pi / 180.0,
                                  2.0 * std::numbers::pi)) < 1e-12);
}

TEST_CASE("orientation: pole de Mars et rotation retrograde de Venus", "[app][orientation]") {
    const auto mars = rotation_elements("mars");
    REQUIRE(mars);
    const glm::dvec3 pole = body_to_icrf(*mars, 0.0) * glm::dvec3(0.0, 0.0, 1.0);
    const double ra = 317.269202 * std::numbers::pi / 180.0;
    const double dec = 54.432516 * std::numbers::pi / 180.0;
    CHECK(std::abs(pole.x - std::cos(dec) * std::cos(ra)) < 1e-12);
    CHECK(std::abs(pole.y - std::cos(dec) * std::sin(ra)) < 1e-12);
    CHECK(std::abs(pole.z - std::sin(dec)) < 1e-12);
    const auto venus = rotation_elements("venus");
    REQUIRE(venus);
    CHECK((venus.has_value() && venus->w_rate_deg_per_day < 0.0));
    CHECK(!rotation_elements("ceres"));
    CHECK(body_orientation("ceres", 1.0e8) == glm::dquat(1.0, 0.0, 0.0, 0.0));
}
