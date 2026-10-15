#include "pandora/sim/scene.hpp"

#include <cmath>
#include <fstream>
#include <nlohmann/json.hpp>
#include <stdexcept>
#include <string>

namespace pandora::sim {

namespace {

[[noreturn]] void fail(const std::string& path, const std::string& what) {
    throw std::runtime_error("scene '" + path + "' : " + what);
}

double finite_number(const nlohmann::json& obj, const char* key, const std::string& path,
                     const std::string& where) {
    const auto it = obj.find(key);
    if (it == obj.end() || !it->is_number()) {
        fail(path, where + " : champ numerique '" + key + "' manquant");
    }
    const double v = it->get<double>();
    if (!std::isfinite(v)) {
        fail(path, where + " : '" + key + "' non fini");
    }
    return v;
}

std::string string_field(const nlohmann::json& obj, const char* key, const std::string& path,
                         const std::string& where) {
    const auto it = obj.find(key);
    if (it == obj.end() || !it->is_string()) {
        fail(path, where + " : champ texte '" + key + "' manquant");
    }
    return it->get<std::string>();
}

glm::dvec3 vec3_field(const nlohmann::json& obj, const char* key, const std::string& path,
                      const std::string& where) {
    const auto it = obj.find(key);
    if (it == obj.end() || !it->is_array() || it->size() != 3) {
        fail(path, where + " : '" + key + "' doit etre un tableau de 3 nombres");
    }
    glm::dvec3 v{};
    for (glm::length_t c = 0; c < 3; ++c) {
        const auto& x = (*it)[static_cast<std::size_t>(c)];
        if (!x.is_number() || !std::isfinite(x.get<double>())) {
            fail(path, where + " : '" + key + "' contient une valeur non numerique ou non finie");
        }
        v[c] = x.get<double>();
    }
    return v;
}

}  // namespace

Scene load_scene(const std::string& path) {
    std::ifstream file(path, std::ios::binary);
    if (!file) {
        fail(path, "fichier illisible");
    }
    nlohmann::json doc;
    try {
        doc = nlohmann::json::parse(file);
    } catch (const nlohmann::json::exception& e) {
        fail(path, std::string("JSON invalide : ") + e.what());
    }
    if (!doc.is_object()) {
        fail(path, "objet JSON attendu");
    }
    Scene scene;
    const auto fv = doc.find("formatVersion");
    if (fv == doc.end() || !fv->is_number_integer() || fv->get<int>() != 1) {
        fail(path, "formatVersion 1 attendu");
    }
    scene.format_version = 1;
    scene.name = string_field(doc, "name", path, "scene");
    scene.epoch_tdb_s = finite_number(doc, "epochTdbS", path, "scene");
    const auto bodies = doc.find("bodies");
    if (bodies == doc.end() || !bodies->is_array() || bodies->empty()) {
        fail(path, "'bodies' doit etre un tableau non vide");
    }
    const auto primary = doc.find("primaryIndex");
    if (primary == doc.end() || !primary->is_number_integer() || primary->get<long long>() < 0 ||
        static_cast<std::size_t>(primary->get<long long>()) >= bodies->size()) {
        fail(path, "'primaryIndex' doit etre un indice de corps valide");
    }
    scene.primary_index = static_cast<std::size_t>(primary->get<long long>());
    for (std::size_t i = 0; i < bodies->size(); ++i) {
        const auto& b = (*bodies)[i];
        const std::string where = "bodies[" + std::to_string(i) + "]";
        if (!b.is_object()) {
            fail(path, where + " : objet attendu");
        }
        SceneBody body;
        body.id = string_field(b, "id", path, where);
        body.name = string_field(b, "name", path, where);
        body.gm_m3_per_s2 = finite_number(b, "gmM3PerS2", path, where);
        body.radius_m = finite_number(b, "radiusM", path, where);
        if (!(body.gm_m3_per_s2 > 0.0)) {
            fail(path, where + " : gmM3PerS2 doit etre > 0");
        }
        if (body.radius_m < 0.0) {
            fail(path, where + " : radiusM doit etre >= 0");
        }
        body.position_m = vec3_field(b, "positionM", path, where);
        body.velocity_m_per_s = vec3_field(b, "velocityMPerS", path, where);
        scene.bodies.push_back(std::move(body));
    }
    return scene;
}

State scene_initial_state(const Scene& scene) {
    State state{scene.epoch_tdb_s, {}, {}, {}};
    for (const SceneBody& b : scene.bodies) {
        state.position_m.push_back(b.position_m);
        state.velocity_m_per_s.push_back(b.velocity_m_per_s);
        state.gm_m3_per_s2.push_back(b.gm_m3_per_s2);
    }
    return state;
}

}  // namespace pandora::sim
