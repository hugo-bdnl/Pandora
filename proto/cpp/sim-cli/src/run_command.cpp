#include "run_command.hpp"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <exception>
#include <fstream>
#include <iostream>
#include <limits>
#include <nlohmann/json.hpp>
#include <optional>
#include <string>
#include <vector>

#include "options.hpp"
#include "pandora/procgen/galaxy.hpp"
#include "pandora/sim/constants.hpp"
#include "pandora/sim/fp_environment.hpp"
#include "pandora/sim/ias15.hpp"
#include "pandora/sim/sampling.hpp"
#include "pandora/sim/scene.hpp"
#include "pandora/sim/state.hpp"
#include "pandora/sim_cli/cli.hpp"
#include "pandora_git_commit.hpp"

namespace pandora::sim_cli {

namespace {

constexpr double kDefaultEps = 1e-9;  // seule valeur par defaut listee par la spec (4.2)
constexpr std::uint64_t kMaxSamples = 1'000'000;   // borne documentee du nombre d'echantillons
constexpr std::uint64_t kMaxSlices = 100'000'000;  // borne documentee du nombre de tranches
constexpr std::uint64_t kMaxThreads = 256;         // spec 4.6 : --threads dans [1, 256]
constexpr double kMaxYears = 1e6;                  // borne documentee de --years (annees juliennes)

struct RunParams {
    std::string scene_path;
    double years = 0.0;
    double eps = kDefaultEps;
    bool pn = true;  // "on" si l'option est absente ; ecrit explicitement dans la sortie
    sim::Kernel kernel = sim::Kernel::Pairwise;
    int threads = 1;
    std::optional<double> sample_years;
    std::uint64_t slices = 1;
    std::optional<double> snapshot_at_years;
    std::string out_path;
};

std::optional<std::string> positive_f64(const Options& opts, std::string_view name, bool required,
                                        std::optional<double>& out) {
    const auto text = opts.get(name);
    if (!text) {
        if (required) {
            return "option obligatoire manquante '" + std::string(name) + "'";
        }
        return std::nullopt;
    }
    const auto value = parse_f64_strict(*text);
    if (!value || !(*value > 0.0)) {
        return "valeur invalide pour '" + std::string(name) + "' : '" + std::string(*text) +
               "' (nombre fini > 0 attendu)";
    }
    out = *value;
    return std::nullopt;
}

std::optional<std::string> bounded_int(const Options& opts, std::string_view name,
                                       std::uint64_t max, std::uint64_t& out) {
    const auto text = opts.get(name);
    if (!text) {
        return std::nullopt;
    }
    const auto value = procgen::parse_u64_decimal(*text);
    if (!value || *value < 1 || *value > max) {
        return "valeur invalide pour '" + std::string(name) + "' : '" + std::string(*text) +
               "' (entier dans [1 ; " + std::to_string(max) + "] attendu)";
    }
    out = *value;
    return std::nullopt;
}

std::optional<std::string> parse_choice(const Options& opts, std::string_view name,
                                        std::string_view first, std::string_view second,
                                        int& index) {
    const auto text = opts.get(name);
    if (!text) {
        return std::nullopt;
    }
    if (*text == first) {
        index = 0;
    } else if (*text == second) {
        index = 1;
    } else {
        return "valeur invalide pour '" + std::string(name) + "' : '" + std::string(*text) + "' (" +
               std::string(first) + " ou " + std::string(second) + " attendu)";
    }
    return std::nullopt;
}

std::optional<std::string> parse_params(std::span<const std::string_view> args, RunParams& params) {
    Options opts;
    if (auto err =
            opts.parse(args, {"--scene", "--years", "--eps", "--pn", "--kernel", "--threads",
                              "--sample-years", "--slices", "--snapshot-at-years", "--out"})) {
        return err;
    }
    const auto scene = opts.get("--scene");
    if (!scene || scene->empty()) {
        return "option obligatoire manquante ou vide '--scene'";
    }
    params.scene_path = std::string(*scene);
    const auto out = opts.get("--out");
    if (!out || out->empty()) {
        return "option obligatoire manquante ou vide '--out'";
    }
    params.out_path = std::string(*out);

    std::optional<double> years;
    if (auto err = positive_f64(opts, "--years", true, years))
        return err;
    if (*years > kMaxYears) {
        return "'--years' doit etre <= " + std::to_string(static_cast<long long>(kMaxYears)) +
               " (borne documentee)";
    }
    params.years = *years;
    std::optional<double> eps;
    if (auto err = positive_f64(opts, "--eps", false, eps))
        return err;
    params.eps = eps.value_or(kDefaultEps);
    if (auto err = positive_f64(opts, "--sample-years", false, params.sample_years))
        return err;
    if (auto err = positive_f64(opts, "--snapshot-at-years", false, params.snapshot_at_years))
        return err;
    if (params.snapshot_at_years && *params.snapshot_at_years >= params.years) {
        return "'--snapshot-at-years' doit etre strictement inferieur a '--years'";
    }
    if (params.sample_years) {
        const double count = std::floor(params.years / *params.sample_years);
        if (count > static_cast<double>(kMaxSamples)) {
            return "trop d'echantillons : years / sample-years > " + std::to_string(kMaxSamples);
        }
    }

    int choice = 0;
    if (auto err = parse_choice(opts, "--pn", "on", "off", choice))
        return err;
    params.pn = (choice == 0);
    choice = 0;
    if (auto err = parse_choice(opts, "--kernel", "pairwise", "per-target", choice))
        return err;
    params.kernel = (choice == 0) ? sim::Kernel::Pairwise : sim::Kernel::PerTarget;

    std::uint64_t threads = 1;
    if (auto err = bounded_int(opts, "--threads", kMaxThreads, threads))
        return err;
    params.threads = static_cast<int>(threads);
    if (params.kernel == sim::Kernel::Pairwise && params.threads != 1) {
        return "le noyau 'pairwise' est mono-fil : '--threads' doit valoir 1";
    }
    if (auto err = bounded_int(opts, "--slices", kMaxSlices, params.slices))
        return err;
    return std::nullopt;
}

enum class EventKind : std::uint8_t { Slice, Snapshot, Sample, Final };

struct Event {
    double t_tdb_s;
    EventKind kind;
    double years;  // valeur affichee ("year") des echantillons
};

// Evenements tries par temps ; a temps egal : tranche, instantane, echantillon, final (ordre de
// l'enum). Refus (message d'erreur, evenements vides) si une duree, un pas d'echantillonnage ou
// l'instant de l'instantane est nul apres arrondi au temps TDB, ou si deux echantillons se
// confondent. Les echantillons sont bornes par t <= t_final (en temps TDB).
std::vector<Event> build_events(const RunParams& p, double epoch_tdb_s, std::string& error) {
    std::vector<Event> events;
    const double span_s = p.years * sim::kJulianYearS;
    const double t_final = epoch_tdb_s + span_s;
    if (!(t_final > epoch_tdb_s)) {
        error = "duree nulle apres arrondi au temps TDB ('--years' trop petit pour l'epoque)";
        return {};
    }
    for (std::uint64_t j = 1; j < p.slices; ++j) {
        events.push_back(
            {epoch_tdb_s + span_s * (static_cast<double>(j) / static_cast<double>(p.slices)),
             EventKind::Slice, 0.0});
    }
    if (p.snapshot_at_years) {
        const double t_snap = epoch_tdb_s + *p.snapshot_at_years * sim::kJulianYearS;
        if (!(t_snap > epoch_tdb_s) || !(t_snap < t_final)) {
            error = "instant d'instantane nul ou confondu avec la fin apres arrondi au temps TDB";
            return {};
        }
        events.push_back({t_snap, EventKind::Snapshot, 0.0});
    }
    if (p.sample_years) {
        double previous = epoch_tdb_s;
        for (std::uint64_t k = 1; k <= kMaxSamples + 1; ++k) {
            const double y = static_cast<double>(k) * *p.sample_years;
            const double t = epoch_tdb_s + y * sim::kJulianYearS;
            if (t > t_final) {
                break;
            }
            if (!(t > previous)) {
                error =
                    "pas d'echantillonnage nul apres arrondi au temps TDB (echantillons confondus)";
                return {};
            }
            previous = t;
            events.push_back({t, EventKind::Sample, y});
        }
    }
    events.push_back({t_final, EventKind::Final, p.years});
    std::stable_sort(events.begin(), events.end(), [](const Event& a, const Event& b) {
        return a.t_tdb_s != b.t_tdb_s ? a.t_tdb_s < b.t_tdb_s : a.kind < b.kind;
    });
    return events;
}

nlohmann::json state_json(const sim::State& s, const sim::Scene& scene,
                          std::uint64_t steps_so_far) {
    nlohmann::json bodies = nlohmann::json::array();
    for (std::size_t i = 0; i < scene.bodies.size(); ++i) {
        bodies.push_back(
            {{"id", scene.bodies[i].id},
             {"positionM", {s.position_m[i].x, s.position_m[i].y, s.position_m[i].z}},
             {"velocityMPerS",
              {s.velocity_m_per_s[i].x, s.velocity_m_per_s[i].y, s.velocity_m_per_s[i].z}}});
    }
    return {{"tTdbS", s.t_tdb_s},
            {"stepsSoFar", steps_so_far},
            {"stateSha256", sim::state_hash(s)},
            {"bodies", std::move(bodies)}};
}

bool all_finite(const sim::State& s) {
    const auto finite3 = [](const glm::dvec3& v) {
        return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z);
    };
    return std::all_of(s.position_m.begin(), s.position_m.end(), finite3) &&
           std::all_of(s.velocity_m_per_s.begin(), s.velocity_m_per_s.end(), finite3);
}

std::string kernel_name(sim::Kernel k) {
    return k == sim::Kernel::Pairwise ? "pairwise" : "per-target";
}

int execute(const RunParams& params) {
    sim::require_clean_fp_environment("fil d'integration");  // D6
    const sim::Scene scene = sim::load_scene(params.scene_path);
    std::string events_error;
    const std::vector<Event> events = build_events(params, scene.epoch_tdb_s, events_error);
    if (!events_error.empty()) {
        std::cerr << "pandora-sim run : " << events_error << "\n";
        return kExitInvalidArguments;
    }
    sim::Ias15Config config{};
    config.eps = params.eps;
    config.pn = params.pn;
    config.kernel = params.kernel;
    config.threads = params.threads;
    config.primary_index = scene.primary_index;
    auto integrator = std::make_unique<sim::Ias15>(config);
    integrator->reset(sim::scene_initial_state(scene));

    nlohmann::json samples = nlohmann::json::array();
    nlohmann::json final_state;
    std::optional<nlohmann::json> snapshot_info;
    double integration_wall_s = 0.0;

    // Pas naturels jusqu'a ce que le temps courant atteigne t (la suite de pas n'est jamais
    // coupee).
    const auto advance = [&](double t) {
        const auto t0 = std::chrono::steady_clock::now();
        while (integrator->time_tdb_s() < t) {
            integrator->step();
        }
        integration_wall_s +=
            std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
    };

    for (const Event& ev : events) {
        advance(ev.t_tdb_s);
        switch (ev.kind) {
            case EventKind::Slice:
                break;
            case EventKind::Snapshot: {
                // Instantane puis reprise dans un integrateur neuf : l'etat final doit rester
                // identique (CA-15).
                const sim::Ias15Snapshot snap = integrator->snapshot();
                auto restored = std::make_unique<sim::Ias15>(config);
                restored->restore(snap);
                integrator = std::move(restored);
                snapshot_info = nlohmann::json{{"atYears", *params.snapshot_at_years},
                                               {"tTdbS", integrator->time_tdb_s()},
                                               {"stepsSoFar", integrator->step_count()},
                                               {"restoredInFreshIntegrator", true}};
                break;
            }
            case EventKind::Sample:
            case EventKind::Final: {
                const sim::State s = sim::natural_dense_state(*integrator, ev.t_tdb_s);
                if (!all_finite(s)) {
                    std::cerr << "pandora-sim run : etat non fini a t = " << ev.t_tdb_s << "\n";
                    return kExitRuntimeError;
                }
                nlohmann::json js = state_json(s, scene, integrator->step_count());
                js["year"] = ev.years;
                if (ev.kind == EventKind::Sample) {
                    samples.push_back(std::move(js));
                } else {
                    final_state = std::move(js);
                }
                break;
            }
        }
    }

    const std::uint64_t steps = integrator->step_count();
    nlohmann::json doc;
    doc["schema"] = "pandora-state/1";
    doc["variant"] = "cpp";
#ifdef NDEBUG
    doc["build"] = "release";
#else
    doc["build"] = "debug";
#endif
    doc["gitCommit"] = PANDORA_GIT_COMMIT;
    doc["scene"] = scene.name;
    doc["years"] = params.years;
    doc["eps"] = params.eps;
    doc["pn"] = params.pn ? "on" : "off";
    doc["kernel"] = kernel_name(params.kernel);
    doc["threads"] = params.threads;
    doc["effectiveThreads"] = integrator->effective_threads();
    doc["slices"] = params.slices;
    doc["samples"] = std::move(samples);
    doc["final"] = std::move(final_state);
    if (snapshot_info) {
        doc["snapshot"] = *snapshot_info;
    }
    doc["stepCount"] = steps;
    doc["iterationCount"] = integrator->iteration_count();
    doc["rejectionCount"] = integrator->rejection_count();
    doc["forceEvalCount"] = integrator->force_eval_count();
    doc["meanIterations"] =
        static_cast<double>(integrator->iteration_count()) / static_cast<double>(steps);
    const double wall = std::max(integration_wall_s, 1e-9);
    doc["integrationWallS"] = wall;
    doc["yearsPerS"] = params.years / wall;

    std::ofstream file(params.out_path, std::ios::binary | std::ios::trunc);
    if (!file) {
        std::cerr << "pandora-sim run : impossible d'ouvrir '" << params.out_path
                  << "' en ecriture\n";
        return kExitRuntimeError;
    }
    file << doc.dump(2) << "\n";
    file.close();
    if (!file) {
        std::cerr << "pandora-sim run : echec d'ecriture de '" << params.out_path << "'\n";
        return kExitRuntimeError;
    }
    return kExitOk;
}

}  // namespace

int run_run_command(std::span<const std::string_view> args) {
    RunParams params;
    if (const auto err = parse_params(args, params)) {
        std::cerr << "pandora-sim run : " << *err << "\n";
        return kExitInvalidArguments;
    }
    try {
        return execute(params);
    } catch (const std::exception& e) {
        std::cerr << "pandora-sim run : erreur d'execution : " << e.what() << "\n";
        return kExitRuntimeError;
    }
}

}  // namespace pandora::sim_cli
