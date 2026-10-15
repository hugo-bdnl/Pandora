#include "ui_pass.hpp"

#include <GLFW/glfw3.h>
#include <imgui.h>
#include <imgui_impl_glfw.h>
#include <imgui_impl_vulkan.h>

#include <stdexcept>

namespace pandora::render {

UiPass::UiPass(GLFWwindow* window, const RenderContext& context,
               std::uint32_t swapchain_image_count) {
    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    ImGui::GetIO().IniFilename = nullptr;
    ImGui::StyleColorsDark();
    if (!ImGui_ImplGlfw_InitForVulkan(window, true)) {
        throw std::runtime_error("ImGui_ImplGlfw_InitForVulkan a echoue");
    }

    const auto color_format = static_cast<VkFormat>(context.swapchain_format);
    VkPipelineRenderingCreateInfoKHR rendering{};
    rendering.sType = VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO_KHR;
    rendering.colorAttachmentCount = 1;
    rendering.pColorAttachmentFormats = &color_format;

    ImGui_ImplVulkan_InitInfo info{};
    info.ApiVersion = VK_API_VERSION_1_3;
    info.Instance = static_cast<VkInstance>(context.instance);
    info.PhysicalDevice = static_cast<VkPhysicalDevice>(context.physical_device);
    info.Device = static_cast<VkDevice>(context.device);
    info.QueueFamily = context.graphics_queue_family;
    info.Queue = static_cast<VkQueue>(context.graphics_queue);
    info.DescriptorPoolSize = 16;
    info.MinImageCount = 2;
    info.ImageCount = swapchain_image_count < 2 ? 2 : swapchain_image_count;
    info.UseDynamicRendering = true;
    info.PipelineInfoMain.MSAASamples = VK_SAMPLE_COUNT_1_BIT;
    info.PipelineInfoMain.PipelineRenderingCreateInfo = rendering;
    if (!ImGui_ImplVulkan_Init(&info)) {
        throw std::runtime_error("ImGui_ImplVulkan_Init a echoue");
    }
}

UiPass::~UiPass() {
    ImGui_ImplVulkan_Shutdown();
    ImGui_ImplGlfw_Shutdown();
    ImGui::DestroyContext();
}

void UiPass::build(const UiPanelData& data) {
    ImGui_ImplVulkan_NewFrame();
    ImGui_ImplGlfw_NewFrame();
    ImGui::NewFrame();
    ImGui::SetNextWindowPos(ImVec2(10.0F, 10.0F), ImGuiCond_Always);
    ImGui::SetNextWindowBgAlpha(0.6F);
    ImGui::Begin("Mesures", nullptr,
                 ImGuiWindowFlags_AlwaysAutoResize | ImGuiWindowFlags_NoMove |
                     ImGuiWindowFlags_NoSavedSettings);
    ImGui::Text("fps            : %.1f", data.stats.fps);
    ImGui::Text("CPU frame      : %.3f ms", data.stats.cpu_frame_ms);
    ImGui::Text("GPU total      : %.3f ms", data.gpu.total_ms);
    for (std::uint32_t i = 0; i < kPassSlotCount; ++i) {
        ImGui::Text("  GPU %-12s: %.3f ms", kPassSlotNames[i], data.gpu.pass_ms[i]);
    }
    ImGui::Text("t TDB simule   : %.3f s", data.stats.sim_t_tdb_s);
    ImGui::Text("distance camera: %.3e m", data.stats.camera_distance_m);
    ImGui::Text("bornages       : %llu", static_cast<unsigned long long>(data.stats.clamp_count));
    ImGui::Text("validation     : %llu err, %llu warn",
                static_cast<unsigned long long>(data.validation_errors),
                static_cast<unsigned long long>(data.validation_warnings));
    ImGui::End();
    ImGui::Render();
}

void UiPass::record(FrameContext& frame) {
    const vk::RenderingAttachmentInfo color(
        frame.swapchain_view, vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eLoad, vk::AttachmentStoreOp::eStore);
    vk::RenderingInfo rendering({}, vk::Rect2D({0, 0}, frame.extent), 1, 0, color);
    frame.cmd.beginRendering(rendering);
    ImGui_ImplVulkan_RenderDrawData(ImGui::GetDrawData(), static_cast<VkCommandBuffer>(frame.cmd));
    frame.cmd.endRendering();
}

}  // namespace pandora::render
