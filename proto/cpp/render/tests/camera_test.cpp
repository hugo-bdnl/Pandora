// Camera et projection reverse-Z a plan lointain infini (spec 2.1 F4).
#include "pandora/render/camera.hpp"

#include <catch2/catch_test_macros.hpp>
#include <cmath>

namespace {

glm::vec4 project(const glm::mat4& proj, const glm::vec3& view_space) {
    return proj * glm::vec4(view_space, 1.0F);
}

}  // namespace

TEST_CASE("camera: profondeur NDC reverse-Z = near / distance", "[render][camera]") {
    const glm::mat4 proj = pandora::render::reverse_z_infinite_projection(
        pandora::render::kVerticalFovRad, 16.0 / 9.0, pandora::render::kNearPlaneM);
    const auto depth_at = [&](float distance) {
        const glm::vec4 clip = project(proj, {0.0F, 0.0F, -distance});
        return clip.z / clip.w;
    };
    CHECK(depth_at(static_cast<float>(pandora::render::kNearPlaneM)) == 1.0F);  // plan proche -> 1
    CHECK(depth_at(1.0F) == 0.05F);
    CHECK(depth_at(1.0e10F) < 1.0e-10F);      // a l'infini -> 0 (pas de plan lointain)
    CHECK(depth_at(10.0F) < depth_at(5.0F));  // plus loin = plus petit (test GREATER)
    CHECK(pandora::render::kNearPlaneM <= 0.05);
}

TEST_CASE("camera: Y vers le bas (NDC Vulkan) et centre sur l'axe", "[render][camera]") {
    const glm::mat4 proj =
        pandora::render::reverse_z_infinite_projection(pandora::render::kVerticalFovRad, 1.0, 0.05);
    const glm::vec4 up = project(proj, {0.0F, 1.0F, -2.0F});
    CHECK(up.y / up.w < 0.0F);  // un point au-dessus de l'axe a un NDC y negatif
    const glm::vec4 centre = project(proj, {0.0F, 0.0F, -2.0F});
    CHECK(centre.x == 0.0F);
    CHECK(centre.y == 0.0F);
}

TEST_CASE("camera: look_at_pose oriente -Z vers la cible, vue = rotation seule",
          "[render][camera]") {
    using pandora::coords::UniversePos;
    const UniversePos eye = pandora::coords::from_meters({1.0e26, 0.0, 0.0});
    const auto pose = pandora::render::look_at_pose(eye, {0.0, 0.0, -1.0}, {0.0, 1.0, 0.0});
    const glm::dvec3 forward = pandora::render::forward_of(pose);
    CHECK(std::abs(forward.z + 1.0) < 1.0e-12);
    const pandora::render::CameraData data = pandora::render::make_camera_data(pose, 16.0 / 9.0);
    // Un point a 3 m devant la camera (relatif camera) se projette au centre.
    const glm::vec4 view_point = data.view * glm::vec4(0.0F, 0.0F, -3.0F, 1.0F);
    CHECK(std::abs(view_point.z + 3.0F) < 1.0e-5F);
    CHECK(data.view[3] == glm::vec4(0.0F, 0.0F, 0.0F, 1.0F));  // aucune translation dans la vue
    // Direction de visee colineaire a `up` : repli sans NaN.
    const auto degenerate = pandora::render::look_at_pose(eye, {0.0, 1.0, 0.0}, {0.0, 1.0, 0.0});
    CHECK(std::isfinite(degenerate.orientation.w));
}
