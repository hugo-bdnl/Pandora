// Fabriques internes des scenarios a capture (jitter, zfight).
#pragma once

#include <memory>

#include "pandora/app/scenario.hpp"

namespace pandora::app {

std::unique_ptr<ScenarioDriver> make_jitter_driver();
// La phase `far` commence a warmup_s + duration_s / 2 (spec 4.5).
std::unique_ptr<ScenarioDriver> make_zfight_driver(double warmup_s, double duration_s);

// Lot G5 : 10^4 cubes, 10^4 appels de dessin (scenario_drawcalls.cpp).
std::unique_ptr<ScenarioDriver> make_drawcalls_driver();

// Lot G3 (captures 1 a 3 ; 4 a 6 aux lots G4/G5) : scenario_shots.cpp.
std::unique_ptr<ScenarioDriver> make_shots_driver();
// Lot G4 : scenario_stars.cpp (fichier de G4, remplace le placeholder).
std::unique_ptr<ScenarioDriver> make_stars_driver(const Options& options);

}  // namespace pandora::app
