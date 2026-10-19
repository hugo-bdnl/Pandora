// Scenario `stars` (spec 4.3) : fabrique dediee, a remplacer au lot G4 (ce fichier lui appartient).
#include "scenario_impl.hpp"

namespace pandora::app {

namespace {

// Fenetre vide mesuree, camera ancree a la Terre, jusqu'a G4.
class StarsPlaceholderDriver final : public ScenarioDriver {
public:
    void update(const ScenarioContext& context, ScenarioFrame& out) override {
        for (std::size_t i = 0; i < context.scene.bodies.size(); ++i) {
            if (context.scene.bodies[i].kind == render::BodyKind::Earth) {
                out.camera = path_camera_pose(0.0, coords::from_meters(context.scene.positions[i]),
                                              context.scene.bodies[i].radius_m);
                out.altitude_m = path_altitude_m(0.0);
            }
        }
    }
    [[nodiscard]] bool implemented() const override { return false; }
};

}  // namespace

std::unique_ptr<ScenarioDriver> make_stars_driver(const Options& /*options*/) {
    return std::make_unique<StarsPlaceholderDriver>();
}

}  // namespace pandora::app
