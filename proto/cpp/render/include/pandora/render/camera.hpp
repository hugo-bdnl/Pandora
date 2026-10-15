// Camera (spec 2.1 F3, F4) : pose en coordonnees hierarchiques, projection reverse-Z a plan
// lointain infini, plan proche <= 0,05 m. Rendu relatif camera : la matrice de vue ne contient QUE
// la rotation ; la translation est appliquee sur CPU en soustrayant les cellules
// (coords::UniversePos) avant l'envoi en f32.
#pragma once

#include <glm/glm.hpp>
#include <glm/gtc/quaternion.hpp>

#include "pandora/coords/universe_pos.hpp"
#include "pandora/render/frame_context.hpp"

namespace pandora::render {

inline constexpr double kNearPlaneM = 0.05;
inline constexpr double kVerticalFovRad = 1.0471975511965976;  // 60 degres

// Pose : `orientation` est la rotation camera -> monde (ICRF). La camera regarde le long de -Z, +Y
// en haut.
struct CameraPose {
    coords::UniversePos position;
    glm::dquat orientation{1.0, 0.0, 0.0, 0.0};
};

// Pose en `eye` regardant dans la direction `forward` (non nulle), +Y de la camera au plus pres de
// `up`. Si `up` est colineaire a `forward`, un axe de repli est choisi.
CameraPose look_at_pose(const coords::UniversePos& eye, const glm::dvec3& forward,
                        const glm::dvec3& up);

// Direction avant (monde) de la pose.
glm::dvec3 forward_of(const CameraPose& pose);

// Projection Vulkan (Y vers le bas) reverse-Z a plan lointain infini : profondeur NDC = near /
// distance (1 au plan proche, 0 a l'infini). Test de profondeur GREATER, effacement a 0.
glm::mat4 reverse_z_infinite_projection(double vertical_fov_rad, double aspect, double near_m);

// view (rotation seule), proj, view_proj et position, pour FrameContext::camera.
CameraData make_camera_data(const CameraPose& pose, double aspect);

}  // namespace pandora::render
