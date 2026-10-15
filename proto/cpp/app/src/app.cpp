#include "pandora/app/app.hpp"

#include <chrono>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <nlohmann/json.hpp>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

#include "pandora/app/frame_log.hpp"
#include "pandora/app/options.hpp"
#include "pandora/render/renderer.hpp"

namespace pandora::app {

namespace {

constexpr std::uint32_t kWindowWidth = 1920;
constexpr std::uint32_t kWindowHeight = 1080;
constexpr double kJulianYearS = 365.25 * 86400.0;
constexpr double kFpsWindowS = 0.5;

using Clock = std::chrono::steady_clock;

const char* build_profile() {
#ifdef NDEBUG
    return "release";
#else
    return "debug";
#endif
}

std::string git_commit() {
    char* env = nullptr;
    std::size_t length = 0;
    if (_dupenv_s(&env, &length, "PANDORA_GIT_COMMIT") == 0 && env != nullptr) {
        const std::string value(env);
        std::free(env);
        if (!value.empty()) {
            return value;
        }
    }
    return PANDORA_GIT_COMMIT;  // fixe au configure CMake
}

// Epoque T0 (s TDB depuis J2000) lue dans la scene partagee en lecture seule.
double load_scene_epoch_tdb_s(const std::string& scene) {
    const std::filesystem::path path =
        std::filesystem::path(PANDORA_SHARED_DIR) / "data" / "scenes" / (scene + "-massive.json");
    std::ifstream in(path);
    if (!in) {
        throw std::runtime_error("scene introuvable : " + path.string());
    }
    const nlohmann::json json = nlohmann::json::parse(in);
    return json.at("epochTdbS").get<double>();
}

nlohmann::json make_run_json(const Options& options, const render::Renderer& renderer,
                             std::size_t frames, double wall_s, double epoch_tdb_s) {
    const render::AdapterInfo& adapter = renderer.adapter();
    const render::ValidationCounters& validation = renderer.validation();
    nlohmann::json json;
    json["schema"] = "pandora-proto-run/1";
    json["variant"] = "cpp";
    json["gitCommit"] = git_commit();
    json["profile"] = build_profile();
    json["scenario"] = std::string(to_string(options.scenario));
    json["scenarioImplemented"] = false;  // G1 : fenetre vide mesuree ; scenarios aux lots G2 a G5
    json["scene"] = options.scene;
    json["epochTdbS"] = epoch_tdb_s;
    json["warpYearsPerS"] = options.warp_years_per_s;
    json["durationS"] = options.duration_s;
    json["warmupS"] = options.warmup_s;
    json["wallS"] = wall_s;
    json["frames"] = frames;
    json["presentMode"] = adapter.present_mode;
    json["resolution"] = {{"width", adapter.swapchain_width}, {"height", adapter.swapchain_height}};
    json["swapchainImages"] = adapter.swapchain_images;
    json["adapter"] = {{"name", adapter.name},
                       {"driverName", adapter.driver_name},
                       {"driverInfo", adapter.driver_info},
                       {"driverVersion", adapter.driver_version},
                       {"vulkanDeviceVersion", adapter.api_version},
                       {"vulkanInstanceVersion", adapter.instance_version},
                       {"timestampPeriodNs", adapter.timestamp_period_ns}};
    json["validation"] = {{"enabled", options.validation},
                          {"errors", validation.errors()},
                          {"warnings", validation.warnings()},
                          {"firstMessages", validation.first_messages()}};
    json["columns"] = {
        {"t_wall_s", "debut de frame, depuis le debut de la boucle de rendu"},
        {"cpu_frame_ms", "intervalle entre les debuts de deux frames consecutives"},
        {"cpu_submit_ms", "enregistrement + soumission, apres l'acquisition de l'image"}};
    return json;
}

void apply_gpu_times(render::Renderer& renderer, std::vector<FrameRow>& rows) {
    for (const render::GpuFrameTimes& times : renderer.take_gpu_times()) {
        if (times.frame < rows.size()) {
            FrameRow& row = rows[times.frame];
            row.gpu_total_ms = times.total_ms;
            row.gpu_pass_ms = times.pass_ms;
        }
    }
}

int run(const Options& options) {
    const std::filesystem::path out_dir(options.out_dir);
    std::filesystem::create_directories(out_dir);
    const double epoch_tdb_s = load_scene_epoch_tdb_s(options.scene);

    render::Window window(kWindowWidth, kWindowHeight, "Pandora proto (cpp)");
    render::Renderer renderer(
        window, render::RendererConfig{options.present, options.validation, PANDORA_SHADER_DIR,
                                       PANDORA_SHARED_DIR});

    std::vector<FrameRow> rows;
    const double total_s = options.duration_s > 0.0 ? options.warmup_s + options.duration_s : 0.0;
    const auto start = Clock::now();
    auto previous_start = start;
    auto fps_window_start = start;
    std::uint64_t fps_window_frames = 0;
    double fps = 0.0;
    bool first_frame_announced = false;

    while (!window.should_close()) {
        window.poll_events();
        const auto frame_start = Clock::now();
        const double elapsed_s = std::chrono::duration<double>(frame_start - start).count();
        if (total_s > 0.0 && elapsed_s >= total_s) {
            break;
        }
        const double sim_t = epoch_tdb_s + elapsed_s * options.warp_years_per_s * kJulianYearS;

        render::FrameInputs inputs;
        inputs.t_tdb_s = sim_t;
        inputs.ui.fps = fps;
        inputs.ui.cpu_frame_ms =
            rows.empty()
                ? 0.0
                : std::chrono::duration<double, std::milli>(frame_start - previous_start).count();
        inputs.ui.sim_t_tdb_s = sim_t;

        const render::FrameResult result = renderer.render_frame(inputs);
        if (!result.rendered) {
            std::this_thread::sleep_for(std::chrono::milliseconds(10));  // fenetre reduite
            continue;
        }

        FrameRow row;
        row.frame = rows.size();
        row.t_wall_s = elapsed_s;
        row.cpu_frame_ms = inputs.ui.cpu_frame_ms;
        row.cpu_submit_ms = result.cpu_submit_ms;
        row.sim_t_tdb_s = sim_t;
        rows.push_back(row);
        previous_start = frame_start;

        ++fps_window_frames;
        const double window_s =
            std::chrono::duration<double>(frame_start - fps_window_start).count();
        if (window_s >= kFpsWindowS) {
            fps = static_cast<double>(fps_window_frames) / window_s;
            fps_window_frames = 0;
            fps_window_start = frame_start;
        }
        apply_gpu_times(renderer, rows);

        if (!first_frame_announced) {
            first_frame_announced = true;
            std::cout << "PANDORA_FIRST_FRAME\n" << std::flush;
        }
    }

    renderer.finish();
    apply_gpu_times(renderer, rows);
    const double wall_s = std::chrono::duration<double>(Clock::now() - start).count();

    write_frames_csv(out_dir / "frames.csv", rows);
    const nlohmann::json report =
        make_run_json(options, renderer, rows.size(), wall_s, epoch_tdb_s);
    std::ofstream out(out_dir / "run.json", std::ios::binary | std::ios::trunc);
    out << report.dump(2) << '\n';
    out.flush();
    if (!out) {
        throw std::runtime_error("ecriture de run.json impossible");
    }
    if (renderer.validation().errors() > 0) {
        std::cerr << "pandora-proto : " << renderer.validation().errors()
                  << " erreur(s) de validation Vulkan (voir run.json)\n";
    }
    std::cout << "PANDORA_DONE\n" << std::flush;
    return kExitOk;
}

}  // namespace

int run_app(std::span<const std::string_view> args) {
    for (const std::string_view arg : args) {
        if (arg == "--help") {
            std::cout << usage();
            return kExitOk;
        }
    }
    const ParseResult parsed = parse_options(args);
    if (!parsed.options) {
        std::cerr << "pandora-proto : " << parsed.error << "\n" << usage();
        return kExitInvalidArguments;
    }
    try {
        return run(*parsed.options);
    } catch (const std::exception& error) {
        std::cerr << "pandora-proto : erreur : " << error.what() << "\n";
        return kExitRuntimeError;
    }
}

}  // namespace pandora::app
