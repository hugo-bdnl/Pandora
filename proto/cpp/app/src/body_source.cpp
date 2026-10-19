#include "pandora/app/body_source.hpp"

#include <fstream>
#include <nlohmann/json.hpp>
#include <stdexcept>

namespace pandora::app {

namespace {

render::BodyKind kind_of(const std::string& id) {
    if (id == "sun") {
        return render::BodyKind::Sun;
    }
    if (id == "earth") {
        return render::BodyKind::Earth;
    }
    if (id == "moon") {
        return render::BodyKind::Moon;
    }
    return render::BodyKind::Other;
}

// Albedo de Lambert des corps rendus en spheres unies (spec 2.1 F5). Planetes : albedo de Bond de
// la fiche NASA NSSDC de chaque planete (https://nssdc.gsfc.nasa.gov/planetary/factsheet/
// <planete>fact.html, consultees 2026-10-18) : Mercure 0,068, Venus 0,77, Mars 0,250, Jupiter
// 0,343, Saturne 0,342, Uranus 0,300, Neptune 0,290, Pluton 0,72. Lune : albedo geometrique
// visuel 0,12 (fiche de la Lune), applique a la texture par le rendu. Ceres, Pallas, Vesta : pas
// d'albedo de Bond publie ici, albedo geometrique du JPL SBDB (https://ssd-api.jpl.nasa.gov/
// sbdb.api, consulte 2026-10-18) : 0,090, 0,155, 0,4228. Terre : 0,294 (fiche NSSDC), inutilise
// (textures). Un diffuseur de Lambert n'a pas la retrodiffusion des corps reels : approximation.
float albedo_of(const std::string& id) {
    if (id == "mercury") {
        return 0.068F;
    }
    if (id == "venus") {
        return 0.77F;
    }
    if (id == "earth") {
        return 0.294F;
    }
    if (id == "moon") {
        return 0.12F;
    }
    if (id == "mars") {
        return 0.250F;
    }
    if (id == "jupiter") {
        return 0.343F;
    }
    if (id == "saturn") {
        return 0.342F;
    }
    if (id == "uranus") {
        return 0.300F;
    }
    if (id == "neptune") {
        return 0.290F;
    }
    if (id == "pluto") {
        return 0.72F;
    }
    if (id == "ceres") {
        return 0.090F;
    }
    if (id == "pallas") {
        return 0.155F;
    }
    if (id == "vesta") {
        return 0.4228F;
    }
    return 0.3F;
}

}  // namespace

KinematicBodySource::KinematicBodySource(const std::string& scene_path) {
    std::ifstream in(scene_path);
    if (!in) {
        throw std::runtime_error("scene introuvable : " + scene_path);
    }
    const nlohmann::json json = nlohmann::json::parse(in);
    epoch_tdb_s_ = json.at("epochTdbS").get<double>();
    for (const nlohmann::json& body : json.at("bodies")) {
        BodyInfo info;
        info.id = body.at("id").get<std::string>();
        info.radius_m = body.at("radiusM").get<double>();
        info.kind = kind_of(info.id);
        info.albedo = albedo_of(info.id);
        const auto& p = body.at("positionM");
        if (p.size() != 3) {
            throw std::runtime_error("positionM invalide pour " + info.id);
        }
        infos_.push_back(info);
        positions_.emplace_back(p[0].get<double>(), p[1].get<double>(), p[2].get<double>());
        const auto& v = body.at("velocityMPerS");
        if (v.size() != 3) {
            throw std::runtime_error("velocityMPerS invalide pour " + info.id);
        }
        velocities_.emplace_back(v[0].get<double>(), v[1].get<double>(), v[2].get<double>());
    }
    if (infos_.empty()) {
        throw std::runtime_error("scene sans corps : " + scene_path);
    }
}

void KinematicBodySource::positions_at(double t_tdb_s, std::span<glm::dvec3> out) {
    if (out.size() < positions_.size()) {
        throw std::runtime_error("tampon de positions trop petit");
    }
    const double dt = t_tdb_s - epoch_tdb_s_;
    for (std::size_t i = 0; i < positions_.size(); ++i) {
        out[i] = positions_[i] + velocities_[i] * dt;
    }
}

}  // namespace pandora::app
