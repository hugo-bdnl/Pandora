#include "procgen_command.hpp"

#include <chrono>
#include <cstdint>
#include <exception>
#include <fstream>
#include <iostream>
#include <limits>
#include <nlohmann/json.hpp>
#include <optional>
#include <stdexcept>
#include <string>

#include "options.hpp"
#include "pandora/procgen/galaxy.hpp"
#include "pandora/sim_cli/cli.hpp"

namespace pandora::sim_cli {

namespace {

struct ProcgenParams {
    std::uint64_t seed = 0;
    std::uint64_t regions = 0;
    std::uint64_t per_region = 0;
    std::uint32_t version = 0;
    std::string order_text;
    procgen::VisitOrder order;
    std::string out_path;
};

// Forme canonique de l'ordre, reconstruite depuis VisitOrder (ex. "shuffle:042" -> "shuffle:42").
std::string canonical_order_text(const procgen::VisitOrder& order) {
    switch (order.kind) {
        case procgen::VisitOrder::Kind::Forward:
            return "forward";
        case procgen::VisitOrder::Kind::Reverse:
            return "reverse";
        case procgen::VisitOrder::Kind::Shuffle:
            break;
    }
    return "shuffle:" + std::to_string(order.shuffle_seed);
}

// Lit un entier decimal non signe obligatoire dans [min ; max] ; message d'erreur sinon.
std::optional<std::string> read_u64(const Options& opts, std::string_view name, std::uint64_t min,
                                    std::uint64_t max, std::uint64_t& out) {
    const auto text = opts.get(name);
    if (!text) {
        return "option obligatoire manquante '" + std::string(name) + "'";
    }
    const auto value = procgen::parse_u64_decimal(*text);
    if (!value || *value < min || *value > max) {
        return "valeur invalide pour '" + std::string(name) + "' : '" + std::string(*text) +
               "' (entier decimal dans [" + std::to_string(min) + " ; " + std::to_string(max) +
               "] attendu)";
    }
    out = *value;
    return std::nullopt;
}

std::optional<std::string> parse_params(std::span<const std::string_view> args,
                                        ProcgenParams& params) {
    Options opts;
    if (auto err = opts.parse(
            args, {"--seed", "--regions", "--per-region", "--version", "--order", "--out"})) {
        return err;
    }
    constexpr std::uint64_t kU64Max = std::numeric_limits<std::uint64_t>::max();
    constexpr std::uint64_t kU32Max = std::numeric_limits<std::uint32_t>::max();
    std::uint64_t version = 0;
    if (auto err = read_u64(opts, "--seed", 0, kU64Max, params.seed))
        return err;
    if (auto err = read_u64(opts, "--regions", 1, kU64Max, params.regions))
        return err;
    if (auto err = read_u64(opts, "--per-region", 1, kU64Max, params.per_region))
        return err;
    if (auto err = read_u64(opts, "--version", 0, kU32Max, version))
        return err;
    params.version = static_cast<std::uint32_t>(version);

    const auto order = opts.get("--order");
    if (!order) {
        return "option obligatoire manquante '--order'";
    }
    const auto parsed_order = procgen::parse_visit_order(*order);
    if (!parsed_order) {
        return "valeur invalide pour '--order' : '" + std::string(*order) +
               "' (forward, reverse ou shuffle:<u64> attendu)";
    }
    params.order_text = canonical_order_text(*parsed_order);
    params.order = *parsed_order;

    const auto out = opts.get("--out");
    if (!out || out->empty()) {
        return "option obligatoire manquante ou vide '--out'";
    }
    params.out_path = std::string(*out);

    try {
        const std::uint64_t count =
            procgen::checked_object_count(params.regions, params.per_region);
        if (count > procgen::kMaxObjectCount) {
            return "trop d'objets : regions * per-region = " + std::to_string(count) + " > borne " +
                   std::to_string(procgen::kMaxObjectCount);
        }
    } catch (const std::length_error& e) {
        return e.what();
    }
    return std::nullopt;
}

}  // namespace

int run_procgen_command(std::span<const std::string_view> args) {
    ProcgenParams params;
    if (const auto err = parse_params(args, params)) {
        std::cerr << "pandora-sim procgen : " << *err << "\n";
        return kExitInvalidArguments;
    }

    try {
        const auto t0 = std::chrono::steady_clock::now();
        const auto objects = procgen::generate_galaxy(
            params.seed, params.regions, params.per_region, params.version, params.order);
        const double generation_wall_s =
            std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();

        nlohmann::json doc;
        doc["schema"] = "pandora-procgen/1";
        doc["seed"] = params.seed;
        doc["regions"] = params.regions;
        doc["perRegion"] = params.per_region;
        doc["version"] = params.version;
        doc["order"] = params.order_text;
        doc["count"] = objects.size();
        doc["paramsSha256"] = procgen::params_hash(objects);
        doc["generationWallS"] = generation_wall_s;

        std::ofstream file(params.out_path, std::ios::binary | std::ios::trunc);
        if (!file) {
            std::cerr << "pandora-sim procgen : impossible d'ouvrir '" << params.out_path
                      << "' en ecriture\n";
            return kExitRuntimeError;
        }
        file << doc.dump(2) << "\n";
        file.close();
        if (!file) {
            std::cerr << "pandora-sim procgen : echec d'ecriture de '" << params.out_path << "'\n";
            return kExitRuntimeError;
        }
    } catch (const std::exception& e) {
        std::cerr << "pandora-sim procgen : erreur d'execution : " << e.what() << "\n";
        return kExitRuntimeError;
    }
    return kExitOk;
}

}  // namespace pandora::sim_cli
