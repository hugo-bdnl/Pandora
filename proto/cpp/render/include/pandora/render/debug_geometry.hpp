// Geometrie de test (cubes, quads) en couleurs unies, pour les scenarios jitter / zfight / free et
// pour valider la camera et la profondeur reverse-Z (spec 4.3). Dessinee en surimpression sur la
// swapchain apres le tonemap (UNORM, sans eclairage) et, a la demande, dans une image de capture
// RGBA8 relue par le CPU.
#pragma once

#include <cstdint>
#include <glm/glm.hpp>
#include <vector>

namespace pandora::render {

enum class DebugMesh : std::uint8_t { Cube, Quad };

// `model` : matrice RELATIVE CAMERA en f32 (rotation * echelle, translation = position - camera).
// Le cube unitaire va de -0.5 a +0.5 ; le quad unitaire est dans le plan z = 0, de -0.5 a +0.5.
struct DebugInstance {
    DebugMesh mesh = DebugMesh::Cube;
    glm::mat4 model{1.0F};
    glm::vec4 color{1.0F};
};

// Image de capture RGBA8 (R, G, B, A en octets, ligne 0 en haut) relue du GPU.
struct CapturedFrame {
    std::uint64_t frame = 0;
    std::uint32_t width = 0;
    std::uint32_t height = 0;
    std::vector<std::uint8_t> rgba;
};

}  // namespace pandora::render
