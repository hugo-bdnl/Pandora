#include "pandora/sim_cli/cli.hpp"

#include <iostream>

#include "procgen_command.hpp"

namespace pandora::sim_cli {

int run_cli(std::span<const std::string_view> args) {
    if (args.empty()) {
        std::cerr << "usage : pandora-sim <run|procgen> [options]\n";
        return kExitInvalidArguments;
    }
    const std::string_view command = args.front();
    const auto rest = args.subspan(1);
    if (command == "procgen") {
        return run_procgen_command(rest);
    }
    if (command == "run") {
        std::cerr << "pandora-sim run : non implemente (lot P2)\n";
        return kExitRuntimeError;
    }
    std::cerr << "pandora-sim : sous-commande inconnue '" << command
              << "' (run ou procgen attendu)\n";
    return kExitInvalidArguments;
}

}  // namespace pandora::sim_cli
