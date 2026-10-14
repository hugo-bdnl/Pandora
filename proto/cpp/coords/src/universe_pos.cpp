#include "pandora/coords/universe_pos.hpp"

#include <stdexcept>

namespace pandora::coords {

UniversePos UniversePos::add(const glm::dvec3&) const {
    throw std::logic_error("coords: non implemente (lot G2) : add");
}

UniversePos UniversePos::normalize() const {
    throw std::logic_error("coords: non implemente (lot G2) : normalize");
}

glm::vec3 UniversePos::to_camera_relative_f32(const UniversePos&) const {
    throw std::logic_error("coords: non implemente (lot G2) : to_camera_relative_f32");
}

glm::dvec3 sub(const UniversePos&, const UniversePos&) {
    throw std::logic_error("coords: non implemente (lot G2) : sub");
}

}  // namespace pandora::coords
