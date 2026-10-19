// Scenarios mesures par relecture GPU : jitter (centroid.csv, CA-23) et zfight (zfight.csv, CA-24).
#include <algorithm>
#include <array>
#include <cmath>
#include <format>
#include <fstream>
#include <limits>
#include <nlohmann/json.hpp>
#include <stdexcept>
#include <string>

#include "pandora/render/image_io.hpp"
#include "scenario_impl.hpp"

namespace pandora::app {

namespace {

constexpr std::uint8_t kChannelOn = 128;
constexpr double kCameraDistanceM = 2.0;  // camera - centre du cube (jitter)

std::ofstream open_csv(const std::filesystem::path& path) {
    std::ofstream out(path, std::ios::binary | std::ios::trunc);
    if (!out) {
        throw std::runtime_error("impossible d'ecrire " + path.string());
    }
    return out;
}

// ---------------------------------------------------------------------------------------------------
// jitter : cube de 1 m a 1e26 m de l'origine, camera fixe a 2 m de son centre (spec 4.3) ; masque
// relu a chaque frame.
class JitterDriver final : public ScenarioDriver {
public:
    void update(const ScenarioContext& context, ScenarioFrame& out) override {
        // Spec 4.5 : cube et camera sont exprimes relativement a une reference qui change a chaque
        // frame (la Terre fournie par BodySource) + 1e26 m sur un axe fixe ; leur pose est
        // recalculee a chaque frame par UniversePos::add (puis sub cote rendu).
        coords::UniversePos reference;
        bool found = false;
        for (std::size_t i = 0; i < context.scene.bodies.size(); ++i) {
            if (context.scene.bodies[i].kind == render::BodyKind::Earth) {
                reference = coords::from_meters(context.scene.positions[i]);
                found = true;
            }
        }
        if (!found) {
            throw std::runtime_error("scenario jitter : la Terre est absente de la scene");
        }
        const coords::UniversePos cube_center = reference.add({1.0e26, 0.0, 0.0});
        // Camera a 2 m du centre du cube (1,5 m de sa face avant), regard le long de -Z.
        out.camera = render::look_at_pose(cube_center.add({0.0, 0.0, kCameraDistanceM}),
                                          {0.0, 0.0, -1.0}, {0.0, 1.0, 0.0});
        out.altitude_m = kCameraDistanceM;
        WorldInstance cube;
        cube.position = cube_center;
        cube.color = glm::vec4(1.0F);
        out.instances.push_back(cube);
        out.capture = true;
    }

    void on_capture(const render::CapturedFrame& image) override {
        double sum_x = 0.0;
        double sum_y = 0.0;
        std::uint64_t count = 0;
        for (std::uint32_t y = 0; y < image.height; ++y) {
            const std::uint8_t* row =
                image.rgba.data() + static_cast<std::size_t>(y) * image.width * 4;
            for (std::uint32_t x = 0; x < image.width; ++x) {
                if (row[static_cast<std::size_t>(x) * 4] >= kChannelOn) {
                    sum_x += static_cast<double>(x) + 0.5;
                    sum_y += static_cast<double>(y) + 0.5;
                    ++count;
                }
            }
        }
        Row r;
        r.frame = image.frame;
        r.cx = count > 0 ? sum_x / static_cast<double>(count)
                         : std::numeric_limits<double>::quiet_NaN();
        r.cy = count > 0 ? sum_y / static_cast<double>(count)
                         : std::numeric_limits<double>::quiet_NaN();
        r.pixels = count;
        rows_.push_back(r);
    }

    void finish(const std::filesystem::path& out_dir) override {
        std::ofstream out = open_csv(out_dir / "centroid.csv");
        out << "frame,cx_px,cy_px,mask_px\n";
        for (const Row& r : rows_) {
            out << std::format("{},{:.9f},{:.9f},{}\n", r.frame, r.cx, r.cy, r.pixels);
        }
    }

    [[nodiscard]] nlohmann::json report() const override {
        std::uint64_t min_pixels = std::numeric_limits<std::uint64_t>::max();
        for (const Row& r : rows_) {
            min_pixels = std::min(min_pixels, r.pixels);
        }
        return {{"capturedFrames", rows_.size()},
                {"maskPixelsMin", rows_.empty() ? 0 : min_pixels},
                {"cubeCentreM", 1.0e26},
                {"cameraDistanceToCentreM", kCameraDistanceM},
                {"cameraDistanceToFaceM", kCameraDistanceM - 0.5}};
    }

private:
    struct Row {
        std::uint64_t frame = 0;
        double cx = 0.0;
        double cy = 0.0;
        std::uint64_t pixels = 0;
    };
    std::vector<Row> rows_;
};

// ---------------------------------------------------------------------------------------------------
// zfight : deux quads paralleles distants de 1 m, vus a 10 m sous 30 degres d'elevation (rasant).
// L'avant est rouge, l'arriere bleu. On compte les pixels bleus dans l'empreinte du rouge (bord de
// 2 px exclu), a l'origine puis a 1e26 m.
constexpr double kQuadHalfM = 3.0;
constexpr double kQuadGapM = 1.0;
constexpr double kViewDistanceM = 10.0;
constexpr double kElevationRad =
    0.5235987755982988;  // 30 degres au-dessus du plan des quads (60 de la normale)
constexpr double kEdgeMarginPx = 2.0;
constexpr std::uint64_t kPngFrame = 5;  // capture PNG de la 5e frame de chaque phase

enum class Phase : std::uint8_t { Origin, Far };

class ZfightDriver final : public ScenarioDriver {
public:
    ZfightDriver(double warmup_s, double duration_s) : switch_s_(warmup_s + duration_s * 0.5) {}

    void update(const ScenarioContext& context, ScenarioFrame& out) override {
        // Spec 4.5 : bascule origin -> far a warmup_s + duration_s / 2.
        const Phase phase = context.t_s >= switch_s_ ? Phase::Far : Phase::Origin;
        if (phases_.size() <= context.frame) {
            phases_.resize(context.frame + 1, Phase::Origin);
        }
        phases_[context.frame] = phase;

        const coords::UniversePos center = phase == Phase::Origin
                                               ? coords::UniversePos{}
                                               : coords::from_meters({1.0e26, 0.0, 0.0});
        const glm::dvec3 eye_local = camera_local();
        out.camera = render::look_at_pose(center.add(eye_local), -glm::normalize(eye_local),
                                          {0.0, 1.0, 0.0});
        out.altitude_m = kViewDistanceM;

        WorldInstance front;  // rouge, devant
        front.mesh = render::DebugMesh::Quad;
        front.position = center;
        front.scale = glm::dvec3(2.0 * kQuadHalfM, 2.0 * kQuadHalfM, 1.0);
        front.color = glm::vec4(1.0F, 0.0F, 0.0F, 1.0F);
        WorldInstance back = front;  // bleu, 1 m derriere
        back.position = center.add({0.0, 0.0, -kQuadGapM});
        back.color = glm::vec4(0.0F, 0.0F, 1.0F, 1.0F);
        out.instances.push_back(front);
        out.instances.push_back(back);
        out.capture = true;
    }

    void on_capture(const render::CapturedFrame& image) override {
        const Phase phase = image.frame < phases_.size() ? phases_[image.frame] : Phase::Origin;
        const std::array<glm::dvec2, 4> polygon = project_footprint(image.width, image.height);
        std::uint64_t blue = 0;
        std::uint64_t red = 0;
        std::uint64_t footprint = 0;
        double min_x = image.width;
        double max_x = 0.0;
        double min_y = image.height;
        double max_y = 0.0;
        for (const glm::dvec2& p : polygon) {
            min_x = std::min(min_x, p.x);
            max_x = std::max(max_x, p.x);
            min_y = std::min(min_y, p.y);
            max_y = std::max(max_y, p.y);
        }
        const auto x0 = static_cast<std::uint32_t>(std::max(0.0, std::floor(min_x)));
        const auto x1 =
            static_cast<std::uint32_t>(std::min<double>(image.width - 1, std::ceil(max_x)));
        const auto y0 = static_cast<std::uint32_t>(std::max(0.0, std::floor(min_y)));
        const auto y1 =
            static_cast<std::uint32_t>(std::min<double>(image.height - 1, std::ceil(max_y)));
        for (std::uint32_t y = y0; y <= y1; ++y) {
            for (std::uint32_t x = x0; x <= x1; ++x) {
                if (!inside_eroded(polygon, x + 0.5, y + 0.5)) {
                    continue;
                }
                ++footprint;
                const std::uint8_t* px =
                    image.rgba.data() + (static_cast<std::size_t>(y) * image.width + x) * 4;
                if (px[2] >= kChannelOn && px[0] < kChannelOn && px[1] < kChannelOn) {
                    ++blue;
                } else if (px[0] >= kChannelOn && px[1] < kChannelOn && px[2] < kChannelOn) {
                    ++red;
                }
            }
        }
        rows_.push_back({image.frame, phase, blue, red, footprint});
        const double coverage =
            footprint > 0 ? static_cast<double>(red) / static_cast<double>(footprint) : 0.0;
        coverage_min_ = std::min(coverage_min_, coverage);
        footprint_max_ = std::max(footprint_max_, footprint);
        std::uint64_t& seen = phase == Phase::Origin ? origin_seen_ : far_seen_;
        if (++seen == kPngFrame) {
            (phase == Phase::Origin ? origin_png_ : far_png_) = image;
        }
    }

    void finish(const std::filesystem::path& out_dir) override {
        std::ofstream out = open_csv(out_dir / "zfight.csv");
        out << "frame,phase,blue_px,red_px,footprint_px\n";
        for (const Row& r : rows_) {
            out << std::format("{},{},{},{},{}\n", r.frame,
                               r.phase == Phase::Origin ? "origin" : "far", r.blue, r.red,
                               r.footprint);
        }
        if (!origin_png_.rgba.empty()) {
            render::write_png(out_dir / "zfight-origin.png", origin_png_);
        }
        if (!far_png_.rgba.empty()) {
            render::write_png(out_dir / "zfight-far.png", far_png_);
        }
    }

    [[nodiscard]] nlohmann::json report() const override {
        std::uint64_t max_blue = 0;
        for (const Row& r : rows_) {
            max_blue = std::max(max_blue, r.blue);
        }
        return {{"capturedFrames", rows_.size()},
                {"blueMax", max_blue},
                {"footprintPxMax", footprint_max_},
                {"redCoverageMin", rows_.empty() ? 0.0 : coverage_min_},
                {"quadSizeM", 2.0 * kQuadHalfM},
                {"gapM", kQuadGapM},
                {"viewDistanceM", kViewDistanceM},
                {"elevationAboveQuadPlaneDeg", 30.0},
                {"coverageRequired", 0.99},
                {"edgeMarginPx", kEdgeMarginPx}};
    }

private:
    struct Row {
        std::uint64_t frame = 0;
        Phase phase = Phase::Origin;
        std::uint64_t blue = 0;
        std::uint64_t red = 0;
        std::uint64_t footprint = 0;
    };

    // Position de la camera dans le repere du quad (m) : 10 m, 30 degres de la normale (+Z).
    static glm::dvec3 camera_local() {
        return kViewDistanceM * glm::dvec3(std::cos(kElevationRad), 0.0, std::sin(kElevationRad));
    }

    // Projette en pixels (f64) les 4 coins du quad rouge, avec les memes conventions que la
    // projection GPU (reverse-Z, Y vers le bas). Identique aux deux phases : la geometrie relative
    // est la meme.
    static std::array<glm::dvec2, 4> project_footprint(std::uint32_t width, std::uint32_t height) {
        const glm::dvec3 eye = camera_local();
        const render::CameraPose pose = render::look_at_pose(coords::UniversePos{}.add(eye),
                                                             -glm::normalize(eye), {0.0, 1.0, 0.0});
        const glm::dmat3 camera_from_world = glm::transpose(glm::mat3_cast(pose.orientation));
        const double focal = 1.0 / std::tan(render::kVerticalFovRad * 0.5);
        const double aspect = static_cast<double>(width) / static_cast<double>(height);
        const std::array<glm::dvec3, 4> corners = {
            glm::dvec3(-kQuadHalfM, -kQuadHalfM, 0.0), glm::dvec3(kQuadHalfM, -kQuadHalfM, 0.0),
            glm::dvec3(kQuadHalfM, kQuadHalfM, 0.0), glm::dvec3(-kQuadHalfM, kQuadHalfM, 0.0)};
        std::array<glm::dvec2, 4> pixels{};
        for (std::size_t i = 0; i < 4; ++i) {
            const glm::dvec3 c = camera_from_world * (corners[i] - eye);
            const double depth = -c.z;
            const double ndc_x = focal / aspect * c.x / depth;
            const double ndc_y = -focal * c.y / depth;
            pixels[i] = {(ndc_x + 1.0) * 0.5 * width, (ndc_y + 1.0) * 0.5 * height};
        }
        // Orientation positive (aire signee > 0) pour que l'interieur soit a gauche de chaque
        // arete.
        double area = 0.0;
        for (std::size_t i = 0; i < 4; ++i) {
            const glm::dvec2& a = pixels[i];
            const glm::dvec2& b = pixels[(i + 1) % 4];
            area += a.x * b.y - b.x * a.y;
        }
        if (area < 0.0) {
            std::swap(pixels[1], pixels[3]);
        }
        return pixels;
    }

    // Point a l'interieur du quad convexe et a au moins kEdgeMarginPx de chaque arete.
    static bool inside_eroded(const std::array<glm::dvec2, 4>& polygon, double x, double y) {
        for (std::size_t i = 0; i < 4; ++i) {
            const glm::dvec2& a = polygon[i];
            const glm::dvec2& b = polygon[(i + 1) % 4];
            const glm::dvec2 edge = b - a;
            const double cross = edge.x * (y - a.y) - edge.y * (x - a.x);
            if (cross / glm::length(edge) < kEdgeMarginPx) {
                return false;
            }
        }
        return true;
    }

    double switch_s_;
    std::vector<Phase> phases_;
    std::vector<Row> rows_;
    double coverage_min_ = 1.0;
    std::uint64_t footprint_max_ = 0;
    std::uint64_t origin_seen_ = 0;
    std::uint64_t far_seen_ = 0;
    render::CapturedFrame origin_png_;
    render::CapturedFrame far_png_;
};

}  // namespace

std::unique_ptr<ScenarioDriver> make_jitter_driver() {
    return std::make_unique<JitterDriver>();
}

std::unique_ptr<ScenarioDriver> make_zfight_driver(double warmup_s, double duration_s) {
    return std::make_unique<ZfightDriver>(warmup_s, duration_s);
}

}  // namespace pandora::app
