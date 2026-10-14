#include "pandora/procgen/fp_probe.hpp"

#if defined(__AVX__) || defined(__AVX2__) || defined(__FMA__)
#error "D2 : pandora_procgen doit viser le x86-64 de base (SSE2), sans /arch:AVX*"
#endif

namespace pandora::procgen {

namespace {
volatile double g_a = 1.0 + 0x1p-30;
volatile double g_b = 1.0 - 0x1p-30;
volatile double g_c = -1.0;
}  // namespace

double fp_probe() {
    const double a = g_a;
    const double b = g_b;
    const double c = g_c;
    return a * b + c;
}

}  // namespace pandora::procgen
