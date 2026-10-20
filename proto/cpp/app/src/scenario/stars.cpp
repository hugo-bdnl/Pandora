// Scenario `stars` (spec 4.3, 4.4) et prises 4 a 6 de `shots`. Lot G4.
//
// `stars` : camera au centre de la Terre, champ de 60 degres, visee successive des 20 etoiles les
// plus brillantes du sous-ensemble HYG. Pour chaque etoile, on dessine l'image, on la relit
// (capture RGBA8 de l'image finale, `screenshot`) et on mesure le centroide du sprite : c'est la
// position PROJETEE PAR LE RENDU, comparee ensuite a la direction du catalogue par un calcul
// independant.
//  - stars.csv (spec 4.4) : 20 lignes, visee exactement sur l'etoile (elle tombe au centre) ;
//  - stars-offaxis.csv : les memes 20 etoiles, visee decalee de 6 a 24 degres (azimuts repartis),
//    qui exerce la focale, le rapport d'aspect et l'orientation de la projection ; colonnes
//    supplementaires expected_x_px, expected_y_px (projection analytique de la direction du
//    catalogue). Convention de roulis : le haut de la camera est au plus pres de +Z ICRF.
#include "scenario/stars.hpp"

#include <algorithm>
#include <cmath>
#include <filesystem>
#include <format>
#include <fstream>
#include <limits>
#include <map>
#include <nlohmann/json.hpp>
#include <numbers>
#include <stdexcept>

#include "../../../render/src/stars/star_catalog.hpp"
#include "pandora/render/image_io.hpp"
#include "scenario_impl.hpp"

namespace pandora::app {

namespace stars_scenario {

namespace {

constexpr double kDegToRad = std::numbers::pi / 180.0;
constexpr int kMinContrast = 24;

int rgb_sum(const render::CapturedFrame& image, int x, int y) {
    const std::uint8_t* px =
        image.rgba.data() +
        (static_cast<std::size_t>(y) * image.width + static_cast<std::size_t>(x)) * 4;
    return px[0] + px[1] + px[2];
}

glm::dvec3 direction_from_ra_dec(double ra_deg, double dec_deg) {
    const double ra = ra_deg * kDegToRad;
    const double dec = dec_deg * kDegToRad;
    return {std::cos(dec) * std::cos(ra), std::cos(dec) * std::sin(ra), std::sin(dec)};
}

}  // namespace

std::optional<PixelPos> project_direction(const glm::dvec3& direction,
                                          const render::CameraPose& pose, std::uint32_t width,
                                          std::uint32_t height) {
    const glm::dmat3 camera_from_world = glm::transpose(glm::mat3_cast(pose.orientation));
    const glm::dvec3 c = camera_from_world * direction;
    if (!(c.z < 0.0)) {
        return std::nullopt;
    }
    const double focal = 1.0 / std::tan(render::kVerticalFovRad * 0.5);
    const double aspect = static_cast<double>(width) / static_cast<double>(height);
    const double ndc_x = focal / aspect * c.x / -c.z;
    const double ndc_y = -focal * c.y / -c.z;  // Y de l'image vers le bas
    return PixelPos{(ndc_x + 1.0) * 0.5 * width, (ndc_y + 1.0) * 0.5 * height};
}

glm::dvec3 offset_aim(const glm::dvec3& star_direction, double angle_rad, double azimuth_rad) {
    const glm::dvec3 helper =
        std::abs(star_direction.z) < 0.9 ? glm::dvec3(0.0, 0.0, 1.0) : glm::dvec3(1.0, 0.0, 0.0);
    const glm::dvec3 e1 = glm::normalize(glm::cross(star_direction, helper));
    const glm::dvec3 e2 = glm::cross(star_direction, e1);
    const glm::dvec3 axis = std::cos(azimuth_rad) * e1 + std::sin(azimuth_rad) * e2;
    // Rodrigues, axe perpendiculaire a la direction.
    return glm::normalize(star_direction * std::cos(angle_rad) +
                          glm::cross(axis, star_direction) * std::sin(angle_rad));
}

std::optional<PixelPos> measure_centroid(const render::CapturedFrame& image, PixelPos expected,
                                         int search_px, int window_px) {
    const int w = static_cast<int>(image.width);
    const int h = static_cast<int>(image.height);
    const int ex = static_cast<int>(std::floor(expected.x));
    const int ey = static_cast<int>(std::floor(expected.y));
    int peak = -1;
    int low = std::numeric_limits<int>::max();
    int peak_x = ex;
    int peak_y = ey;
    for (int y = std::max(ey - search_px, 0); y <= std::min(ey + search_px, h - 1); ++y) {
        for (int x = std::max(ex - search_px, 0); x <= std::min(ex + search_px, w - 1); ++x) {
            const int v = rgb_sum(image, x, y);
            low = std::min(low, v);
            if (v > peak) {
                peak = v;
                peak_x = x;
                peak_y = y;
            }
        }
    }
    if (peak < 0 || peak - low < kMinContrast) {
        return std::nullopt;
    }
    const int x0 = std::max(peak_x - window_px, 0);
    const int x1 = std::min(peak_x + window_px, w - 1);
    const int y0 = std::max(peak_y - window_px, 0);
    const int y1 = std::min(peak_y + window_px, h - 1);
    int background = std::numeric_limits<int>::max();
    for (int y = y0; y <= y1; ++y) {
        for (int x = x0; x <= x1; ++x) {
            background = std::min(background, rgb_sum(image, x, y));
        }
    }
    double sum = 0.0;
    double sum_x = 0.0;
    double sum_y = 0.0;
    for (int y = y0; y <= y1; ++y) {
        for (int x = x0; x <= x1; ++x) {
            const double weight = rgb_sum(image, x, y) - background;
            sum += weight;
            sum_x += weight * (x + 0.5);
            sum_y += weight * (y + 0.5);
        }
    }
    return PixelPos{sum_x / sum, sum_y / sum};
}

DeepSkyShot deep_sky_shot(int number, const coords::UniversePos& earth,
                          const glm::dvec3& sun_from_earth_m) {
    constexpr double kDistancesM[3] = {1.0e13, 1.0e21, 1.0e26};
    if (number < 4 || number > 6) {
        throw std::invalid_argument("deep_sky_shot : numero de prise hors de [4 ; 6]");
    }
    const double distance = kDistancesM[number - 4];
    DeepSkyShot shot;
    shot.altitude_m = distance;
    const glm::dvec3 up(0.0, 0.0, 1.0);
    if (number == 4) {
        // Camera sur la ligne de visee du centre galactique (Sgr A*, environ AD 17 h 45 min, Dec
        // -29 deg ; choix de composition, pas une donnee) a 1e13 m de la Terre, regard vers le
        // Soleil : le champ d'etoiles dense de la Voie lactee est derriere lui.
        const glm::dvec3 toward_centre = direction_from_ra_dec(266.4168, -29.0078);
        const coords::UniversePos eye = earth.add(-toward_centre * distance);
        const coords::UniversePos sun = earth.add(sun_from_earth_m);
        shot.camera = render::look_at_pose(eye, coords::sub(sun, eye), up);
        shot.details = {{"distanceFromEarthM", distance},
                        {"lookAtRaDeg", 266.4168},
                        {"lookAtDecDeg", -29.0078}};
    } else {
        // Vue oblique de la plaque galactique (centree sur l'origine de l'univers) : elevation de
        // 40 degres au-dessus du plan XY, azimut -35 degres, regard vers l'origine.
        constexpr double kElevationDeg = 40.0;
        constexpr double kAzimuthDeg = -35.0;
        const glm::dvec3 direction = direction_from_ra_dec(kAzimuthDeg, kElevationDeg);
        const coords::UniversePos eye = earth.add(direction * distance);
        shot.camera = render::look_at_pose(eye, -coords::to_meters(eye), up);
        shot.details = {{"distanceFromEarthM", distance},
                        {"elevationDeg", kElevationDeg},
                        {"azimuthDeg", kAzimuthDeg}};
    }
    return shot;
}

}  // namespace stars_scenario

namespace {

using stars_scenario::PixelPos;

constexpr std::size_t kStarCount = 20;
constexpr std::size_t kViewCount = 2 * kStarCount;  // 20 sur l'axe, puis 20 hors axe
constexpr std::uint64_t kFramesPerView = 4;
constexpr std::uint64_t kCaptureFrameInView = 3;  // apres deux frames de mise en place
constexpr double kGoldenAngleRad = 2.399963229728653;
constexpr double kOffAxisStepDeg = 6.0;
constexpr int kSearchPx = 10;
constexpr int kWindowPx = 5;
const char* const kCatalogRelativePath = "/assets/catalog/hyg-subset.csv";

struct View {
    std::size_t star = 0;  // indice dans `selected_`
    bool off_axis = false;
    glm::dvec3 aim{0.0};
    PixelPos expected;
};

struct Measurement {
    View view;
    std::optional<PixelPos> measured;
};

class StarsDriver final : public ScenarioDriver {
public:
    StarsDriver() {
        catalog_ =
            render::stars::load_catalog(std::string(PANDORA_SHARED_DIR) + kCatalogRelativePath);
        const std::vector<std::size_t> top = render::stars::brightest(catalog_, kStarCount);
        if (top.size() != kStarCount) {
            throw std::runtime_error("scenario stars : catalogue de moins de 20 etoiles");
        }
        selected_ = top;
    }

    void update(const ScenarioContext& context, ScenarioFrame& out) override {
        std::optional<coords::UniversePos> earth;
        for (std::size_t i = 0; i < context.scene.bodies.size(); ++i) {
            if (context.scene.bodies[i].kind == render::BodyKind::Earth) {
                earth = coords::from_meters(context.scene.positions[i]);
            }
        }
        if (!earth) {
            throw std::runtime_error("scenario stars : la Terre est absente de la scene");
        }
        const std::uint64_t slot = context.frame / kFramesPerView;
        const std::size_t view_index =
            static_cast<std::size_t>(std::min<std::uint64_t>(slot, kViewCount - 1));
        View view;
        view.star = view_index % kStarCount;
        view.off_axis = view_index >= kStarCount;
        const glm::dvec3 star_direction = direction_of(view.star);
        view.aim = star_direction;
        if (view.off_axis) {
            const std::size_t k = view_index - kStarCount;
            view.aim = stars_scenario::offset_aim(
                star_direction,
                static_cast<double>(k % 4 + 1) * kOffAxisStepDeg * std::numbers::pi / 180.0,
                static_cast<double>(k) * kGoldenAngleRad);
        }
        // Camera exactement au centre de la Terre (distance nulle : ni corps ni atmosphere
        // dessines).
        out.camera = render::look_at_pose(*earth, view.aim, {0.0, 0.0, 1.0});
        out.altitude_m = 0.0;
        if (slot < kViewCount && context.frame % kFramesPerView == kCaptureFrameInView) {
            const auto expected =
                stars_scenario::project_direction(star_direction, out.camera, kWidthPx, kHeightPx);
            if (!expected) {
                throw std::runtime_error("scenario stars : etoile hors du demi-espace de visee");
            }
            view.expected = *expected;
            pending_[context.frame] = view;
            out.screenshot = true;  // image finale (capture / masque de debug : pas de ciel)
        }
    }

    void on_capture(const render::CapturedFrame& image) override {
        const auto it = pending_.find(image.frame);
        if (it == pending_.end()) {
            return;
        }
        // Les dimensions de projection sont celles de l'image reellement rendue.
        measurements_.push_back(
            {it->second,
             stars_scenario::measure_centroid(image, it->second.expected, kSearchPx, kWindowPx)});
        width_ = image.width;
        height_ = image.height;
        // Une image de chaque serie, jointe aux CSV comme preuve visuelle.
        render::CapturedFrame& sample = it->second.off_axis ? sample_off_axis_ : sample_on_axis_;
        if (sample.rgba.empty()) {
            sample = image;
        }
    }

    void finish(const std::filesystem::path& out_dir) override {
        std::ofstream on_axis = open(out_dir / "stars.csv");
        on_axis << "star_id,x_px,y_px,aim_x,aim_y,aim_z\n";
        std::ofstream off_axis = open(out_dir / "stars-offaxis.csv");
        off_axis << "star_id,x_px,y_px,aim_x,aim_y,aim_z,expected_x_px,expected_y_px\n";
        for (const auto& [name, image] : {std::pair{"stars-view-onaxis.png", &sample_on_axis_},
                                          std::pair{"stars-view-offaxis.png", &sample_off_axis_}}) {
            if (!image->rgba.empty()) {
                render::write_png(out_dir / name, *image);
            }
        }
        std::size_t missing = 0;
        for (const Measurement& m : measurements_) {
            if (!m.measured) {
                ++missing;
            }
            const double nan = std::numeric_limits<double>::quiet_NaN();
            const double x = m.measured ? m.measured->x : nan;
            const double y = m.measured ? m.measured->y : nan;
            const std::uint32_t id = catalog_[selected_[m.view.star]].id;
            std::ofstream& file = m.view.off_axis ? off_axis : on_axis;
            file << std::format("{},{:.6f},{:.6f},{:.12f},{:.12f},{:.12f}", id, x, y, m.view.aim.x,
                                m.view.aim.y, m.view.aim.z);
            if (m.view.off_axis) {
                file << std::format(",{:.6f},{:.6f}", m.view.expected.x, m.view.expected.y);
            }
            file << '\n';
        }
        if (measurements_.size() != kViewCount || missing > 0) {
            throw std::runtime_error(
                "scenario stars : " + std::to_string(kViewCount - measurements_.size()) +
                " capture(s) manquante(s), " + std::to_string(missing) +
                " etoile(s) non detectee(s) (duree trop courte ?)");
        }
    }

    [[nodiscard]] nlohmann::json report() const override {
        double max_error = 0.0;
        for (const Measurement& m : measurements_) {
            if (m.measured) {
                max_error = std::max(max_error, std::hypot(m.measured->x - m.view.expected.x,
                                                           m.measured->y - m.view.expected.y));
            }
        }
        nlohmann::json ids = nlohmann::json::array();
        for (const std::size_t i : selected_) {
            ids.push_back(catalog_[i].id);
        }
        return {{"starIds", ids},
                {"catalogStars", catalog_.size()},
                {"views", measurements_.size()},
                {"framesPerView", kFramesPerView},
                {"imageWidth", width_},
                {"imageHeight", height_},
                {"cameraUpHint", {0.0, 0.0, 1.0}},
                {"maxErrorPxSelfCheck", max_error},
                {"offAxisStepDeg", kOffAxisStepDeg}};
    }

private:
    // Direction du catalogue (repere equatorial J2000, depuis le Soleil) de la k-ieme etoile.
    [[nodiscard]] glm::dvec3 direction_of(std::size_t k) const {
        return glm::normalize(catalog_[selected_[k]].position_m);
    }
    static std::ofstream open(const std::filesystem::path& path) {
        std::ofstream out(path, std::ios::binary | std::ios::trunc);
        if (!out) {
            throw std::runtime_error("impossible d'ecrire " + path.string());
        }
        return out;
    }

    // Resolution de la fenetre (spec F1) pour la projection attendue.
    static constexpr std::uint32_t kWidthPx = 1920;
    static constexpr std::uint32_t kHeightPx = 1080;

    std::vector<render::stars::CatalogStar> catalog_;
    std::vector<std::size_t> selected_;
    std::map<std::uint64_t, View> pending_;  // frame -> vue demandee
    std::vector<Measurement> measurements_;
    std::uint32_t width_ = 0;
    std::uint32_t height_ = 0;
    render::CapturedFrame sample_on_axis_;
    render::CapturedFrame sample_off_axis_;
};

}  // namespace

std::unique_ptr<ScenarioDriver> make_stars_driver(const Options& /*options*/) {
    return std::make_unique<StarsDriver>();
}

}  // namespace pandora::app
