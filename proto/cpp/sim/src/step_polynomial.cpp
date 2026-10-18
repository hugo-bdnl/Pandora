#include "pandora/sim/step_polynomial.hpp"

#include <algorithm>
#include <stdexcept>
#include <string>

namespace pandora::sim {

void evaluate_step_polynomial_raw(const double* position0, const double* velocity0,
                                  const double* acceleration0, const double* b, std::size_t m,
                                  double t0_tdb_s, double dt_s, double t_eval_tdb_s,
                                  double* position_out, double* velocity_out) {
    const double h = (t_eval_tdb_s - t0_tdb_s) / dt_s;
    const double dth = dt_s * h;
    for (std::size_t i = 0; i < m; ++i) {
        const double a0 = acceleration0[i];
        const double b0 = b[i];
        const double b1 = b[m + i];
        const double b2 = b[2 * m + i];
        const double b3 = b[3 * m + i];
        const double b4 = b[4 * m + i];
        const double b5 = b[5 * m + i];
        const double b6 = b[6 * m + i];
        const double v_series =
            a0 +
            h * (b0 / 2 +
                 h * (b1 / 3 +
                      h * (b2 / 4 + h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
        const double x_series =
            a0 / 2 +
            h * (b0 / 6 +
                 h * (b1 / 12 +
                      h * (b2 / 20 +
                           h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
        velocity_out[i] = velocity0[i] + dth * v_series;
        position_out[i] = position0[i] + dth * (velocity0[i] + dth * x_series);
    }
}

void evaluate_step_polynomial(const StepPolynomial& poly, double t_tdb_s,
                              std::span<glm::dvec3> position_m,
                              std::span<glm::dvec3> velocity_m_per_s) {
    const std::size_t n = poly.body_count;
    if (position_m.size() < n || velocity_m_per_s.size() < n) {
        throw std::invalid_argument("evaluate_step_polynomial : tableaux de sortie trop courts");
    }
    if (poly.position0_m.size() != 3 * n || poly.velocity0_m_per_s.size() != 3 * n ||
        poly.acceleration0_m_per_s2.size() != 3 * n || poly.b.size() != std::size_t{21} * n) {
        throw std::invalid_argument("evaluate_step_polynomial : polynome incoherent");
    }
    if (!(t_tdb_s >= poly.t0_tdb_s && t_tdb_s <= poly.t_end_tdb_s)) {
        throw std::out_of_range("evaluate_step_polynomial : t hors du pas [" +
                                std::to_string(poly.t0_tdb_s) + " ; " +
                                std::to_string(poly.t_end_tdb_s) + "]");
    }
    const double t_eval = std::min(t_tdb_s, poly.t0_tdb_s + poly.dt_s);
    std::vector<double> pos(3 * n);
    std::vector<double> vel(3 * n);
    evaluate_step_polynomial_raw(poly.position0_m.data(), poly.velocity0_m_per_s.data(),
                                 poly.acceleration0_m_per_s2.data(), poly.b.data(), 3 * n,
                                 poly.t0_tdb_s, poly.dt_s, t_eval, pos.data(), vel.data());
    for (std::size_t i = 0; i < n; ++i) {
        position_m[i] = glm::dvec3(pos[3 * i], pos[3 * i + 1], pos[3 * i + 2]);
        velocity_m_per_s[i] = glm::dvec3(vel[3 * i], vel[3 * i + 1], vel[3 * i + 2]);
    }
}

}  // namespace pandora::sim
