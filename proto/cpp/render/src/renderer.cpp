#include "pandora/render/renderer.hpp"

#include <chrono>
#include <iostream>
#include <limits>
#include <memory>
#include <stdexcept>
#include <utility>

#include "device.hpp"
#include "frame_graph.hpp"
#include "targets.hpp"

namespace pandora::render {

namespace {

// Frame en vol : tampon de commandes, synchronisation et requetes de timestamp.
struct FrameSlot {
    vk::raii::CommandPool pool{nullptr};
    vk::raii::CommandBuffer cmd{nullptr};
    vk::raii::Semaphore image_available{nullptr};
    vk::raii::Fence fence{nullptr};
    vk::raii::QueryPool query{nullptr};
    bool pending = false;  // des temps GPU n'ont pas encore ete recuperes
    std::uint64_t frame_number = 0;
};

// Delai fini (ns) des attentes de fence et d'acquisition : au-dela la frame est sautee, jamais de
// blocage infini.
constexpr std::uint64_t kWaitTimeoutNs = 2'000'000'000;

}  // namespace

struct Renderer::Impl {
    Window& window;
    RendererConfig config;
    ValidationCounters& counters;
    detail::VulkanDevice vulkan;
    RenderContext context;
    detail::Swapchain swapchain;
    std::unique_ptr<detail::GpuImage> hdr;
    std::unique_ptr<detail::GpuImage> depth;
    std::vector<vk::raii::Semaphore> render_finished;
    std::vector<FrameSlot> slots;
    std::unique_ptr<FrameGraph> graph;
    AdapterInfo adapter;
    std::vector<GpuFrameTimes> completed;
    std::vector<CapturedFrame> captures;
    GpuFrameTimes last_gpu;
    std::uint32_t slot_index = 0;
    std::uint64_t frames = 0;

    Impl(Window& win, const RendererConfig& cfg, ValidationCounters& validation_counters)
        : window(win),
          config(cfg),
          counters(validation_counters),
          vulkan(win.handle(), cfg.validation, validation_counters) {
        std::uint32_t width = 0;
        std::uint32_t height = 0;
        window.framebuffer_size(width, height);
        if (width == 0 || height == 0) {
            throw std::runtime_error("fenetre de taille nulle au demarrage");
        }
        swapchain = detail::create_swapchain(vulkan, width, height, config.present_mode, nullptr);
        create_targets();

        context.instance = *vulkan.instance;
        context.physical_device = *vulkan.physical;
        context.device = *vulkan.device;
        context.graphics_queue = *vulkan.queue;
        context.graphics_queue_family = vulkan.queue_family;
        context.allocator = vulkan.allocator->get();
        context.extent = swapchain.extent;
        context.shader_dir = config.shader_dir;
        context.shared_dir = config.shared_dir;

        create_sync();
        graph = std::make_unique<FrameGraph>(window.handle(), context,
                                             static_cast<std::uint32_t>(swapchain.images.size()));
        fill_adapter();
    }

    ~Impl() {
        try {
            vulkan.device.waitIdle();
        } catch (const vk::SystemError& error) {
            std::cerr << "waitIdle a la destruction : " << error.what() << '\n';
        }
    }

    void create_targets() {
        hdr = std::make_unique<detail::GpuImage>(vulkan, kHdrFormat, swapchain.extent,
                                                 vk::ImageUsageFlagBits::eColorAttachment |
                                                     vk::ImageUsageFlagBits::eSampled |
                                                     vk::ImageUsageFlagBits::eTransferSrc,
                                                 vk::ImageAspectFlagBits::eColor);
        depth = std::make_unique<detail::GpuImage>(
            vulkan, kDepthFormat, swapchain.extent,
            vk::ImageUsageFlagBits::eDepthStencilAttachment | vk::ImageUsageFlagBits::eSampled,
            vk::ImageAspectFlagBits::eDepth);
    }

    void create_sync() {
        render_finished.clear();
        for (std::size_t i = 0; i < swapchain.images.size(); ++i) {
            render_finished.emplace_back(vulkan.device, vk::SemaphoreCreateInfo());
        }
        if (!slots.empty()) {
            return;
        }
        slots.resize(kFramesInFlight);
        for (FrameSlot& slot : slots) {
            slot.pool = vk::raii::CommandPool(
                vulkan.device,
                vk::CommandPoolCreateInfo(vk::CommandPoolCreateFlagBits::eResetCommandBuffer,
                                          vulkan.queue_family));
            slot.cmd =
                std::move(vk::raii::CommandBuffers(
                              vulkan.device, vk::CommandBufferAllocateInfo(
                                                 *slot.pool, vk::CommandBufferLevel::ePrimary, 1))
                              .front());
            slot.image_available = vk::raii::Semaphore(vulkan.device, vk::SemaphoreCreateInfo());
            slot.fence = vk::raii::Fence(vulkan.device,
                                         vk::FenceCreateInfo(vk::FenceCreateFlagBits::eSignaled));
            slot.query = vk::raii::QueryPool(
                vulkan.device,
                vk::QueryPoolCreateInfo({}, vk::QueryType::eTimestamp, kTimestampCount));
        }
    }

    void fill_adapter() {
        const detail::DeviceInfo& info = vulkan.info;
        adapter.name = info.name;
        adapter.driver_name = info.driver_name;
        adapter.driver_info = info.driver_info;
        adapter.driver_version = info.driver_version;
        adapter.api_version = info.api_version;
        adapter.instance_version = info.instance_version;
        adapter.timestamp_period_ns = info.timestamp_period_ns;
        adapter.present_mode = swapchain.present_mode_name;
        adapter.validation_requested = config.validation;
        adapter.validation_layer_active = vulkan.validation_layer_active;
        adapter.swapchain_width = swapchain.extent.width;
        adapter.swapchain_height = swapchain.extent.height;
        adapter.swapchain_images = static_cast<std::uint32_t>(swapchain.images.size());
    }

    // Recreation de la swapchain et des cibles ; false si la fenetre est reduite (taille nulle).
    bool recreate() {
        std::uint32_t width = 0;
        std::uint32_t height = 0;
        window.framebuffer_size(width, height);
        if (width == 0 || height == 0) {
            return false;
        }
        vulkan.device.waitIdle();
        detail::Swapchain fresh =
            detail::create_swapchain(vulkan, width, height, config.present_mode, *swapchain.handle);
        swapchain = std::move(fresh);
        create_targets();
        create_sync();
        context.extent = swapchain.extent;
        graph->on_resize(context);
        fill_adapter();
        return true;
    }

    void harvest(FrameSlot& slot) {
        if (!slot.pending) {
            return;
        }
        slot.pending = false;
        auto [result, ticks] = slot.query.getResults<std::uint64_t>(
            0, kTimestampCount, kTimestampCount * sizeof(std::uint64_t), sizeof(std::uint64_t),
            vk::QueryResultFlagBits::e64);
        if (result != vk::Result::eSuccess) {
            throw std::runtime_error("lecture des timestamps GPU impossible");
        }
        const double to_ms = adapter.timestamp_period_ns * 1.0e-6;
        GpuFrameTimes times;
        times.frame = slot.frame_number;
        times.total_ms = static_cast<double>(ticks[kTimestampCount - 1] - ticks[0]) * to_ms;
        times.prepare_ms = static_cast<double>(ticks[1] - ticks[0]) * to_ms;
        for (std::uint32_t i = 0; i < kPassSlotCount; ++i) {
            times.pass_ms[i] = static_cast<double>(ticks[i + 2] - ticks[i + 1]) * to_ms;
        }
        last_gpu = times;
        completed.push_back(times);
    }
};

Renderer::Renderer(Window& window, const RendererConfig& config, ValidationCounters& counters)
    : impl_(std::make_unique<Impl>(window, config, counters)) {}

Renderer::~Renderer() {
    shutdown();
}

void Renderer::shutdown() {
    if (!impl_) {
        return;
    }
    final_adapter_ = impl_->adapter;
    final_frames_ = impl_->frames;
    impl_.reset();  // passes, ImGui, swapchain, VMA, device, instance : messages comptes dans
                    // `counters`
}

FrameResult Renderer::render_frame(const FrameInputs& inputs) {
    Impl& s = *impl_;
    FrameSlot& slot = s.slots[s.slot_index];
    const vk::Result fence_result =
        s.vulkan.device.waitForFences(*slot.fence, VK_TRUE, kWaitTimeoutNs);
    if (fence_result == vk::Result::eTimeout) {
        return {};  // frame sautee
    }
    if (fence_result != vk::Result::eSuccess) {
        throw std::runtime_error("attente de fence echouee");
    }
    s.harvest(slot);
    CapturedFrame captured;
    while (s.graph->harvest_capture(s.slot_index, captured)) {
        s.captures.push_back(std::move(captured));
        captured = CapturedFrame{};
    }

    std::uint32_t width = 0;
    std::uint32_t height = 0;
    s.window.framebuffer_size(width, height);
    if (width == 0 || height == 0) {
        return {};
    }
    if (width != s.context.extent.width || height != s.context.extent.height) {
        if (!s.recreate()) {
            return {};
        }
    }

    std::uint32_t image_index = 0;
    try {
        const auto [acquire_result, index] =
            s.swapchain.handle.acquireNextImage(kWaitTimeoutNs, *slot.image_available, nullptr);
        if (acquire_result == vk::Result::eTimeout || acquire_result == vk::Result::eNotReady) {
            return {};  // frame sautee
        }
        image_index = index;
    } catch (const vk::OutOfDateKHRError&) {
        s.recreate();
        return {};
    }

    UiPanelData panel;
    panel.stats = inputs.ui;
    panel.gpu = s.last_gpu;
    panel.validation_errors = s.counters.errors();
    panel.validation_warnings = s.counters.warnings();
    s.graph->build_ui(panel);

    // cpu_submit_ms : de l'enregistrement de la premiere commande au retour de submit (widgets
    // exclus).
    const auto submit_start = std::chrono::steady_clock::now();

    FrameContext frame;
    frame.cmd = *slot.cmd;
    frame.frame_index = s.slot_index;
    frame.frame_number = s.frames;
    frame.swapchain_image_index = image_index;
    frame.extent = s.context.extent;
    frame.hdr_image = s.hdr->image();
    frame.hdr_view = s.hdr->view();
    frame.depth_image = s.depth->image();
    frame.depth_view = s.depth->view();
    frame.swapchain_image = s.swapchain.images[image_index];
    frame.swapchain_view = *s.swapchain.views[image_index];
    frame.t_tdb_s = inputs.t_tdb_s;
    frame.camera = inputs.camera;
    frame.bodies = inputs.bodies;
    frame.sun_direction = inputs.sun_direction;
    frame.debug_instances = inputs.debug_instances;
    frame.capture_requested = inputs.capture;
    frame.screenshot_requested = inputs.screenshot;

    slot.cmd.reset();
    slot.cmd.begin(vk::CommandBufferBeginInfo(vk::CommandBufferUsageFlagBits::eOneTimeSubmit));
    s.graph->record(frame, *slot.query);
    slot.cmd.end();

    const vk::SemaphoreSubmitInfo wait(*slot.image_available, 0,
                                       vk::PipelineStageFlagBits2::eAllCommands);
    const vk::CommandBufferSubmitInfo command(*slot.cmd);
    const vk::SemaphoreSubmitInfo signal(*s.render_finished[image_index], 0,
                                         vk::PipelineStageFlagBits2::eAllCommands);
    const vk::SubmitInfo2 submit({}, wait, command, signal);
    s.vulkan.device.resetFences(*slot.fence);
    s.vulkan.queue.submit2(submit, *slot.fence);
    slot.pending = true;
    slot.frame_number = s.frames;

    FrameResult result;
    result.rendered = true;
    result.cpu_submit_ms =
        std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - submit_start)
            .count();

    try {
        const vk::PresentInfoKHR present(*s.render_finished[image_index], *s.swapchain.handle,
                                         image_index);
        static_cast<void>(s.vulkan.queue.presentKHR(present));
    } catch (const vk::OutOfDateKHRError&) {
        s.recreate();
    }
    ++s.frames;
    s.slot_index = (s.slot_index + 1) % kFramesInFlight;
    return result;
}

std::vector<GpuFrameTimes> Renderer::take_gpu_times() {
    return std::exchange(impl_->completed, {});
}

void Renderer::finish() {
    impl_->vulkan.device.waitIdle();
    // Recuperer dans l'ordre des frames : l'emplacement suivant est le plus ancien.
    for (std::uint32_t i = 0; i < kFramesInFlight; ++i) {
        const std::uint32_t index = (impl_->slot_index + i) % kFramesInFlight;
        impl_->harvest(impl_->slots[index]);
        CapturedFrame captured;
        while (impl_->graph->harvest_capture(index, captured)) {
            impl_->captures.push_back(std::move(captured));
            captured = CapturedFrame{};
        }
    }
}

std::vector<CapturedFrame> Renderer::take_captures() {
    return std::exchange(impl_->captures, {});
}

const AdapterInfo& Renderer::adapter() const {
    return impl_ ? impl_->adapter : final_adapter_;
}

const RenderContext& Renderer::context() const {
    return impl_->context;
}

std::uint64_t Renderer::frames_rendered() const {
    return impl_ ? impl_->frames : final_frames_;
}

}  // namespace pandora::render
