#include <string_view>
#include <vector>

#include "pandora/app/app.hpp"

int main(int argc, char** argv) {
    std::vector<std::string_view> args;
    for (int i = 1; i < argc; ++i) {
        args.emplace_back(argv[i]);
    }
    return pandora::app::run_app(args);
}
