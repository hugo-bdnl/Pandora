#include "targets.hpp"

#include <VkBootstrap.h>

#include <stdexcept>

namespace pandora::render::detail {

GpuImage::GpuImage(const VulkanDevice& vulkan, vk::Format format, vk::Extent2D extent,
                   vk::ImageUsageFlags usage, vk::ImageAspectFlags aspect)
    : allocator_(vulkan.allocator->get()) {
    const VkImageCreateInfo image_info = static_cast<VkImageCreateInfo>(
        vk::ImageCreateInfo({}, vk::ImageType::e2D, format, vk::Extent3D(extent, 1), 1, 1,
                            vk::SampleCountFlagBits::e1, vk::ImageTiling::eOptimal, usage));
    VmaAllocationCreateInfo allocation_info{};
    allocation_info.usage = VMA_MEMORY_USAGE_AUTO_PREFER_DEVICE;
    allocation_info.flags = VMA_ALLOCATION_CREATE_DEDICATED_MEMORY_BIT;
    if (vmaCreateImage(allocator_, &image_info, &allocation_info, &image_, &allocation_, nullptr) !=
        VK_SUCCESS) {
        throw std::runtime_error("vmaCreateImage a echoue");
    }
    view_ = vk::raii::ImageView(
        vulkan.device, vk::ImageViewCreateInfo({}, image_, vk::ImageViewType::e2D, format, {},
                                               vk::ImageSubresourceRange(aspect, 0, 1, 0, 1)));
}

GpuImage::~GpuImage() {
    view_ = vk::raii::ImageView(nullptr);
    vmaDestroyImage(allocator_, image_, allocation_);
}

Swapchain create_swapchain(VulkanDevice& vulkan, std::uint32_t width, std::uint32_t height,
                           PresentMode mode, vk::SwapchainKHR old_swapchain) {
    const VkPresentModeKHR wanted =
        mode == PresentMode::Immediate ? VK_PRESENT_MODE_IMMEDIATE_KHR : VK_PRESENT_MODE_FIFO_KHR;
    vkb::SwapchainBuilder builder(
        static_cast<VkPhysicalDevice>(*vulkan.physical), static_cast<VkDevice>(*vulkan.device),
        static_cast<VkSurfaceKHR>(*vulkan.surface), vulkan.queue_family, vulkan.queue_family);
    builder
        .set_desired_format(VkSurfaceFormatKHR{static_cast<VkFormat>(kSwapchainFormat),
                                               VK_COLOR_SPACE_SRGB_NONLINEAR_KHR})
        .set_desired_present_mode(wanted)
        .set_desired_extent(width, height)
        .add_image_usage_flags(VK_IMAGE_USAGE_TRANSFER_SRC_BIT)
        .set_old_swapchain(static_cast<VkSwapchainKHR>(old_swapchain));
    auto built = builder.build();
    if (!built) {
        throw std::runtime_error("creation de la swapchain : " + built.error().message());
    }
    const vkb::Swapchain& created = built.value();
    if (created.present_mode != wanted) {
        vkb::destroy_swapchain(created);
        throw std::runtime_error("mode de presentation demande indisponible sur ce GPU");
    }
    if (created.image_format != static_cast<VkFormat>(kSwapchainFormat)) {
        vkb::destroy_swapchain(created);
        throw std::runtime_error("format de swapchain B8G8R8A8_UNORM indisponible");
    }

    Swapchain result;
    result.handle = vk::raii::SwapchainKHR(vulkan.device, created.swapchain);
    result.extent = vk::Extent2D(created.extent.width, created.extent.height);
    result.present_mode_name = mode == PresentMode::Immediate ? "immediate" : "fifo";
    for (const vk::Image image : result.handle.getImages()) {
        result.images.push_back(image);
        result.views.emplace_back(
            vulkan.device,
            vk::ImageViewCreateInfo(
                {}, image, vk::ImageViewType::e2D, kSwapchainFormat, {},
                vk::ImageSubresourceRange(vk::ImageAspectFlagBits::eColor, 0, 1, 0, 1)));
    }
    return result;
}

}  // namespace pandora::render::detail
