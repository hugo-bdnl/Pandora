// Perspective aerienne (G3, M2) : la diffusion cumulee d'un voxel dont le rayon atteint le sol doit
// egaler l'integrale d'une marche unique du meme rayon (LUT sky-view), a 3 % pres, et rester
// constante au-dela du sol (pas de discontinuite). Ancien defaut : echantillons en (i + 0,3) / n
// avec dt = newT - t, soit 17,5 % de chaque tranche manquante. Rendu reel sur le GPU.
#include <algorithm>
#include <array>
#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <numbers>
#include <vector>

#include "../src/atmosphere/atmosphere_pass.hpp"
#include "../src/atmosphere/atmosphere_resources.hpp"
#include "../src/planet/planet_pass.hpp"
#include "gpu_harness.hpp"
#include "pandora/render/camera.hpp"

namespace {

using namespace pandora::render;
using atmosphere::AtmosphereResources;

constexpr double kEarthRadiusM = 6371008.4;
constexpr double kCameraAltitudeM = 1000.0;
constexpr double kAstronomicalUnitM = 149597870700.0;
constexpr std::uint32_t kSkyW = 192;
constexpr std::uint32_t kSkyH = 108;
constexpr std::uint32_t kApSize = 32;

// Miroir C++ de skyViewUv (atmosphere_common.glsl) : parametrisation de la LUT sky-view.
double unit_to_sub(double x, double res) {
    return (x * (res - 1.0) + 0.5) / res;
}

glm::dvec2 sky_view_uv(double a, double phi, double r_km) {
    const double rb = atmosphere::kBottomRadiusKm;
    const double beta =
        std::acos(std::clamp(std::sqrt(std::max(r_km * r_km - rb * rb, 0.0)) / r_km, 0.0, 1.0));
    const double ah = std::numbers::pi - beta;
    double v = 0.0;
    if (a < ah) {
        v = 0.5 * (1.0 - std::sqrt(std::max(1.0 - a / ah, 0.0)));
    } else {
        v = 0.5 + 0.5 * std::sqrt(std::clamp((a - ah) / std::max(beta, 1e-6), 0.0, 1.0));
    }
    const double u = std::sqrt(std::clamp(phi / std::numbers::pi, 0.0, 1.0));
    return {unit_to_sub(u, kSkyW), unit_to_sub(v, kSkyH)};
}

glm::dvec3 texel(const std::vector<std::uint16_t>& data, std::uint32_t w, std::uint32_t x,
                 std::uint32_t y, std::uint32_t z = 0, std::uint32_t h = 1) {
    const std::size_t i = ((static_cast<std::size_t>(z) * h + y) * w + x) * 4;
    return {test::half_to_float(data[i]), test::half_to_float(data[i + 1]),
            test::half_to_float(data[i + 2])};
}

// Echantillon bilineaire (bords clampes) de la LUT sky-view en coordonnees normalisees.
glm::dvec3 sample_sky(const std::vector<std::uint16_t>& data, const glm::dvec2& uv) {
    const double fx = std::clamp(uv.x * kSkyW - 0.5, 0.0, kSkyW - 1.0);
    const double fy = std::clamp(uv.y * kSkyH - 0.5, 0.0, kSkyH - 1.0);
    const auto x0 = static_cast<std::uint32_t>(fx);
    const auto y0 = static_cast<std::uint32_t>(fy);
    const std::uint32_t x1 = std::min(x0 + 1, kSkyW - 1);
    const std::uint32_t y1 = std::min(y0 + 1, kSkyH - 1);
    const double tx = fx - x0;
    const double ty = fy - y0;
    const glm::dvec3 a =
        glm::mix(texel(data, kSkyW, x0, y0, 0, kSkyH), texel(data, kSkyW, x1, y0, 0, kSkyH), tx);
    const glm::dvec3 b =
        glm::mix(texel(data, kSkyW, x0, y1, 0, kSkyH), texel(data, kSkyW, x1, y1, 0, kSkyH), tx);
    return glm::mix(a, b, ty);
}

struct AerialCapture {
    std::vector<std::uint16_t> sky;
    std::vector<std::uint16_t> ap;
    glm::mat4 view{1.0F};
    glm::mat4 proj{1.0F};
};

const glm::dvec3 kUp(0.0, 1.0, 0.0);
const glm::dvec3 kSunDir = glm::normalize(glm::dvec3(1.0, 1.0, 0.0));

// Camera a 1 km d'altitude, Soleil a 45 degres d'elevation (azimut +X), regard `forward` : calcule
// les LUT (sky-view, perspective aerienne) et les relit.
AerialCapture capture_aerial(test::GpuHarness& harness, atmosphere::AtmospherePass& atmosphere,
                             const AtmosphereResources& resources, const glm::dvec3& forward) {
    const glm::dvec3 up = kUp;
    const glm::dvec3 sun_dir = kSunDir;
    BodyState earth;
    earth.kind = BodyKind::Earth;
    earth.radius_m = kEarthRadiusM;
    BodyState sun;
    sun.kind = BodyKind::Sun;
    sun.radius_m = 6.957e8;
    sun.position = pandora::coords::from_meters(sun_dir * kAstronomicalUnitM);
    const std::vector<BodyState> bodies = {earth, sun};
    const CameraPose pose = look_at_pose(
        pandora::coords::from_meters(up * (kEarthRadiusM + kCameraAltitudeM)), forward, up);
    FrameContext frame = harness.frame();
    frame.camera = make_camera_data(pose, 1.0);
    frame.bodies = bodies;
    frame.sun_direction = glm::vec3(sun_dir);

    const vk::DeviceSize sky_bytes = static_cast<vk::DeviceSize>(kSkyW) * kSkyH * 8;
    const vk::DeviceSize ap_bytes = static_cast<vk::DeviceSize>(kApSize) * kApSize * kApSize * 8;
    gpu::MappedBuffer sky_buffer(harness.context().allocator, sky_bytes,
                                 vk::BufferUsageFlagBits::eTransferDst);
    gpu::MappedBuffer ap_buffer(harness.context().allocator, ap_bytes,
                                vk::BufferUsageFlagBits::eTransferDst);
    gpu::submit_and_wait(harness.context(), [&](vk::CommandBuffer cmd) {
        frame.cmd = cmd;
        harness.clear_targets(cmd);
        atmosphere.prepare(frame);
        atmosphere.record_lut(frame);
        gpu::memory_barrier(cmd, vk::PipelineStageFlagBits2::eComputeShader,
                            vk::AccessFlagBits2::eShaderWrite, vk::PipelineStageFlagBits2::eCopy,
                            vk::AccessFlagBits2::eTransferRead);
        const vk::ImageSubresourceLayers layers(vk::ImageAspectFlagBits::eColor, 0, 0, 1);
        cmd.copyImageToBuffer(
            resources.sky_view->image(), vk::ImageLayout::eGeneral, sky_buffer.buffer(),
            vk::BufferImageCopy(0, 0, 0, layers, {0, 0, 0}, vk::Extent3D(kSkyW, kSkyH, 1)));
        cmd.copyImageToBuffer(resources.aerial_scatter->image(), vk::ImageLayout::eGeneral,
                              ap_buffer.buffer(),
                              vk::BufferImageCopy(0, 0, 0, layers, {0, 0, 0},
                                                  vk::Extent3D(kApSize, kApSize, kApSize)));
    });
    AerialCapture out;
    out.sky.resize(sky_bytes / 2);
    out.ap.resize(ap_bytes / 2);
    std::memcpy(out.sky.data(), sky_buffer.data(), sky_bytes);
    std::memcpy(out.ap.data(), ap_buffer.data(), ap_bytes);
    out.view = frame.camera.view;
    out.proj = frame.camera.proj;
    return out;
}

}  // namespace

TEST_CASE("atmosphere: la perspective aerienne integre tout le rayon (voxel contre marche unique)",
          "[render][atmosphere][gpu]") {
    test::GpuHarness harness;
    atmosphere::AtmospherePass atmosphere(harness.context());
    const auto resources =
        harness.context().shared->get<AtmosphereResources>(atmosphere::kAtmosphereResourcesKey);
    REQUIRE(resources);

    // Camera a 1 km d'altitude, Soleil a 45 degres d'elevation (azimut +X), regard a 45 degres vers
    // le bas vers -Z : le rayon du voxel central touche le sol a ~1,4 km.
    const glm::dvec3 up = kUp;
    const glm::dvec3 sun_dir = kSunDir;
    const AerialCapture cap = capture_aerial(harness, atmosphere, *resources,
                                             glm::normalize(glm::dvec3(0.0, -1.0, -1.0)));
    const std::vector<std::uint16_t>& sky = cap.sky;
    const std::vector<std::uint16_t>& ap = cap.ap;
    // Direction monde du voxel central (meme formule que pixelRay).
    const glm::mat4 view = cap.view;
    const glm::mat4 proj = cap.proj;
    const double ndc = (16.5 / kApSize) * 2.0 - 1.0;
    const glm::dvec3 dv = glm::normalize(glm::dvec3(ndc / proj[0][0], ndc / proj[1][1], -1.0));
    const glm::dvec3 dir = glm::dvec3(glm::transpose(glm::mat3(view)) * glm::vec3(dv));
    const glm::dvec3 dh = dir - up * glm::dot(dir, up);
    const glm::dvec3 sh = sun_dir - up * glm::dot(sun_dir, up);
    const double phi =
        std::acos(std::clamp(glm::dot(glm::normalize(dh), glm::normalize(sh)), -1.0, 1.0));
    const double a = std::acos(std::clamp(glm::dot(dir, up), -1.0, 1.0));
    const double r_km = (kEarthRadiusM + kCameraAltitudeM) * 1.0e-3;
    REQUIRE(a > 2.2);  // le rayon descend bien vers le sol
    const glm::dvec3 reference = sample_sky(sky, sky_view_uv(a, phi, r_km));

    const glm::dvec3 last = texel(ap, kApSize, 16, 16, kApSize - 1, kApSize);
    const glm::dvec3 saturated = texel(ap, kApSize, 16, 16, 8, kApSize);
    REQUIRE(reference.x > 1.0e-4);
    for (int c = 0; c < 3; ++c) {
        INFO("canal " << c << " : voxel " << last[c] << ", marche unique " << reference[c]);
        CHECK(std::abs(last[c] / reference[c] - 1.0) <= 0.03);
        // Au-dela du sol, plus aucune contribution : la tranche 8 egale la derniere (continuite).
        CHECK(std::abs(saturated[c] / last[c] - 1.0) <= 0.01);
    }
    CHECK(harness.validation_errors() == 0);
}

namespace {

// Echantillon trilineaire (bords clampes) du volume de perspective aerienne, en coordonnees de
// voxel fractionnaires (x, y, k) ; canal c.
double sample_ap(const std::vector<std::uint16_t>& ap, double x, double y, double k, int c) {
    const double fx = std::clamp(x, 0.0, kApSize - 1.0);
    const double fy = std::clamp(y, 0.0, kApSize - 1.0);
    const double fk = std::clamp(k, 0.0, kApSize - 1.0);
    const auto x0 = static_cast<std::uint32_t>(fx);
    const auto y0 = static_cast<std::uint32_t>(fy);
    const auto k0 = static_cast<std::uint32_t>(fk);
    const std::uint32_t x1 = std::min(x0 + 1, kApSize - 1);
    const std::uint32_t y1 = std::min(y0 + 1, kApSize - 1);
    const std::uint32_t k1 = std::min(k0 + 1, kApSize - 1);
    const auto at = [&](std::uint32_t xx, std::uint32_t yy, std::uint32_t kk) {
        return texel(ap, kApSize, xx, yy, kk, kApSize)[c];
    };
    const double tx = fx - x0;
    const double ty = fy - y0;
    const double tk = fk - k0;
    const auto plane = [&](std::uint32_t kk) {
        return glm::mix(glm::mix(at(x0, y0, kk), at(x1, y0, kk), tx),
                        glm::mix(at(x0, y1, kk), at(x1, y1, kk), tx), ty);
    };
    return glm::mix(plane(k0), plane(k1), tk);
}

}  // namespace

TEST_CASE("atmosphere: perspective aerienne continue autour de l'horizon (pixel non aligne)",
          "[render][atmosphere][gpu]") {
    test::GpuHarness harness;
    atmosphere::AtmospherePass atmosphere(harness.context());
    const auto resources =
        harness.context().shared->get<AtmosphereResources>(atmosphere::kAtmosphereResourcesKey);
    REQUIRE(resources);
    // Regard 0,3 degre sous l'horizontale : l'horizon (depression 1,0 degre a 1 km) tombe entre
    // deux rangees de voxels, a cheval sur la frontiere sol / ciel.
    const double pitch = -0.3 * std::numbers::pi / 180.0;
    const AerialCapture cap = capture_aerial(harness, atmosphere, *resources,
                                             glm::dvec3(0.0, std::sin(pitch), -std::cos(pitch)));
    const double r_km = (kEarthRadiusM + kCameraAltitudeM) * 1.0e-3;
    std::array<double, kApSize> last_row{};
    for (const double y : {15.5, 15.75, 16.0, 16.25, 16.5, 16.75, 17.0, 17.5, 18.0}) {
        // Direction du pixel fractionnaire (x = 16.3, y) : meme formule que pixelRay.
        const double nx = ((16.3 + 0.5) / kApSize) * 2.0 - 1.0;
        const double ny = ((y + 0.5) / kApSize) * 2.0 - 1.0;
        const glm::dvec3 dv =
            glm::normalize(glm::dvec3(nx / cap.proj[0][0], ny / cap.proj[1][1], -1.0));
        const glm::dvec3 dir = glm::dvec3(glm::transpose(glm::mat3(cap.view)) * glm::vec3(dv));
        const glm::dvec3 dh = dir - kUp * glm::dot(dir, kUp);
        const glm::dvec3 sh = kSunDir - kUp * glm::dot(kSunDir, kUp);
        const double phi =
            std::acos(std::clamp(glm::dot(glm::normalize(dh), glm::normalize(sh)), -1.0, 1.0));
        const double a = std::acos(std::clamp(glm::dot(dir, kUp), -1.0, 1.0));
        const double sky_b = sample_sky(cap.sky, sky_view_uv(a, phi, r_km)).z * 1000.0;
        // Toutes les tranches (y compris celles au-dela du sol, bornees au point d'impact) : le
        // voile croit avec la distance, et la derniere tranche reste proche de la sky-view.
        double previous = 0.0;
        for (std::uint32_t k = 0; k < kApSize; ++k) {
            const double value = sample_ap(cap.ap, 16.3, y, k, 2) * 1000.0;
            CHECK(value >= previous - 1.0e-6);
            previous = value;
            if (last_row[k] > 0.0) {
                // Pas de 0,25 a 0,5 rangee : pas de saut de plus de 22 % (le gradient du ciel seul
                // atteint 16 %).
                CHECK(std::abs(value - last_row[k]) <= 0.22 * std::max(value, last_row[k]) + 0.05);
            }
            last_row[k] = value;
        }
        CHECK(std::abs(previous - sky_b) <= 0.20 * sky_b);
    }
    CHECK(harness.validation_errors() == 0);
}

namespace {

// Diffusion simple (Rayleigh + Mie de Cornette-Shanks), canal vert, E_soleil = 1, integree en f64
// par points milieux le long d'un rayon vertical descendant de `altitude_km` au sol, Soleil dans la
// direction `sun`. Independante de integrateSky : parametres de Hillaire 2020 recopies a part,
// transmittance de la vue et du Soleil integrees numeriquement (geometrie spherique). Borne basse
// de la luminance au nadir : ni diffusion multiple ni sol.
double single_scatter_green(double altitude_km, const glm::dvec3& sun) {
    constexpr double kRayleighG = 0.013558;
    constexpr double kMieScattering = 0.003996;
    constexpr double kMieExtinction = 0.004440;
    constexpr double kOzoneG = 0.001881;
    constexpr double kMieG = 0.8;
    const double rb = atmosphere::kBottomRadiusKm;
    const double rt = rb + atmosphere::kThicknessKm;
    const auto extinction = [&](double h) {
        const double ozone =
            std::clamp(h < 25.0 ? h / 15.0 - 2.0 / 3.0 : -h / 15.0 + 8.0 / 3.0, 0.0, 1.0);
        return kRayleighG * std::exp(-h / 8.0) + kMieExtinction * std::exp(-h / 1.2) +
               kOzoneG * ozone;
    };
    const double cosine = -sun.y;  // dot(direction du rayon (0, -1, 0), Soleil)
    const double rayleigh_phase = 3.0 / (16.0 * std::numbers::pi) * (1.0 + cosine * cosine);
    const double k = 3.0 / (8.0 * std::numbers::pi) * (1.0 - kMieG * kMieG) / (2.0 + kMieG * kMieG);
    const double mie_phase =
        k * (1.0 + cosine * cosine) / std::pow(1.0 + kMieG * kMieG - 2.0 * kMieG * cosine, 1.5);
    constexpr int kSteps = 4000;
    const double dt = altitude_km / kSteps;
    double view_depth = 0.0;
    double result = 0.0;
    for (int i = 0; i < kSteps; ++i) {
        const double h = altitude_km - (i + 0.5) * dt;
        view_depth += 0.5 * extinction(h) * dt;  // moitie du pas jusqu'au point milieu
        // Transmittance du point vers le Soleil : sortie de la sphere du sommet.
        const glm::dvec3 p(0.0, rb + h, 0.0);
        const double b = glm::dot(p, sun);
        const double exit = -b + std::sqrt(std::max(b * b - glm::dot(p, p) + rt * rt, 0.0));
        constexpr int kSunSteps = 400;
        double sun_depth = 0.0;
        for (int j = 0; j < kSunSteps; ++j) {
            const glm::dvec3 q = p + sun * ((j + 0.5) * exit / kSunSteps);
            sun_depth += extinction(glm::length(q) - rb) * exit / kSunSteps;
        }
        const double scatter = kRayleighG * std::exp(-h / 8.0) * rayleigh_phase +
                               kMieScattering * std::exp(-h / 1.2) * mie_phase;
        result += std::exp(-view_depth - sun_depth) * scatter * dt;
        view_depth += 0.5 * extinction(h) * dt;
    }
    return result;
}

}  // namespace

// Sol vu au nadir depuis 40 a 44 km (G3, piege de la bascule d'horizon) : les tranches de
// perspective aerienne s'arretent au sol, la composition interpole donc jusqu'au sol et non jusqu'a
// la tranche suivante. Sans cela, la luminance au sol saute (dent de scie de periode ~4 km, facteur
// ~5) quand la distance d'une tranche traverse l'altitude. Rendu complet (planete + composition).
TEST_CASE("atmosphere: le sol au nadir est continu entre 40 et 44 km d'altitude",
          "[render][atmosphere][gpu]") {
    test::GpuHarness harness;
    atmosphere::AtmospherePass atmosphere(harness.context());
    planet::PlanetPass planets(harness.context());
    constexpr vk::DeviceSize kBytes = static_cast<vk::DeviceSize>(test::kSize) * test::kSize * 8;
    gpu::MappedBuffer readback(harness.context().allocator, kBytes,
                               vk::BufferUsageFlagBits::eTransferDst);
    BodyState earth;
    earth.kind = BodyKind::Earth;
    earth.radius_m = kEarthRadiusM;
    BodyState sun;
    sun.kind = BodyKind::Sun;
    sun.radius_m = 6.957e8;
    sun.position = pandora::coords::from_meters(kSunDir * kAstronomicalUnitM);
    const std::vector<BodyState> bodies = {earth, sun};

    std::vector<double> luminance;
    for (double altitude_km = 40.0; altitude_km <= 44.0001; altitude_km += 0.125) {
        const CameraPose pose =
            look_at_pose(pandora::coords::from_meters(kUp * (kEarthRadiusM + altitude_km * 1.0e3)),
                         glm::dvec3(0.0, -1.0, 0.0), glm::dvec3(0.0, 0.0, 1.0));
        FrameContext frame = harness.frame();
        frame.camera = make_camera_data(pose, 1.0);
        frame.bodies = bodies;
        frame.sun_direction = glm::vec3(kSunDir);
        gpu::submit_and_wait(harness.context(), [&](vk::CommandBuffer cmd) {
            frame.cmd = cmd;
            atmosphere.prepare(frame);
            planets.prepare(frame);
            atmosphere.record_lut(frame);
            harness.clear_targets(cmd);
            planets.record(frame);
            atmosphere.record(frame);
            harness.copy_hdr(cmd, readback.buffer());
        });
        std::vector<std::uint16_t> texels(kBytes / 2);
        std::memcpy(texels.data(), readback.data(), kBytes);
        // Moyenne du carre central de 16 x 16 pixels (canal vert).
        double sum = 0.0;
        for (std::uint32_t y = 248; y < 264; ++y) {
            for (std::uint32_t x = 248; x < 264; ++x) {
                sum += test::half_to_float(
                    texels[(static_cast<std::size_t>(y) * test::kSize + x) * 4 + 1]);
            }
        }
        luminance.push_back(sum / 256.0);
    }
    REQUIRE(luminance.size() > 2);
    // Borne basse absolue a 42 km (indice 16) : la diffusion simple calculee a part, fois
    // SUN_ILLUMINANCE (pi), sans sol ni diffusion multiple, ne peut pas depasser la luminance.
    const double single = single_scatter_green(42.0, kSunDir) * std::numbers::pi;
    INFO("diffusion simple x pi = " << single << ", luminance a 42 km = " << luminance[16]);
    CHECK(luminance[16] >= 0.97 * single);
    CHECK(luminance[16] <= 3.0 * single);
    for (std::size_t i = 1; i < luminance.size(); ++i) {
        INFO("pas " << i);
        CHECK(luminance[i] > 0.0);
        CHECK(std::abs(luminance[i] / luminance[i - 1] - 1.0) <= 0.03);
    }
    CHECK(harness.validation_errors() == 0);
}
