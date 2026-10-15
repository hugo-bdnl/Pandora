#include "force_kernel.hpp"

#include <array>
#include <cmath>

#include "pandora/sim/constants.hpp"

namespace pandora::sim::forces {

namespace {

constexpr double kInvC2S2PerM2 = 1.0 / (kSpeedOfLightMPerS * kSpeedOfLightMPerS);

// 1PN pour un corps de position et vitesse heliocentriques (r, v), GM du primaire donne.
std::array<double, 3> solar_post_newtonian(double rx, double ry, double rz, double vx, double vy,
                                           double vz, double gm_primary_m3_per_s2) {
    const double r2 = rx * rx + ry * ry + rz * rz;
    const double r = std::sqrt(r2);
    const double v2 = vx * vx + vy * vy + vz * vz;
    const double rv = rx * vx + ry * vy + rz * vz;
    const double k = (gm_primary_m3_per_s2 * kInvC2S2PerM2) / (r2 * r);
    const double radial = (kPnCoeffMuOverR * gm_primary_m3_per_s2) / r - kPnCoeffV2 * v2;
    return {k * (radial * rx + kPnCoeffRdotV * rv * vx),
            k * (radial * ry + kPnCoeffRdotV * rv * vy),
            k * (radial * rz + kPnCoeffRdotV * rv * vz)};
}

}  // namespace

void compute_newton_accelerations(const double* position_m, const double* gm_m3_per_s2,
                                  std::size_t n, double* acc_out) {
    for (std::size_t i = 0; i < 3 * n; ++i) {
        acc_out[i] = 0.0;
    }
    for (std::size_t i = 0; i < n; ++i) {
        const std::size_t i3 = 3 * i;
        const double xi = position_m[i3];
        const double yi = position_m[i3 + 1];
        const double zi = position_m[i3 + 2];
        const double gi = gm_m3_per_s2[i];
        double ax = acc_out[i3];
        double ay = acc_out[i3 + 1];
        double az = acc_out[i3 + 2];
        for (std::size_t j = i + 1; j < n; ++j) {
            const std::size_t j3 = 3 * j;
            const double dx = position_m[j3] - xi;
            const double dy = position_m[j3 + 1] - yi;
            const double dz = position_m[j3 + 2] - zi;
            const double r2 = dx * dx + dy * dy + dz * dz;
            const double s = 1.0 / (r2 * std::sqrt(r2));
            const double fj = gm_m3_per_s2[j] * s;
            ax += fj * dx;
            ay += fj * dy;
            az += fj * dz;
            const double fi = gi * s;
            acc_out[j3] = acc_out[j3] - fi * dx;
            acc_out[j3 + 1] = acc_out[j3 + 1] - fi * dy;
            acc_out[j3 + 2] = acc_out[j3 + 2] - fi * dz;
        }
        acc_out[i3] = ax;
        acc_out[i3 + 1] = ay;
        acc_out[i3 + 2] = az;
    }
}

void add_solar_post_newtonian(const double* position_m, const double* velocity_m_per_s,
                              const double* gm_m3_per_s2, std::size_t n, std::size_t primary_index,
                              double* acc_in_out) {
    const std::size_t p3 = 3 * primary_index;
    const double gm_primary = gm_m3_per_s2[primary_index];
    const double px = position_m[p3];
    const double py = position_m[p3 + 1];
    const double pz = position_m[p3 + 2];
    const double pvx = velocity_m_per_s[p3];
    const double pvy = velocity_m_per_s[p3 + 1];
    const double pvz = velocity_m_per_s[p3 + 2];
    double rax = 0.0;
    double ray = 0.0;
    double raz = 0.0;
    for (std::size_t i = 0; i < n; ++i) {
        if (i == primary_index) {
            continue;
        }
        const std::size_t i3 = 3 * i;
        const std::array<double, 3> da = solar_post_newtonian(
            position_m[i3] - px, position_m[i3 + 1] - py, position_m[i3 + 2] - pz,
            velocity_m_per_s[i3] - pvx, velocity_m_per_s[i3 + 1] - pvy,
            velocity_m_per_s[i3 + 2] - pvz, gm_primary);
        acc_in_out[i3] = acc_in_out[i3] + da[0];
        acc_in_out[i3 + 1] = acc_in_out[i3 + 1] + da[1];
        acc_in_out[i3 + 2] = acc_in_out[i3 + 2] + da[2];
        const double ratio = gm_m3_per_s2[i] / gm_primary;
        rax += ratio * da[0];
        ray += ratio * da[1];
        raz += ratio * da[2];
    }
    acc_in_out[p3] = acc_in_out[p3] - rax;
    acc_in_out[p3 + 1] = acc_in_out[p3 + 1] - ray;
    acc_in_out[p3 + 2] = acc_in_out[p3 + 2] - raz;
}

}  // namespace pandora::sim::forces
