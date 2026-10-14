#include "pandora/app/app.hpp"

#include <iostream>

namespace pandora::app {

int run_app(std::span<const std::string_view> args) {
    std::cerr << "pandora-proto: non implemente (lot G1)";
    if (!args.empty()) {
        std::cerr << " : premier argument '" << args.front() << "'";
    }
    std::cerr << "\n";
    return kExitInvalidArguments;
}

}  // namespace pandora::app
