// Chargement de textures PNG 8 bits vers une image GPU RGBA8 avec chaine de mips (blit lineaire).
#pragma once

#include <memory>
#include <string>

#include "gpu_util.hpp"

namespace pandora::render::planet {

struct Texture {
    std::unique_ptr<gpu::Image> image;
    // Luminance moyenne lineaire (Rec. 709) de l'image decodee, sRGB -> lineaire si `srgb`.
    double mean_luminance = 0.0;
};

// Leve std::runtime_error si le fichier est absent ou illisible. `srgb` : format R8G8B8A8_SRGB
// (couleurs), sinon R8G8B8A8_UNORM (donnees : normales, masques).
Texture load_texture(const RenderContext& context, const std::string& path, bool srgb);

}  // namespace pandora::render::planet
