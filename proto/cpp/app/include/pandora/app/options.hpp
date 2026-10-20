// Options de la ligne de commande de pandora-proto (spec 4.3).
#pragma once

#include <cstdint>
#include <optional>
#include <span>
#include <string>
#include <string_view>

#include "pandora/render/renderer.hpp"

namespace pandora::app {

enum class Scenario : std::uint8_t { Path, Free, Jitter, Zfight, Drawcalls, Shots, Stars };

std::string_view to_string(Scenario scenario);

struct Options {
    Scenario scenario = Scenario::Path;
    std::string scene = "r1";  // defaut liste par la spec
    double duration_s =
        60.0;  // defaut liste par la spec ; 0 = illimite (fenetre fermee par l'utilisateur)
    double warmup_s = 10.0;  // defaut liste par la spec
    render::PresentMode present = render::PresentMode::Immediate;
    bool validation = false;
    // 0 : temps simule fige. Defaut absent de la ligne de commande : 1 pour path, jitter et free
    // (spec 4.3), 0 pour les autres. Valeur effective enregistree dans run.json.
    double warp_years_per_s = 0.0;
    std::string out_dir;
};

struct ParseResult {
    std::optional<Options> options;
    std::string error;  // non vide : arguments invalides (code de sortie 2)
};

// Obligatoires : --scenario, --present, --validation, --out-dir. Toute option inconnue, valeur
// manquante, non numerique, negative ou non finie est refusee explicitement.
ParseResult parse_options(std::span<const std::string_view> args);

// Texte d'aide (sortie standard avec --help).
std::string usage();

}  // namespace pandora::app
