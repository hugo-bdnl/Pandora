#include "pandora/sim/fp_environment.hpp"

#include <xmmintrin.h>

#include <stdexcept>
#include <string>

namespace pandora::sim {

namespace {
constexpr unsigned int kFlushToZero = 0x8000U;       // bit 15 du MXCSR
constexpr unsigned int kDenormalsAreZero = 0x0040U;  // bit 6 du MXCSR
}  // namespace

bool fp_environment_clean() noexcept {
    return (_mm_getcsr() & (kFlushToZero | kDenormalsAreZero)) == 0U;
}

void require_clean_fp_environment(const char* where) {
    const unsigned int csr = _mm_getcsr();
    if ((csr & (kFlushToZero | kDenormalsAreZero)) != 0U) {
        throw std::runtime_error(std::string("D6 : FTZ/DAZ actif sur le ") + where +
                                 " (MXCSR = 0x" + std::to_string(csr) +
                                 " en decimal) ; les drapeaux doivent valoir 0");
    }
}

}  // namespace pandora::sim
