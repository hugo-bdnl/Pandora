// Scene de simulation (format r1-massive.json / bench-massive.json, spec 2.2). Unites SI.
#pragma once

#include <cstddef>
#include <glm/glm.hpp>
#include <string>
#include <vector>

#include "pandora/sim/state.hpp"

namespace pandora::sim {

struct SceneBody {
    std::string id;
    std::string name;
    double gm_m3_per_s2;
    double radius_m;
    glm::dvec3 position_m;
    glm::dvec3 velocity_m_per_s;
};

struct Scene {
    int format_version;
    std::string name;
    double epoch_tdb_s;
    std::size_t primary_index;
    std::vector<SceneBody> bodies;
};

// Charge une scene JSON. Erreur de lecture ou de schema : leve std::runtime_error.
Scene load_scene(const std::string& path);

// Etat initial (t = epoch, positions, vitesses et GM dans l'ordre de la scene).
State scene_initial_state(const Scene& scene);

}  // namespace pandora::sim
