#include "sphere_bounds.hpp"

#include <algorithm>
#include <cmath>
#include <numbers>

namespace pandora::render {

namespace {
constexpr int kSilhouettePoints = 48;
constexpr double kBehindEpsilon = 1.0e-9;
}  // namespace

std::optional<vk::Rect2D> sphere_scissor(const glm::mat4& view, const glm::mat4& proj,
                                         const glm::dvec3& center_rel, double radius,
                                         vk::Extent2D extent) {
    const vk::Rect2D full({0, 0}, extent);
    const double distance = glm::length(center_rel);
    if (!(radius > 0.0)) {
        return std::nullopt;
    }
    if (!(distance > radius * 1.000001)) {
        return full;
    }
    const glm::dvec3 axis = glm::dmat3(view) * (center_rel / distance);
    const double alpha = std::asin(std::min(radius / distance, 1.0));
    const glm::dvec3 helper = std::abs(axis.y) < 0.9 ? glm::dvec3(0, 1, 0) : glm::dvec3(1, 0, 0);
    const glm::dvec3 e1 = glm::normalize(glm::cross(axis, helper));
    const glm::dvec3 e2 = glm::cross(axis, e1);
    const double p00 = proj[0][0];
    const double p11 = proj[1][1];
    double min_x = 1.0e300;
    double max_x = -1.0e300;
    double min_y = 1.0e300;
    double max_y = -1.0e300;
    for (int k = 0; k < kSilhouettePoints; ++k) {
        const double phi = 2.0 * std::numbers::pi * k / kSilhouettePoints;
        const glm::dvec3 dir =
            std::cos(alpha) * axis + std::sin(alpha) * (std::cos(phi) * e1 + std::sin(phi) * e2);
        if (dir.z >= -kBehindEpsilon) {
            return full;  // le cone atteint le plan de la camera
        }
        const double x = dir.x / -dir.z * p00;
        const double y = dir.y / -dir.z * p11;
        min_x = std::min(min_x, x);
        max_x = std::max(max_x, x);
        min_y = std::min(min_y, y);
        max_y = std::max(max_y, y);
    }
    const double w = extent.width;
    const double h = extent.height;
    const auto to_px_x = [&](double ndc) { return (ndc * 0.5 + 0.5) * w; };
    const auto to_px_y = [&](double ndc) { return (ndc * 0.5 + 0.5) * h; };
    double x0 = std::min(to_px_x(min_x), to_px_x(max_x));
    double x1 = std::max(to_px_x(min_x), to_px_x(max_x));
    double y0 = std::min(to_px_y(min_y), to_px_y(max_y));
    double y1 = std::max(to_px_y(min_y), to_px_y(max_y));
    // Le polygone est inscrit dans l'ellipse de silhouette : marge proportionnelle + 3 px.
    const double pad = 0.02 * std::max(x1 - x0, y1 - y0) + 3.0;
    x0 = std::max(x0 - pad, 0.0);
    y0 = std::max(y0 - pad, 0.0);
    x1 = std::min(x1 + pad, w);
    y1 = std::min(y1 + pad, h);
    if (x1 <= x0 || y1 <= y0) {
        return std::nullopt;
    }
    const auto ox = static_cast<std::int32_t>(std::floor(x0));
    const auto oy = static_cast<std::int32_t>(std::floor(y0));
    return vk::Rect2D({ox, oy}, {static_cast<std::uint32_t>(std::ceil(x1) - ox),
                                 static_cast<std::uint32_t>(std::ceil(y1) - oy)});
}

}  // namespace pandora::render
