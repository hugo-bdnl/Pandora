// Cibles de rendu : swapchain, image HDR RGBA16F, profondeur D32 (VMA).
#pragma once

#include <cstdint>
#include <string>
#include <vector>

#include "device.hpp"
#include "pandora/render/renderer.hpp"

namespace pandora::render::detail {

// Image GPU allouee par VMA, avec sa vue. La vue est detruite avant l'image.
class GpuImage {
public:
    GpuImage(const VulkanDevice& vulkan, vk::Format format, vk::Extent2D extent,
             vk::ImageUsageFlags usage, vk::ImageAspectFlags aspect);
    ~GpuImage();
    GpuImage(const GpuImage&) = delete;
    GpuImage& operator=(const GpuImage&) = delete;

    [[nodiscard]] vk::Image image() const { return image_; }
    [[nodiscard]] vk::ImageView view() const { return *view_; }

private:
    VmaAllocator allocator_;
    VkImage image_ = VK_NULL_HANDLE;
    VmaAllocation allocation_ = nullptr;
    vk::raii::ImageView view_{nullptr};
};

struct Swapchain {
    vk::raii::SwapchainKHR handle{nullptr};
    std::vector<vk::Image> images;
    std::vector<vk::raii::ImageView> views;
    vk::Extent2D extent;
    std::string present_mode_name;
};

// Cree une swapchain B8G8R8A8_UNORM (usage : attachement couleur + source de copie pour les
// captures). Leve si le mode de presentation demande n'est pas disponible (pas de repli
// silencieux).
Swapchain create_swapchain(VulkanDevice& vulkan, std::uint32_t width, std::uint32_t height,
                           PresentMode mode, vk::SwapchainKHR old_swapchain);

}  // namespace pandora::render::detail
