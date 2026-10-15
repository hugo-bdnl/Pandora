// Sous-commande `pandora-sim procgen` (spec 002, 4.2).
#pragma once

#include <span>
#include <string_view>

namespace pandora::sim_cli {

// args = arguments apres "procgen". Codes de sortie : 0, 1 (execution), 2 (arguments invalides).
int run_procgen_command(std::span<const std::string_view> args);

}  // namespace pandora::sim_cli
