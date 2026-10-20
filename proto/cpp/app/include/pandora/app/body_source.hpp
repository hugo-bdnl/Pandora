// Source de positions des corps pour le rendu (spec 4.1). Adaptateur sim::runner (lot G5). Le
// rendu lit l'etat, ne le modifie jamais.
#pragma once

#include <cstdint>
#include <glm/glm.hpp>
#include <memory>
#include <span>
#include <string>
#include <vector>

#include "pandora/render/frame_context.hpp"
#include "pandora/sim/runner.hpp"

namespace pandora::app {

// Description statique d'un corps de la scene (ordre de la scene).
struct BodyInfo {
    std::string id;
    double radius_m = 0.0;
    render::BodyKind kind = render::BodyKind::Other;
    float albedo = 0.3F;  // Lambert, corps sans texture (voir body_source.cpp pour les sources)
};

// Compteurs du runner (run.json, panneau F2).
struct SourceStats {
    std::uint64_t clamp_count = 0;
    std::uint64_t steps = 0;
    double busy_ratio = 0.0;
};

class BodySource {
public:
    virtual ~BodySource() = default;

    // Positions barycentriques (m, repere ICRF) des corps de la scene, dans l'ordre de la scene.
    // Renvoie true si l'instant demande a ete borne a la fenetre des polynomes publies.
    virtual bool positions_at(double t_tdb_s, std::span<glm::dvec3> out) = 0;
    [[nodiscard]] virtual std::span<const BodyInfo> bodies() const = 0;
    [[nodiscard]] virtual double epoch_tdb_s() const = 0;
    [[nodiscard]] virtual SourceStats stats() const = 0;
};

// Adaptateur sim::runner : physique r1 reelle (IAS15, 1PN, eps 1e-9, pairwise, 1 fil, comme les
// valeurs par defaut de pandora-sim). Le fil physique demarre a start_physics() (horloge a la
// vitesse warp_years_per_s), apres le chargement des ressources de rendu.
class RunnerBodySource final : public BodySource {
public:
    // Leve std::runtime_error si la scene est absente ou invalide, std::invalid_argument si le warp
    // n'est pas fini et >= 0.
    RunnerBodySource(const std::string& scene_path, double warp_years_per_s);

    // Demarre le fil physique ; leve std::runtime_error s'il echoue (D6, etat invalide).
    void start_physics();

    // Leve std::logic_error avant start_physics(), std::runtime_error si le fil physique a echoue.
    bool positions_at(double t_tdb_s, std::span<glm::dvec3> out) override;
    [[nodiscard]] std::span<const BodyInfo> bodies() const override { return infos_; }
    [[nodiscard]] double epoch_tdb_s() const override { return scene_.epoch_tdb_s; }
    [[nodiscard]] SourceStats stats() const override;

private:
    sim::Scene scene_;
    std::vector<BodyInfo> infos_;
    double warp_years_per_s_;
    std::unique_ptr<sim::runner::Handle> runner_;
};

}  // namespace pandora::app
