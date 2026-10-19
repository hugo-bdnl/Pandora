#include "gpu_util.hpp"

#include <fstream>
#include <stdexcept>

namespace pandora::render::gpu {

namespace {
constexpr std::uint64_t kSubmitTimeoutNs = 30'000'000'000ULL;
}

std::vector<std::uint32_t> read_spirv(const std::string& path) {
    std::ifstream in(path, std::ios::binary | std::ios::ate);
    if (!in) {
        throw std::runtime_error("shader SPIR-V introuvable : " + path);
    }
    const auto bytes = static_cast<std::size_t>(in.tellg());
    if (bytes == 0 || bytes % sizeof(std::uint32_t) != 0) {
        throw std::runtime_error("SPIR-V invalide : " + path);
    }
    std::vector<std::uint32_t> words(bytes / sizeof(std::uint32_t));
    in.seekg(0);
    in.read(reinterpret_cast<char*>(words.data()), static_cast<std::streamsize>(bytes));
    return words;
}

vk::UniqueShaderModule load_shader(vk::Device device, const std::string& shader_dir,
                                   const std::string& name) {
    const auto code = read_spirv(shader_dir + "/" + name + ".spv");
    return device.createShaderModuleUnique(
        vk::ShaderModuleCreateInfo({}, code.size() * sizeof(std::uint32_t), code.data()));
}

Image::Image(const RenderContext& context, const ImageSpec& spec)
    : allocator_(context.allocator), spec_(spec) {
    const auto info = static_cast<VkImageCreateInfo>(
        vk::ImageCreateInfo({}, spec.type, spec.format, spec.extent, spec.mip_levels, 1,
                            vk::SampleCountFlagBits::e1, vk::ImageTiling::eOptimal, spec.usage));
    VmaAllocationCreateInfo alloc{};
    alloc.usage = VMA_MEMORY_USAGE_AUTO_PREFER_DEVICE;
    alloc.flags = VMA_ALLOCATION_CREATE_DEDICATED_MEMORY_BIT;
    if (vmaCreateImage(allocator_, &info, &alloc, &image_, &allocation_, nullptr) != VK_SUCCESS) {
        throw std::runtime_error("vmaCreateImage a echoue");
    }
    const vk::ImageViewType view_type =
        spec.type == vk::ImageType::e3D ? vk::ImageViewType::e3D : vk::ImageViewType::e2D;
    view_ = context.device.createImageViewUnique(
        vk::ImageViewCreateInfo({}, image_, view_type, spec.format, {},
                                vk::ImageSubresourceRange(spec.aspect, 0, spec.mip_levels, 0, 1)));
}

Image::~Image() {
    view_.reset();
    vmaDestroyImage(allocator_, image_, allocation_);
}

MappedBuffer::MappedBuffer(VmaAllocator allocator, vk::DeviceSize size, vk::BufferUsageFlags usage)
    : allocator_(allocator), size_(size) {
    const auto info = static_cast<VkBufferCreateInfo>(vk::BufferCreateInfo({}, size, usage));
    VmaAllocationCreateInfo alloc{};
    alloc.usage = VMA_MEMORY_USAGE_AUTO;
    alloc.flags =
        VMA_ALLOCATION_CREATE_HOST_ACCESS_SEQUENTIAL_WRITE_BIT | VMA_ALLOCATION_CREATE_MAPPED_BIT;
    VmaAllocationInfo result{};
    if (vmaCreateBuffer(allocator_, &info, &alloc, &buffer_, &allocation_, &result) != VK_SUCCESS) {
        throw std::runtime_error("vmaCreateBuffer a echoue");
    }
    mapped_ = result.pMappedData;
}

MappedBuffer::~MappedBuffer() {
    vmaDestroyBuffer(allocator_, buffer_, allocation_);
}

void MappedBuffer::flush() const {
    vmaFlushAllocation(allocator_, allocation_, 0, VK_WHOLE_SIZE);
}

void submit_and_wait(const RenderContext& context,
                     const std::function<void(vk::CommandBuffer)>& record) {
    const vk::Device device = context.device;
    const vk::UniqueCommandPool pool = device.createCommandPoolUnique(vk::CommandPoolCreateInfo(
        vk::CommandPoolCreateFlagBits::eTransient, context.graphics_queue_family));
    const std::vector<vk::CommandBuffer> buffers = device.allocateCommandBuffers(
        vk::CommandBufferAllocateInfo(*pool, vk::CommandBufferLevel::ePrimary, 1));
    const vk::CommandBuffer cmd = buffers.front();
    cmd.begin(vk::CommandBufferBeginInfo(vk::CommandBufferUsageFlagBits::eOneTimeSubmit));
    record(cmd);
    cmd.end();
    const vk::UniqueFence fence = device.createFenceUnique(vk::FenceCreateInfo());
    const vk::CommandBufferSubmitInfo command(cmd);
    context.graphics_queue.submit2(vk::SubmitInfo2({}, {}, command), *fence);
    if (device.waitForFences(*fence, VK_TRUE, kSubmitTimeoutNs) != vk::Result::eSuccess) {
        throw std::runtime_error("soumission ponctuelle : delai depasse");
    }
}

void image_barrier(vk::CommandBuffer cmd, vk::Image image, const vk::ImageSubresourceRange& range,
                   vk::ImageLayout from, vk::ImageLayout to, vk::PipelineStageFlags2 src_stage,
                   vk::AccessFlags2 src_access, vk::PipelineStageFlags2 dst_stage,
                   vk::AccessFlags2 dst_access) {
    const vk::ImageMemoryBarrier2 barrier(src_stage, src_access, dst_stage, dst_access, from, to,
                                          VK_QUEUE_FAMILY_IGNORED, VK_QUEUE_FAMILY_IGNORED, image,
                                          range);
    cmd.pipelineBarrier2(vk::DependencyInfo({}, {}, {}, barrier));
}

void memory_barrier(vk::CommandBuffer cmd, vk::PipelineStageFlags2 src_stage,
                    vk::AccessFlags2 src_access, vk::PipelineStageFlags2 dst_stage,
                    vk::AccessFlags2 dst_access) {
    const vk::MemoryBarrier2 barrier(src_stage, src_access, dst_stage, dst_access);
    cmd.pipelineBarrier2(vk::DependencyInfo({}, barrier));
}

}  // namespace pandora::render::gpu
