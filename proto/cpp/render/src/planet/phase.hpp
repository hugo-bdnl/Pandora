// Fonctions de phase des spheres diffusantes, integrees sur le disque (flux de phase). Servent aux
// corps sub-pixel elargis : leur flux est celui du disque resolu, reparti uniformement.
#pragma once

#include <cmath>
#include <numbers>

namespace pandora::render::planet {

// Sphere de Lambert : Phi(alpha) = (sin a + (pi - a) cos a) / pi, Phi(0) = 1 ; alpha : angle de
// phase (Soleil - corps - camera), dans [0, pi].
inline double lambert_phase(double alpha) {
    return (std::sin(alpha) + (std::numbers::pi - alpha) * std::cos(alpha)) / std::numbers::pi;
}

// Sphere de Lommel-Seeliger : Phi(alpha) = 1 - sin(a/2) tan(a/2) ln(cot(a/4)), Phi(0) = 1,
// Phi(pi) = 0 (forme classique, verifiee par integration numerique dans phase_test.cpp).
inline double lommel_seeliger_phase(double alpha) {
    if (alpha <= 1.0e-9) {
        return 1.0;
    }
    if (alpha >= std::numbers::pi - 1.0e-9) {
        return 0.0;
    }
    return 1.0 -
           std::sin(alpha / 2.0) * std::tan(alpha / 2.0) * std::log(1.0 / std::tan(alpha / 4.0));
}

}  // namespace pandora::render::planet
