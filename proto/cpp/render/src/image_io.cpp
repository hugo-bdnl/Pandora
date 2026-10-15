#include "pandora/render/image_io.hpp"

#include <stdexcept>
#include <string>

#define STB_IMAGE_WRITE_IMPLEMENTATION
#include <stb_image_write.h>

namespace pandora::render {

void write_png(const std::filesystem::path& path, const CapturedFrame& image) {
    const std::size_t expected = static_cast<std::size_t>(image.width) * image.height * 4;
    if (image.width == 0 || image.height == 0 || image.rgba.size() != expected) {
        throw std::runtime_error("capture invalide, PNG non ecrit : " + path.string());
    }
    const std::string text = path.string();
    const int stride = static_cast<int>(image.width) * 4;
    if (stbi_write_png(text.c_str(), static_cast<int>(image.width), static_cast<int>(image.height),
                       4, image.rgba.data(), stride) == 0) {
        throw std::runtime_error("ecriture PNG impossible : " + text);
    }
}

}  // namespace pandora::render
