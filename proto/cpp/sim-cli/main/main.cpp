#include <string_view>
#include <vector>

#include "pandora/sim_cli/cli.hpp"

int main(int argc, char** argv) {
    std::vector<std::string_view> args;
    for (int i = 1; i < argc; ++i) {
        args.emplace_back(argv[i]);
    }
    return pandora::sim_cli::run_cli(args);
}
