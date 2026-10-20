#include "pandora/app/body_source.hpp"

#include <cmath>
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

RunnerBodySource::RunnerBodySource(const std::string& scene_path, double warp_years_per_s)
    : scene_(sim::load_scene(scene_path)), warp_years_per_s_(warp_years_per_s) {
    if (!(std::isfinite(warp_years_per_s) && warp_years_per_s >= 0.0)) {
        throw std::invalid_argument("warp_years_per_s doit etre fini et >= 0");
    }
    if (scene_.bodies.empty()) {
        throw std::runtime_error("scene sans corps : " + scene_path);
    }
    for (const sim::SceneBody& body : scene_.bodies) {
        BodyInfo info;
        info.id = body.id;
        info.radius_m = body.radius_m;
        info.kind = kind_of(body.id);
        info.albedo = albedo_of(body.id);
        infos_.push_back(info);
    }
}

void RunnerBodySource::start_physics() {
    sim::Ias15Config config{};
    config.eps = 1e-9;
    config.pn = true;
    config.kernel = sim::Kernel::Pairwise;
    config.threads = 1;
    config.primary_index = scene_.primary_index;
    runner_ = std::make_unique<sim::runner::Handle>(
        sim::runner::start(scene_, config, warp_years_per_s_));
}

bool RunnerBodySource::positions_at(double t_tdb_s, std::span<glm::dvec3> out) {
    if (!runner_) {
        throw std::logic_error("RunnerBodySource : physique non demarree");
    }
    return runner_->sample_into(t_tdb_s, out).clamped;
}

SourceStats RunnerBodySource::stats() const {
    if (!runner_) {
        return {};
    }
    const sim::runner::Stats s = runner_->stats();
    return {s.clamp_count, s.steps, s.busy_ratio};
}

}  // namespace pandora::app
