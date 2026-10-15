#include "pandora/render/camera.hpp"

#include <cmath>

namespace pandora::render {

namespace {
constexpr double kParallelThreshold = 0.999999;
}

CameraPose look_at_pose(const coords::UniversePos& eye, const glm::dvec3& forward,
                        const glm::dvec3& up) {
    const glm::dvec3 f = glm::normalize(forward);
    glm::dvec3 hint = up;
    if (std::abs(glm::dot(glm::normalize(hint), f)) > kParallelThreshold) {
        hint = std::abs(f.y) < 0.9 ? glm::dvec3(0.0, 1.0, 0.0) : glm::dvec3(1.0, 0.0, 0.0);
    }
    const glm::dvec3 right = glm::normalize(glm::cross(f, hint));
    const glm::dvec3 true_up = glm::cross(right, f);
    CameraPose pose;
    pose.position = eye;
    pose.orientation = glm::normalize(glm::quat_cast(glm::dmat3(right, true_up, -f)));
    return pose;
}

glm::dvec3 forward_of(const CameraPose& pose) {
    return pose.orientation * glm::dvec3(0.0, 0.0, -1.0);
}

glm::mat4 reverse_z_infinite_projection(double vertical_fov_rad, double aspect, double near_m) {
    const double focal = 1.0 / std::tan(vertical_fov_rad * 0.5);
    glm::mat4 proj(0.0F);
    proj[0][0] = static_cast<float>(focal / aspect);
    proj[1][1] = static_cast<float>(-focal);  // NDC Vulkan : Y vers le bas
    proj[2][3] = -1.0F;                       // w_clip = -z_vue
    proj[3][2] = static_cast<float>(near_m);  // z_clip = near => profondeur NDC = near / distance
    return proj;
}

CameraData make_camera_data(const CameraPose& pose, double aspect) {
    CameraData data;
    data.position = pose.position;
    const glm::dmat3 world_from_camera = glm::mat3_cast(pose.orientation);
    data.view = glm::mat4(glm::mat3(glm::transpose(world_from_camera)));
    data.proj = reverse_z_infinite_projection(kVerticalFovRad, aspect, kNearPlaneM);
    data.view_proj = data.proj * data.view;
    return data;
}

}  // namespace pandora::render
