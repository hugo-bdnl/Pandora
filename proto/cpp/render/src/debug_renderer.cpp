#include "debug_renderer.hpp"

#include <array>
#include <cstring>
#include <fstream>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

namespace pandora::render {

namespace {

constexpr vk::Format kCaptureFormat = vk::Format::eR8G8B8A8Unorm;
constexpr std::uint32_t kCubeVertices = 36;
constexpr std::uint32_t kQuadVertices = 6;

struct Push {
    glm::mat4 mvp;
    glm::vec4 color;
    std::uint32_t mesh;
    std::uint32_t shade;
    std::array<std::uint32_t, 2> padding;
};
static_assert(sizeof(Push) == 96);

constexpr vk::ImageSubresourceRange kColorRange(vk::ImageAspectFlagBits::eColor, 0, 1, 0, 1);
constexpr vk::ImageSubresourceRange kDepthRange(vk::ImageAspectFlagBits::eDepth, 0, 1, 0, 1);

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

void barrier(vk::CommandBuffer cmd, vk::Image image, const vk::ImageSubresourceRange& range,
             vk::ImageLayout from, vk::ImageLayout to, vk::PipelineStageFlags2 src_stage,
             vk::AccessFlags2 src_access, vk::PipelineStageFlags2 dst_stage,
             vk::AccessFlags2 dst_access) {
    const vk::ImageMemoryBarrier2 b(src_stage, src_access, dst_stage, dst_access, from, to,
                                    VK_QUEUE_FAMILY_IGNORED, VK_QUEUE_FAMILY_IGNORED, image, range);
    cmd.pipelineBarrier2(vk::DependencyInfo({}, {}, {}, b));
}

// Image VMA + vue ; la vue est detruite avant l'image.
class Image {
public:
    Image(const RenderContext& ctx, vk::Format format, vk::ImageUsageFlags usage,
          vk::ImageAspectFlags aspect)
        : allocator_(ctx.allocator) {
        const auto info = static_cast<VkImageCreateInfo>(
            vk::ImageCreateInfo({}, vk::ImageType::e2D, format, vk::Extent3D(ctx.extent, 1), 1, 1,
                                vk::SampleCountFlagBits::e1, vk::ImageTiling::eOptimal, usage));
        VmaAllocationCreateInfo alloc{};
        alloc.usage = VMA_MEMORY_USAGE_AUTO_PREFER_DEVICE;
        alloc.flags = VMA_ALLOCATION_CREATE_DEDICATED_MEMORY_BIT;
        if (vmaCreateImage(allocator_, &info, &alloc, &image_, &allocation_, nullptr) !=
            VK_SUCCESS) {
            throw std::runtime_error("vmaCreateImage (capture) a echoue");
        }
        view_ = ctx.device.createImageViewUnique(
            vk::ImageViewCreateInfo({}, image_, vk::ImageViewType::e2D, format, {},
                                    vk::ImageSubresourceRange(aspect, 0, 1, 0, 1)));
    }
    ~Image() {
        view_.reset();
        vmaDestroyImage(allocator_, image_, allocation_);
    }
    Image(const Image&) = delete;
    Image& operator=(const Image&) = delete;
    [[nodiscard]] vk::Image image() const { return image_; }
    [[nodiscard]] vk::ImageView view() const { return *view_; }

private:
    VmaAllocator allocator_;
    VkImage image_ = VK_NULL_HANDLE;
    VmaAllocation allocation_ = nullptr;
    vk::UniqueImageView view_;
};

// Tampon hote lisible par le CPU (destination des copies de capture).
class HostBuffer {
public:
    HostBuffer(VmaAllocator allocator, vk::DeviceSize size) : allocator_(allocator), size_(size) {
        const auto info = static_cast<VkBufferCreateInfo>(
            vk::BufferCreateInfo({}, size, vk::BufferUsageFlagBits::eTransferDst));
        VmaAllocationCreateInfo alloc{};
        alloc.usage = VMA_MEMORY_USAGE_AUTO;
        alloc.flags =
            VMA_ALLOCATION_CREATE_HOST_ACCESS_RANDOM_BIT | VMA_ALLOCATION_CREATE_MAPPED_BIT;
        VmaAllocationInfo result{};
        if (vmaCreateBuffer(allocator_, &info, &alloc, &buffer_, &allocation_, &result) !=
            VK_SUCCESS) {
            throw std::runtime_error("vmaCreateBuffer (capture) a echoue");
        }
        mapped_ = result.pMappedData;
    }
    ~HostBuffer() { vmaDestroyBuffer(allocator_, buffer_, allocation_); }
    HostBuffer(const HostBuffer&) = delete;
    HostBuffer& operator=(const HostBuffer&) = delete;

    [[nodiscard]] vk::Buffer buffer() const { return buffer_; }
    void read(std::vector<std::uint8_t>& out) const {
        vmaInvalidateAllocation(allocator_, allocation_, 0, VK_WHOLE_SIZE);
        out.resize(static_cast<std::size_t>(size_));
        std::memcpy(out.data(), mapped_, out.size());
    }

private:
    VmaAllocator allocator_;
    vk::DeviceSize size_;
    VkBuffer buffer_ = VK_NULL_HANDLE;
    VmaAllocation allocation_ = nullptr;
    void* mapped_ = nullptr;
};

void swap_red_blue(std::vector<std::uint8_t>& pixels) {
    for (std::size_t i = 0; i + 3 < pixels.size(); i += 4) {
        std::swap(pixels[i], pixels[i + 2]);
    }
}

}  // namespace

struct DebugRenderer::Impl {
    vk::Device device;
    vk::Format swapchain_format;
    std::string shader_dir;
    vk::UniqueShaderModule vert;
    vk::UniqueShaderModule frag;
    vk::UniquePipelineLayout layout;
    vk::UniquePipeline overlay_pipeline;
    vk::UniquePipeline capture_pipeline;

    VmaAllocator allocator = nullptr;
    vk::Extent2D extent;
    std::unique_ptr<Image> capture_color;
    std::unique_ptr<Image> capture_depth;
    std::vector<std::unique_ptr<HostBuffer>> host_buffers;
    std::vector<std::uint64_t> pending_frame;  // numero de frame en attente par emplacement
    std::vector<bool> pending;
    std::vector<bool> pending_bgra;  // la copie vient de la swapchain (B8G8R8A8) : permuter R et B
    std::vector<CapturedFrame> orphaned;  // captures sauvees avant une recreation des cibles

    explicit Impl(const RenderContext& ctx)
        : device(ctx.device),
          swapchain_format(ctx.swapchain_format),
          shader_dir(ctx.shader_dir),
          allocator(ctx.allocator) {
        const auto vert_code = read_spirv(shader_dir + "/debug/debug.vert.spv");
        const auto frag_code = read_spirv(shader_dir + "/debug/debug.frag.spv");
        vert = device.createShaderModuleUnique(vk::ShaderModuleCreateInfo(
            {}, vert_code.size() * sizeof(std::uint32_t), vert_code.data()));
        frag = device.createShaderModuleUnique(vk::ShaderModuleCreateInfo(
            {}, frag_code.size() * sizeof(std::uint32_t), frag_code.data()));
        const vk::PushConstantRange range(
            vk::ShaderStageFlagBits::eVertex | vk::ShaderStageFlagBits::eFragment, 0, sizeof(Push));
        layout = device.createPipelineLayoutUnique(vk::PipelineLayoutCreateInfo({}, {}, range));
        overlay_pipeline = make_pipeline(ctx.swapchain_format, ctx.depth_format);
        capture_pipeline = make_pipeline(kCaptureFormat, ctx.depth_format);
        pending_frame.assign(ctx.frames_in_flight, 0);
        pending.assign(ctx.frames_in_flight, false);
        pending_bgra.assign(ctx.frames_in_flight, false);
        create_capture_targets(ctx);
    }

    vk::UniquePipeline make_pipeline(vk::Format color_format, vk::Format depth_format) const {
        const std::array stages = {
            vk::PipelineShaderStageCreateInfo({}, vk::ShaderStageFlagBits::eVertex, *vert, "main"),
            vk::PipelineShaderStageCreateInfo({}, vk::ShaderStageFlagBits::eFragment, *frag,
                                              "main")};
        const vk::PipelineVertexInputStateCreateInfo vertex_input;
        const vk::PipelineInputAssemblyStateCreateInfo assembly(
            {}, vk::PrimitiveTopology::eTriangleList);
        const vk::PipelineViewportStateCreateInfo viewport({}, 1, nullptr, 1, nullptr);
        const vk::PipelineRasterizationStateCreateInfo raster(
            {}, VK_FALSE, VK_FALSE, vk::PolygonMode::eFill, vk::CullModeFlagBits::eNone,
            vk::FrontFace::eCounterClockwise, VK_FALSE, 0.0F, 0.0F, 0.0F, 1.0F);
        const vk::PipelineMultisampleStateCreateInfo multisample({}, vk::SampleCountFlagBits::e1);
        const vk::PipelineDepthStencilStateCreateInfo depth({}, VK_TRUE, VK_TRUE,
                                                            vk::CompareOp::eGreater);  // reverse-Z
        vk::PipelineColorBlendAttachmentState attachment;
        attachment.colorWriteMask = vk::ColorComponentFlagBits::eR |
                                    vk::ColorComponentFlagBits::eG |
                                    vk::ColorComponentFlagBits::eB | vk::ColorComponentFlagBits::eA;
        const vk::PipelineColorBlendStateCreateInfo blend({}, VK_FALSE, vk::LogicOp::eCopy,
                                                          attachment);
        const std::array dynamic_states = {vk::DynamicState::eViewport, vk::DynamicState::eScissor};
        const vk::PipelineDynamicStateCreateInfo dynamic({}, dynamic_states);
        const vk::PipelineRenderingCreateInfo rendering(0, color_format, depth_format);
        vk::GraphicsPipelineCreateInfo info({}, stages, &vertex_input, &assembly, nullptr,
                                            &viewport, &raster, &multisample, &depth, &blend,
                                            &dynamic, *layout);
        info.pNext = &rendering;
        auto result = device.createGraphicsPipelineUnique(nullptr, info);
        return std::move(result.value);
    }

    void create_capture_targets(const RenderContext& ctx) {
        extent = ctx.extent;
        capture_color = std::make_unique<Image>(
            ctx, kCaptureFormat,
            vk::ImageUsageFlagBits::eColorAttachment | vk::ImageUsageFlagBits::eTransferSrc,
            vk::ImageAspectFlagBits::eColor);
        capture_depth = std::make_unique<Image>(ctx, ctx.depth_format,
                                                vk::ImageUsageFlagBits::eDepthStencilAttachment,
                                                vk::ImageAspectFlagBits::eDepth);
        host_buffers.clear();
        const vk::DeviceSize bytes = static_cast<vk::DeviceSize>(extent.width) * extent.height * 4;
        for (std::uint32_t i = 0; i < ctx.frames_in_flight; ++i) {
            host_buffers.push_back(std::make_unique<HostBuffer>(allocator, bytes));
        }
    }

    void draw(FrameContext& frame, vk::Pipeline pipeline, std::uint32_t shade) const {
        const vk::CommandBuffer cmd = frame.cmd;
        cmd.bindPipeline(vk::PipelineBindPoint::eGraphics, pipeline);
        cmd.setViewport(0, vk::Viewport(0.0F, 0.0F, static_cast<float>(frame.extent.width),
                                        static_cast<float>(frame.extent.height), 0.0F, 1.0F));
        cmd.setScissor(0, vk::Rect2D({0, 0}, frame.extent));
        for (const DebugInstance& instance : frame.debug_instances) {
            Push push{};
            push.mvp = frame.camera.view_proj * instance.model;
            push.color = instance.color;
            push.mesh = instance.mesh == DebugMesh::Cube ? 0U : 1U;
            push.shade = shade;
            cmd.pushConstants<Push>(
                *layout, vk::ShaderStageFlagBits::eVertex | vk::ShaderStageFlagBits::eFragment, 0,
                push);
            cmd.draw(instance.mesh == DebugMesh::Cube ? kCubeVertices : kQuadVertices, 1, 0, 0);
        }
    }
};

DebugRenderer::DebugRenderer(const RenderContext& context)
    : impl_(std::make_unique<Impl>(context)) {}

DebugRenderer::~DebugRenderer() = default;

void DebugRenderer::on_resize(const RenderContext& context) {
    Impl& s = *impl_;
    if (context.extent.width == s.extent.width && context.extent.height == s.extent.height) {
        return;
    }
    // Le device est au repos (Renderer::recreate) : on sauve les captures en attente avant de
    // detruire les tampons, elles seront rendues par harvest().
    for (std::uint32_t i = 0; i < s.pending.size(); ++i) {
        if (s.pending[i]) {
            CapturedFrame saved;
            saved.frame = s.pending_frame[i];
            saved.width = s.extent.width;
            saved.height = s.extent.height;
            s.host_buffers[i]->read(saved.rgba);
            if (s.pending_bgra[i]) {
                swap_red_blue(saved.rgba);  // copie de swapchain (B8G8R8A8)
            }
            s.orphaned.push_back(std::move(saved));
            s.pending[i] = false;
        }
    }
    s.create_capture_targets(context);
}

void DebugRenderer::record_overlay(FrameContext& frame) {
    if (frame.debug_instances.empty()) {
        return;
    }
    const vk::RenderingAttachmentInfo color(
        frame.swapchain_view, vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eLoad, vk::AttachmentStoreOp::eStore);
    const vk::RenderingAttachmentInfo depth(
        frame.depth_view, vk::ImageLayout::eDepthAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eLoad, vk::AttachmentStoreOp::eStore);
    frame.cmd.beginRendering(
        vk::RenderingInfo({}, vk::Rect2D({0, 0}, frame.extent), 1, 0, color, &depth));
    impl_->draw(frame, *impl_->overlay_pipeline, 1);
    frame.cmd.endRendering();
}

void DebugRenderer::record_capture(FrameContext& frame) {
    if (!frame.capture_requested) {
        return;
    }
    Impl& s = *impl_;
    const vk::CommandBuffer cmd = frame.cmd;
    barrier(cmd, s.capture_color->image(), kColorRange, vk::ImageLayout::eUndefined,
            vk::ImageLayout::eColorAttachmentOptimal, vk::PipelineStageFlagBits2::eAllCommands, {},
            vk::PipelineStageFlagBits2::eColorAttachmentOutput,
            vk::AccessFlagBits2::eColorAttachmentWrite);
    barrier(cmd, s.capture_depth->image(), kDepthRange, vk::ImageLayout::eUndefined,
            vk::ImageLayout::eDepthAttachmentOptimal, vk::PipelineStageFlagBits2::eAllCommands, {},
            vk::PipelineStageFlagBits2::eEarlyFragmentTests |
                vk::PipelineStageFlagBits2::eLateFragmentTests,
            vk::AccessFlagBits2::eDepthStencilAttachmentRead |
                vk::AccessFlagBits2::eDepthStencilAttachmentWrite);

    const vk::ClearValue black(vk::ClearColorValue(std::array<float, 4>{0.0F, 0.0F, 0.0F, 1.0F}));
    const vk::ClearValue far_depth(vk::ClearDepthStencilValue(0.0F, 0));  // reverse-Z
    const vk::RenderingAttachmentInfo color(
        s.capture_color->view(), vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eClear, vk::AttachmentStoreOp::eStore, black);
    const vk::RenderingAttachmentInfo depth(
        s.capture_depth->view(), vk::ImageLayout::eDepthAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eClear, vk::AttachmentStoreOp::eDontCare, far_depth);
    cmd.beginRendering(
        vk::RenderingInfo({}, vk::Rect2D({0, 0}, frame.extent), 1, 0, color, &depth));
    s.draw(frame, *s.capture_pipeline, 0);
    cmd.endRendering();

    barrier(cmd, s.capture_color->image(), kColorRange, vk::ImageLayout::eColorAttachmentOptimal,
            vk::ImageLayout::eTransferSrcOptimal,
            vk::PipelineStageFlagBits2::eColorAttachmentOutput,
            vk::AccessFlagBits2::eColorAttachmentWrite, vk::PipelineStageFlagBits2::eCopy,
            vk::AccessFlagBits2::eTransferRead);
    const vk::BufferImageCopy region(
        0, 0, 0, vk::ImageSubresourceLayers(vk::ImageAspectFlagBits::eColor, 0, 0, 1), {0, 0, 0},
        vk::Extent3D(frame.extent, 1));
    cmd.copyImageToBuffer(s.capture_color->image(), vk::ImageLayout::eTransferSrcOptimal,
                          s.host_buffers[frame.frame_index]->buffer(), region);
    const vk::BufferMemoryBarrier2 to_host(
        vk::PipelineStageFlagBits2::eCopy, vk::AccessFlagBits2::eTransferWrite,
        vk::PipelineStageFlagBits2::eHost, vk::AccessFlagBits2::eHostRead, VK_QUEUE_FAMILY_IGNORED,
        VK_QUEUE_FAMILY_IGNORED, s.host_buffers[frame.frame_index]->buffer(), 0, VK_WHOLE_SIZE);
    cmd.pipelineBarrier2(vk::DependencyInfo({}, {}, to_host));
    s.pending[frame.frame_index] = true;
    s.pending_bgra[frame.frame_index] = false;
    s.pending_frame[frame.frame_index] = frame.frame_number;
}

void DebugRenderer::record_screenshot(FrameContext& frame) {
    if (!frame.screenshot_requested || frame.capture_requested) {
        return;  // une seule copie par frame (le tampon hote de l'emplacement est partage)
    }
    Impl& s = *impl_;
    const vk::CommandBuffer cmd = frame.cmd;
    barrier(cmd, frame.swapchain_image, kColorRange, vk::ImageLayout::eColorAttachmentOptimal,
            vk::ImageLayout::eTransferSrcOptimal,
            vk::PipelineStageFlagBits2::eColorAttachmentOutput,
            vk::AccessFlagBits2::eColorAttachmentWrite, vk::PipelineStageFlagBits2::eCopy,
            vk::AccessFlagBits2::eTransferRead);
    const vk::BufferImageCopy region(
        0, 0, 0, vk::ImageSubresourceLayers(vk::ImageAspectFlagBits::eColor, 0, 0, 1), {0, 0, 0},
        vk::Extent3D(frame.extent, 1));
    cmd.copyImageToBuffer(frame.swapchain_image, vk::ImageLayout::eTransferSrcOptimal,
                          s.host_buffers[frame.frame_index]->buffer(), region);
    barrier(cmd, frame.swapchain_image, kColorRange, vk::ImageLayout::eTransferSrcOptimal,
            vk::ImageLayout::eColorAttachmentOptimal, vk::PipelineStageFlagBits2::eCopy,
            vk::AccessFlagBits2::eTransferRead, vk::PipelineStageFlagBits2::eColorAttachmentOutput,
            vk::AccessFlagBits2::eColorAttachmentRead | vk::AccessFlagBits2::eColorAttachmentWrite);
    const vk::BufferMemoryBarrier2 to_host(
        vk::PipelineStageFlagBits2::eCopy, vk::AccessFlagBits2::eTransferWrite,
        vk::PipelineStageFlagBits2::eHost, vk::AccessFlagBits2::eHostRead, VK_QUEUE_FAMILY_IGNORED,
        VK_QUEUE_FAMILY_IGNORED, s.host_buffers[frame.frame_index]->buffer(), 0, VK_WHOLE_SIZE);
    cmd.pipelineBarrier2(vk::DependencyInfo({}, {}, to_host));
    s.pending[frame.frame_index] = true;
    s.pending_bgra[frame.frame_index] = true;
    s.pending_frame[frame.frame_index] = frame.frame_number;
}

bool DebugRenderer::harvest(std::uint32_t frame_index, CapturedFrame& out) {
    Impl& s = *impl_;
    if (!s.orphaned.empty()) {
        out = std::move(s.orphaned.front());
        s.orphaned.erase(s.orphaned.begin());
        return true;
    }
    if (frame_index >= s.pending.size() || !s.pending[frame_index]) {
        return false;
    }
    s.pending[frame_index] = false;
    out.frame = s.pending_frame[frame_index];
    out.width = s.extent.width;
    out.height = s.extent.height;
    s.host_buffers[frame_index]->read(out.rgba);
    if (s.pending_bgra[frame_index]) {
        swap_red_blue(out.rgba);
    }
    return true;
}

}  // namespace pandora::render
