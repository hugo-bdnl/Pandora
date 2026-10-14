// Source de positions des corps pour le rendu (spec 4.1). Faux adaptateur (positions figees de r1)
// jusqu'a G5, puis adaptateur sim::runner. Le rendu lit l'etat, ne le modifie jamais.
#pragma once

#include <glm/glm.hpp>
#include <span>

namespace pandora::app {

class BodySource {
public:
    virtual ~BodySource() = default;

    // Positions barycentriques (m, repere ICRF) des corps de la scene, dans l'ordre de la scene.
    virtual void positions_at(double t_tdb_s, std::span<glm::dvec3> out) = 0;
};

}  // namespace pandora::app
