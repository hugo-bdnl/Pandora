// Briques SSE2 (x86-64 de base, D2) des noyaux de force : deux paires a la fois. Chaque operation
// est une operation IEEE binary64 correctement arrondie appliquee voie par voie (sqrt, division
// comprises) et jamais contractee (D1) : le resultat de chaque voie est bit a bit celui du code
// scalaire.
#pragma once

#include <emmintrin.h>

namespace pandora::sim::forces::simd {

struct PairTerms {
    __m128d dx;
    __m128d dy;
    __m128d dz;
    __m128d s;  // 1 / (r2 * sqrt(r2))
};

// d = r_j - r_i pour deux j consecutifs (x, y, z pointent sur le premier), s = 1 / (r2 sqrt(r2)).
inline PairTerms pair_terms(const double* x, const double* y, const double* z, __m128d xi,
                            __m128d yi, __m128d zi) {
    const __m128d dx = _mm_sub_pd(_mm_loadu_pd(x), xi);
    const __m128d dy = _mm_sub_pd(_mm_loadu_pd(y), yi);
    const __m128d dz = _mm_sub_pd(_mm_loadu_pd(z), zi);
    // r2 = dx*dx + dy*dy + dz*dz evalue de gauche a droite, comme le scalaire.
    const __m128d r2 =
        _mm_add_pd(_mm_add_pd(_mm_mul_pd(dx, dx), _mm_mul_pd(dy, dy)), _mm_mul_pd(dz, dz));
    const __m128d s = _mm_div_pd(_mm_set1_pd(1.0), _mm_mul_pd(r2, _mm_sqrt_pd(r2)));
    return {dx, dy, dz, s};
}

inline double lane0(__m128d v) {
    return _mm_cvtsd_f64(v);
}
inline double lane1(__m128d v) {
    return _mm_cvtsd_f64(_mm_unpackhi_pd(v, v));
}

}  // namespace pandora::sim::forces::simd
