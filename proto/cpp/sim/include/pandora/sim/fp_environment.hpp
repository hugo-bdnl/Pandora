// Environnement flottant du fil courant (spec 002, 2.4, D6) : les drapeaux FTZ (flush-to-zero) et
// DAZ (denormals-are-zero) du registre MXCSR doivent valoir 0 sur tout fil qui integre, sinon les
// sous-normaux sont tronques et les resultats cessent d'etre ceux de l'IEEE 754 complet.
#pragma once

namespace pandora::sim {

// Vrai si FTZ et DAZ du MXCSR du fil appelant valent 0.
[[nodiscard]] bool fp_environment_clean() noexcept;

// Leve std::runtime_error (message explicite) si FTZ ou DAZ est actif sur le fil appelant. `where`
// nomme le fil verifie (ex. "fil physique").
void require_clean_fp_environment(const char* where);

}  // namespace pandora::sim
