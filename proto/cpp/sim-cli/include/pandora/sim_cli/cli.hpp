// CLI pandora-sim (spec 4.2). API vide au lot L0 : implementee par les lots P1 (procgen) et P2
// (run).
#pragma once

#include <span>
#include <string_view>

namespace pandora::sim_cli {

inline constexpr int kExitOk = 0;
inline constexpr int kExitRuntimeError = 1;
inline constexpr int kExitInvalidArguments = 2;

// Point d'entree testable : args = arguments sans le nom du programme. Renvoie le code de sortie.
int run_cli(std::span<const std::string_view> args);

}  // namespace pandora::sim_cli
