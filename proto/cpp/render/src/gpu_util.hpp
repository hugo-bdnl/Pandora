// Utilitaires GPU des passes G3 : chargement de shaders, images et tampons VMA, soumission
// ponctuelle.
#pragma once

#include <vk_mem_alloc.h>

#include <cstdint>
#include <functional>
#include <string>
#include <vector>
#include <vulkan/vulkan.hpp>

#include "pandora/render/frame_context.hpp"

namespace pandora::render::gpu {

std::vector<std::uint32_t> read_spirv(const std::string& path);
// `name` relatif a RenderContext::shader_dir, par exemple "planet/planet.frag" (le suffixe .spv est
// ajoute).
vk::UniqueShaderModule load_shader(vk::Device device, const std::string& shader_dir,
                                   const std::string& name);

struct ImageSpec {
    vk::ImageType type = vk::ImageType::e2D;
    vk::Format format = vk::Format::eUndefined;
    vk::Extent3D extent{1, 1, 1};
    std::uint32_t mip_levels = 1;
    vk::ImageUsageFlags usage;
    vk::ImageAspectFlags aspect = vk::ImageAspectFlagBits::eColor;
};

// Image VMA (memoire dediee) + vue complete ; la vue est detruite avant l'image.
class Image {
public:
    Image(const RenderContext& context, const ImageSpec& spec);
    ~Image();
    Image(const Image&) = delete;
    Image& operator=(const Image&) = delete;
    [[nodiscard]] vk::Image image() const { return image_; }
    [[nodiscard]] vk::ImageView view() const { return *view_; }
    [[nodiscard]] const ImageSpec& spec() const { return spec_; }

private:
    VmaAllocator allocator_;
    ImageSpec spec_;
    VkImage image_ = VK_NULL_HANDLE;
    VmaAllocation allocation_ = nullptr;
    vk::UniqueImageView view_;
};

// Tampon visible du CPU, mappe en permanence (ecriture sequentielle).
class MappedBuffer {
public:
    MappedBuffer(VmaAllocator allocator, vk::DeviceSize size, vk::BufferUsageFlags usage);
    ~MappedBuffer();
    MappedBuffer(const MappedBuffer&) = delete;
    MappedBuffer& operator=(const MappedBuffer&) = delete;
    [[nodiscard]] vk::Buffer buffer() const { return buffer_; }
    [[nodiscard]] void* data() const { return mapped_; }
    [[nodiscard]] vk::DeviceSize size() const { return size_; }
    void flush() const;

private:
    VmaAllocator allocator_;
    vk::DeviceSize size_;
    VkBuffer buffer_ = VK_NULL_HANDLE;
    VmaAllocation allocation_ = nullptr;
    void* mapped_ = nullptr;
};

// Enregistre des commandes dans un tampon temporaire, les soumet et attend leur fin (delai fini).
void submit_and_wait(const RenderContext& context,
                     const std::function<void(vk::CommandBuffer)>& record);

void image_barrier(vk::CommandBuffer cmd, vk::Image image, const vk::ImageSubresourceRange& range,
                   vk::ImageLayout from, vk::ImageLayout to, vk::PipelineStageFlags2 src_stage,
                   vk::AccessFlags2 src_access, vk::PipelineStageFlags2 dst_stage,
                   vk::AccessFlags2 dst_access);

void memory_barrier(vk::CommandBuffer cmd, vk::PipelineStageFlags2 src_stage,
                    vk::AccessFlags2 src_access, vk::PipelineStageFlags2 dst_stage,
                    vk::AccessFlags2 dst_access);

}  // namespace pandora::render::gpu
