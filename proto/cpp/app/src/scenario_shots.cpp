// Scenario `shots` (spec 4.3) : physique en pause a T0, captures PNG de l'image finale (apres
// tonemap, sans UI). Lot G3 : captures 1 a 3 (sol, limbe, Terre + terminateur + Lune) ; lot G4 :
// captures 4 a 6 (Soleil + etoiles, galaxie, 1e26 m), poses dans scenario/stars.cpp.
#include <algorithm>
#include <cmath>
#include <filesystem>
#include <functional>
#include <map>
#include <nlohmann/json.hpp>
#include <numbers>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

#include "pandora/app/orientation.hpp"
#include "pandora/render/image_io.hpp"
#include "scenario/stars.hpp"
#include "scenario_impl.hpp"

namespace pandora::app {

namespace {

constexpr double kDegToRad = std::numbers::pi / 180.0;
constexpr std::uint64_t kFramesPerShot = 8;
constexpr std::uint64_t kCaptureFrameInShot = 5;  // les LUT et les descripteurs sont etablis
constexpr double kGroundAltitudeM = 2.0;
constexpr double kGroundSunElevationRad = 20.0 * kDegToRad;
constexpr double kGroundPitchRad = 5.0 * kDegToRad;
constexpr double kLimbAltitudeM = 400.0e3;
// Point survole pour la capture 2 : ouest des Etats-Unis, au crepuscule a T0 (choisi pour montrer
// le terminateur et les lumieres nocturnes ; le rapport donne l'elevation du Soleil au sol).
constexpr double kLimbLatitudeDeg = 40.0;
constexpr double kLimbLongitudeDeg = -111.0;
constexpr double kLimbAzimuthOffsetRad = 50.0 * kDegToRad;
constexpr double kMoonShotDistanceM = 1.0e8;

struct LocalFrame {  // verticale locale et horizon
    glm::dvec3 up;
    glm::dvec3 toward_sun;  // horizontal, unitaire
};

struct SceneGeometry {
    coords::UniversePos earth;
    double earth_radius_m = 0.0;
    glm::dvec3 sun_dir;  // Terre -> Soleil
    glm::dvec3 sun_m;    // Terre -> Soleil (m)
    glm::dvec3 pole;     // axe de rotation de la Terre (ICRF)
    glm::dquat earth_q;  // repere de la Terre -> ICRF
    glm::dvec3 moon_m;   // Terre -> Lune
};

struct ShotPose {
    render::CameraPose camera;
    double altitude_m = 0.0;
    nlohmann::json details;
};

SceneGeometry read_scene(const ScenarioContext& context) {
    SceneGeometry g;
    std::optional<glm::dvec3> sun;
    std::optional<glm::dvec3> moon;
    std::optional<glm::dvec3> earth;
    for (std::size_t i = 0; i < context.scene.bodies.size(); ++i) {
        const BodyInfo& info = context.scene.bodies[i];
        const glm::dvec3& p = context.scene.positions[i];
        if (info.kind == render::BodyKind::Earth) {
            earth = p;
            g.earth_radius_m = info.radius_m;
        } else if (info.kind == render::BodyKind::Sun) {
            sun = p;
        } else if (info.kind == render::BodyKind::Moon) {
            moon = p;
        }
    }
    if (!sun || !moon || !earth) {
        throw std::runtime_error("scenario shots : Soleil, Terre et Lune requis dans la scene");
    }
    g.earth = coords::from_meters(*earth);
    g.sun_m = *sun - *earth;
    g.sun_dir = glm::normalize(g.sun_m);
    g.moon_m = *moon - *earth;
    g.earth_q = body_orientation("earth", context.t_tdb_s);
    g.pole = g.earth_q * glm::dvec3(0.0, 0.0, 1.0);
    return g;
}

// Point de la surface ou le Soleil est a `elevation_rad` au-dessus de l'horizon, sur le plan
// contenant la direction du Soleil et l'axe de rotation, du cote de l'hemisphere nord.
LocalFrame ground_frame(const SceneGeometry& g, double elevation_rad) {
    const glm::dvec3 north_perp = glm::normalize(g.pole - g.sun_dir * glm::dot(g.pole, g.sun_dir));
    const double zenith_angle = std::numbers::pi / 2.0 - elevation_rad;
    LocalFrame f;
    f.up = std::cos(zenith_angle) * g.sun_dir + std::sin(zenith_angle) * north_perp;
    f.toward_sun = glm::normalize(g.sun_dir - f.up * glm::dot(g.sun_dir, f.up));
    return f;
}

ShotPose ground_shot(const SceneGeometry& g) {
    const LocalFrame f = ground_frame(g, kGroundSunElevationRad);
    ShotPose shot;
    const coords::UniversePos eye = g.earth.add(f.up * (g.earth_radius_m + kGroundAltitudeM));
    const glm::dvec3 forward =
        std::cos(kGroundPitchRad) * f.toward_sun + std::sin(kGroundPitchRad) * f.up;
    shot.camera = render::look_at_pose(eye, forward, f.up);
    shot.altitude_m = kGroundAltitudeM;
    const double elevation = std::asin(glm::dot(g.sun_dir, f.up));
    shot.details = {{"altitudeM", kGroundAltitudeM},
                    {"sunElevationDeg", elevation / kDegToRad},
                    {"pitchDeg", kGroundPitchRad / kDegToRad},
                    {"latitudeDeg", std::asin(glm::dot(f.up, g.pole)) / kDegToRad}};
    return shot;
}

// Repere geographique local (ICRF) au point de latitude / longitude donnees.
struct GeoFrame {
    glm::dvec3 up;
    glm::dvec3 north;
};

GeoFrame geo_frame(const SceneGeometry& g, double lat_rad, double lon_rad) {
    const glm::dvec3 up_body(std::cos(lat_rad) * std::cos(lon_rad),
                             std::cos(lat_rad) * std::sin(lon_rad), std::sin(lat_rad));
    const glm::dvec3 north_body(-std::sin(lat_rad) * std::cos(lon_rad),
                                -std::sin(lat_rad) * std::sin(lon_rad), std::cos(lat_rad));
    return {g.earth_q * up_body, g.earth_q * north_body};
}

ShotPose limb_shot(const SceneGeometry& g) {
    // Au-dessus d'un point proche du terminateur (crepuscule) : cote jour, terminateur, lumieres
    // nocturnes et lueur du limbe dans la meme image. Regard horizontal vers le nord, incline vers
    // le bas de l'angle de depression de l'horizon : le limbe est au centre.
    const GeoFrame f = geo_frame(g, kLimbLatitudeDeg * kDegToRad, kLimbLongitudeDeg * kDegToRad);
    const double r = g.earth_radius_m;
    const double dip = std::acos(r / (r + kLimbAltitudeM));
    // Azimut : vers le Soleil (couchant) tourne de kLimbAzimuthOffsetRad vers le nord, pour avoir
    // le cote jour a gauche et le cote nuit a droite.
    const glm::dvec3 toward_sun = glm::normalize(g.sun_dir - f.up * glm::dot(g.sun_dir, f.up));
    glm::dvec3 side = glm::cross(f.up, toward_sun);
    if (glm::dot(side, f.north) < 0.0) {
        side = -side;
    }
    const glm::dvec3 heading =
        std::cos(kLimbAzimuthOffsetRad) * toward_sun + std::sin(kLimbAzimuthOffsetRad) * side;
    const glm::dvec3 forward = std::cos(dip) * heading - std::sin(dip) * f.up;
    ShotPose shot;
    shot.camera = render::look_at_pose(g.earth.add(f.up * (r + kLimbAltitudeM)), forward, f.up);
    shot.altitude_m = kLimbAltitudeM;
    shot.details = {{"altitudeM", kLimbAltitudeM},
                    {"horizonDipDeg", dip / kDegToRad},
                    {"latitudeDeg", kLimbLatitudeDeg},
                    {"longitudeDeg", kLimbLongitudeDeg},
                    {"sunElevationAtGroundDeg", std::asin(glm::dot(g.sun_dir, f.up)) / kDegToRad}};
    return shot;
}

ShotPose moon_shot(const SceneGeometry& g) {
    // Camera dans le plan (Soleil, Lune) vu de la Terre, perpendiculaire a la direction du Soleil
    // et du cote oppose a la Lune : disque terrestre mi-eclaire (angle de phase 90 degres,
    // terminateur au milieu), Lune dans le champ horizontal (axe de la Terre vers le haut).
    const glm::dvec3 moon_dir = glm::normalize(g.moon_m);
    const glm::dvec3 c = -glm::normalize(moon_dir - g.sun_dir * glm::dot(moon_dir, g.sun_dir));
    const glm::dvec3 camera_from_earth = c * kMoonShotDistanceM;
    const glm::dvec3 to_earth = glm::normalize(-camera_from_earth);
    const glm::dvec3 to_moon = glm::normalize(g.moon_m - camera_from_earth);
    const glm::dvec3 forward = glm::normalize(to_earth + to_moon);
    ShotPose shot;
    shot.camera = render::look_at_pose(g.earth.add(camera_from_earth), forward, g.pole);
    shot.altitude_m = kMoonShotDistanceM - g.earth_radius_m;
    shot.details = {{"distanceFromEarthCentreM", kMoonShotDistanceM},
                    {"earthMoonAngleDeg",
                     std::acos(std::clamp(glm::dot(to_earth, to_moon), -1.0, 1.0)) / kDegToRad},
                    {"phaseAngleDeg",
                     std::acos(std::clamp(glm::dot(-to_earth, g.sun_dir), -1.0, 1.0)) / kDegToRad}};
    return shot;
}

// Prises 4 a 6 (lot G4) : Soleil + etoiles (1e13 m), galaxie (1e21 m), 1e26 m.
ShotPose deep_sky_pose(int number, const SceneGeometry& g) {
    const stars_scenario::DeepSkyShot deep =
        stars_scenario::deep_sky_shot(number, g.earth, g.sun_m);
    ShotPose shot;
    shot.camera = deep.camera;
    shot.altitude_m = deep.altitude_m;
    shot.details = nlohmann::json::object();
    for (const auto& [key, value] : deep.details) {
        shot.details[key] = value;
    }
    return shot;
}

struct ShotDef {
    int number;
    const char* name;
    std::function<ShotPose(const SceneGeometry&)> pose;
};

class ShotsDriver final : public ScenarioDriver {
public:
    ShotsDriver()
        : shots_{{1, "sol", ground_shot},
                 {2, "limbe", limb_shot},
                 {3, "terre-lune", moon_shot},
                 {4, "soleil-etoiles", [](const SceneGeometry& g) { return deep_sky_pose(4, g); }},
                 {5, "galaxie", [](const SceneGeometry& g) { return deep_sky_pose(5, g); }},
                 {6, "1e26m", [](const SceneGeometry& g) { return deep_sky_pose(6, g); }}} {}

    void update(const ScenarioContext& context, ScenarioFrame& out) override {
        const SceneGeometry g = read_scene(context);
        const std::uint64_t slot = context.frame / kFramesPerShot;
        const std::size_t index = std::min<std::size_t>(slot, shots_.size() - 1);
        const ShotPose pose = shots_[index].pose(g);
        out.camera = pose.camera;
        out.altitude_m = pose.altitude_m;
        details_[index] = pose.details;
        if (slot < shots_.size() && context.frame % kFramesPerShot == kCaptureFrameInShot) {
            out.screenshot = true;
            requested_[context.frame] = index;
        }
    }

    void on_capture(const render::CapturedFrame& image) override {
        const auto it = requested_.find(image.frame);
        if (it != requested_.end()) {
            images_[it->second] = image;
        }
    }

    void finish(const std::filesystem::path& out_dir) override {
        for (const auto& [index, image] : images_) {
            const ShotDef& shot = shots_[index];
            const std::string name =
                "shot-" + std::to_string(shot.number) + "-" + shot.name + ".png";
            render::write_png(out_dir / name, image);
            files_[index] = name;
        }
        if (images_.size() != shots_.size()) {
            throw std::runtime_error(
                "scenario shots : " + std::to_string(shots_.size() - images_.size()) +
                " capture(s) manquante(s) (duree trop courte ?)");
        }
    }

    [[nodiscard]] nlohmann::json report() const override {
        nlohmann::json shots = nlohmann::json::array();
        for (std::size_t i = 0; i < shots_.size(); ++i) {
            nlohmann::json entry = {{"number", shots_[i].number}, {"name", shots_[i].name}};
            if (const auto f = files_.find(i); f != files_.end()) {
                entry["file"] = f->second;
            }
            if (const auto d = details_.find(i); d != details_.end()) {
                entry["details"] = d->second;
            }
            shots.push_back(entry);
        }
        return {{"shots", shots}, {"framesPerShot", kFramesPerShot}};
    }

private:
    std::vector<ShotDef> shots_;
    std::map<std::uint64_t, std::size_t> requested_;  // frame -> indice de capture
    std::map<std::size_t, render::CapturedFrame> images_;
    std::map<std::size_t, nlohmann::json> details_;
    std::map<std::size_t, std::string> files_;
};

}  // namespace

std::unique_ptr<ScenarioDriver> make_shots_driver() {
    return std::make_unique<ShotsDriver>();
}

}  // namespace pandora::app
