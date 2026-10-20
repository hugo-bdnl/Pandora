#include "pandora/app/options.hpp"

#include <charconv>
#include <cmath>
#include <system_error>

namespace pandora::app {

namespace {

struct ScenarioName {
    std::string_view name;
    Scenario value;
};
constexpr ScenarioName kScenarios[] = {
    {"path", Scenario::Path},     {"free", Scenario::Free},           {"jitter", Scenario::Jitter},
    {"zfight", Scenario::Zfight}, {"drawcalls", Scenario::Drawcalls}, {"shots", Scenario::Shots},
    {"stars", Scenario::Stars},
};

bool parse_number(std::string_view text, double& out) {
    double value = 0.0;
    const auto [end, ec] = std::from_chars(text.data(), text.data() + text.size(), value);
    if (ec != std::errc() || end != text.data() + text.size() || !std::isfinite(value) ||
        value < 0.0) {
        return false;
    }
    out = value;
    return true;
}

}  // namespace

std::string_view to_string(Scenario scenario) {
    for (const ScenarioName& entry : kScenarios) {
        if (entry.value == scenario) {
            return entry.name;
        }
    }
    return "?";
}

std::string usage() {
    return "usage: pandora-proto --scenario path|free|jitter|zfight|drawcalls|shots|stars\n"
           "                     --present immediate|fifo --validation on|off --out-dir <dossier>\n"
           "                     [--scene r1] [--duration-s 60] [--warmup-s 10]\n"
           "                     [--warp-years-per-s <f64>]  (defaut 0 : temps simule fige)\n";
}

ParseResult parse_options(std::span<const std::string_view> args) {
    ParseResult result;
    Options options;
    bool has_scenario = false;
    bool has_present = false;
    bool has_validation = false;
    bool has_out_dir = false;
    bool has_warp = false;

    for (std::size_t i = 0; i < args.size(); i += 2) {
        const std::string_view name = args[i];
        if (i + 1 >= args.size()) {
            result.error = "valeur manquante pour " + std::string(name);
            return result;
        }
        const std::string_view value = args[i + 1];
        if (name == "--scenario") {
            has_scenario = false;
            for (const ScenarioName& entry : kScenarios) {
                if (entry.name == value) {
                    options.scenario = entry.value;
                    has_scenario = true;
                }
            }
            if (!has_scenario) {
                result.error = "scenario inconnu : " + std::string(value);
                return result;
            }
        } else if (name == "--scene") {
            if (value != "r1") {
                result.error = "scene non supportee (attendu : r1) : " + std::string(value);
                return result;
            }
            options.scene = std::string(value);
        } else if (name == "--duration-s") {
            if (!parse_number(value, options.duration_s)) {
                result.error = "--duration-s invalide : " + std::string(value);
                return result;
            }
        } else if (name == "--warmup-s") {
            if (!parse_number(value, options.warmup_s)) {
                result.error = "--warmup-s invalide : " + std::string(value);
                return result;
            }
        } else if (name == "--warp-years-per-s") {
            if (!parse_number(value, options.warp_years_per_s)) {
                result.error = "--warp-years-per-s invalide : " + std::string(value);
                return result;
            }
            has_warp = true;
        } else if (name == "--present") {
            if (value == "immediate") {
                options.present = render::PresentMode::Immediate;
            } else if (value == "fifo") {
                options.present = render::PresentMode::Fifo;
            } else {
                result.error = "--present invalide (immediate|fifo) : " + std::string(value);
                return result;
            }
            has_present = true;
        } else if (name == "--validation") {
            if (value != "on" && value != "off") {
                result.error = "--validation invalide (on|off) : " + std::string(value);
                return result;
            }
            options.validation = value == "on";
            has_validation = true;
        } else if (name == "--out-dir") {
            if (value.empty()) {
                result.error = "--out-dir vide";
                return result;
            }
            options.out_dir = std::string(value);
            has_out_dir = true;
        } else {
            result.error = "option inconnue : " + std::string(name);
            return result;
        }
    }

    if (!has_scenario) {
        result.error = "--scenario est obligatoire";
    } else if (!has_present) {
        result.error = "--present est obligatoire";
    } else if (!has_validation) {
        result.error = "--validation est obligatoire";
    } else if (!has_out_dir) {
        result.error = "--out-dir est obligatoire";
    } else if (options.duration_s == 0.0 && options.scenario != Scenario::Free) {
        result.error = "--duration-s 0 (sans fin) n'est accepte que pour --scenario free";
    } else {
        if (!has_warp &&
            (options.scenario == Scenario::Path || options.scenario == Scenario::Jitter ||
             options.scenario == Scenario::Free)) {
            options.warp_years_per_s = 1.0;  // spec 4.3 : physique r1 a 1 an/s
        }
        result.options = options;
    }
    return result;
}

}  // namespace pandora::app
