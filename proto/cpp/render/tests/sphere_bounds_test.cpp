// Rectangle ecran des impostors (G3) : contient la silhouette, ecran entier dans la sphere.
#include "../src/sphere_bounds.hpp"

#include <catch2/catch_test_macros.hpp>
#include <cmath>

#include "pandora/render/camera.hpp"

using pandora::render::sphere_scissor;

namespace {
constexpr vk::Extent2D kExtent{1920, 1080};
const glm::mat4 kProj = pandora::render::reverse_z_infinite_projection(
    pandora::render::kVerticalFovRad, 1920.0 / 1080.0, pandora::render::kNearPlaneM);
}  // namespace

TEST_CASE(
    "sphere_scissor: sphere centree devant la camera, rectangle centre et contenant la silhouette",
    "[render][sphere]") {
    const double radius = 1.0e6;
    const double distance = 1.0e7;
    const auto found =
        sphere_scissor(glm::mat4(1.0F), kProj, {0.0, 0.0, -distance}, radius, kExtent);
    REQUIRE(found.has_value());
    const vk::Rect2D rect = found.value_or(vk::Rect2D{});
    // Rayon apparent vertical : tan(asin(r / d)) * (hauteur / 2) / tan(fov / 2).
    const double px = std::tan(std::asin(radius / distance)) * 540.0 /
                      std::tan(pandora::render::kVerticalFovRad * 0.5);
    const double cx = rect.offset.x + rect.extent.width * 0.5;
    const double cy = rect.offset.y + rect.extent.height * 0.5;
    CHECK(std::abs(cx - 960.0) <= 1.0);
    CHECK(std::abs(cy - 540.0) <= 1.0);
    CHECK(rect.extent.height >= 2.0 * px);
    CHECK(rect.extent.height <= 2.0 * px + 20.0);
}

TEST_CASE("sphere_scissor: derriere la camera ou camera dans la sphere", "[render][sphere]") {
    // Derriere la camera : le cone coupe le plan de la camera, le rectangle est conservatif
    // (ecran).
    const auto behind = sphere_scissor(glm::mat4(1.0F), kProj, {0.0, 0.0, 1.0e7}, 1.0e6, kExtent);
    REQUIRE(behind.has_value());
    CHECK(behind.value_or(vk::Rect2D{}).extent.width == kExtent.width);
    const auto inside = sphere_scissor(glm::mat4(1.0F), kProj, {0.0, 0.0, -1.0}, 5.0, kExtent);
    REQUIRE(inside.has_value());
    CHECK(inside.value_or(vk::Rect2D{}).extent.width == kExtent.width);
    CHECK(!sphere_scissor(glm::mat4(1.0F), kProj, {1.0e9, 0.0, -1.0e7}, 1.0e6, kExtent));
    CHECK(!sphere_scissor(glm::mat4(1.0F), kProj, {0.0, 0.0, -1.0}, 0.0, kExtent));
}
