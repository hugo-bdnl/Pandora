#include "pandora/app/body_source.hpp"

#include <algorithm>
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

}  // namespace

FixedBodySource::FixedBodySource(const std::string& scene_path) {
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
        const auto& p = body.at("positionM");
        if (p.size() != 3) {
            throw std::runtime_error("positionM invalide pour " + info.id);
        }
        infos_.push_back(info);
        positions_.emplace_back(p[0].get<double>(), p[1].get<double>(), p[2].get<double>());
    }
    if (infos_.empty()) {
        throw std::runtime_error("scene sans corps : " + scene_path);
    }
}

void FixedBodySource::positions_at(double /*t_tdb_s*/, std::span<glm::dvec3> out) {
    if (out.size() < positions_.size()) {
        throw std::runtime_error("tampon de positions trop petit");
    }
    std::copy(positions_.begin(), positions_.end(), out.begin());
}

}  // namespace pandora::app
