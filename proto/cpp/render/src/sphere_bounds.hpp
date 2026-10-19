// Rectangle ecran conservatif de la projection d'une sphere (scissor des impostors).
#pragma once

#include <glm/glm.hpp>
#include <optional>
#include <vulkan/vulkan.hpp>

namespace pandora::render {

// `center_rel` : centre relatif a la camera (m, double). nullopt : sphere hors ecran. Camera dans
// la sphere ou cone de silhouette coupant le plan de la camera : ecran entier.
std::optional<vk::Rect2D> sphere_scissor(const glm::mat4& view, const glm::mat4& proj,
                                         const glm::dvec3& center_rel, double radius,
                                         vk::Extent2D extent);

}  // namespace pandora::render
