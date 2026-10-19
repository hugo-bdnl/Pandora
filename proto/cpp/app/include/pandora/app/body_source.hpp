// Source de positions des corps pour le rendu (spec 4.1). Faux adaptateur (positions figees de r1)
// jusqu'a G5, puis adaptateur sim::runner. Le rendu lit l'etat, ne le modifie jamais.
#pragma once

#include <glm/glm.hpp>
#include <span>
#include <string>
#include <vector>

#include "pandora/render/frame_context.hpp"

namespace pandora::app {

// Description statique d'un corps de la scene (ordre de la scene).
struct BodyInfo {
    std::string id;
    double radius_m = 0.0;
    render::BodyKind kind = render::BodyKind::Other;
    float albedo = 0.3F;  // Lambert, corps sans texture (voir body_source.cpp pour les sources)
};

class BodySource {
public:
    virtual ~BodySource() = default;

    // Positions barycentriques (m, repere ICRF) des corps de la scene, dans l'ordre de la scene.
    virtual void positions_at(double t_tdb_s, std::span<glm::dvec3> out) = 0;
    [[nodiscard]] virtual std::span<const BodyInfo> bodies() const = 0;
};

// Faux source cinematique (non physique, en attendant G5) : x(t) = x0 + v (t - T0), extrapolation
// lineaire des etats initiaux de la scene (proto/shared/data/scenes/<scene>-massive.json). Les
// positions changent a chaque frame, comme avec le runner physique : les ancrages (Terre) bougent
// reellement.
class KinematicBodySource final : public BodySource {
public:
    // Leve std::runtime_error si le fichier est absent ou invalide.
    explicit KinematicBodySource(const std::string& scene_path);

    void positions_at(double t_tdb_s, std::span<glm::dvec3> out) override;
    [[nodiscard]] std::span<const BodyInfo> bodies() const override { return infos_; }
    [[nodiscard]] double epoch_tdb_s() const { return epoch_tdb_s_; }

private:
    std::vector<BodyInfo> infos_;
    std::vector<glm::dvec3> positions_;
    std::vector<glm::dvec3> velocities_;
    double epoch_tdb_s_ = 0.0;
};

}  // namespace pandora::app
