#include "pandora/sim_cli/cli.hpp"

#include <iostream>

namespace pandora::sim_cli {

int run_cli(std::span<const std::string_view> args) {
    std::cerr << "pandora-sim: non implemente (lots P1/P2)";
    if (!args.empty()) {
        std::cerr << " : sous-commande '" << args.front() << "'";
    }
    std::cerr << "\n";
    return kExitInvalidArguments;
}

}  // namespace pandora::sim_cli
