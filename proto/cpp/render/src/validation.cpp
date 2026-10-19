#include "pandora/render/validation.hpp"

#include <stdexcept>

#include "device.hpp"

namespace pandora::render {

void ValidationCounters::record(Severity severity, const std::string& text) {
    if (probing_.load()) {
        ++probe_hits_;  // sonde de couche : ni erreur ni avertissement de l'application
        return;
    }
    if (severity == Severity::Error) {
        ++errors_;
    } else {
        ++warnings_;
    }
    const std::lock_guard<std::mutex> lock(mutex_);
    if (messages_.size() < kMaxStoredMessages) {
        messages_.push_back((severity == Severity::Error ? "ERROR " : "WARNING ") + text);
    }
}

std::vector<std::string> ValidationCounters::first_messages() const {
    const std::lock_guard<std::mutex> lock(mutex_);
    return messages_;
}

ValidationProbeResult run_validation_probe() {
    ValidationCounters counters;
    detail::VulkanDevice vulkan(nullptr, true, counters);
    if (!vulkan.validation_layer_active) {
        throw std::runtime_error("couche VK_LAYER_KHRONOS_validation indisponible");
    }
    ValidationProbeResult result;

    // Appel valide : un tampon de 256 octets.
    {
        const vk::BufferCreateInfo valid({}, 256, vk::BufferUsageFlagBits::eUniformBuffer);
        const vk::raii::Buffer buffer(vulkan.device, valid);
    }
    result.errors_after_valid_call = counters.errors();

    // Appel volontairement invalide : taille nulle (VUID-VkBufferCreateInfo-size-00912).
    counters.set_abort_on_error(true);  // la couche abandonne l'appel invalide (VK_TRUE)
    try {
        const vk::BufferCreateInfo invalid({}, 0, vk::BufferUsageFlagBits::eUniformBuffer);
        const vk::raii::Buffer buffer(vulkan.device, invalid);
    } catch (const vk::ValidationFailedError&) {
        result.invalid_call_aborted_by_layer = true;  // eErrorValidationFailedEXT, et rien d'autre
    }
    counters.set_abort_on_error(false);
    result.errors_after_invalid_call = counters.errors();
    result.messages = counters.first_messages();
    return result;
}

}  // namespace pandora::render
