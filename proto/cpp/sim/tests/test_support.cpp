#include "test_support.hpp"

#include <cmath>
#include <fstream>
#include <stdexcept>

#include "det_math/det_math.hpp"
#include "pandora/sim/constants.hpp"

namespace pandora::sim::testing {

std::string shared_path(const std::string& relative) {
    return std::string(PANDORA_SHARED_DIR) + "/" + relative;
}

nlohmann::json read_json_file(const std::string& path) {
    std::ifstream f(path, std::ios::binary);
    if (!f) {
        throw std::runtime_error("fichier illisible : " + path);
    }
    return nlohmann::json::parse(f);
}

Ias15Config config_for(const Scene& scene, bool pn, double eps) {
    Ias15Config c{};
    c.eps = eps;
    c.pn = pn;
    c.kernel = Kernel::Pairwise;
    c.threads = 1;
    c.primary_index = scene.primary_index;
    return c;
}

double energy_gm(const State& s) {
    double e = 0.0;
    const std::size_t n = s.gm_m3_per_s2.size();
    for (std::size_t i = 0; i < n; ++i) {
        e += 0.5 * s.gm_m3_per_s2[i] * glm::dot(s.velocity_m_per_s[i], s.velocity_m_per_s[i]);
    }
    for (std::size_t i = 0; i < n; ++i) {
        for (std::size_t j = i + 1; j < n; ++j) {
            e -= s.gm_m3_per_s2[i] * s.gm_m3_per_s2[j] /
                 glm::length(s.position_m[j] - s.position_m[i]);
        }
    }
    return e;
}

glm::dvec3 angular_momentum_gm(const State& s) {
    glm::dvec3 l(0.0);
    for (std::size_t i = 0; i < s.gm_m3_per_s2.size(); ++i) {
        l += s.gm_m3_per_s2[i] * glm::cross(s.position_m[i], s.velocity_m_per_s[i]);
    }
    return l;
}

glm::dvec3 momentum_gm(const State& s) {
    glm::dvec3 p(0.0);
    for (std::size_t i = 0; i < s.gm_m3_per_s2.size(); ++i) {
        p += s.gm_m3_per_s2[i] * s.velocity_m_per_s[i];
    }
    return p;
}

double momentum_scale_gm(const State& s) {
    double sum = 0.0;
    for (std::size_t i = 0; i < s.gm_m3_per_s2.size(); ++i) {
        sum += s.gm_m3_per_s2[i] * glm::length(s.velocity_m_per_s[i]);
    }
    return sum;
}

glm::dvec3 barycentre_m(const State& s) {
    glm::dvec3 r(0.0);
    double mu = 0.0;
    for (std::size_t i = 0; i < s.gm_m3_per_s2.size(); ++i) {
        r += s.gm_m3_per_s2[i] * s.position_m[i];
        mu += s.gm_m3_per_s2[i];
    }
    return r / mu;
}

glm::dvec3 barycentre_velocity(const State& s) {
    return momentum_gm(s) / [&] {
        double mu = 0.0;
        for (const double g : s.gm_m3_per_s2) {
            mu += g;
        }
        return mu;
    }();
}

namespace {

using Mat3 = std::array<std::array<double, 3>, 3>;

Mat3 rot_z(double a) {
    const double c = det_math::cos(a);
    const double s = det_math::sin(a);
    return {{{c, -s, 0.0}, {s, c, 0.0}, {0.0, 0.0, 1.0}}};
}

Mat3 rot_x(double a) {
    const double c = det_math::cos(a);
    const double s = det_math::sin(a);
    return {{{1.0, 0.0, 0.0}, {0.0, c, -s}, {0.0, s, c}}};
}

Mat3 matmul(const Mat3& a, const Mat3& b) {
    Mat3 r{};
    for (std::size_t i = 0; i < 3; ++i) {
        for (std::size_t j = 0; j < 3; ++j) {
            double s = 0.0;
            for (std::size_t k = 0; k < 3; ++k) {
                s += a[i][k] * b[k][j];
            }
            r[i][j] = s;
        }
    }
    return r;
}

glm::dvec3 rotate_vec(const Mat3& m, const glm::dvec3& v) {
    return {m[0][0] * v.x + m[0][1] * v.y + m[0][2] * v.z,
            m[1][0] * v.x + m[1][1] * v.y + m[1][2] * v.z,
            m[2][0] * v.x + m[2][1] * v.y + m[2][2] * v.z};
}

Mat3 orbit_plane() {
    return matmul(rot_z(0.7), matmul(rot_x(0.3), rot_z(0.4)));
}

}  // namespace

KeplerSetup make_kepler(double a_m, double e, double t0_tdb_s) {
    constexpr double kProbeGm = 1.0;
    KeplerSetup k{};
    k.a_m = a_m;
    k.e = e;
    k.mu_m3_per_s2 = kGmSunM3PerS2 + kProbeGm;
    k.period_s = 2.0 * kPi * std::sqrt(a_m * a_m * a_m / kGmSunM3PerS2);
    const double rp = a_m * (1.0 - e);
    const double vp = std::sqrt(k.mu_m3_per_s2 * (1.0 + e) / (a_m * (1.0 - e)));
    const Mat3 rot = orbit_plane();
    k.initial = State{t0_tdb_s,
                      {glm::dvec3(0.0), rotate_vec(rot, glm::dvec3(rp, 0.0, 0.0))},
                      {glm::dvec3(0.0), rotate_vec(rot, glm::dvec3(0.0, vp, 0.0))},
                      {kGmSunM3PerS2, kProbeGm}};
    return k;
}

glm::dvec3 kepler_relative_position(const KeplerSetup& k, double t_s) {
    const double two_pi = 2.0 * kPi;
    const double n = std::sqrt(k.mu_m3_per_s2 / (k.a_m * k.a_m * k.a_m));
    const double m_raw = n * t_s;
    const double m = m_raw - two_pi * std::floor(m_raw / two_pi);
    double ecc_anom = k.e < 0.8 ? m : kPi;
    for (int i = 0; i < 100; ++i) {
        const double f = ecc_anom - k.e * det_math::sin(ecc_anom) - m;
        const double d = f / (1.0 - k.e * det_math::cos(ecc_anom));
        ecc_anom -= d;
        if (std::fabs(d) < 1e-15) {
            break;
        }
    }
    const double x = k.a_m * (det_math::cos(ecc_anom) - k.e);
    const double y = k.a_m * std::sqrt(1.0 - k.e * k.e) * det_math::sin(ecc_anom);
    return rotate_vec(orbit_plane(), glm::dvec3(x, y, 0.0));
}

}  // namespace pandora::sim::testing
