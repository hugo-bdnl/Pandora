// Coefficients du schema IAS15 : identites algebriques et valeurs publiees des noeuds.
#include "ias15_coefficients.hpp"

#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <cstddef>

namespace ias = pandora::sim::ias15;

TEST_CASE("IAS15: noeuds de Gauss-Radau (docs/physics/modele-dynamique.md)", "[sim][ias15]") {
    // Valeurs a 30 chiffres du document ; comparaison a l'arrondi pres.
    REQUIRE(ias::kH[0] == 0.0);
    REQUIRE(ias::kH[1] == 0.056262560536922146465652191032);
    REQUIRE(ias::kH[2] == 0.180240691736892364987579942809);
    REQUIRE(ias::kH[3] == 0.352624717113169637373907770171);
    REQUIRE(ias::kH[4] == 0.547153626330555383001448557652);
    REQUIRE(ias::kH[5] == 0.734210177215410531523210608307);
    REQUIRE(ias::kH[6] == 0.885320946839095768090359762932);
    REQUIRE(ias::kH[7] == 0.977520613561287501891174500429);
}

TEST_CASE("IAS15: kGToB et kBToG sont inverses (triangulaires, diagonale unite)", "[sim][ias15]") {
    for (std::size_t r = 0; r < 7; ++r) {
        for (std::size_t c = 0; c < 7; ++c) {
            double sum = 0.0;
            for (std::size_t k = 0; k < 7; ++k) {
                sum += ias::kGToB[r * 7 + k] * ias::kBToG[k * 7 + c];
            }
            INFO("r=" << r << " c=" << c);
            REQUIRE(std::fabs(sum - (r == c ? 1.0 : 0.0)) < 1e-12);
        }
    }
    for (std::size_t r = 0; r < 7; ++r) {
        REQUIRE(ias::kGToB[r * 7 + r] == 1.0);
        for (std::size_t c = 0; c < r; ++c) {
            REQUIRE(ias::kGToB[r * 7 + c] == 0.0);
        }
    }
}

TEST_CASE("IAS15: inverses des noeuds et des differences de noeuds", "[sim][ias15]") {
    for (std::size_t k = 1; k <= 7; ++k) {
        REQUIRE(std::fabs(ias::kHInv[k] * ias::kH[k] - 1.0) < 4e-16);
        for (std::size_t m = 1; m < k; ++m) {
            REQUIRE(std::fabs(ias::kRInv[8 * k + m] * (ias::kH[k] - ias::kH[m]) - 1.0) < 1e-14);
        }
    }
}
