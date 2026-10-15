// Instance, device, file de commandes graphique et allocateur VMA (vk-bootstrap pour la selection,
// handles adoptes par Vulkan-Hpp RAII : vk-bootstrap ne detruit rien).
#pragma once

#include <vk_mem_alloc.h>

#include <cstdint>
#include <memory>
#include <string>
#include <vulkan/vulkan_raii.hpp>

#include "pandora/render/validation.hpp"

struct GLFWwindow;

namespace pandora::render::detail {

class Allocator {
public:
    explicit Allocator(VmaAllocator allocator) : allocator_(allocator) {}
    ~Allocator();
    Allocator(const Allocator&) = delete;
    Allocator& operator=(const Allocator&) = delete;
    [[nodiscard]] VmaAllocator get() const { return allocator_; }

private:
    VmaAllocator allocator_;
};

struct DeviceInfo {
    std::string name;
    std::string driver_name;
    std::string driver_info;
    std::string driver_version;
    std::string api_version;
    std::string instance_version;
    double timestamp_period_ns = 0.0;
};

// Ordre de declaration = ordre de construction ; la destruction se fait en sens inverse.
class VulkanDevice {
public:
    // window == nullptr : device sans surface (sonde de validation, tests).
    VulkanDevice(GLFWwindow* window, bool validation, ValidationCounters& counters);

    vk::raii::Context context;
    vk::raii::Instance instance{nullptr};
    vk::raii::DebugUtilsMessengerEXT messenger{nullptr};
    vk::raii::SurfaceKHR surface{nullptr};
    vk::raii::PhysicalDevice physical{nullptr};
    vk::raii::Device device{nullptr};
    vk::raii::Queue queue{nullptr};
    std::uint32_t queue_family = 0;
    bool validation_layer_active = false;  // VK_LAYER_KHRONOS_validation reellement chargee
    std::unique_ptr<Allocator> allocator;
    DeviceInfo info;
};

std::string format_api_version(std::uint32_t version);

}  // namespace pandora::render::detail
