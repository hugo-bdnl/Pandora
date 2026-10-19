// Fonctions de phase de planet/phase.hpp contre integration numerique du disque eclaire.
#include "../src/planet/phase.hpp"

#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <numbers>

namespace {

// Flux relatif d'une sphere de rayon 1 : integrale sur le disque visible (mesure mu d(omega)) de
// `radiance(mu0, mu)`, divisee par la valeur a phase nulle. Soleil dans la direction
// (sin a, 0, cos a), camera selon +z.
template <class F>
double disc_flux(double alpha, F radiance) {
    constexpr int kN = 1200;
    double sum = 0.0;
    for (int i = 0; i < kN; ++i) {
        for (int j = 0; j < kN; ++j) {
            // Disque projete, echantillonne en (x, y) uniforme (aire projetee : dA = dx dy).
            const double x = (i + 0.5) / kN * 2.0 - 1.0;
            const double y = (j + 0.5) / kN * 2.0 - 1.0;
            const double r2 = x * x + y * y;
            if (r2 >= 1.0) {
                continue;
            }
            const double mu = std::sqrt(1.0 - r2);
            const double mu0 = x * std::sin(alpha) + mu * std::cos(alpha);
            if (mu0 > 0.0) {
                sum += radiance(mu0, mu);
            }
        }
    }
    return sum * (2.0 / kN) * (2.0 / kN);
}

}  // namespace

TEST_CASE("phase: Lambert, formule contre integration numerique", "[render][phase]") {
    const auto lambert = [](double mu0, double) { return mu0; };
    const double full = disc_flux(0.0, lambert);
    for (const double deg : {0.0, 30.0, 60.0, 90.0, 120.0, 150.0}) {
        const double a = deg * std::numbers::pi / 180.0;
        CHECK(std::abs(disc_flux(a, lambert) / full - pandora::render::planet::lambert_phase(a)) <
              2.0e-3);
    }
}

TEST_CASE("phase: Lommel-Seeliger, formule contre integration numerique", "[render][phase]") {
    const auto ls = [](double mu0, double mu) { return 2.0 * mu0 / (mu0 + mu); };
    const double full = disc_flux(0.0, ls);
    for (const double deg : {0.0, 30.0, 60.0, 90.0, 120.0, 150.0}) {
        const double a = deg * std::numbers::pi / 180.0;
        CHECK(std::abs(disc_flux(a, ls) / full -
                       pandora::render::planet::lommel_seeliger_phase(a)) < 3.0e-3);
    }
}
