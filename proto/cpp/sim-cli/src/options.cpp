#include "options.hpp"

#include <algorithm>
#include <charconv>
#include <cmath>

namespace pandora::sim_cli {

std::optional<std::string> Options::parse(std::span<const std::string_view> args,
                                          std::initializer_list<std::string_view> allowed) {
    for (std::size_t i = 0; i < args.size(); i += 2) {
        const std::string_view name = args[i];
        if (!name.starts_with("--")) {
            return "argument inattendu '" + std::string(name) + "' (option '--nom' attendue)";
        }
        if (std::find(allowed.begin(), allowed.end(), name) == allowed.end()) {
            return "option inconnue '" + std::string(name) + "'";
        }
        if (i + 1 >= args.size()) {
            return "l'option '" + std::string(name) + "' attend une valeur";
        }
        const auto [it, inserted] = values_.emplace(std::string(name), std::string(args[i + 1]));
        if (!inserted) {
            return "option dupliquee '" + std::string(name) + "'";
        }
    }
    return std::nullopt;
}

std::optional<std::string_view> Options::get(std::string_view name) const {
    const auto it = values_.find(name);
    if (it == values_.end()) {
        return std::nullopt;
    }
    return std::string_view(it->second);
}

std::optional<double> parse_f64_strict(std::string_view text) {
    if (text.empty()) {
        return std::nullopt;
    }
    double value = 0.0;
    const char* const first = text.data();
    const char* const last = first + text.size();
    const auto [ptr, ec] = std::from_chars(first, last, value);
    if (ec != std::errc{} || ptr != last || !std::isfinite(value)) {
        return std::nullopt;
    }
    return value;
}

}  // namespace pandora::sim_cli
