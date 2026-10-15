// Sous-commande `pandora-sim run` (spec 002, 4.2).
#pragma once

#include <span>
#include <string_view>

namespace pandora::sim_cli {

// args = arguments apres "run". Codes de sortie : 0, 1 (execution), 2 (arguments invalides).
int run_run_command(std::span<const std::string_view> args);

}  // namespace pandora::sim_cli
