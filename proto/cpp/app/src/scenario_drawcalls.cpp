// Scenario `drawcalls` (spec 4.3, CA-28) : 10^4 cubes dessines par 10^4 appels de dessin
// individuels ; le temps CPU de soumission par frame est dans frames.csv (cpu_submit_ms). Grille
// 100 x 100 de cubes de 0,5 m espaces de 0,6 m, vue de face a 60 m : tous visibles (le cout de
// rasterisation est reel), aucun ne se recouvre.
#include <nlohmann/json.hpp>

#include "scenario_impl.hpp"

namespace pandora::app {

namespace {

constexpr int kGridSide = 100;
constexpr double kCubeSizeM = 0.5;
constexpr double kSpacingM = 0.6;
constexpr double kViewDistanceM = 60.0;

class DrawcallsDriver final : public ScenarioDriver {
public:
    DrawcallsDriver() {
        // Grille dans le plan z = 0 de l'origine universelle, camera a 60 m sur +Z regardant -Z.
        const double half = (kGridSide - 1) * 0.5;
        cubes_.reserve(static_cast<std::size_t>(kGridSide) * kGridSide);
        for (int row = 0; row < kGridSide; ++row) {
            for (int col = 0; col < kGridSide; ++col) {
                WorldInstance cube;
                cube.position =
                    coords::from_meters({(col - half) * kSpacingM, (row - half) * kSpacingM, 0.0});
                cube.scale = glm::dvec3(kCubeSizeM);
                cube.color = glm::vec4(
                    0.2F + 0.8F * static_cast<float>(col) / static_cast<float>(kGridSide - 1),
                    0.2F + 0.8F * static_cast<float>(row) / static_cast<float>(kGridSide - 1), 0.5F,
                    1.0F);
                cubes_.push_back(cube);
            }
        }
    }

    void update(const ScenarioContext& /*context*/, ScenarioFrame& out) override {
        out.camera = render::look_at_pose(coords::from_meters({0.0, 0.0, kViewDistanceM}),
                                          {0.0, 0.0, -1.0}, {0.0, 1.0, 0.0});
        out.altitude_m = kViewDistanceM;
        out.instances = cubes_;
    }

    [[nodiscard]] nlohmann::json report() const override {
        return {{"cubes", cubes_.size()},
                {"drawCallsPerFrame", cubes_.size()},
                {"cubeSizeM", kCubeSizeM},
                {"viewDistanceM", kViewDistanceM}};
    }

private:
    std::vector<WorldInstance> cubes_;
};

}  // namespace

std::unique_ptr<ScenarioDriver> make_drawcalls_driver() {
    return std::make_unique<DrawcallsDriver>();
}

}  // namespace pandora::app
