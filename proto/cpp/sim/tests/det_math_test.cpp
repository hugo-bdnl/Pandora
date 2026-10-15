// Tests de det_math (D3). Valeurs de reference : `tests/reference/det_math_ref.py` (arithmetique
// decimale a 70 chiffres, arrondi au plus proche), jamais la libm de la machine. Precision exigee :
// au plus 8 ulp.
#include "det_math/det_math.hpp"

#include <catch2/catch_test_macros.hpp>
#include <cmath>
#include <cstdint>
#include <limits>

namespace dm = pandora::det_math;

namespace {

constexpr double kMaxUlp = 8.0;

// Ecart en ulp de la reference.
double ulp_error(double got, double want) {
    if (want == 0.0) {
        return got == 0.0 ? 0.0 : std::numeric_limits<double>::infinity();
    }
    const double ulp =
        std::nextafter(std::fabs(want), std::numeric_limits<double>::infinity()) - std::fabs(want);
    return std::fabs(got - want) / ulp;
}

struct Unary {
    double x;
    double want;
};
struct SinCos {
    double x;
    double sin;
    double cos;
};
struct Binary {
    double a;
    double b;
    double want;
};

const SinCos kSinCos[] = {
    {0x1.999999999999ap-4, 0x1.98eaecb8bcb2cp-4, 0x1.fd712f9a817c1p-1},
    {0x1.0000000000000p-1, 0x1.eaee8744b05f0p-2, 0x1.c1528065b7d50p-1},
    {0x1.0000000000000p+0, 0x1.aed548f090ceep-1, 0x1.14a280fb5068cp-1},
    {0x1.0000000000000p+1, 0x1.d18f6ead1b446p-1, -0x1.aa22657537205p-2},
    {0x1.8000000000000p+1, 0x1.210386db6d55bp-3, -0x1.fae04be85e5d2p-1},
    {0x1.921f9f01b866ep+1, 0x1.6428a6aa44cd0p-19, -0x1.fffffffff8420p-1},
    {0x1.4000000000000p+3, -0x1.1689ef5f34f52p-1, -0x1.ad9ac890c6b1fp-1},
    {0x1.9000000000000p+6, -0x1.03425b78c4db8p-1, 0x1.b981dbf665fdfp-1},
    {0x1.f400000000000p+9, 0x1.a75cc150a206bp-1, 0x1.1ff026793f1bbp-1},
    {0x1.88b2f704a9409p+12, -0x1.69e20a6f0f0efp-41, 0x1.0000000000000p+0},
    {0x1.81cd6c8b43958p+13, -0x1.687d5890974a5p-1, 0x1.6b94c3bbe24b8p-1},
    {0x1.86a0000000000p+16, 0x1.24daa9c527e96p-5, -0x1.ffac3841b3da7p-1},
    {-0x1.4000000000000p+1, -0x1.326af0dcfcab1p-1, -0x1.9a2f7ef858b7dp-1},
    {0x1.921fb54442d18p+0, 0x1.0000000000000p+0, 0x1.1a62633145c07p-54},
    {0x1.55cc000000000p+19, 0x1.fb44bc68252a3p-3, -0x1.f00bb84d2e073p-1},
    {0x1.4f8b588e368f1p-17, 0x1.4f8b588e1e8a2p-17, 0x1.ffffffff920c8p-1},
    {0x1.921fb54442d18p-1, 0x1.6a09e667f3bccp-1, 0x1.6a09e667f3bcdp-1},
};

const Binary kAtan2[] = {
    {0x1.0000000000000p+0, 0x1.0000000000000p+0, 0x1.921fb54442d18p-1},
    {0x1.0000000000000p+0, 0x1.0000000000000p+1, 0x1.dac670561bb4fp-2},
    {-0x1.8000000000000p+1, 0x1.0000000000000p-1, -0x1.67d8863bc99bdp+0},
    {0x1.0000000000000p+1, -0x1.0000000000000p+1, 0x1.2d97c7f3321d2p+1},
    {-0x1.0000000000000p+0, -0x1.0000000000000p+0, -0x1.2d97c7f3321d2p+1},
    {0x1.0624dd2f1a9fcp-10, 0x1.f400000000000p+9, 0x1.0c6f7a0b5e767p-20},
    {0x1.4f8b588e368f1p-17, -0x1.8000000000000p+1, 0x1.921f994dfb705p+1},
    {0x0.0p+0, -0x1.0000000000000p+0, 0x1.921fb54442d18p+1},
    {0x0.0p+0, 0x1.0000000000000p+0, 0x0.0p+0},
    {0x1.0000000000000p+0, 0x0.0p+0, 0x1.921fb54442d18p+0},
    {-0x1.0000000000000p+0, 0x0.0p+0, -0x1.921fb54442d18p+0},
    {0x1.4000000000000p+2, 0x1.0624dd2f1a9fcp-10, 0x1.921299d2d0320p+0},
    {-0x1.c000000000000p+2, 0x1.86a0000000000p+16, -0x1.2599ed746417cp-14},
};

const Unary kExp[] = {
    {0x0.0p+0, 0x1.0000000000000p+0},
    {0x1.0000000000000p+0, 0x1.5bf0a8b145769p+1},
    {-0x1.0000000000000p+0, 0x1.78b56362cef38p-2},
    {0x1.0000000000000p-1, 0x1.a61298e1e069cp+0},
    {0x1.4000000000000p+3, 0x1.5829dcf950560p+14},
    {-0x1.4000000000000p+3, 0x1.7cd79b5647c9bp-15},
    {0x1.9000000000000p+6, 0x1.3494a9b171bf5p+144},
    {-0x1.9000000000000p+6, 0x1.a8c1f14e2af5dp-145},
    {0x1.5e00000000000p+9, 0x1.d945df4f8ec8ep+1009},
    {0x1.b7cdfd9d7bdbbp-34, 0x1.000000006df38p+0},
    {0x1.a666666666666p+1, 0x1.b1cd5e7807b7bp+4},
};

const Unary kLog[] = {
    {0x1.0000000000000p+0, 0x0.0p+0},
    {0x1.0000000000000p+1, 0x1.62e42fefa39efp-1},
    {0x1.0000000000000p-1, -0x1.62e42fefa39efp-1},
    {0x1.4000000000000p+3, 0x1.26bb1bbb55516p+1},
    {0x1.12e0be826d695p-30, -0x1.4b927f32bffb8p+4},
    {0x1.523a8a6a7ca09p-18, -0x1.8656df32a3341p+3},
    {0x1.e240c9fbe76c9p+16, 0x1.77281cad8a844p+3},
    {0x1.7e43c8800759cp+996, 0x1.5963447f87fb5p+9},
    {0x1.56e1fc2f8f359p-997, -0x1.5963447f87fb5p+9},
    {0x1.6a09e667f3bcdp+0, 0x1.62e42fefa39f0p-2},
};

const Binary kPow[] = {
    {0x1.523a8a6a7ca09p-18, 0x1.2492492492492p-3, 0x1.66898aec5d0c4p-3},
    {0x1.0000000000000p+1, 0x1.0000000000000p-1, 0x1.6a09e667f3bcdp+0},
    {0x1.4000000000000p+3, 0x1.8000000000000p+1, 0x1.f400000000000p+9},
    {0x1.8000000000000p+0, -0x1.4000000000000p+1, 0x1.7398bf1d1ee70p-2},
    {0x1.c000000000000p+2, 0x1.5555555555555p-2, 0x1.e9b5dba58189dp+0},
    {0x1.523a8a6a7ca09p-18, 0x1.2492492492492p-3, 0x1.66898aec5d0c4p-3},
    {0x1.0000000000000p+1, 0x1.f400000000000p+9, 0x1.0000000000000p+1000},
    {0x1.e240c9fbe76c9p+16, 0x1.0000000000000p-2, 0x1.2bea55de63d4fp+4},
};

}  // namespace

TEST_CASE("det_math: sin et cos contre references decimales", "[det_math]") {
    for (const SinCos& c : kSinCos) {
        INFO("x = " << c.x);
        REQUIRE(ulp_error(dm::sin(c.x), c.sin) <= kMaxUlp);
        REQUIRE(ulp_error(dm::cos(c.x), c.cos) <= kMaxUlp);
    }
    REQUIRE(std::isnan(dm::sin(1e9)));
    REQUIRE(std::isnan(dm::cos(std::numeric_limits<double>::infinity())));
}

TEST_CASE("det_math: atan2 contre references decimales", "[det_math]") {
    for (const Binary& c : kAtan2) {
        INFO("y = " << c.a << " x = " << c.b);
        REQUIRE(ulp_error(dm::atan2(c.a, c.b), c.want) <= kMaxUlp);
    }
    REQUIRE(dm::atan2(0.0, 0.0) == 0.0);
    REQUIRE(std::isnan(dm::atan2(std::numeric_limits<double>::quiet_NaN(), 1.0)));
}

TEST_CASE("det_math: exp et log contre references decimales", "[det_math]") {
    for (const Unary& c : kExp) {
        INFO("x = " << c.x);
        REQUIRE(ulp_error(dm::exp(c.x), c.want) <= kMaxUlp);
    }
    for (const Unary& c : kLog) {
        INFO("x = " << c.x);
        REQUIRE(ulp_error(dm::log(c.x), c.want) <= kMaxUlp);
    }
    REQUIRE(std::isinf(dm::exp(710.0)));
    REQUIRE(dm::exp(-800.0) == 0.0);
    REQUIRE(std::isnan(dm::log(0.0)));
    REQUIRE(std::isnan(dm::log(-1.0)));
}

TEST_CASE("det_math: pow contre references decimales", "[det_math]") {
    for (const Binary& c : kPow) {
        INFO("x = " << c.a << " y = " << c.b);
        REQUIRE(ulp_error(dm::pow(c.a, c.b), c.want) <= kMaxUlp);
    }
    REQUIRE(dm::pow(5.0, 0.0) == 1.0);
    REQUIRE(dm::pow(1.0, 123.0) == 1.0);
    REQUIRE(dm::pow(0.0, 2.0) == 0.0);
    REQUIRE(std::isnan(dm::pow(-2.0, 0.5)));
    REQUIRE(std::isinf(dm::pow(10.0, 400.0)));
    REQUIRE(dm::pow(10.0, -400.0) == 0.0);
}
