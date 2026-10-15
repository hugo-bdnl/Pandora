#include "det_math/det_math.hpp"

#include <cmath>
#include <limits>

// Algorithmes classiques (reduction d'argument + serie de Taylor ordre eleve), ecrits pour ce
// depot. Constantes (ln 2 en deux morceaux, pi/2 en trois morceaux, 2/pi, pi/2 et pi en deux
// morceaux) : calculees en decimal a 70 chiffres par sim/tests/reference/det_math_ref.py. Aucune
// FMA : /fp:precise, SSE2.

namespace pandora::det_math {

namespace {

constexpr double kInf = std::numeric_limits<double>::infinity();
constexpr double kNaN = std::numeric_limits<double>::quiet_NaN();

constexpr double kLn2Hi = 0x1.62e42ff000000p-1;  // 32 bits : k * kLn2Hi exact pour |k| < 2^21
constexpr double kLn2Lo = -0x1.718432a1b0e26p-35;
constexpr double kLn2 = kLn2Hi + kLn2Lo;
constexpr double kPio2_1 = 0x1.921fb54400000p+0;   // 33 bits : n * kPio2_1 exact pour |n| < 2^20
constexpr double kPio2_2 = 0x1.0b4611a600000p-34;  // 33 bits
constexpr double kPio2_3 = 0x1.3198a2e037073p-69;
constexpr double kTwoOverPi = 0x1.45f306dc9c883p-1;
constexpr double kPio2Hi = 0x1.921fb54442d18p+0;
constexpr double kPio2Lo = 0x1.1a62633145c07p-54;
constexpr double kPiHi = 0x1.921fb54442d18p+1;
constexpr double kPiLo = 0x1.1a62633145c07p-53;

constexpr double kSinCosDomain = 1.6e6;
constexpr double kExpOverflow = 709.782712893384;
constexpr double kExpUnderflow = -745.2;

// Erreur exacte du produit p = fl(a * b) (Dekker 1971, partage de Veltkamp 2^27 + 1) : a * b = p +
// e.
double two_product_error(double a, double b, double p) {
    constexpr double kSplitter = 134217729.0;
    double t = kSplitter * a;
    const double a_hi = t - (t - a);
    const double a_lo = a - a_hi;
    t = kSplitter * b;
    const double b_hi = t - (t - b);
    const double b_lo = b - b_hi;
    return ((a_hi * b_hi - p) + a_hi * b_lo + a_lo * b_hi) + a_lo * b_lo;
}

// exp(a + c) pour c petit devant a (c = terme correctif du produit y * log x de pow).
double exp_split(double a, double c) {
    if (!(a <= kExpOverflow)) {
        return a > kExpOverflow ? kInf : kNaN;
    }
    if (a < kExpUnderflow) {
        return 0.0;
    }
    const double kf = std::floor(a / kLn2 + 0.5);
    const double r = ((a - kf * kLn2Hi) - kf * kLn2Lo) + c;  // |r| <= ~0.3466
    double s = 1.0;
    for (int i = 17; i >= 1; --i) {
        s = 1.0 + r * s / static_cast<double>(i);
    }
    return std::ldexp(s, static_cast<int>(kf));
}

// log x = big + small avec big = k * ln2_hi exact (x > 0 fini).
struct LogParts {
    double big;
    double small;
};

LogParts log_parts(double x) {
    int e = 0;
    double m = std::frexp(x, &e);  // m dans [0,5 ; 1)
    if (m < 0.7071067811865476) {
        m *= 2.0;
        --e;
    }
    const double kd = static_cast<double>(e);
    const double f = (m - 1.0) / (m + 1.0);
    const double s = f * f;
    // log m = 2 f (1 + s/3 + s^2/5 + ...) ; q = somme_{j>=1} s^(j-1) / (2j+1)
    double q = 0.0;
    for (int j = 15; j >= 1; --j) {
        q = 1.0 / static_cast<double>(2 * j + 1) + s * q;
    }
    const double two_f = 2.0 * f;
    const double tail = two_f * s * q;
    return {kd * kLn2Hi, (kd * kLn2Lo + tail) + two_f};
}

struct Reduced {
    double r;
    int quadrant;
};

bool reduce_pio2(double x, Reduced& out) {
    if (!(std::fabs(x) < kSinCosDomain)) {
        return false;
    }
    const double nf = std::floor(x * kTwoOverPi + 0.5);
    out.r = ((x - nf * kPio2_1) - nf * kPio2_2) - nf * kPio2_3;
    const int n = static_cast<int>(nf);
    out.quadrant = ((n % 4) + 4) % 4;
    return true;
}

// sin r et cos r pour |r| <= pi/4 + epsilon (formes imbriquees 1 - r^2 / (k (k+1)) (...)).
double sin_kernel(double r) {
    const double r2 = r * r;
    double s = 1.0;
    for (int i = 13; i >= 1; --i) {
        s = 1.0 - r2 * s / static_cast<double>((2 * i) * (2 * i + 1));
    }
    return r * s;
}

double cos_kernel(double r) {
    const double r2 = r * r;
    double c = 1.0;
    for (int i = 13; i >= 1; --i) {
        c = 1.0 - r2 * c / static_cast<double>((2 * i - 1) * (2 * i));
    }
    return c;
}

// atan t pour t dans [0 ; 1] : deux demi-angles puis serie de Taylor sur u <= tan(pi/16) = 0,199.
double atan_unit(double t) {
    double u = t / (1.0 + std::sqrt(1.0 + t * t));
    u = u / (1.0 + std::sqrt(1.0 + u * u));
    const double u2 = u * u;
    double s = 0.0;
    for (int k = 14; k >= 0; --k) {
        const double sign = (k % 2 == 0) ? 1.0 : -1.0;
        s = sign / static_cast<double>(2 * k + 1) + u2 * s;
    }
    return 4.0 * (u * s);
}

}  // namespace

double exp(double x) {
    if (std::isnan(x)) {
        return kNaN;
    }
    return exp_split(x, 0.0);
}

double log(double x) {
    if (!(x > 0.0) || !std::isfinite(x)) {
        return kNaN;
    }
    const LogParts p = log_parts(x);
    return p.big + p.small;
}

double pow(double x, double y) {
    if (!std::isfinite(x) || !std::isfinite(y) || x < 0.0) {
        return kNaN;
    }
    if (x == 0.0) {
        return y > 0.0 ? 0.0 : kNaN;
    }
    if (y == 0.0 || x == 1.0) {
        return 1.0;
    }
    const LogParts p = log_parts(x);
    const double w = y * p.big;
    const double c = two_product_error(y, p.big, w) + y * p.small;
    return exp_split(w, c);
}

double sin(double x) {
    Reduced red{};
    if (!reduce_pio2(x, red)) {
        return kNaN;
    }
    switch (red.quadrant) {
        case 0:
            return sin_kernel(red.r);
        case 1:
            return cos_kernel(red.r);
        case 2:
            return -sin_kernel(red.r);
        default:
            return -cos_kernel(red.r);
    }
}

double cos(double x) {
    Reduced red{};
    if (!reduce_pio2(x, red)) {
        return kNaN;
    }
    switch (red.quadrant) {
        case 0:
            return cos_kernel(red.r);
        case 1:
            return -sin_kernel(red.r);
        case 2:
            return -cos_kernel(red.r);
        default:
            return sin_kernel(red.r);
    }
}

double atan2(double y, double x) {
    if (!std::isfinite(x) || !std::isfinite(y)) {
        return kNaN;
    }
    const double ax = std::fabs(x);
    const double ay = std::fabs(y);
    if (ax == 0.0 && ay == 0.0) {
        return 0.0;
    }
    const bool swap = ay > ax;
    double a = atan_unit(swap ? ax / ay : ay / ax);
    if (swap) {
        a = (kPio2Hi - a) + kPio2Lo;
    }
    if (x < 0.0) {
        a = (kPiHi - a) + kPiLo;
    }
    return y < 0.0 ? -a : a;
}

}  // namespace pandora::det_math
