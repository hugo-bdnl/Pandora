// Registre de ressources partagees entre passes (point d'injection, spec 3.1) : une passe publie
// une ressource sous un nom (`put`), une autre la recupere (`get`) sans que frame_graph.* ne
// change. Exemple : AtmospherePass publie "atmosphere.transmittance_lut", PlanetPass la lit.
//
// Ordre de construction GARANTI par le graphe de frame : AtmospherePass, PlanetPass, TonemapPass,
// StarsPass, GalaxyPass (une passe peut donc lire dans son constructeur ce que publient les
// precedentes) ; `prepare` est appele pour toutes les passes avant le premier `record`. Les
// ressources sont liberees avant le device. Fil de rendu unique : aucune synchronisation.
#pragma once

#include <any>
#include <memory>
#include <string>
#include <unordered_map>
#include <utility>

namespace pandora::render {

class SharedResources {
public:
    template <class T>
    void put(const std::string& key, std::shared_ptr<T> value) {
        items_[key] = std::move(value);
    }

    // nullptr si la cle est absente ou si le type ne correspond pas.
    template <class T>
    [[nodiscard]] std::shared_ptr<T> get(const std::string& key) const {
        const auto it = items_.find(key);
        if (it == items_.end()) {
            return nullptr;
        }
        const auto* typed = std::any_cast<std::shared_ptr<T>>(&it->second);
        return typed != nullptr ? *typed : nullptr;
    }

private:
    std::unordered_map<std::string, std::any> items_;
};

}  // namespace pandora::render
