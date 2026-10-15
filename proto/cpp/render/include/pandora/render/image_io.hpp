// Ecriture PNG des captures RGBA8 (stb_image_write, domaine public / MIT).
#pragma once

#include <filesystem>

#include "pandora/render/debug_geometry.hpp"

namespace pandora::render {

// Ecrit `image` (RGBA8, ligne 0 en haut) en PNG ; leve std::runtime_error en cas d'echec.
void write_png(const std::filesystem::path& path, const CapturedFrame& image);

}  // namespace pandora::render
