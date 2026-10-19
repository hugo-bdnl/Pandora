#include "pandora/app/scenario.hpp"

#include <algorithm>
#include <cmath>
#include <limits>
#include <nlohmann/json.hpp>
#include <numbers>
#include <stdexcept>

#include "scenario_impl.hpp"

namespace pandora::app {

nlohmann::json ScenarioDriver::report() const {
    return nlohmann::json::object();
}

double path_altitude_m(double t_s) {
    const double u = (1.0 - std::cos(2.0 * std::numbers::pi * t_s / kPathPeriodS)) * 0.5;
    return kPathMinAltitudeM * std::pow(kPathMaxRatio, u);
}

render::CameraPose path_camera_pose(double t_s, const coords::UniversePos& earth_center,
                                    double earth_radius_m) {
    const glm::dvec3 direction(1.0, 0.0, 0.0);  // fixe en ICRF
    const coords::UniversePos eye =
        earth_center.add(direction * (earth_radius_m + path_altitude_m(t_s)));
    return render::look_at_pose(eye, -direction, glm::dvec3(0.0, 0.0, 1.0));
}

std::vector<render::DebugInstance> to_debug_instances(const coords::UniversePos& camera,
                                                      const std::vector<WorldInstance>& world) {
    std::vector<render::DebugInstance> result;
    result.reserve(world.size());
    for (const WorldInstance& item : world) {
        const glm::dmat4 rotation = glm::mat4_cast(item.orientation);
        glm::dmat4 model = rotation;
        model[0] *= item.scale.x;
        model[1] *= item.scale.y;
        model[2] *= item.scale.z;
        const glm::vec3 relative = item.position.to_camera_relative_f32(camera);
        render::DebugInstance instance;
        instance.mesh = item.mesh;
        instance.model = glm::mat4(model);
        instance.model[3] = glm::vec4(relative, 1.0F);
        instance.color = item.color;
        result.push_back(instance);
    }
    return result;
}

namespace {

const BodyInfo* find_kind(const SceneView& scene, render::BodyKind kind, std::size_t& index) {
    for (std::size_t i = 0; i < scene.bodies.size(); ++i) {
        if (scene.bodies[i].kind == kind) {
            index = i;
            return &scene.bodies[i];
        }
    }
    return nullptr;
}

class PathDriver final : public ScenarioDriver {
public:
    void update(const ScenarioContext& context, ScenarioFrame& out) override {
        std::size_t earth = 0;
        const BodyInfo* info = find_kind(context.scene, render::BodyKind::Earth, earth);
        if (info == nullptr) {
            throw std::runtime_error("scenario path : la Terre est absente de la scene");
        }
        earth_ = coords::from_meters(context.scene.positions[earth]);
        radius_m_ = info->radius_m;
        out.camera = path_camera_pose(context.t_s, earth_, radius_m_);
        out.altitude_m = path_altitude_m(context.t_s);
    }

    [[nodiscard]] nlohmann::json report() const override {
        // CA-22 : pose a t = 60 s contre t = 0 (meme ancrage), ecart en metres.
        const render::CameraPose start = path_camera_pose(0.0, earth_, radius_m_);
        const render::CameraPose end = path_camera_pose(kPathPeriodS, earth_, radius_m_);
        const double drift = glm::length(coords::sub(end.position, start.position));
        return {{"poseDriftT60VsT0M", drift}, {"periodS", kPathPeriodS}};
    }

private:
    coords::UniversePos earth_;
    double radius_m_ = 0.0;
};

class FreeDriver final : public ScenarioDriver {
public:
    void update(const ScenarioContext& context, ScenarioFrame& out) override {
        std::size_t earth = 0;
        const BodyInfo* info = find_kind(context.scene, render::BodyKind::Earth, earth);
        if (info == nullptr) {
            throw std::runtime_error("scenario free : la Terre est absente de la scene");
        }
        const coords::UniversePos earth_pos = coords::from_meters(context.scene.positions[earth]);
        if (!initialized_) {
            initialized_ = true;
            position_ = earth_pos.add(glm::dvec3(1.0, 0.0, 0.0) * (info->radius_m + 2.0e7));
            yaw_ = std::numbers::pi;  // regarde vers -X : la Terre
            pitch_ = 0.0;
        }
        const InputState& in = context.input;
        if (in.look) {
            yaw_ -= in.look_dx * kLookRadPerPixel;
            pitch_ = std::clamp(pitch_ - in.look_dy * kLookRadPerPixel, -1.5, 1.5);
        }
        const glm::dvec3 forward(std::cos(pitch_) * std::cos(yaw_),
                                 std::cos(pitch_) * std::sin(yaw_), std::sin(pitch_));
        const glm::dvec3 world_up(0.0, 0.0, 1.0);
        const glm::dvec3 right = glm::normalize(glm::cross(forward, world_up));
        const glm::dvec3 up = glm::cross(right, forward);

        const double altitude = nearest_surface_distance(context.scene);
        // Vitesse plafonnee (kMaxSpeedMps) : evite tout depassement des cellules i64 apres un long
        // vol.
        const double speed =
            std::min(std::max(altitude, 1.0) * 0.8 * (in.fast ? 10.0 : 1.0), kMaxSpeedMps);
        glm::dvec3 move(0.0);
        move += forward * (static_cast<double>(in.forward) - static_cast<double>(in.back));
        move += right * (static_cast<double>(in.right) - static_cast<double>(in.left));
        move += up * (static_cast<double>(in.up) - static_cast<double>(in.down));
        const coords::UniversePos previous = position_;
        position_ = position_.add(move * speed * context.dt_s);
        // Position plafonnee : au-dela de kMaxDistanceM de l'origine le deplacement est annule.
        if (glm::length(coords::to_meters(position_)) > kMaxDistanceM) {
            position_ = previous;
        }

        out.camera = render::look_at_pose(position_, forward, world_up);
        out.altitude_m = nearest_surface_distance(context.scene);
        if (!ladder_built_) {
            ladder_built_ = true;
            const glm::vec4 colors[3] = {
                {1.0F, 0.3F, 0.3F, 1.0F}, {0.3F, 1.0F, 0.3F, 1.0F}, {0.4F, 0.5F, 1.0F, 1.0F}};
            const double sizes[3] = {1.0, 1.0e3, 1.0e6};
            for (int k = 0; k < 3; ++k) {
                WorldInstance cube;
                cube.position =
                    position_.add(forward * (10.0 * sizes[k]) + right * ((k - 1) * 3.0 * sizes[k]));
                cube.scale = glm::dvec3(sizes[k]);
                cube.color = colors[k];
                ladder_.push_back(cube);
            }
        }
        out.instances = ladder_;
    }

private:
    static constexpr double kLookRadPerPixel = 0.0025;
    static constexpr double kMaxSpeedMps = 1.0e24;
    static constexpr double kMaxDistanceM = 1.0e27;

    // Distance du centre camera a la surface du corps le plus proche (m, minimum 0).
    double nearest_surface_distance(const SceneView& scene) const {
        double best = std::numeric_limits<double>::max();
        for (std::size_t i = 0; i < scene.bodies.size(); ++i) {
            const double distance =
                glm::length(coords::sub(position_, coords::from_meters(scene.positions[i]))) -
                scene.bodies[i].radius_m;
            best = std::min(best, distance);
        }
        return std::max(best, 0.0);
    }

    bool initialized_ = false;
    bool ladder_built_ = false;
    coords::UniversePos position_;
    double yaw_ = 0.0;
    double pitch_ = 0.0;
    std::vector<WorldInstance> ladder_;
};

// Scenarios des lots G4/G5 : fenetre vide mesuree, camera ancree a la Terre.
class PendingDriver final : public ScenarioDriver {
public:
    void update(const ScenarioContext& context, ScenarioFrame& out) override {
        std::size_t earth = 0;
        const BodyInfo* info = find_kind(context.scene, render::BodyKind::Earth, earth);
        if (info != nullptr) {
            out.camera = path_camera_pose(0.0, coords::from_meters(context.scene.positions[earth]),
                                          info->radius_m);
            out.altitude_m = path_altitude_m(0.0);
        }
    }
    [[nodiscard]] bool implemented() const override { return false; }
};

}  // namespace

std::unique_ptr<ScenarioDriver> make_scenario_driver(const Options& options) {
    switch (options.scenario) {
        case Scenario::Path:
            return std::make_unique<PathDriver>();
        case Scenario::Free:
            return std::make_unique<FreeDriver>();
        case Scenario::Jitter:
            return make_jitter_driver();
        case Scenario::Zfight:
            return make_zfight_driver(options.warmup_s, options.duration_s);
        case Scenario::Shots:
            return make_shots_driver();
        case Scenario::Stars:
            return make_stars_driver(options);
        case Scenario::Drawcalls:
            break;
    }
    return std::make_unique<PendingDriver>();
}

}  // namespace pandora::app
