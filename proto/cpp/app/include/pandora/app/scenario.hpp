// Scenarios de pandora-proto (spec 4.3) : path, free, jitter, zfight (G2) ; drawcalls, shots, stars
// aux lots G4/G5. Un scenario decide de la camera et de la geometrie de test a chaque frame ; il ne
// modifie jamais l'etat de simulation.
#pragma once

#include <cstdint>
#include <filesystem>
#include <glm/glm.hpp>
#include <glm/gtc/quaternion.hpp>
#include <memory>
#include <nlohmann/json_fwd.hpp>
#include <span>
#include <vector>

#include "pandora/app/body_source.hpp"
#include "pandora/app/options.hpp"
#include "pandora/coords/universe_pos.hpp"
#include "pandora/render/camera.hpp"
#include "pandora/render/debug_geometry.hpp"

namespace pandora::app {

// Objet de test en coordonnees universelles ; converti en DebugInstance relative camera par
// l'application.
struct WorldInstance {
    render::DebugMesh mesh = render::DebugMesh::Cube;
    coords::UniversePos position;
    glm::dquat orientation{1.0, 0.0, 0.0, 0.0};
    glm::dvec3 scale{1.0};
    glm::vec4 color{1.0F};
};

struct InputState {
    bool forward = false;
    bool back = false;
    bool left = false;
    bool right = false;
    bool up = false;
    bool down = false;
    bool fast = false;
    bool look = false;  // bouton droit enfonce
    double look_dx = 0.0;
    double look_dy = 0.0;
};

struct SceneView {
    std::span<const BodyInfo> bodies;
    std::span<const glm::dvec3> positions;  // barycentriques ICRF, ordre de la scene
};

struct ScenarioContext {
    double t_s = 0.0;   // secondes depuis la premiere frame
    double dt_s = 0.0;  // depuis la frame precedente
    std::uint64_t frame = 0;
    double t_tdb_s = 0.0;  // temps TDB presente (secondes depuis J2000)
    double total_s = 0.0;  // warmup + duree (0 : illimite)
    InputState input;
    SceneView scene;
};

struct ScenarioFrame {
    render::CameraPose camera;
    double altitude_m = 0.0;
    std::vector<WorldInstance> instances;
    bool capture = false;
    bool screenshot = false;  // image finale (sans UI) a relire, voir FrameInputs::screenshot
};

class ScenarioDriver {
public:
    virtual ~ScenarioDriver() = default;
    virtual void update(const ScenarioContext& context, ScenarioFrame& out) = 0;
    // Capture RGBA8 d'une frame demandee (arrive 1 a 2 frames plus tard).
    virtual void on_capture(const render::CapturedFrame& /*image*/) {}
    // Ecrit les fichiers propres au scenario (centroid.csv, zfight.csv, PNG...) dans out_dir.
    virtual void finish(const std::filesystem::path& /*out_dir*/) {}
    [[nodiscard]] virtual nlohmann::json report() const;
    [[nodiscard]] virtual bool implemented() const { return true; }
};

std::unique_ptr<ScenarioDriver> make_scenario_driver(const Options& options);

// Pose de `path` (spec 4.3) : camera ancree a la Terre, direction fixe ICRF (+X), altitude
// h(t) = 2 m x (5e25)^u(t), u(t) = (1 - cos(2 pi t / 60 s)) / 2, regard vers le centre de la Terre.
// Calculee image par image a partir de t (aucune accumulation, donc aucune derive).
inline constexpr double kPathPeriodS = 60.0;
inline constexpr double kPathMinAltitudeM = 2.0;
inline constexpr double kPathMaxRatio = 5.0e25;
double path_altitude_m(double t_s);
render::CameraPose path_camera_pose(double t_s, const coords::UniversePos& earth_center,
                                    double earth_radius_m);

// Conversion monde -> relatif camera (soustraction des cellules puis f64, envoi en f32).
std::vector<render::DebugInstance> to_debug_instances(const coords::UniversePos& camera,
                                                      const std::vector<WorldInstance>& world);

}  // namespace pandora::app
