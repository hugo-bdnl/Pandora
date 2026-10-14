// Etat physique complet des corps a un instant TDB (spec 2.1 F9, D7). Unites SI.
#pragma once

#include <glm/glm.hpp>
#include <string>
#include <vector>

namespace pandora::sim {

struct State {
    double t_tdb_s;
    std::vector<glm::dvec3> position_m;
    std::vector<glm::dvec3> velocity_m_per_s;
    std::vector<double> gm_m3_per_s2;
};

// D7 : SHA-256 (hexadecimal minuscule) des octets little-endian de t_TDB_s, puis, pour chaque
// corps dans l'ordre de la scene, x, y, z, vx, vy, vz, GM (f64).
std::string state_hash(const State& state);

}  // namespace pandora::sim
