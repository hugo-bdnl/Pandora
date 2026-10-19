// Flux des corps de petite taille apparente (G3) : la somme des pixels HDR (luminance) egale le
// flux de reference ABSOLU, ne depend ni de la position sous le pixel ni de la phase, et reste
// continue aux seuils (elargissement a 1,5 px, passage disque -> resolu a 6 px). Unites de la scene
// : E / pi = 1, donc le flux d'un disque de rayon apparent r (px) vaut
//   Lambert : A (2/3) Phi_L(alpha) pi r^2 ;  Lune : A Phi_LS(alpha) pi r^2 ;
//   Soleil : (1 / theta^2) pi r^2 (luminance moyenne du disque E / (pi theta^2), theta = rayon
//   angulaire de reference). Rendu reel sur le GPU (device sans fenetre), passe des planetes seule.
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <numbers>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "../src/atmosphere/atmosphere_pass.hpp"
#include "../src/planet/phase.hpp"
#include "../src/planet/planet_pass.hpp"
#include "../src/planet/texture.hpp"
#include "gpu_harness.hpp"
#include "pandora/render/camera.hpp"

namespace {

using namespace pandora::render;

constexpr double kRadiusM = 1.0e6;
constexpr double kSunRadiusM = 6.957e8;
constexpr double kSunReferenceAngularRadius = 0.004650;  // planet.frag : SUN_ANGULAR_RADIUS
constexpr double kAstronomicalUnitM = 149597870700.0;
constexpr float kAlbedo = 0.5F;
constexpr double kMoonGeometricAlbedo = 0.12;  // planet_pass.cpp : kMoonTargetAlbedo
constexpr double kPerBodyTolerance = 0.10;
constexpr double kMeanTolerance = 0.03;
constexpr int kOffsetGrid = 8;

double luminance(const std::uint16_t* rgba) {
    return 0.2126 * test::half_to_float(rgba[0]) + 0.7152 * test::half_to_float(rgba[1]) +
           0.0722 * test::half_to_float(rgba[2]);
}

class FluxBench {
public:
    FluxBench()
        : readback_(harness_.context().allocator, kBytes, vk::BufferUsageFlagBits::eTransferDst) {
        atmosphere_ = std::make_unique<atmosphere::AtmospherePass>(harness_.context());
        planets_ = std::make_unique<planet::PlanetPass>(harness_.context());
        earth_mean_luminance_ =
            planet::load_texture(
                harness_.context(),
                harness_.context().shared_dir + "/assets/textures/earth_day_4k.png", true)
                .mean_luminance;
    }

    // Flux de reference absolu (unites de la scene) d'un disque de rayon apparent `r` px.
    [[nodiscard]] double expected(BodyKind kind, double alpha, double r) const {
        const double area = std::numbers::pi * r * r;
        switch (kind) {
            case BodyKind::Sun:
                return area / (kSunReferenceAngularRadius * kSunReferenceAngularRadius);
            case BodyKind::Moon:
                return kMoonGeometricAlbedo * planet::lommel_seeliger_phase(alpha) * area;
            case BodyKind::Earth:
                return earth_mean_luminance_ * (2.0 / 3.0) * planet::lambert_phase(alpha) * area;
            case BodyKind::Other:
                break;
        }
        return kAlbedo * (2.0 / 3.0) * planet::lambert_phase(alpha) * area;
    }

    // Somme de la luminance de l'image HDR pour un corps de type `kind` vu avec la phase `alpha`,
    // le rayon apparent `radius_px` et le decalage sous-pixel (dx, dy) en pixels.
    // `second` : (fraction de la distance, albedo) d'un deuxieme corps de meme rayon sur la meme
    // ligne de visee (m4 : les disques elargis s'additionnent, ils ne s'occultent pas).
    double lum_sum(BodyKind kind, double alpha, double dx, double dy, double radius_px,
                   const std::optional<std::pair<double, float>>& second = std::nullopt) {
        const double px_per_rad = 0.5 * test::kSize / std::tan(kVerticalFovRad * 0.5);
        BodyState body;
        body.kind = kind;
        body.radius_m = kind == BodyKind::Sun ? kSunRadiusM : kRadiusM;
        body.albedo = kAlbedo;
        const double distance = body.radius_m / std::tan(radius_px / px_per_rad);
        std::vector<BodyState> bodies = {body};
        if (kind != BodyKind::Sun) {
            BodyState sun;
            sun.kind = BodyKind::Sun;
            sun.radius_m = kSunRadiusM;
            sun.position = pandora::coords::from_meters(
                kAstronomicalUnitM * glm::dvec3(std::sin(alpha), 0.0, std::cos(alpha)));
            bodies.push_back(sun);
        }
        if (second) {
            BodyState other = body;
            other.kind = BodyKind::Other;
            other.albedo = second->second;
            other.position = pandora::coords::from_meters({0.0, 0.0, distance * second->first});
            bodies.push_back(other);
        }

        const glm::dvec3 forward =
            glm::normalize(glm::dvec3(dx / px_per_rad, -dy / px_per_rad, -1.0));
        const CameraPose pose =
            look_at_pose(pandora::coords::from_meters({0.0, 0.0, distance}), forward, {0, 1, 0});
        FrameContext frame = harness_.frame();
        frame.camera = make_camera_data(pose, 1.0);
        frame.bodies = bodies;
        frame.sun_direction = glm::vec3(std::sin(alpha), 0.0F, std::cos(alpha));

        gpu::submit_and_wait(harness_.context(), [&](vk::CommandBuffer cmd) {
            frame.cmd = cmd;
            harness_.clear_targets(cmd);
            planets_->prepare(frame);
            planets_->record(frame);
            harness_.copy_hdr(cmd, readback_.buffer());
        });
        std::vector<std::uint16_t> texels(kBytes / 2);
        std::memcpy(texels.data(), readback_.data(), kBytes);
        double sum = 0.0;
        for (std::size_t i = 0; i < texels.size(); i += 4) {
            sum += luminance(&texels[i]);
        }
        return sum;
    }

    // Verifie le flux de `kind` sur une grille kOffsetGrid x kOffsetGrid de decalages sous-pixel :
    // chaque rapport mesure / attendu dans +/- 10 %, leur moyenne dans +/- 3 %.
    void check_flux(BodyKind kind, double alpha_deg, double radius_px, bool check_mean = true) {
        const double alpha = alpha_deg * std::numbers::pi / 180.0;
        const double reference = expected(kind, alpha, radius_px);
        double total = 0.0;
        for (int i = 0; i < kOffsetGrid; ++i) {
            for (int j = 0; j < kOffsetGrid; ++j) {
                const double dx = (i + 0.5) / kOffsetGrid - 0.5;
                const double dy = (j + 0.5) / kOffsetGrid - 0.5;
                const double ratio = lum_sum(kind, alpha, dx, dy, radius_px) / reference;
                total += ratio;
                INFO("materiau " << static_cast<int>(kind) << ", r = " << radius_px
                                 << " px, alpha = " << alpha_deg << " deg, decalage (" << dx << ", "
                                 << dy << ")");
                CHECK(std::abs(ratio - 1.0) <= kPerBodyTolerance);
            }
        }
        const double mean = total / (kOffsetGrid * kOffsetGrid);
        INFO("materiau " << static_cast<int>(kind) << ", r = " << radius_px
                         << " px, alpha = " << alpha_deg << " deg : rapport moyen " << mean);
        if (check_mean) {
            CHECK(std::abs(mean - 1.0) <= kMeanTolerance);
        }
    }

    // Canal vert moyen (carre central 8 x 8) de la Terre vue au nadir depuis 400 km (ocean), Soleil
    // a `zenith_deg` du zenith, LUT d'atmosphere calculees mais sans composition de l'atmosphere.
    double earth_nadir_green(double zenith_deg) {
        const double theta = zenith_deg * std::numbers::pi / 180.0;
        const glm::dvec3 to_sun(std::sin(theta), std::cos(theta), 0.0);
        BodyState earth;
        earth.kind = BodyKind::Earth;
        earth.radius_m = 6371008.4;
        BodyState sun;
        sun.kind = BodyKind::Sun;
        sun.radius_m = kSunRadiusM;
        sun.position = pandora::coords::from_meters(kAstronomicalUnitM * to_sun);
        const CameraPose pose =
            look_at_pose(pandora::coords::from_meters({0.0, earth.radius_m + 4.0e5, 0.0}),
                         {0.0, -1.0, 0.0}, {0.0, 0.0, 1.0});
        FrameContext frame = harness_.frame();
        frame.camera = make_camera_data(pose, 1.0);
        const std::vector<BodyState> bodies = {earth, sun};
        frame.bodies = bodies;
        frame.sun_direction = glm::vec3(to_sun);
        gpu::submit_and_wait(harness_.context(), [&](vk::CommandBuffer cmd) {
            frame.cmd = cmd;
            atmosphere_->prepare(frame);
            planets_->prepare(frame);
            atmosphere_->record_lut(frame);
            harness_.clear_targets(cmd);
            planets_->record(frame);
            harness_.copy_hdr(cmd, readback_.buffer());
        });
        std::vector<std::uint16_t> texels(kBytes / 2);
        std::memcpy(texels.data(), readback_.data(), kBytes);
        double sum = 0.0;
        for (std::uint32_t y = 252; y < 260; ++y) {
            for (std::uint32_t x = 252; x < 260; ++x) {
                sum += test::half_to_float(
                    texels[(static_cast<std::size_t>(y) * test::kSize + x) * 4 + 1]);
            }
        }
        return sum / 64.0;
    }

    [[nodiscard]] std::uint64_t validation_errors() const { return harness_.validation_errors(); }

private:
    static constexpr vk::DeviceSize kBytes =
        static_cast<vk::DeviceSize>(test::kSize) * test::kSize * 8;
    test::GpuHarness harness_;
    gpu::MappedBuffer readback_;
    std::unique_ptr<atmosphere::AtmospherePass> atmosphere_;
    std::unique_ptr<planet::PlanetPass> planets_;
    double earth_mean_luminance_ = 0.0;
};

}  // namespace

TEST_CASE(
    "planetes: le flux absolu d'un corps sub-pixel est constant (+/- 10 %, moyenne +/- 3 %) selon "
    "la position sous le pixel et la phase",
    "[render][planet][gpu]") {
    FluxBench bench;
    for (const BodyKind kind : {BodyKind::Other, BodyKind::Earth, BodyKind::Moon}) {
        for (const double alpha_deg : {0.0, 60.0, 120.0}) {
            bench.check_flux(kind, alpha_deg, 0.2);
        }
    }
    bench.check_flux(BodyKind::Sun, 0.0, 0.2);
    CHECK(bench.validation_errors() == 0);
}

TEST_CASE("planetes: deux disques elargis superposes s'additionnent (pas d'occultation)",
          "[render][planet][gpu]") {
    FluxBench bench;
    const double alpha = 60.0 * std::numbers::pi / 180.0;
    const double r = 0.2;
    const double fraction = 0.10;  // le deuxieme corps est 10 % plus proche
    const float second_albedo = 0.25F;
    const double r2 = r / (1.0 - fraction);
    const double expected = (2.0 / 3.0) * planet::lambert_phase(alpha) * std::numbers::pi *
                            (kAlbedo * r * r + second_albedo * r2 * r2);
    const double ratio = bench.lum_sum(BodyKind::Other, alpha, 0.0, 0.0, r,
                                       std::make_pair(fraction, second_albedo)) /
                         expected;
    INFO("rapport mesure / attendu " << ratio);
    CHECK(std::abs(ratio - 1.0) <= 0.10);
    CHECK(bench.validation_errors() == 0);
}

TEST_CASE(
    "planetes: le flux absolu est continu a travers les seuils (disque elargi -> disque -> resolu)",
    "[render][planet][gpu]") {
    FluxBench bench;
    // Sous et au-dessus de 1,5 px, puis 2, 3, 4, 5,9 (disque) et 6,1, 7, 8 (resolu).
    for (const double r : {1.45, 1.55, 2.0, 3.0, 4.0, 5.9, 6.1, 7.0, 8.0}) {
        for (const double alpha_deg : {0.0, 90.0}) {
            bench.check_flux(BodyKind::Other, alpha_deg, r);
        }
    }
    // Materiaux texture : disque (couleur moyenne exacte) ; au-dela le disque resolu montre une
    // moitie de globe, seul l'ecart par corps (10 %) est verifie.
    for (const BodyKind kind : {BodyKind::Earth, BodyKind::Moon}) {
        for (const double r : {1.55, 3.0, 5.9}) {
            bench.check_flux(kind, 90.0, r);
        }
    }
    for (const double r : {1.55, 3.0, 5.9}) {
        bench.check_flux(BodyKind::Sun, 0.0, r);
    }
    CHECK(bench.validation_errors() == 0);
}

TEST_CASE("planetes: la Lune pleine de face, rayon 8 px, rend 0,12 E/pi (albedo geometrique)",
          "[render][planet][gpu]") {
    FluxBench bench;
    constexpr double kR = 8.0;
    const double area = std::numbers::pi * kR * kR;
    // Moyenne de la luminance des pixels de la Lune pleine (E/pi = 1) : 0,12 a la variabilite
    // d'albedo de l'hemisphere visible pres (+/- 25 %).
    const double mean = bench.lum_sum(BodyKind::Moon, 0.0, 0.0, 0.0, kR) / area;
    INFO("luminance moyenne " << mean);
    CHECK(std::abs(mean / kMoonGeometricAlbedo - 1.0) <= 0.25);
    CHECK(bench.validation_errors() == 0);
}

TEST_CASE("planetes: l'albedo de l'ocean au nadir est decode une seule fois (sRGB)",
          "[render][planet][gpu]") {
    FluxBench bench;
    // Albedo de l'ocean au nadir (texture decodee sRGB -> lineaire, une seule fois) : 0,0423. Un
    // double decodage donnerait 0,0033 (x 0,08). Soleil a 60 degres du zenith : eclairement direct
    // cos(60) x transmittance du Soleil (mesure 0,85, fourchette 0,75 a 0,95).
    constexpr double kOceanAlbedo = 0.0423;
    const double green = bench.earth_nadir_green(60.0);
    INFO("canal vert mesure " << green);
    CHECK(green >= kOceanAlbedo * 0.5 * 0.75);
    CHECK(green <= kOceanAlbedo * 0.5 * 0.95);
    CHECK(bench.validation_errors() == 0);
}
