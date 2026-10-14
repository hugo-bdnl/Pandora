// Application pandora-proto (spec 4.3). API vide au lot L0 : implementee par le lot G1.
#pragma once

#include <span>
#include <string_view>

namespace pandora::app {

inline constexpr int kExitOk = 0;
inline constexpr int kExitRuntimeError = 1;
inline constexpr int kExitInvalidArguments = 2;

// Point d'entree testable : args = arguments sans le nom du programme. Renvoie le code de sortie.
int run_app(std::span<const std::string_view> args);

}  // namespace pandora::app
