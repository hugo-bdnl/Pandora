// Garde FMA (spec 2.4, D1/D2) : le compilateur ne doit fusionner ni a*b+c ni rien d'autre dans
// le code du projet. Les valeurs sont lues a l'execution (volatile) pour que le compilateur ne
// puisse pas les plier ; pour ces valeurs fl(a*b)+c != fma(a,b,c) = -2^-60 (constante ci-dessous).
// Le test controle son unite de compilation ET la bibliotheque pandora_sim (sonde fp_probe).
#include <array>
#include <catch2/catch_test_macros.hpp>
#include <cstddef>

#include "pandora/sim/fp_probe.hpp"

#if defined(__AVX__) || defined(__AVX2__) || defined(__FMA__)
#error "D2 : le binaire doit viser le x86-64 de base (SSE2), sans /arch:AVX*"
#endif

namespace {

struct Triple {
    double a;
    double b;
    double c;
};

// a*b = 1 - 2^-60 exactement ; fl(a*b) = 1 ; avec c = -1 : non fusionne = 0, fusionne = -2^-60.
constexpr double kEps = 0x1p-30;
constexpr double kFusedResidue = -0x1p-60;

volatile double g_a = 1.0 + kEps;
volatile double g_b = 1.0 - kEps;
volatile double g_c = -1.0;

double multiply_add(double a, double b, double c) {
    return a * b + c;
}

}  // namespace

TEST_CASE("garde FMA: a*b+c n'est pas fusionne", "[sim][determinism]") {
    const Triple t{g_a, g_b, g_c};
    const double unfused = multiply_add(t.a, t.b, t.c);
    CAPTURE(unfused);
    REQUIRE(unfused != kFusedResidue);  // le code du projet ne fusionne pas
    REQUIRE(unfused == 0.0);
}

TEST_CASE("garde FMA: la bibliotheque sim n'est pas fusionnee", "[sim][determinism]") {
    REQUIRE(pandora::sim::fp_probe() == 0.0);
}

TEST_CASE("garde FMA: accumulation en boucle non fusionnee", "[sim][determinism]") {
    const std::array<double, 4> a{g_a, g_a, g_a, g_a};
    const std::array<double, 4> b{g_b, g_b, g_b, g_b};
    double acc = g_c;
    for (std::size_t i = 0; i < a.size(); ++i) {
        const double product = a[i] * b[i];
        acc = product + acc;
    }
    // Chaque terme vaut 1 apres arrondi : -1 + 4 = 3 exactement si rien n'est fusionne.
    REQUIRE(acc == 3.0);
}
