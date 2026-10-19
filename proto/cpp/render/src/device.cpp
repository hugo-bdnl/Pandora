#include "device.hpp"

#include <GLFW/glfw3.h>
#include <VkBootstrap.h>

#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

namespace pandora::render::detail {

namespace {

template <class T>
T unwrap(vkb::Result<T> result, const char* what) {
    if (!result) {
        std::string message = std::string(what) + " : " + result.error().message();
        for (const auto& reason : result.detailed_failure_reasons()) {
            message += "\n  - " + reason;
        }
        throw std::runtime_error(message);
    }
    return std::move(result.value());
}

VKAPI_ATTR VkBool32 VKAPI_CALL debug_callback(VkDebugUtilsMessageSeverityFlagBitsEXT severity,
                                              VkDebugUtilsMessageTypeFlagsEXT /*type*/,
                                              const VkDebugUtilsMessengerCallbackDataEXT* data,
                                              void* user) {
    auto* counters = static_cast<ValidationCounters*>(user);
    std::string text =
        data != nullptr
            ? std::string(data->pMessageIdName != nullptr ? data->pMessageIdName : "?") + " : " +
                  std::string(data->pMessage != nullptr ? data->pMessage : "")
            : std::string("(pas de donnees)");
    if ((severity & VK_DEBUG_UTILS_MESSAGE_SEVERITY_ERROR_BIT_EXT) != 0) {
        counters->record(ValidationCounters::Severity::Error, text);
    } else if ((severity & VK_DEBUG_UTILS_MESSAGE_SEVERITY_WARNING_BIT_EXT) != 0) {
        counters->record(ValidationCounters::Severity::Warning, text);
    }
    const bool is_error = (severity & VK_DEBUG_UTILS_MESSAGE_SEVERITY_ERROR_BIT_EXT) != 0;
    // VK_TRUE abandonne l'appel fautif : reserve a la sonde de validation.
    return (is_error && counters->abort_on_error()) ? VK_TRUE : VK_FALSE;
}

vkb::Instance build_instance(GLFWwindow* window, bool validation, ValidationCounters& counters) {
    vkb::InstanceBuilder builder;
    builder.set_app_name("pandora-proto").require_api_version(1, 3, 0);
    if (validation) {
        builder.request_validation_layers(true)
            .set_debug_callback(&debug_callback)
            .set_debug_callback_user_data_pointer(&counters)
            .set_debug_messenger_severity(VK_DEBUG_UTILS_MESSAGE_SEVERITY_WARNING_BIT_EXT |
                                          VK_DEBUG_UTILS_MESSAGE_SEVERITY_ERROR_BIT_EXT)
            .set_debug_messenger_type(VK_DEBUG_UTILS_MESSAGE_TYPE_GENERAL_BIT_EXT |
                                      VK_DEBUG_UTILS_MESSAGE_TYPE_VALIDATION_BIT_EXT |
                                      VK_DEBUG_UTILS_MESSAGE_TYPE_PERFORMANCE_BIT_EXT);
    }
    if (window != nullptr) {
        std::uint32_t count = 0;
        const char** extensions = glfwGetRequiredInstanceExtensions(&count);
        if (extensions == nullptr) {
            throw std::runtime_error(
                "GLFW : Vulkan indisponible (extensions d'instance introuvables)");
        }
        builder.enable_extensions(static_cast<std::size_t>(count), extensions);
    }
    return unwrap(builder.build(), "creation de l'instance Vulkan");
}

}  // namespace

std::string format_api_version(std::uint32_t version) {
    return std::to_string(VK_API_VERSION_MAJOR(version)) + "." +
           std::to_string(VK_API_VERSION_MINOR(version)) + "." +
           std::to_string(VK_API_VERSION_PATCH(version));
}

Allocator::~Allocator() {
    vmaDestroyAllocator(allocator_);
}

VulkanDevice::VulkanDevice(GLFWwindow* window, bool validation, ValidationCounters& counters) {
    // Couche installee ? Sinon on continue sans : run.json aura requested=true et layerActive=false
    // (CA-25 echoue). "Installee" ne suffit pas : layerActive est etabli plus bas par une sonde (un
    // appel invalide doit declencher un message de la couche).
    const auto system_info = vkb::SystemInfo::get_system_info();
    const bool layer_available =
        validation && system_info.has_value() && system_info->validation_layers_available;
    validation_layer_active = false;
    vkb::Instance vkb_instance = build_instance(window, validation, counters);
    instance = vk::raii::Instance(context, vkb_instance.instance);
    if (vkb_instance.debug_messenger != VK_NULL_HANDLE) {
        messenger = vk::raii::DebugUtilsMessengerEXT(instance, vkb_instance.debug_messenger);
    }
    if (window != nullptr) {
        VkSurfaceKHR raw_surface = VK_NULL_HANDLE;
        if (glfwCreateWindowSurface(static_cast<VkInstance>(*instance), window, nullptr,
                                    &raw_surface) != VK_SUCCESS) {
            throw std::runtime_error("glfwCreateWindowSurface a echoue");
        }
        surface = vk::raii::SurfaceKHR(instance, raw_surface);
    }

    VkPhysicalDeviceFeatures features10{};
    features10.samplerAnisotropy = VK_TRUE;  // textures de surface (G3)
    features10.dualSrcBlend = VK_TRUE;       // composition de l'atmosphere : L + T * fond (G3)
    VkPhysicalDeviceVulkan13Features features13{};
    features13.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES;
    features13.dynamicRendering = VK_TRUE;
    features13.synchronization2 = VK_TRUE;
    features13.shaderDemoteToHelperInvocation = VK_TRUE;  // `discard` des impostors (SPIR-V 1.6)
    vkb::PhysicalDeviceSelector selector(vkb_instance);
    selector.set_minimum_version(1, 3)
        .set_required_features(features10)
        .set_required_features_13(features13)
        .add_required_extension("VK_KHR_dynamic_rendering");  // exige par le backend Dear ImGui
    if (window != nullptr) {
        selector.set_surface(static_cast<VkSurfaceKHR>(*surface));
    } else {
        selector.defer_surface_initialization();
    }
    vkb::PhysicalDevice vkb_physical = unwrap(selector.select(), "selection du GPU Vulkan 1.3");

    vkb::Device vkb_device = unwrap(vkb::DeviceBuilder(vkb_physical).build(), "creation du device");
    queue_family = unwrap(vkb_device.get_queue_index(vkb::QueueType::graphics), "file graphique");

    physical = vk::raii::PhysicalDevice(instance, vkb_physical.physical_device);
    device = vk::raii::Device(physical, vkb_device.device);
    queue = vk::raii::Queue(device, queue_family, 0);

    if (layer_available) {
        counters.begin_probe();
        bool aborted = false;
        try {
            const vk::BufferCreateInfo invalid({}, 0, vk::BufferUsageFlagBits::eUniformBuffer);
            const vk::raii::Buffer probe_buffer(device, invalid);
        } catch (const vk::ValidationFailedError&) {
            aborted = true;  // attendu : la couche a abandonne l'appel (callback VK_TRUE)
        }
        validation_layer_active = counters.end_probe() > 0 && aborted;
    }

    if (window != nullptr && !physical.getSurfaceSupportKHR(queue_family, *surface)) {
        throw std::runtime_error("la file graphique ne supporte pas la presentation");
    }

    const auto chain =
        physical
            .getProperties2<vk::PhysicalDeviceProperties2, vk::PhysicalDeviceDriverProperties>();
    const auto& props = chain.get<vk::PhysicalDeviceProperties2>().properties;
    const auto& driver = chain.get<vk::PhysicalDeviceDriverProperties>();
    if (props.limits.timestampComputeAndGraphics == VK_FALSE) {
        throw std::runtime_error("le GPU ne supporte pas les timestamps compute/graphics");
    }
    const auto queue_props = physical.getQueueFamilyProperties();
    if (queue_props[queue_family].timestampValidBits == 0) {
        throw std::runtime_error("la file graphique n'a pas de bits de timestamp valides");
    }
    info.name = props.deviceName.data();
    info.driver_name = driver.driverName.data();
    info.driver_info = driver.driverInfo.data();
    info.driver_version = std::to_string(props.driverVersion);
    info.api_version = format_api_version(props.apiVersion);
    info.instance_version = format_api_version(vkb_instance.instance_version);
    info.timestamp_period_ns = static_cast<double>(props.limits.timestampPeriod);

    VmaAllocatorCreateInfo allocator_info{};
    allocator_info.instance = static_cast<VkInstance>(*instance);
    allocator_info.physicalDevice = static_cast<VkPhysicalDevice>(*physical);
    allocator_info.device = static_cast<VkDevice>(*device);
    allocator_info.vulkanApiVersion = VK_API_VERSION_1_3;
    VmaAllocator raw_allocator = nullptr;
    if (vmaCreateAllocator(&allocator_info, &raw_allocator) != VK_SUCCESS) {
        throw std::runtime_error("vmaCreateAllocator a echoue");
    }
    allocator = std::make_unique<Allocator>(raw_allocator);
}

}  // namespace pandora::render::detail
