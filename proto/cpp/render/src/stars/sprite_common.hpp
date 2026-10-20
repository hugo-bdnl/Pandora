// Briques communes aux passes de sprites gaussiens (etoiles, galaxie) : tampon de stockage
// device-local rempli une fois, pipeline additif sans ecriture de profondeur, enregistrement du
// dessin. Proprietaire : G4.
#pragma once

#include <cstdint>
#include <functional>
#include <memory>
#include <vulkan/vulkan.hpp>

#include "gpu_util.hpp"
#include "pandora/render/frame_context.hpp"

namespace pandora::render::stars {

// Tampon de stockage en memoire locale du GPU, rempli une seule fois a la construction par
// `fill(pointeur, taille)` (ecrit dans un tampon de transfert, copie, attente de fin).
class DeviceBuffer {
public:
    DeviceBuffer(const RenderContext& context, vk::DeviceSize size,
                 const std::function<void(void*)>& fill);
    ~DeviceBuffer();
    DeviceBuffer(const DeviceBuffer&) = delete;
    DeviceBuffer& operator=(const DeviceBuffer&) = delete;
    [[nodiscard]] vk::Buffer buffer() const { return buffer_; }
    [[nodiscard]] vk::DeviceSize size() const { return size_; }

private:
    VmaAllocator allocator_;
    vk::DeviceSize size_;
    VkBuffer buffer_ = VK_NULL_HANDLE;
    VmaAllocation allocation_ = nullptr;
};

// Pipeline de sprites : 4 sommets en bande de triangles par instance, melange additif (la
// luminance s'ajoute a l'image HDR), test de profondeur >= (reverse-Z : les sprites sont a la
// profondeur 0, l'infini, donc derriere toute geometrie ecrite) sans ecriture.
vk::UniquePipeline make_sprite_pipeline(const RenderContext& context, vk::PipelineLayout layout,
                                        vk::ShaderModule vert, vk::ShaderModule frag);

// Ouvre le rendu (HDR + profondeur, LOAD), dessine `instances` sprites, ferme le rendu.
void draw_sprites(FrameContext& frame, vk::Pipeline pipeline, vk::PipelineLayout layout,
                  vk::DescriptorSet set, std::uint32_t instances);

}  // namespace pandora::render::stars
