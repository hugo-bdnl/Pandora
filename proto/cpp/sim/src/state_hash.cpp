#include <stdexcept>

#include "pandora/sim/state.hpp"

namespace pandora::sim {

std::string state_hash(const State&) {
    throw std::logic_error("sim: non implemente (lot P2) : state_hash");
}

}  // namespace pandora::sim
