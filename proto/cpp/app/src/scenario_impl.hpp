// Fabriques internes des scenarios a capture (jitter, zfight).
#pragma once

#include <memory>

#include "pandora/app/scenario.hpp"

namespace pandora::app {

std::unique_ptr<ScenarioDriver> make_jitter_driver();
// total_s : duree totale du run (chauffe comprise) ; la phase `far` commence a la moitie.
std::unique_ptr<ScenarioDriver> make_zfight_driver(double total_s);

}  // namespace pandora::app
