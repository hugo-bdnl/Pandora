#include "force_kernel.hpp"

#include <array>
#include <cmath>

#include "force_kernel_simd.hpp"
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

// Accumulateur d'une cible : somme sequentielle (ordre des j).
struct Accumulator {
    double x;
    double y;
    double z;
};

// Ajoute la contribution des j de [j_begin, j_end) a la cible i (noyau per-target), dans l'ordre
// croissant des j.
void accumulate_targets(const ForceWorkspace& ws, const double* gm, std::size_t j_begin,
                        std::size_t j_end, double xi, double yi, double zi, Accumulator& acc) {
    const __m128d vxi = _mm_set1_pd(xi);
    const __m128d vyi = _mm_set1_pd(yi);
    const __m128d vzi = _mm_set1_pd(zi);
    std::size_t j = j_begin;
    for (; j + 1 < j_end; j += 2) {
        const simd::PairTerms t =
            simd::pair_terms(ws.x.data() + j, ws.y.data() + j, ws.z.data() + j, vxi, vyi, vzi);
        const __m128d fj = _mm_mul_pd(_mm_loadu_pd(gm + j), t.s);
        const __m128d fx = _mm_mul_pd(fj, t.dx);
        const __m128d fy = _mm_mul_pd(fj, t.dy);
        const __m128d fz = _mm_mul_pd(fj, t.dz);
        acc.x += simd::lane0(fx);
        acc.y += simd::lane0(fy);
        acc.z += simd::lane0(fz);
        acc.x += simd::lane1(fx);
        acc.y += simd::lane1(fy);
        acc.z += simd::lane1(fz);
    }
    for (; j < j_end; ++j) {
        const double dx = ws.x[j] - xi;
        const double dy = ws.y[j] - yi;
        const double dz = ws.z[j] - zi;
        const double r2 = dx * dx + dy * dy + dz * dz;
        const double s = 1.0 / (r2 * std::sqrt(r2));
        const double fj = gm[j] * s;
        acc.x += fj * dx;
        acc.y += fj * dy;
        acc.z += fj * dz;
    }
}

}  // namespace

void ForceWorkspace::resize(std::size_t n) {
    x.assign(n, 0.0);
    y.assign(n, 0.0);
    z.assign(n, 0.0);
    ax.assign(n, 0.0);
    ay.assign(n, 0.0);
    az.assign(n, 0.0);
}

void ForceWorkspace::load_positions(const double* position_m, std::size_t n) {
    for (std::size_t i = 0; i < n; ++i) {
        x[i] = position_m[3 * i];
        y[i] = position_m[3 * i + 1];
        z[i] = position_m[3 * i + 2];
    }
}

void compute_newton_accelerations(const double* position_m, const double* gm_m3_per_s2,
                                  std::size_t n, double* acc_out, ForceWorkspace& ws) {
    ws.load_positions(position_m, n);
    for (std::size_t i = 0; i < n; ++i) {
        ws.ax[i] = 0.0;
        ws.ay[i] = 0.0;
        ws.az[i] = 0.0;
    }
    for (std::size_t i = 0; i < n; ++i) {
        const double xi = ws.x[i];
        const double yi = ws.y[i];
        const double zi = ws.z[i];
        const double gi = gm_m3_per_s2[i];
        double ax = ws.ax[i];
        double ay = ws.ay[i];
        double az = ws.az[i];
        const __m128d vxi = _mm_set1_pd(xi);
        const __m128d vyi = _mm_set1_pd(yi);
        const __m128d vzi = _mm_set1_pd(zi);
        const __m128d vgi = _mm_set1_pd(gi);
        std::size_t j = i + 1;
        for (; j + 1 < n; j += 2) {
            const simd::PairTerms t =
                simd::pair_terms(ws.x.data() + j, ws.y.data() + j, ws.z.data() + j, vxi, vyi, vzi);
            const __m128d fj = _mm_mul_pd(_mm_loadu_pd(gm_m3_per_s2 + j), t.s);
            const __m128d fx = _mm_mul_pd(fj, t.dx);
            const __m128d fy = _mm_mul_pd(fj, t.dy);
            const __m128d fz = _mm_mul_pd(fj, t.dz);
            ax += simd::lane0(fx);
            ay += simd::lane0(fy);
            az += simd::lane0(fz);
            ax += simd::lane1(fx);
            ay += simd::lane1(fy);
            az += simd::lane1(fz);
            const __m128d fi = _mm_mul_pd(vgi, t.s);
            _mm_storeu_pd(ws.ax.data() + j,
                          _mm_sub_pd(_mm_loadu_pd(ws.ax.data() + j), _mm_mul_pd(fi, t.dx)));
            _mm_storeu_pd(ws.ay.data() + j,
                          _mm_sub_pd(_mm_loadu_pd(ws.ay.data() + j), _mm_mul_pd(fi, t.dy)));
            _mm_storeu_pd(ws.az.data() + j,
                          _mm_sub_pd(_mm_loadu_pd(ws.az.data() + j), _mm_mul_pd(fi, t.dz)));
        }
        for (; j < n; ++j) {
            const double dx = ws.x[j] - xi;
            const double dy = ws.y[j] - yi;
            const double dz = ws.z[j] - zi;
            const double r2 = dx * dx + dy * dy + dz * dz;
            const double s = 1.0 / (r2 * std::sqrt(r2));
            const double fj = gm_m3_per_s2[j] * s;
            ax += fj * dx;
            ay += fj * dy;
            az += fj * dz;
            const double fi = gi * s;
            ws.ax[j] = ws.ax[j] - fi * dx;
            ws.ay[j] = ws.ay[j] - fi * dy;
            ws.az[j] = ws.az[j] - fi * dz;
        }
        ws.ax[i] = ax;
        ws.ay[i] = ay;
        ws.az[i] = az;
    }
    for (std::size_t i = 0; i < n; ++i) {
        acc_out[3 * i] = ws.ax[i];
        acc_out[3 * i + 1] = ws.ay[i];
        acc_out[3 * i + 2] = ws.az[i];
    }
}

void newton_per_target_range(const ForceWorkspace& ws, const double* gm_m3_per_s2, std::size_t n,
                             std::size_t i_begin, std::size_t i_end, double* acc_out) {
    for (std::size_t i = i_begin; i < i_end; ++i) {
        Accumulator acc{0.0, 0.0, 0.0};
        accumulate_targets(ws, gm_m3_per_s2, 0, i, ws.x[i], ws.y[i], ws.z[i], acc);
        accumulate_targets(ws, gm_m3_per_s2, i + 1, n, ws.x[i], ws.y[i], ws.z[i], acc);
        acc_out[3 * i] = acc.x;
        acc_out[3 * i + 1] = acc.y;
        acc_out[3 * i + 2] = acc.z;
    }
}

void solar_post_newtonian_range(const double* position_m, const double* velocity_m_per_s,
                                const double* gm_m3_per_s2, std::size_t primary_index,
                                std::size_t i_begin, std::size_t i_end, double* da_out) {
    const std::size_t p3 = 3 * primary_index;
    const double gm_primary = gm_m3_per_s2[primary_index];
    const double px = position_m[p3];
    const double py = position_m[p3 + 1];
    const double pz = position_m[p3 + 2];
    const double pvx = velocity_m_per_s[p3];
    const double pvy = velocity_m_per_s[p3 + 1];
    const double pvz = velocity_m_per_s[p3 + 2];
    for (std::size_t i = i_begin; i < i_end; ++i) {
        if (i == primary_index) {
            continue;
        }
        const std::size_t i3 = 3 * i;
        const std::array<double, 3> da = solar_post_newtonian(
            position_m[i3] - px, position_m[i3 + 1] - py, position_m[i3 + 2] - pz,
            velocity_m_per_s[i3] - pvx, velocity_m_per_s[i3 + 1] - pvy,
            velocity_m_per_s[i3 + 2] - pvz, gm_primary);
        da_out[i3] = da[0];
        da_out[i3 + 1] = da[1];
        da_out[i3 + 2] = da[2];
    }
}

void accumulate_solar_post_newtonian(const double* da, const double* gm_m3_per_s2, std::size_t n,
                                     std::size_t primary_index, double* acc_in_out) {
    const std::size_t p3 = 3 * primary_index;
    const double gm_primary = gm_m3_per_s2[primary_index];
    double rax = 0.0;
    double ray = 0.0;
    double raz = 0.0;
    for (std::size_t i = 0; i < n; ++i) {
        if (i == primary_index) {
            continue;
        }
        const std::size_t i3 = 3 * i;
        acc_in_out[i3] = acc_in_out[i3] + da[i3];
        acc_in_out[i3 + 1] = acc_in_out[i3 + 1] + da[i3 + 1];
        acc_in_out[i3 + 2] = acc_in_out[i3 + 2] + da[i3 + 2];
        const double ratio = gm_m3_per_s2[i] / gm_primary;
        rax += ratio * da[i3];
        ray += ratio * da[i3 + 1];
        raz += ratio * da[i3 + 2];
    }
    acc_in_out[p3] = acc_in_out[p3] - rax;
    acc_in_out[p3 + 1] = acc_in_out[p3 + 1] - ray;
    acc_in_out[p3 + 2] = acc_in_out[p3 + 2] - raz;
}

void add_solar_post_newtonian(const double* position_m, const double* velocity_m_per_s,
                              const double* gm_m3_per_s2, std::size_t n, std::size_t primary_index,
                              double* acc_in_out) {
    std::vector<double> da(3 * n, 0.0);
    solar_post_newtonian_range(position_m, velocity_m_per_s, gm_m3_per_s2, primary_index, 0, n,
                               da.data());
    accumulate_solar_post_newtonian(da.data(), gm_m3_per_s2, n, primary_index, acc_in_out);
}

}  // namespace pandora::sim::forces
