#include "pandora/app/orientation.hpp"

#include <array>
#include <cmath>
#include <numbers>
#include <string>
#include <utility>

namespace pandora::app {

namespace {

constexpr double kDegToRad = std::numbers::pi / 180.0;
constexpr double kSecondsPerDay = 86400.0;

struct Entry {
    std::string_view id;
    RotationElements elements;
};

// pck00011.tpc : BODYnnn_POLE_RA, _POLE_DEC, _PM (termes constants et en jours uniquement).
constexpr std::array<Entry, 11> kTable = {{
    {"sun", {286.13, 63.87, 84.176, 14.1844}},
    {"mercury", {281.0103, 61.4155, 329.5988, 6.1385108}},
    {"venus", {272.76, 67.16, 160.2, -1.4813688}},
    {"earth", {0.0, 90.0, 190.147, 360.9856235}},
    {"moon", {269.9949, 66.5392, 38.3213, 13.17635815}},
    {"mars", {317.269202, 54.432516, 176.049863, 350.891982443297}},
    {"jupiter", {268.056595, 64.495303, 284.95, 870.536}},
    {"saturn", {40.589, 83.537, 38.9, 810.7939024}},
    {"uranus", {257.311, -15.175, 203.81, -501.1600928}},
    {"neptune", {299.36, 43.46, 249.978, 541.1397757}},
    {"pluto", {132.993, -6.163, 302.695, 56.3625225}},
}};

glm::dquat axis_angle(const glm::dvec3& axis, double angle_rad) {
    return glm::angleAxis(angle_rad, axis);
}

}  // namespace

std::optional<RotationElements> rotation_elements(std::string_view body_id) {
    for (const Entry& entry : kTable) {
        if (entry.id == body_id) {
            return entry.elements;
        }
    }
    return std::nullopt;
}

double prime_meridian_rad(const RotationElements& elements, double t_tdb_s) {
    const double days = t_tdb_s / kSecondsPerDay;
    double w_deg = std::fmod(elements.w0_deg + elements.w_rate_deg_per_day * days, 360.0);
    if (w_deg < 0.0) {
        w_deg += 360.0;
    }
    return w_deg * kDegToRad;
}

glm::dquat body_to_icrf(const RotationElements& elements, double t_tdb_s) {
    const glm::dvec3 x_axis(1.0, 0.0, 0.0);
    const glm::dvec3 z_axis(0.0, 0.0, 1.0);
    return axis_angle(z_axis, (elements.pole_ra_deg + 90.0) * kDegToRad) *
           axis_angle(x_axis, (90.0 - elements.pole_dec_deg) * kDegToRad) *
           axis_angle(z_axis, prime_meridian_rad(elements, t_tdb_s));
}

glm::dquat body_orientation(std::string_view body_id, double t_tdb_s) {
    const std::optional<RotationElements> elements = rotation_elements(body_id);
    return elements ? body_to_icrf(*elements, t_tdb_s) : glm::dquat(1.0, 0.0, 0.0, 0.0);
}

}  // namespace pandora::app
