#include "pandora/app/app.hpp"

#include <GLFW/glfw3.h>

#include <algorithm>
#include <chrono>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <nlohmann/json.hpp>
#include <optional>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

#include "git_commit.hpp"
#include "pandora/app/body_source.hpp"
#include "pandora/app/frame_log.hpp"
#include "pandora/app/options.hpp"
#include "pandora/app/orientation.hpp"
#include "pandora/app/scenario.hpp"
#include "pandora/render/camera.hpp"
#include "pandora/render/renderer.hpp"

namespace pandora::app {

namespace {

constexpr std::uint32_t kWindowWidth = 1920;
constexpr std::uint32_t kWindowHeight = 1080;
constexpr double kJulianYearS = 365.25 * 86400.0;
constexpr double kFpsWindowS = 0.5;
constexpr double kNoFrameGuardS = 60.0;  // aucune frame rendue apres total + garde : abandon

using Clock = std::chrono::steady_clock;

const char* build_profile() {
#ifdef NDEBUG
    return "release";
#else
    return "debug";
#endif
}

// Commit : PANDORA_GIT_COMMIT (harnais) l'emporte ; sinon la valeur generee a chaque build (-dirty
// si modifie).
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
    return PANDORA_GIT_COMMIT;
}

nlohmann::json make_run_json(const Options& options, const render::AdapterInfo& adapter,
                             const render::ValidationCounters& validation,
                             const ScenarioDriver& driver, std::size_t frames, double wall_s,
                             double epoch_tdb_s, const SourceStats& physics,
                             std::vector<double> prepare_ms) {
    nlohmann::json json;
    json["schema"] = "pandora-run/1";
    json["variant"] = "cpp";
    json["build"] = build_profile();
    json["gitCommit"] = git_commit();
    json["adapter"] = adapter.name;
    json["driver"] =
        adapter.driver_name + " " + adapter.driver_info + " (" + adapter.driver_version + ")";
    json["presentMode"] = adapter.present_mode;
    json["resolution"] = {adapter.swapchain_width, adapter.swapchain_height};
    json["validation"] = {{"requested", adapter.validation_requested},
                          {"layerActive", adapter.validation_layer_active},
                          {"errors", validation.errors()},
                          {"warnings", validation.warnings()},
                          {"firstMessages", validation.first_messages()}};
    json["warmupS"] = options.warmup_s;
    json["durationS"] = options.duration_s;
    json["scenario"] = std::string(to_string(options.scenario));
    // Champs supplementaires (autorises par la spec 4.4).
    json["scenarioImplemented"] = driver.implemented();
    json["scenarioReport"] = driver.report();
    json["scene"] = options.scene;
    json["epochTdbS"] = epoch_tdb_s;
    json["warpYearsPerS"] = options.warp_years_per_s;
    json["frames"] = frames;
    json["physics"] = {{"clampCount", physics.clamp_count},
                       {"steps", physics.steps},
                       {"busyRatio", physics.busy_ratio}};
    std::sort(prepare_ms.begin(), prepare_ms.end());
    json["gpuPrepareMsMedian"] = prepare_ms.empty() ? 0.0 : prepare_ms[prepare_ms.size() / 2];
    json["wallS"] = wall_s;
    json["adapterDetails"] = {{"driverName", adapter.driver_name},
                              {"driverInfo", adapter.driver_info},
                              {"driverVersion", adapter.driver_version},
                              {"vulkanDeviceVersion", adapter.api_version},
                              {"vulkanInstanceVersion", adapter.instance_version},
                              {"timestampPeriodNs", adapter.timestamp_period_ns},
                              {"swapchainImages", adapter.swapchain_images}};
    json["columns"] = {
        {"t_wall_s", "debut de frame, relatif a la premiere frame rendue"},
        {"cpu_frame_ms", "duree de la frame : debut de frame -> retour de present"},
        {"cpu_submit_ms",
         "de la preparation des instances de test (conversion relative camera) au retour de "
         "submit : push constants et enregistrement GPU de l'UI inclus, widgets UI et "
         "presentation exclus"}};
    return json;
}

void apply_gpu_times(render::Renderer& renderer, std::vector<FrameRow>& rows,
                     std::vector<double>& prepare_ms) {
    for (const render::GpuFrameTimes& times : renderer.take_gpu_times()) {
        if (times.frame < rows.size()) {
            FrameRow& row = rows[times.frame];
            if (row.frame != times.frame) {  // alignement frames.csv : ligne k = frame k
                throw std::logic_error("frames.csv : temps GPU de la frame " +
                                       std::to_string(times.frame) + " sur la ligne " +
                                       std::to_string(row.frame));
            }
            row.gpu_total_ms = times.total_ms;
            row.gpu_pass_ms = times.pass_ms;
            prepare_ms.push_back(times.prepare_ms);
        }
    }
}

InputState read_input(const render::Window& window, double& last_x, double& last_y) {
    InputState in;
    in.forward = window.key_down(GLFW_KEY_W);
    in.back = window.key_down(GLFW_KEY_S);
    in.left = window.key_down(GLFW_KEY_A);
    in.right = window.key_down(GLFW_KEY_D);
    in.up = window.key_down(GLFW_KEY_E);
    in.down = window.key_down(GLFW_KEY_Q);
    in.fast = window.key_down(GLFW_KEY_LEFT_SHIFT);
    in.look = window.mouse_down(GLFW_MOUSE_BUTTON_RIGHT);
    double x = 0.0;
    double y = 0.0;
    window.cursor_pos(x, y);
    in.look_dx = x - last_x;
    in.look_dy = y - last_y;
    last_x = x;
    last_y = y;
    return in;
}

// Corps, direction du Soleil et geometrie de test de la frame (positions universelles -> relatif
// camera). Renvoie la duree (ms) de la preparation des instances de test (conversion relative
// camera), comptee dans cpu_submit_ms (spec 4.3, drawcalls).
double fill_inputs(render::FrameInputs& inputs, const coords::UniversePos& camera, double t_tdb_s,
                   std::span<const BodyInfo> infos, std::span<const glm::dvec3> positions,
                   const std::vector<WorldInstance>& world) {
    inputs.bodies.clear();
    for (std::size_t i = 0; i < infos.size(); ++i) {
        render::BodyState body;
        body.index = static_cast<std::uint32_t>(i);
        body.kind = infos[i].kind;
        body.radius_m = infos[i].radius_m;
        body.albedo = infos[i].albedo;
        body.orientation = body_orientation(infos[i].id, t_tdb_s);
        body.position = coords::from_meters(positions[i]);
        body.camera_relative_m = body.position.to_camera_relative_f32(camera);
        inputs.bodies.push_back(body);
        if (body.kind == render::BodyKind::Sun) {
            const glm::dvec3 to_sun = coords::sub(body.position, camera);
            if (glm::length(to_sun) > 0.0) {
                inputs.sun_direction = glm::vec3(glm::normalize(to_sun));
            }
        }
    }
    const auto prepare_start = Clock::now();
    inputs.debug_instances = to_debug_instances(camera, world);
    return std::chrono::duration<double, std::milli>(Clock::now() - prepare_start).count();
}

double distance_to_earth_m(const coords::UniversePos& camera,
                           const std::vector<render::BodyState>& bodies) {
    for (const render::BodyState& body : bodies) {
        if (body.kind == render::BodyKind::Earth) {
            return glm::length(coords::sub(camera, body.position));
        }
    }
    return 0.0;
}

int run(const Options& options) {
    const std::filesystem::path out_dir(options.out_dir);
    std::filesystem::create_directories(out_dir);
    RunnerBodySource source(
        std::string(PANDORA_SHARED_DIR) + "/data/scenes/" + options.scene + "-massive.json",
        options.warp_years_per_s);
    auto driver = make_scenario_driver(options);
    if (!driver->implemented()) {
        std::cerr << "pandora-proto : scenario '" << to_string(options.scenario)
                  << "' non implemente (lots G4/G5) : fenetre vide mesuree\n";
    }

    render::Window window(kWindowWidth, kWindowHeight, "Pandora proto (cpp)");
    // Les compteurs survivent au Renderer : les messages emis pendant sa destruction sont comptes.
    render::ValidationCounters validation;
    render::Renderer renderer(window,
                              render::RendererConfig{options.present, options.validation,
                                                     PANDORA_SHADER_DIR, PANDORA_SHARED_DIR},
                              validation);

    // drawcalls : scene sans corps ni fil physique (spec 4.3, definition commune de CA-28).
    const bool with_bodies = options.scenario != Scenario::Drawcalls;
    if (with_bodies) {
        source.start_physics();  // apres le chargement des ressources : l'horloge demarre ici
    }
    std::vector<FrameRow> rows;
    std::vector<double> prepare_ms;  // commandes GPU des `prepare`, hors colonnes par passe
    std::vector<glm::dvec3> positions(source.bodies().size());
    render::FrameInputs inputs;
    ScenarioFrame scenario_frame;
    const double total_s = options.duration_s > 0.0 ? options.warmup_s + options.duration_s : 0.0;
    const auto loop_start = Clock::now();
    std::optional<Clock::time_point> first_frame;
    auto previous_start = loop_start;
    auto fps_window_start = loop_start;
    std::uint64_t fps_window_frames = 0;
    double fps = 0.0;
    double cursor_x = 0.0;
    double cursor_y = 0.0;
    window.cursor_pos(cursor_x, cursor_y);

    while (!window.should_close()) {
        window.poll_events();
        const auto frame_start = Clock::now();
        const double t_s =
            first_frame ? std::chrono::duration<double>(frame_start - *first_frame).count() : 0.0;
        if (total_s > 0.0 && t_s >= total_s) {
            break;
        }
        if (!first_frame && std::chrono::duration<double>(frame_start - loop_start).count() >
                                total_s + kNoFrameGuardS) {
            throw std::runtime_error("aucune frame rendue (fenetre reduite ?)");
        }
        const double dt_s = std::chrono::duration<double>(frame_start - previous_start).count();
        const double t_tdb = source.epoch_tdb_s() + t_s * options.warp_years_per_s * kJulianYearS;
        const bool clamped = with_bodies && source.positions_at(t_tdb, positions);
        const std::span<const BodyInfo> body_infos =
            with_bodies ? source.bodies() : std::span<const BodyInfo>{};

        ScenarioContext context;
        context.t_s = t_s;
        context.dt_s = first_frame ? dt_s : 0.0;
        context.frame = rows.size();
        context.t_tdb_s = t_tdb;
        context.total_s = total_s;
        context.input = read_input(window, cursor_x, cursor_y);
        context.scene = SceneView{body_infos, positions};
        scenario_frame.instances.clear();
        scenario_frame.capture = false;
        scenario_frame.screenshot = false;
        driver->update(context, scenario_frame);

        inputs.t_tdb_s = t_tdb;
        // Aspect recalcule a chaque frame depuis l'extent courant (redimensionnement, recreation).
        const render::RenderContext& render_context = renderer.context();
        const double aspect = static_cast<double>(render_context.extent.width) /
                              static_cast<double>(render_context.extent.height);
        inputs.camera = render::make_camera_data(scenario_frame.camera, aspect);
        inputs.capture = scenario_frame.capture;
        inputs.screenshot = scenario_frame.screenshot;
        const double prepare_instances_ms =
            fill_inputs(inputs, scenario_frame.camera.position, t_tdb, body_infos, positions,
                        scenario_frame.instances);
        inputs.ui.fps = fps;
        inputs.ui.cpu_frame_ms = rows.empty() ? 0.0 : dt_s * 1000.0;
        inputs.ui.sim_t_tdb_s = t_tdb;
        inputs.ui.clamp_count = source.stats().clamp_count;
        inputs.ui.camera_distance_m =
            distance_to_earth_m(scenario_frame.camera.position, inputs.bodies);

        const render::FrameResult result = renderer.render_frame(inputs);
        if (!result.rendered) {
            std::this_thread::sleep_for(
                std::chrono::milliseconds(10));  // fenetre reduite ou delai depasse
            continue;
        }
        if (!first_frame) {
            first_frame = frame_start;
            std::cout << "PANDORA_FIRST_FRAME\n" << std::flush;
        }

        FrameRow row;
        row.frame = rows.size();
        row.t_wall_s = t_s;
        // Meme definition que rs : debut de cette frame -> retour de present (render_frame).
        row.cpu_frame_ms =
            std::chrono::duration<double, std::milli>(Clock::now() - frame_start).count();
        row.cpu_submit_ms = result.cpu_submit_ms + prepare_instances_ms;
        row.sim_t_tdb_s = t_tdb;
        row.sim_clamped = clamped;
        row.cam_altitude_m = scenario_frame.altitude_m;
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
        apply_gpu_times(renderer, rows, prepare_ms);
        for (const render::CapturedFrame& capture : renderer.take_captures()) {
            driver->on_capture(capture);
        }
    }

    renderer.finish();
    apply_gpu_times(renderer, rows, prepare_ms);
    for (const render::CapturedFrame& capture : renderer.take_captures()) {
        driver->on_capture(capture);
    }
    const double wall_s =
        first_frame ? std::chrono::duration<double>(Clock::now() - *first_frame).count() : 0.0;
    const double epoch_tdb_s = source.epoch_tdb_s();
    const SourceStats physics = source.stats();

    // Destruction complete du moteur AVANT d'ecrire run.json : les messages de validation emis
    // pendant la destruction (passes, ImGui, swapchain, VMA, device, instance) sont ainsi comptes.
    renderer.shutdown();

    driver->finish(out_dir);
    write_frames_csv(out_dir / "frames.csv", rows);
    const nlohmann::json report =
        make_run_json(options, renderer.adapter(), validation, *driver, rows.size(), wall_s,
                      epoch_tdb_s, physics, prepare_ms);
    std::ofstream out(out_dir / "run.json", std::ios::binary | std::ios::trunc);
    out << report.dump(2) << '\n';
    out.flush();
    if (!out) {
        throw std::runtime_error("ecriture de run.json impossible");
    }
    if (validation.errors() > 0) {
        std::cerr << "pandora-proto : " << validation.errors()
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
