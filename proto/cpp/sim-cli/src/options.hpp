// Analyse stricte des options "--nom valeur" de pandora-sim (spec 002, 4.2) : aucune valeur par
// defaut silencieuse, option inconnue, dupliquee ou sans valeur = refus explicite (code 2).
#pragma once

#include <functional>
#include <initializer_list>
#include <map>
#include <optional>
#include <span>
#include <string>
#include <string_view>

namespace pandora::sim_cli {

class Options {
public:
    // Renvoie un message d'erreur, ou std::nullopt si l'analyse a reussi.
    std::optional<std::string> parse(std::span<const std::string_view> args,
                                     std::initializer_list<std::string_view> allowed);

    [[nodiscard]] std::optional<std::string_view> get(std::string_view name) const;

private:
    std::map<std::string, std::string, std::less<>> values_;
};

}  // namespace pandora::sim_cli
